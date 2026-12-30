"""Hands a built animal to Blender (mesh, skeleton, weights, material, actions), has it
write the .glb, and adds what the game reads beside: the skin's slots, its palette and what
each clip is."""

import json
import math
import struct
import tempfile
from pathlib import Path

import numpy as np

from .anim import FPS
from .rig import Solver
from .xf import quat

# The game's axes in Blender's: (x, y, z) -> (x, -z, y).
B = np.array([[1, 0, 0], [0, 0, -1], [0, 1, 0]], float)


def _image(bpy, name, rgba):
    h, w = rgba.shape[:2]
    img = bpy.data.images.new(name, w, h, alpha=True)
    img.colorspace_settings.name = "sRGB"
    img.pixels.foreach_set((rgba[::-1].astype(np.float32) / 255).ravel())
    img.pack()
    return img


def png(rgba):
    """PNG bytes, plain (no library Blender's Python lacks)."""
    import zlib

    h, w = rgba.shape[:2]
    raw = b"".join(b"\0" + rgba[y].astype(np.uint8).tobytes() for y in range(h))
    chunk = lambda k, d: struct.pack(">I", len(d)) + k + d + struct.pack(">I", zlib.crc32(k + d))
    return b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, 6, 0, 0, 0)) + chunk(b"IDAT", zlib.compress(raw, 9)) + chunk(b"IEND", b"")


def export(model, path):
    import bpy
    from mathutils import Matrix, Quaternion, Vector

    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    scene.render.fps = FPS
    mesh, rig, skin = model.mesh, model.rig, model.skin

    # The meshes: one, or for people one for each part of each piece, so they can be worn
    # one without another. Corners are split where the skin's charts meet.
    split = bool(getattr(mesh, "hides", None))
    objects, keeps = [], []
    groups = {}
    for i, (f, part, _) in enumerate(mesh.faces):
        groups.setdefault(part if split else model.name, []).append((f, skin.uv(i)))
    for name, (ids, _, _) in mesh.decals.items():
        uv = skin.decal_uv(name)
        groups.setdefault(name if split else model.name, []).append((ids, uv))
    count = 0
    for name, faces in groups.items():
        verts, uvs, index, tris, keep = [], [], {}, [], []
        for f, uv in faces:
            ids = []
            for k, t in zip(f, uv):
                key = (k, round(t[0], 6), round(t[1], 6))
                if key not in index:
                    index[key] = len(verts)
                    verts.append(mesh.verts[k])
                    uvs.append(t)
                    keep.append(k)
                ids.append(index[key])
            # A decal's four corners run clockwise as seen.
            tris += [ids] if len(ids) == 3 else [[ids[0], ids[3], ids[2]], [ids[0], ids[2], ids[1]]]
        count += len(tris)
        me = bpy.data.meshes.new(name)
        me.from_pydata([tuple(B @ v) for v in verts], [], tris)
        layer = me.uv_layers.new(name="skin")
        for loop in me.loops:
            u, v = uvs[loop.vertex_index]
            layer.data[loop.index].uv = (u, 1 - v)
        body = bpy.data.objects.new(name, me)
        scene.collection.objects.link(body)
        objects.append(body)
        keeps.append(keep)

    rgba, slots = skin.images(model.default_colours())
    mat = bpy.data.materials.new(model.name)
    mat.use_nodes = True
    nodes, links = mat.node_tree.nodes, mat.node_tree.links
    shader = next(n for n in nodes if n.type == "BSDF_PRINCIPLED")
    tex = nodes.new("ShaderNodeTexImage")
    tex.image, tex.interpolation = _image(bpy, "skin", rgba), "Closest"
    links.new(tex.outputs["Color"], shader.inputs["Base Color"])
    shader.inputs["Roughness"].default_value = 1.0
    for body in objects:
        body.data.materials.append(mat)

    # The skeleton.
    arm = bpy.data.armatures.new(model.name + "_rig")
    ob = bpy.data.objects.new(model.name + "_rig", arm)
    scene.collection.objects.link(ob)
    bpy.context.view_layer.objects.active = ob
    bpy.ops.object.mode_set(mode="EDIT")
    for n in rig.names:
        bone = arm.edit_bones.new(n)
        a, b = B @ rig.at[n], B @ rig.end(n)
        if np.linalg.norm(b - a) < 0.01:
            b = a + np.array([0, 0.03, 0])
        bone.head, bone.tail = a, b
        if rig.parent[n]:
            bone.parent = arm.edit_bones[rig.parent[n]]
    bpy.ops.object.mode_set(mode="OBJECT")
    rest = {n: np.array(arm.bones[n].matrix_local.to_3x3()) for n in rig.names}
    for body, keep in zip(objects, keeps):
        body.parent = ob
        groups = {n: body.vertex_groups.new(name=n) for n in rig.names}
        for i, k in enumerate(keep):
            for n, w in mesh.weights[k].items():
                groups[n].add([i], w, "REPLACE")
        mod = body.modifiers.new("rig", "ARMATURE")
        mod.object = ob

    for pb in ob.pose.bones:
        pb.rotation_mode = "QUATERNION"
    ob.animation_data_create()
    solver = getattr(rig, "solver", Solver)(rig)
    clips, baked = {}, {}
    for clip in model.clips:
        solver.short = 0.0
        times = clip.frames()
        poses = [solver.solve(clip.at(t)) for t in times]
        if solver.short > 0.012 * rig.scale:
            print(f"  {clip.name}: a foot falls {solver.short:.3f} short of where it is put")
        meta = dict(clip.meta)
        if "stride" in meta:
            meta["stride"] = round(meta["stride"] * rig.scale, 4)
        clips[clip.name] = {"seconds": round(clip.seconds, 4), "loop": clip.loop, **meta}
        # Each bone's turn, place and size against its rest, in its own axes.
        moves = {}
        for n in rig.names:
            r = B.T @ rest[n]
            q = np.array([quat(r.T @ p[n][0] @ r) for p in poses])
            for i in range(1, len(q)):
                if np.dot(q[i], q[i - 1]) < 0:
                    q[i] = -q[i]
            moves[n] = (q, np.array([r.T @ p[n][1] for p in poses]), np.array([p[n][2] for p in poses]))
        if split:
            # A wardrobe's hundreds of meshes and dozens of clips are too many for Blender to
            # play through one by one: its clips go straight into the file it writes.
            baked[clip.name] = (times, moves)
            continue
        action = bpy.data.actions.new(clip.name)
        action.use_fake_user = True
        slot = action.slots.new("OBJECT", ob.name)
        strip = action.layers.new("base").strips.new(type="KEYFRAME")
        bag = strip.channelbag(slot, ensure=True)
        frames = np.array([t * FPS for t in times], np.float32)

        def curve(bone, what, i, values):
            fc = bag.fcurves.new(f'pose.bones["{bone}"].{what}', index=i)
            fc.keyframe_points.add(len(frames))
            co = np.empty(len(frames) * 2, np.float32)
            co[0::2], co[1::2] = frames, values
            fc.keyframe_points.foreach_set("co", co)
            fc.keyframe_points.foreach_set("interpolation", np.full(len(frames), 1, np.int32))
            fc.update()

        for n, (q, move, size) in moves.items():
            for i, k in enumerate((3, 0, 1, 2)):
                curve(n, "rotation_quaternion", i, q[:, k])
            if n in ("root", "pelvis") or np.abs(move).max() > 1e-5:
                for i in range(3):
                    curve(n, "location", i, move[:, i])
            if n == "lids" or np.abs(size - 1).max() > 1e-5:
                for i in range(3):
                    curve(n, "scale", i, size)
        ob.animation_data.action = action
        ob.animation_data.action_slot = slot

    path = Path(path)
    path.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory() as tmp:
        out = Path(tmp) / "out.glb"
        bpy.ops.export_scene.gltf(
            filepath=str(out), export_format="GLB", export_yup=True, export_apply=False, export_animations=not split,
            export_animation_mode="ACTIONS", export_force_sampling=True, export_optimize_animation_size=True,
            export_optimize_animation_keep_anim_armature=False, export_def_bones=False, export_skins=True, export_all_influences=False,
            export_materials="EXPORT", export_image_format="AUTO", export_morph=False, export_cameras=False, export_lights=False,
            export_extras=False, export_anim_single_armature=True, export_reset_pose_bones=True,
        )
        glb = out.read_bytes()
    more = {
        "palette": model.palette,
        "clips": clips,
        "legs": [
            {"name": l.name, "hind": l.hind, "left": l.left, "scapula": l.scapula, "upper": l.upper, "lower": l.lower, "foot": l.foot, "toe": l.toe}
            for l in rig.legs
        ],
        **model.meta,
    }
    path.write_bytes(_with(glb, png(slots), more, baked))
    return count


def _clip(doc, name, times, moves):
    """A clip as glTF has it, its numbers still arrays: each bone's node turned, moved and
    sized from where it rests."""
    from .xf import matrix

    nodes = {n.get("name"): i for i, n in enumerate(doc["nodes"])}
    t = np.array(times, np.float32)
    channels, samplers = [], []
    for bone, (q, move, size) in moves.items():
        node = doc["nodes"][nodes[bone]]
        turn, at = np.array(node.get("rotation", [0, 0, 0, 1]), float), np.array(node.get("translation", [0, 0, 0]), float)
        x0, y0, z0, w0 = turn
        x, y, z, w = q.T
        turned = np.stack([w0 * x + x0 * w + y0 * z - z0 * y, w0 * y - x0 * z + y0 * w + z0 * x, w0 * z + x0 * y - y0 * x + z0 * w, w0 * w - x0 * x - y0 * y - z0 * z], -1)
        for what, v in (("rotation", turned), ("translation", at + move @ matrix(turn).T), ("scale", np.repeat(size[:, None], 3, 1))):
            samplers.append({"input": t, "output": v.astype(np.float32)})
            channels.append({"sampler": len(samplers) - 1, "target": {"node": nodes[bone], "path": what}})
    return {"name": name, "channels": channels, "samplers": samplers}


def _with(glb, slots, more, baked):
    """`glb` with the slots image added, `more` in the asset's extras for the game, and its
    clips packed: turns in 16-bit whole numbers, as glTF allows, and no track for a bone
    that never leaves its rest."""
    (n,) = struct.unpack_from("<I", glb, 12)
    doc = json.loads(glb[20 : 20 + n])
    old = glb[20 + n + 8 :]
    views, accessors, data = doc["bufferViews"], doc["accessors"], bytearray()
    new_views, new_accessors, moved, seen = [], [], {}, {}

    def store(raw, target=None):
        if raw in seen:
            return seen[raw]
        data.extend(b"\0" * (-len(data) % 4))
        view = {"buffer": 0, "byteOffset": len(data), "byteLength": len(raw)}
        if target:
            view["target"] = target
        data.extend(raw)
        new_views.append(view)
        seen[raw] = len(new_views) - 1
        return seen[raw]

    def raw_of(accessor):
        v = views[accessor["bufferView"]]
        size = {5120: 1, 5121: 1, 5122: 2, 5123: 2, 5125: 4, 5126: 4}[accessor["componentType"]] * {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4, "MAT4": 16}[accessor["type"]]
        o = v.get("byteOffset", 0) + accessor.get("byteOffset", 0)
        assert v.get("byteStride", size) == size
        return bytes(old[o : o + size * accessor["count"]]), v.get("target")

    def keep(i):
        if i not in moved:
            raw, target = raw_of(accessors[i])
            a = {k: v for k, v in accessors[i].items() if k not in ("bufferView", "byteOffset")}
            new_accessors.append({"bufferView": store(raw, target), **a})
            moved[i] = len(new_accessors) - 1
        return moved[i]

    for mesh in doc["meshes"]:
        for p in mesh["primitives"]:
            p["attributes"] = {k: keep(i) for k, i in p["attributes"].items()}
            p["indices"] = keep(p["indices"])
    for skin in doc["skins"]:
        skin["inverseBindMatrices"] = keep(skin["inverseBindMatrices"])
    rest = {"rotation": [0, 0, 0, 1], "translation": [0, 0, 0], "scale": [1, 1, 1]}
    doc["animations"] = doc.get("animations", []) + [_clip(doc, name, *clip) for name, clip in baked.items()]
    for anim in doc["animations"]:
        channels, samplers = [], []
        for ch in anim["channels"]:
            s = anim["samplers"][ch["sampler"]]
            what = ch["target"]["path"]
            ours = isinstance(s["output"], np.ndarray)
            v = s["output"] if ours else np.frombuffer(raw_of(accessors[s["output"]])[0], np.float32).reshape(-1, 4 if what == "rotation" else 3)
            at = np.array(doc["nodes"][ch["target"]["node"]].get(what, rest[what]), np.float32)
            off = np.minimum(np.abs(v - at).max(), np.abs(v + at).max()) if what == "rotation" else np.abs(v - at).max()
            if off < 1e-4:
                continue
            if what == "rotation":
                raw = np.round(np.clip(v, -1, 1) * 32767).astype(np.int16).tobytes()
                new_accessors.append({"bufferView": store(raw), "componentType": 5122, "normalized": True, "count": len(v), "type": "VEC4"})
            else:
                new_accessors.append({"bufferView": store(v.tobytes()), "componentType": 5126, "count": len(v), "type": "VEC3"})
            output = len(new_accessors) - 1
            if ours:
                t = s["input"]
                new_accessors.append({"bufferView": store(t.tobytes()), "componentType": 5126, "count": len(t), "type": "SCALAR", "min": [float(t[0])], "max": [float(t[-1])]})
            samplers.append({"input": len(new_accessors) - 1 if ours else keep(s["input"]), "interpolation": s.get("interpolation", "LINEAR"), "output": output})
            channels.append({"sampler": len(samplers) - 1, "target": ch["target"]})
        anim["channels"], anim["samplers"] = channels, samplers
    for image in doc["images"]:
        v = views[image["bufferView"]]
        image["bufferView"] = store(bytes(old[v["byteOffset"] : v["byteOffset"] + v["byteLength"]]))
    doc["images"].append({"name": "slots", "mimeType": "image/png", "bufferView": store(slots)})
    data.extend(b"\0" * (-len(data) % 4))
    doc["bufferViews"], doc["accessors"] = new_views, new_accessors
    doc["buffers"] = [{"byteLength": len(data)}]
    doc["asset"].pop("copyright", None)
    doc["asset"]["extras"] = {"voxmar": more}
    text = json.dumps(doc, separators=(",", ":")).encode()
    text += b" " * (-len(text) % 4)
    total = 12 + 8 + len(text) + 8 + len(data)
    return struct.pack("<III", 0x46546C67, 2, total) + struct.pack("<II", len(text), 0x4E4F534A) + text + struct.pack("<II", len(data), 0x004E4942) + bytes(data)
