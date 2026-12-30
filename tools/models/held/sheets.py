"""Renders of models to look at while making them (never shipped)."""

import math
import pathlib

import bpy

from kit import V, WIDTH

# Colours to look at them in: the game's own are held.ron's.
LOOK = {
    "metal": (0x2A2E38, 0xF2F6FA), "trim": (0x3A2A1C, 0xD9B060), "wood": (0x2A1A10, 0xB07C48), "wrap": (0x1E1410, 0x8A5A3C),
    "skin": (0x5A2E22, 0xFFD2AE), "sleeve": (0x18233F, 0x7F9AD8), "cuff": (0x222C48, 0xA8BCEC), "accent": (0x3A1414, 0xD86A50),
    "cord": (0x4A3A24, 0xE8D8AC), "nail": (0x7A4A3C, 0xFFE6D4), "glow": (0x8A3A08, 0xFFF0A0), "dark": (0x08070A, 0x2A2630),
}


def colour(ramp, shade):
    from kit import RAMPS

    lo, hi = LOOK[RAMPS[ramp]]
    t = shade / 7
    c = [((lo >> s) & 255) * (1 - t) + ((hi >> s) & 255) * t for s in (16, 8, 0)]
    return [(x / 255) ** 2.2 for x in c]


def render(models, out):
    out = pathlib.Path(out)
    out.mkdir(parents=True, exist_ok=True)
    for model in models:
        for pose in range(model.poses):
            shot(model, pose, out / (f"{model.name}.png" if model.poses == 1 else f"{model.name}-{pose}.png"))


def shot(model, pose, path):
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    image = bpy.data.images.new("skin", WIDTH, model.height)
    pixels = []
    for row in reversed(model.pixels):
        for ramp, shade in row:
            pixels += [x ** (1 / 2.2) for x in colour(ramp, shade)] + [1]
    image.pixels = pixels
    material = bpy.data.materials.new("skin")
    material.use_nodes = True
    nodes, links = material.node_tree.nodes, material.node_tree.links
    texture = nodes.new("ShaderNodeTexImage")
    texture.image, texture.interpolation = image, "Closest"
    shader = nodes["Principled BSDF"]
    shader.inputs["Roughness"].default_value = 0.7
    links.new(texture.outputs["Color"], shader.inputs["Base Color"])
    corners = list(model.corners())
    # Turned from the game's axes (Y up) to Blender's (Z up).
    turn = lambda p: (p.x, -p.z, p.y)
    middle = None
    places = [turn(c[0][pose]) for c in corners]
    low = [min(p[k] for p in places) for k in range(3)]
    high = [max(p[k] for p in places) for k in range(3)]
    middle = [(a + b) / 2 for a, b in zip(low, high)]
    span = max(b - a for a, b in zip(low, high))
    # From behind and above, as the eye sees it held; from the left; the right; the front.
    for k, yaw in enumerate((-25, 60, 150, 240)):
        mesh = bpy.data.meshes.new("m")
        spin = math.radians(yaw)
        tilt = math.radians(28)
        moved = []
        for p in places:
            x, y, z = (a - b for a, b in zip(p, middle))
            x, y = x * math.cos(spin) - y * math.sin(spin), x * math.sin(spin) + y * math.cos(spin)
            y, z = y * math.cos(tilt) - z * math.sin(tilt), y * math.sin(tilt) + z * math.cos(tilt)
            moved.append((x + (k - 1.5) * span * 1.05, y, z))
        mesh.from_pydata(moved, [], [(i, i + 1, i + 2) for i in range(0, len(moved), 3)])
        layer = mesh.uv_layers.new()
        for loop, corner in zip(layer.data, corners):
            loop.uv = (corner[2][0], 1 - corner[2][1])
        mesh.materials.append(material)
        scene.collection.objects.link(bpy.data.objects.new("m", mesh))
    camera = bpy.data.objects.new("c", bpy.data.cameras.new("c"))
    camera.data.type = "ORTHO"
    camera.data.ortho_scale = span * 4.3
    camera.location = (0, -10, 0)
    camera.rotation_euler = (math.pi / 2, 0, 0)
    scene.collection.objects.link(camera)
    scene.camera = camera
    for at, power in (((-4, -5, 7), 3.0), ((6, -4, 2), 0.9)):
        sun = bpy.data.objects.new("s", bpy.data.lights.new("s", "SUN"))
        sun.data.energy = power
        sun.rotation_euler = V(at).to_track_quat("Z", "Y").to_euler()
        scene.collection.objects.link(sun)
    world = bpy.data.worlds.new("w")
    scene.world = world
    world.use_nodes = True
    world.node_tree.nodes["Background"].inputs[0].default_value = (0.42, 0.5, 0.6, 1)
    scene.render.engine = "CYCLES"
    scene.cycles.samples = 12
    scene.cycles.use_denoising = False
    scene.view_settings.view_transform = "Standard"
    scene.render.resolution_x, scene.render.resolution_y = 1800, 460
    scene.render.filepath = str(path)
    bpy.ops.render.render(write_still=True)
