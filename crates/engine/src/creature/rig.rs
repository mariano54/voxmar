//! Modelled creatures: a mesh on a skeleton with keyframed clips, read from a `.glb`
//! (docs/models.md; ours are built by the scripts in `tools/models`, and a mod's may come
//! from any program that writes glTF).
//!
//! A [`Rig`] is plain data: the mesh and each vertex's bones, the bones and their rest, the
//! clips resampled to even frames, and what the file says of itself for the game (its
//! `asset.extras.voxmar`): the skin's palette, each clip's stride or strike, and the legs.
//! [`super::pose`] poses it and [`super::coat`] paints it in an individual's colours. The
//! client draws it; nothing here knows how.
//!
//! Model space is every creature's: feet at the origin, Y up, facing −Z, a unit a block.

use std::collections::BTreeMap;
use std::ops::Range;
use std::sync::Arc;

use glam::{Affine3A, Mat4, Quat, Vec3};
use serde::Deserialize;

use super::pose::{Local, Pose};

/// A modelled body and everything it can do.
#[derive(Clone, Debug)]
pub struct Rig {
    pub mesh: RigMesh,
    /// Parents come before their children.
    pub bones: Vec<Bone>,
    pub clips: Arc<Vec<Clip>>,
    pub legs: Vec<Leg>,
    /// The skin's colours by slot, if it says which slot each texel is.
    pub palette: Vec<Slot>,
    /// The skin as drawn in the species' own colours, and which slot and shade each texel
    /// is: PNG files.
    pub skin: Vec<u8>,
    pub slots: Option<Vec<u8>>,
    /// The bones a head turns by (the neck's, then the head), the back's, the tail's from
    /// its root, and the ears.
    pub neck: Vec<usize>,
    pub spine: Vec<usize>,
    pub tail: Vec<usize>,
    pub ears: Vec<usize>,
    /// Bones only some of them have, grown (a stag's antlers): the bone, and the share that do.
    pub some: Vec<(usize, f32)>,
    /// What people are dressed from (`super::people`): each piece, and the parts it hides.
    pub pieces: BTreeMap<String, Vec<String>>,
    /// For a body built otherwise than it was modelled: each bone's place at rest in the
    /// model and in this body, and how much further it moves in it.
    pub fit: Vec<(Vec3, Vec3, f32)>,
}

/// A mesh at rest, in model space.
#[derive(Clone, Debug, Default)]
pub struct RigMesh {
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub uvs: Vec<[f32; 2]>,
    /// The four bones each vertex follows most, and how much.
    pub joints: Vec<[u16; 4]>,
    pub weights: Vec<[f32; 4]>,
    pub indices: Vec<u32>,
    /// The meshes the file has, by name, and which of `indices` are theirs.
    pub parts: Vec<(String, Range<usize>)>,
    pub min: Vec3,
    pub max: Vec3,
}

#[derive(Clone, Debug)]
pub struct Bone {
    pub name: String,
    pub parent: Option<usize>,
    /// Its turn and place in its parent's frame at rest.
    pub rest: Local,
    /// Model space at rest to the bone's own.
    pub inverse_bind: Mat4,
}

/// A leg's bones from the top: the two that are solved for, then the foot (hock or wrist to
/// the toe joint) and the toes.
#[derive(Clone, Copy, Debug)]
pub struct Leg {
    pub upper: usize,
    pub lower: usize,
    pub foot: usize,
    pub toe: usize,
    pub hind: bool,
    pub left: bool,
    /// The bone the leg hangs from.
    pub root: usize,
    /// Which way the knee goes: the turn axis's sign when it bends as at rest.
    pub bend: f32,
}

/// A colour of the skin's palette.
#[derive(Clone, Debug, Deserialize)]
pub struct Slot {
    #[serde(default)]
    pub name: String,
    /// The body's colour (`creatures.ron`'s `colours`) this is, multiplied by `tint`; a gene
    /// that changes that colour changes this with it.
    #[serde(default)]
    pub of: Option<u8>,
    #[serde(default = "untinted")]
    pub tint: [f32; 3],
    /// How much of the tint a coat with no markings (`Plain`) keeps, 0 ..= 1.
    #[serde(default = "kept")]
    pub plain: f32,
    /// Or a colour that never changes: an eye, a nose.
    #[serde(default)]
    pub rgb: Option<[u8; 3]>,
    /// How far it gives light of its own, 0 ..= 1: embers, crystal, a wisp's heart.
    #[serde(default)]
    pub glow: f32,
    /// How much it shines, 0 ..= 1: beaten metal.
    #[serde(default)]
    pub shine: f32,
}

fn untinted() -> [f32; 3] {
    [1.0; 3]
}

fn kept() -> f32 {
    1.0
}

/// What the file says of a clip.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct ClipMeta {
    #[serde(rename = "loop")]
    pub looped: bool,
    /// A gait: blocks the body goes in one cycle at full size, and when each foot (by its
    /// leg's name) falls and how much of the cycle it stays down.
    pub stride: Option<f32>,
    pub falls: BTreeMap<String, (f32, f32)>,
    /// Stepping round on the spot: radians it turns in one cycle.
    pub turn: Option<f32>,
    /// An attack: seconds in when the blow lands, and when it has done and gathers itself.
    pub strike: Option<f32>,
    pub recover: Option<f32>,
    /// A charge: once it has struck out it runs on in its gait as long as it goes.
    pub runs: bool,
    /// A death: seconds in when the body meets the ground.
    pub landed: Option<f32>,
    /// Added over whatever else the body does, from its own first frame.
    pub additive: bool,
    /// Done now and then, standing about.
    pub fidget: bool,
    /// Only the waist up means anything in it: it is laid over whatever else they do.
    pub upper: bool,
    /// A bow: seconds in when it is fully drawn.
    pub drawn: Option<f32>,
    /// What is in the hand meanwhile: a piece (`super::people`).
    pub hold: Option<String>,
    /// Standing so, it does nothing else of its own now and then.
    pub still: bool,
    /// It takes both hands: nothing else is carried meanwhile.
    pub busy: bool,
}

/// A clip, resampled to even frames.
#[derive(Clone, Debug)]
pub struct Clip {
    pub name: String,
    pub seconds: f32,
    pub meta: ClipMeta,
    /// Each leg's fall and duty, in [`Rig::legs`]' order, for a gait.
    pub falls: Vec<(f32, f32)>,
    /// Frames, the last one the clip's end (for a loop, its beginning again).
    frames: usize,
    tracks: Vec<Track>,
}

#[derive(Clone, Debug)]
enum Values {
    Turn(Vec<Quat>),
    Place(Vec<Vec3>),
    Size(Vec<f32>),
}

/// One bone's turn, place or size over a clip; a single value holds all through it.
#[derive(Clone, Debug)]
struct Track {
    bone: usize,
    values: Values,
}

/// Frames a second clips are kept at.
const RATE: f32 = 30.0;

impl Clip {
    /// Lays the clip's pose at `time` over `pose` (bones it does not move are left).
    pub fn sample(&self, time: f32, pose: &mut Pose) {
        let last = self.frames - 1;
        let time = if self.meta.looped { time.rem_euclid(self.seconds) } else { time.clamp(0.0, self.seconds) };
        let at = time / self.seconds * last as f32;
        let i = (at as usize).min(last.saturating_sub(1));
        let u = at - i as f32;
        for track in &self.tracks {
            let local = &mut pose.0[track.bone];
            match &track.values {
                Values::Turn(v) if v.len() == 1 => local.turn = v[0],
                Values::Turn(v) => local.turn = v[i].lerp(v[i + 1], u),
                Values::Place(v) if v.len() == 1 => local.place = v[0],
                Values::Place(v) => local.place = v[i].lerp(v[i + 1], u),
                Values::Size(v) if v.len() == 1 => local.size = v[0],
                Values::Size(v) => local.size = v[i] + (v[i + 1] - v[i]) * u,
            }
        }
    }
}

impl Rig {
    /// Reads a `.glb`. Whatever is wrong with it is said in words a modder can act on.
    pub fn read(bytes: &[u8]) -> Result<Rig, String> {
        Glb::open(bytes)?.rig()
    }

    pub fn clip(&self, name: &str) -> Option<usize> {
        self.clips.iter().position(|c| c.name == name)
    }

    pub fn bone(&self, name: &str) -> Option<usize> {
        self.bones.iter().position(|b| b.name == name)
    }

    pub fn rest(&self) -> Pose {
        Pose(self.bones.iter().map(|b| b.rest).collect())
    }
}

/// The parts of glTF's JSON a rig is read from.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Doc {
    asset: Asset,
    #[serde(default)]
    accessors: Vec<Accessor>,
    #[serde(default)]
    buffer_views: Vec<View>,
    #[serde(default)]
    nodes: Vec<Node>,
    #[serde(default)]
    meshes: Vec<MeshDoc>,
    #[serde(default)]
    skins: Vec<SkinDoc>,
    #[serde(default)]
    animations: Vec<Animation>,
    #[serde(default)]
    images: Vec<ImageDoc>,
}

#[derive(Deserialize)]
struct Asset {
    #[serde(default)]
    extras: Extras,
}

#[derive(Default, Deserialize)]
struct Extras {
    #[serde(default)]
    voxmar: Said,
}

/// What a file says of itself for the game.
#[derive(Default, Deserialize)]
#[serde(default)]
struct Said {
    palette: Vec<Slot>,
    clips: BTreeMap<String, ClipMeta>,
    legs: Vec<LegDoc>,
    some: BTreeMap<String, f32>,
    pieces: BTreeMap<String, Vec<String>>,
}

#[derive(Deserialize)]
struct LegDoc {
    name: String,
    hind: bool,
    left: bool,
    upper: String,
    lower: String,
    foot: String,
    toe: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Accessor {
    buffer_view: Option<usize>,
    #[serde(default)]
    byte_offset: usize,
    component_type: u32,
    count: usize,
    #[serde(rename = "type")]
    kind: String,
    #[serde(default)]
    normalized: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct View {
    #[serde(default)]
    byte_offset: usize,
    byte_length: usize,
    byte_stride: Option<usize>,
}

#[derive(Deserialize)]
struct Node {
    #[serde(default)]
    name: String,
    #[serde(default)]
    children: Vec<usize>,
    translation: Option<[f32; 3]>,
    rotation: Option<[f32; 4]>,
    scale: Option<[f32; 3]>,
    matrix: Option<[f32; 16]>,
}

impl Node {
    fn local(&self) -> Local {
        if let Some(m) = self.matrix {
            let (scale, turn, place) = Mat4::from_cols_array(&m).to_scale_rotation_translation();
            return Local { turn, place, size: scale.x };
        }
        Local {
            turn: self.rotation.map_or(Quat::IDENTITY, Quat::from_array),
            place: self.translation.map_or(Vec3::ZERO, Vec3::from_array),
            size: self.scale.map_or(1.0, |s| s[0]),
        }
    }
}

#[derive(Deserialize)]
struct MeshDoc {
    #[serde(default)]
    name: String,
    primitives: Vec<Primitive>,
}

#[derive(Deserialize)]
struct Primitive {
    attributes: BTreeMap<String, usize>,
    indices: Option<usize>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SkinDoc {
    joints: Vec<usize>,
    inverse_bind_matrices: Option<usize>,
}

#[derive(Deserialize)]
struct Animation {
    #[serde(default)]
    name: String,
    channels: Vec<Channel>,
    samplers: Vec<Sampler>,
}

#[derive(Deserialize)]
struct Channel {
    sampler: usize,
    target: Target,
}

#[derive(Deserialize)]
struct Target {
    node: Option<usize>,
    path: String,
}

#[derive(Deserialize)]
struct Sampler {
    input: usize,
    output: usize,
    #[serde(default)]
    interpolation: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ImageDoc {
    #[serde(default)]
    name: String,
    buffer_view: Option<usize>,
}

struct Glb<'a> {
    doc: Doc,
    data: &'a [u8],
}

fn word(bytes: &[u8], at: usize) -> Result<usize, String> {
    let four = bytes.get(at..at + 4).ok_or("it is cut short")?;
    Ok(u32::from_le_bytes([four[0], four[1], four[2], four[3]]) as usize)
}

impl<'a> Glb<'a> {
    fn open(bytes: &'a [u8]) -> Result<Self, String> {
        if bytes.get(..4) != Some(b"glTF") {
            return Err("it is not a binary glTF (.glb) file".into());
        }
        let length = word(bytes, 12)?;
        let json = bytes.get(20..20 + length).ok_or("it is cut short")?;
        let doc = serde_json::from_slice(json).map_err(|e| format!("its glTF cannot be read: {e}"))?;
        let at = 20 + length;
        let data = if bytes.len() > at + 8 { bytes.get(at + 8..at + 8 + word(bytes, at)?).ok_or("it is cut short")? } else { &[] };
        Ok(Self { doc, data })
    }

    fn view(&self, index: usize) -> Result<(&'a [u8], Option<usize>), String> {
        let view = self.doc.buffer_views.get(index).ok_or("it names a buffer view it has not got")?;
        let bytes = self.data.get(view.byte_offset..view.byte_offset + view.byte_length).ok_or("a buffer view runs past its data")?;
        Ok((bytes, view.byte_stride))
    }

    /// An accessor's numbers, `wide` of them an item.
    fn numbers(&self, index: usize, wide: usize) -> Result<Vec<f32>, String> {
        let a = self.doc.accessors.get(index).ok_or("it names an accessor it has not got")?;
        let kind = match a.kind.as_str() {
            "SCALAR" => 1,
            "VEC2" => 2,
            "VEC3" => 3,
            "VEC4" => 4,
            "MAT4" => 16,
            other => return Err(format!("an accessor of {other}")),
        };
        if kind != wide {
            return Err(format!("an accessor of {} where {wide} numbers an item were wanted", a.kind));
        }
        let size = match a.component_type {
            5120 | 5121 => 1,
            5122 | 5123 => 2,
            5125 | 5126 => 4,
            other => return Err(format!("numbers of type {other}")),
        };
        let (bytes, stride) = self.view(a.buffer_view.ok_or("a sparse accessor, which is not read")?)?;
        let stride = stride.unwrap_or(size * wide);
        let mut out = Vec::with_capacity(a.count * wide);
        for item in 0..a.count {
            for k in 0..wide {
                let at = a.byte_offset + item * stride + k * size;
                let b = bytes.get(at..at + size).ok_or("an accessor runs past its buffer")?;
                let (value, most) = match a.component_type {
                    5120 => (b[0] as i8 as f32, 127.0),
                    5121 => (b[0] as f32, 255.0),
                    5122 => (i16::from_le_bytes([b[0], b[1]]) as f32, 32767.0),
                    5123 => (u16::from_le_bytes([b[0], b[1]]) as f32, 65535.0),
                    5125 => (u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as f32, 1.0),
                    _ => (f32::from_le_bytes([b[0], b[1], b[2], b[3]]), 1.0),
                };
                out.push(if a.normalized { value / most } else { value });
            }
        }
        Ok(out)
    }

    fn rig(&self) -> Result<Rig, String> {
        let doc = &self.doc;
        let said = &doc.asset.extras.voxmar;
        let skin = doc.skins.first().ok_or("it has no skin (a mesh bound to a skeleton)")?;
        let mut parents = vec![None; doc.nodes.len()];
        for (i, node) in doc.nodes.iter().enumerate() {
            for &child in &node.children {
                *parents.get_mut(child).ok_or("a node names a child it has not got")? = Some(i);
            }
        }
        // The bones with parents first, and where each of the skin's joints went.
        let depth = |mut node: usize| {
            let mut n = 0;
            while let Some(p) = parents[node] {
                (node, n) = (p, n + 1);
                if n > doc.nodes.len() {
                    break;
                }
            }
            n
        };
        let mut order: Vec<usize> = (0..skin.joints.len()).collect();
        if skin.joints.iter().any(|&j| j >= doc.nodes.len()) {
            return Err("its skin names a joint it has not got".into());
        }
        order.sort_by_key(|&j| depth(skin.joints[j]));
        let mut place = vec![0u16; order.len()];
        for (new, &old) in order.iter().enumerate() {
            place[old] = new as u16;
        }
        let bone_of = |node: usize| skin.joints.iter().position(|&j| j == node).map(|old| place[old] as usize);
        let binds = match skin.inverse_bind_matrices {
            Some(a) => self.numbers(a, 16)?.chunks_exact(16).map(|m| Mat4::from_cols_slice(m)).collect(),
            None => vec![Mat4::IDENTITY; order.len()],
        };
        let mut bones = Vec::with_capacity(order.len());
        for &old in &order {
            let node = skin.joints[old];
            let mut rest = doc.nodes[node].local();
            // What lies between it and the bone above (an armature's own node) is folded in.
            let mut up = parents[node];
            let parent = loop {
                match up {
                    None => break None,
                    Some(p) if bone_of(p).is_some() => break bone_of(p),
                    Some(p) => {
                        rest = doc.nodes[p].local().then(rest);
                        up = parents[p];
                    }
                }
            };
            bones.push(Bone { name: doc.nodes[node].name.clone(), parent, rest, inverse_bind: *binds.get(old).ok_or("it has fewer inverse binds than joints")? });
        }

        let mut mesh = RigMesh { min: Vec3::MAX, max: Vec3::MIN, ..Default::default() };
        if doc.meshes.is_empty() {
            return Err("it has no mesh".into());
        }
        for (name, primitive) in doc.meshes.iter().flat_map(|m| m.primitives.iter().map(|p| (&m.name, p))) {
            let begins = mesh.indices.len();
            let get = |name: &str| primitive.attributes.get(name).copied().ok_or(format!("its mesh has no {name}"));
            let first = mesh.positions.len() as u32;
            let positions: Vec<[f32; 3]> = self.numbers(get("POSITION")?, 3)?.chunks_exact(3).map(|c| [c[0], c[1], c[2]]).collect();
            mesh.uvs.extend(self.numbers(get("TEXCOORD_0")?, 2)?.chunks_exact(2).map(|c| [c[0], c[1]]));
            for c in self.numbers(get("JOINTS_0")?, 4)?.chunks_exact(4) {
                let mut joints = [0; 4];
                for (to, from) in joints.iter_mut().zip(c) {
                    *to = *place.get(*from as usize).ok_or("a vertex follows a joint it has not got")?;
                }
                mesh.joints.push(joints);
            }
            for c in self.numbers(get("WEIGHTS_0")?, 4)?.chunks_exact(4) {
                let sum: f32 = c.iter().sum();
                mesh.weights.push(if sum > 1e-4 { [c[0] / sum, c[1] / sum, c[2] / sum, c[3] / sum] } else { [1.0, 0.0, 0.0, 0.0] });
            }
            let indices: Vec<u32> = match primitive.indices {
                Some(a) => self.numbers(a, 1)?.into_iter().map(|i| i as u32).collect(),
                None => (0..positions.len() as u32).collect(),
            };
            if indices.iter().any(|&i| i as usize >= positions.len()) {
                return Err("a triangle names a vertex it has not got".into());
            }
            match primitive.attributes.get("NORMAL") {
                Some(&a) => mesh.normals.extend(self.numbers(a, 3)?.chunks_exact(3).map(|c| [c[0], c[1], c[2]])),
                None => mesh.normals.extend(normals(&positions, &indices)),
            }
            mesh.indices.extend(indices.into_iter().map(|i| i + first));
            for &p in &positions {
                (mesh.min, mesh.max) = (mesh.min.min(p.into()), mesh.max.max(p.into()));
            }
            mesh.positions.extend(positions);
            mesh.parts.push((name.clone(), begins..mesh.indices.len()));
        }
        let n = mesh.positions.len();
        if n == 0 || [mesh.uvs.len(), mesh.joints.len(), mesh.weights.len(), mesh.normals.len()].iter().any(|&m| m != n) {
            return Err("its mesh's attributes are of different lengths".into());
        }

        let image = |name: &str| doc.images.iter().find(|i| i.name == name);
        let png = |image: &ImageDoc| -> Result<Vec<u8>, String> { Ok(self.view(image.buffer_view.ok_or("an image kept outside the file")?)?.0.to_vec()) };
        let skin_png = png(image("skin").or_else(|| doc.images.iter().find(|i| i.name != "slots")).ok_or("it has no skin (an image)")?)?;
        let slots = image("slots").map(png).transpose()?;

        let named = |name: &str| bones.iter().position(|b| b.name == name).ok_or(format!("a leg names the bone `{name}`, which it has not got"));
        let globals = Pose(bones.iter().map(|b| b.rest).collect()).globals_of(&bones);
        let mut legs = Vec::new();
        for leg in &said.legs {
            let (upper, lower, foot, toe) = (named(&leg.upper)?, named(&leg.lower)?, named(&leg.foot)?, named(&leg.toe)?);
            let at = |bone: usize| Vec3::from(globals[bone].translation);
            let bend = (at(lower) - at(upper)).cross(at(foot) - at(lower)).x;
            let root = bones[upper].parent.ok_or(format!("the leg `{}` hangs from nothing", leg.name))?;
            legs.push(Leg { upper, lower, foot, toe, hind: leg.hind, left: leg.left, root, bend: if bend < 0.0 { -1.0 } else { 1.0 } });
        }

        let mut clips = Vec::new();
        for animation in &doc.animations {
            let meta = said.clips.get(&animation.name).cloned().unwrap_or_default();
            clips.push(self.clip(animation, meta, said, &bone_of, &bones).map_err(|e| format!("clip `{}`: {e}", animation.name))?);
        }
        if clips.is_empty() {
            return Err("it has no clips".into());
        }
        for (name, meta) in &said.clips {
            if !clips.iter().any(|c| &c.name == name) {
                return Err(format!("it describes a clip `{name}` it has not got"));
            }
            if meta.stride.is_some_and(|s| !(0.02..=20.0).contains(&s)) {
                return Err(format!("clip `{name}`'s stride is {:?} blocks (0.02 to 20)", meta.stride));
            }
        }

        let starting = |prefix: &str| (0..bones.len()).filter(|&i| bones[i].name.starts_with(prefix)).collect::<Vec<_>>();
        let mut neck = starting("neck");
        neck.extend(bones.iter().position(|b| b.name == "head"));
        let (spine, mut tail, ears) = (starting("spine"), starting("tail"), starting("ear_"));
        // A cloak trails as a tail does.
        tail.extend(starting("cape"));
        let some = said.some.iter().map(|(name, &share)| Ok((bones.iter().position(|b| &b.name == name).ok_or(format!("only some have the bone `{name}`, which it has not got"))?, share))).collect::<Result<_, String>>()?;
        Ok(Rig { mesh, bones, clips: Arc::new(clips), legs, palette: said.palette.clone(), skin: skin_png, slots, neck, spine, tail, ears, some, pieces: said.pieces.clone(), fit: Vec::new() })
    }

    fn clip(&self, animation: &Animation, meta: ClipMeta, said: &Said, bone_of: &impl Fn(usize) -> Option<usize>, bones: &[Bone]) -> Result<Clip, String> {
        let mut seconds = 0.0f32;
        let mut raw = Vec::new();
        for channel in &animation.channels {
            let Some(bone) = channel.target.node.and_then(bone_of) else { continue };
            let sampler = animation.samplers.get(channel.sampler).ok_or("a channel names a sampler it has not got")?;
            let steps = match sampler.interpolation.as_deref() {
                None | Some("LINEAR") => false,
                Some("STEP") => true,
                Some(other) => return Err(format!("{other} keys (bake them to LINEAR)")),
            };
            let times = self.numbers(sampler.input, 1)?;
            let wide = if channel.target.path == "rotation" { 4 } else { 3 };
            if !matches!(channel.target.path.as_str(), "rotation" | "translation" | "scale") {
                continue;
            }
            let values = self.numbers(sampler.output, wide)?;
            if times.is_empty() || values.len() != times.len() * wide {
                return Err("a sampler's times and values do not match".into());
            }
            seconds = seconds.max(*times.last().unwrap_or(&0.0));
            raw.push((bone, channel.target.path.clone(), steps, times, values, wide));
        }
        if seconds <= 0.0 {
            return Err("it lasts no time".into());
        }
        let count = ((seconds * RATE).round() as usize).max(1);
        let mut tracks = Vec::new();
        for (bone, path, steps, times, values, wide) in raw {
            let at = |time: f32| -> (usize, usize, f32) {
                let next = times.partition_point(|&t| t <= time + 1e-5);
                if next == 0 {
                    return (0, 0, 0.0);
                }
                if next == times.len() {
                    return (next - 1, next - 1, 0.0);
                }
                let (a, b) = (times[next - 1], times[next]);
                (next - 1, next, if steps { 0.0 } else { ((time - a) / (b - a).max(1e-6)).clamp(0.0, 1.0) })
            };
            let samples = (0..=count).map(|i| at(i as f32 / count as f32 * seconds));
            let rest = bones[bone].rest;
            let vector = |i: usize| Vec3::new(values[i * wide], values[i * wide + 1], values[i * wide + 2]);
            let still = |far: &dyn Fn(usize) -> f32, n: usize| (1..n).all(|i| far(i) < 1e-5);
            let values = match path.as_str() {
                "rotation" => {
                    let turn = |i: usize| Quat::from_slice(&values[i * 4..i * 4 + 4]).normalize();
                    let mut turns: Vec<Quat> = samples
                        .map(|(a, b, u)| {
                            let (a, b) = (turn(a), turn(b));
                            a.lerp(b, u)
                        })
                        .collect();
                    // Each near the last, and the first near its rest, so mixing never goes
                    // the long way round.
                    let mut last = rest.turn;
                    for q in &mut turns {
                        if q.dot(last) < 0.0 {
                            *q = -*q;
                        }
                        last = *q;
                    }
                    if still(&|i| 1.0 - turns[i].dot(turns[0]).abs(), turns.len()) {
                        turns.truncate(1);
                    }
                    Values::Turn(turns)
                }
                "translation" => {
                    let mut places: Vec<Vec3> = samples.map(|(a, b, u)| vector(a).lerp(vector(b), u)).collect();
                    if still(&|i| places[i].distance(places[0]), places.len()) {
                        places.truncate(1);
                    }
                    Values::Place(places)
                }
                _ => {
                    let mut sizes: Vec<f32> = samples.map(|(a, b, u)| vector(a).x + (vector(b).x - vector(a).x) * u).collect();
                    if still(&|i| (sizes[i] - sizes[0]).abs(), sizes.len()) {
                        sizes.truncate(1);
                    }
                    Values::Size(sizes)
                }
            };
            tracks.push(Track { bone, values });
        }
        let falls = if meta.stride.is_some() { said.legs.iter().map(|leg| meta.falls.get(&leg.name).copied().unwrap_or((0.0, 0.0))).collect() } else { Vec::new() };
        let within = |mark: Option<f32>| mark.is_none_or(|m| (0.0..=seconds + 1e-3).contains(&m));
        if !within(meta.strike) || !within(meta.recover) || !within(meta.landed) || meta.strike.zip(meta.recover).is_some_and(|(s, r)| r < s) {
            return Err(format!("its marks (strike {:?}, recover {:?}, landed {:?}) are out of order or past its {seconds} s", meta.strike, meta.recover, meta.landed));
        }
        Ok(Clip { name: animation.name.clone(), seconds, meta, falls, frames: count + 1, tracks })
    }
}

/// Smooth normals, for a mesh that brings none.
fn normals(positions: &[[f32; 3]], indices: &[u32]) -> Vec<[f32; 3]> {
    let mut out = vec![Vec3::ZERO; positions.len()];
    for t in indices.chunks_exact(3) {
        let [a, b, c] = [t[0], t[1], t[2]].map(|i| Vec3::from(positions[i as usize]));
        let n = (b - a).cross(c - a);
        for &i in t {
            out[i as usize] += n;
        }
    }
    out.into_iter().map(|n| n.normalize_or(Vec3::Y).to_array()).collect()
}

/// Where a point at rest is with its bones at `globals`: the skinning the renderer does, for
/// tests and tools.
pub fn skinned(rig: &Rig, globals: &[Affine3A], vertex: usize) -> Vec3 {
    let p = Vec3::from(rig.mesh.positions[vertex]);
    let mut out = Vec3::ZERO;
    for (&joint, &weight) in rig.mesh.joints[vertex].iter().zip(&rig.mesh.weights[vertex]) {
        if weight > 0.0 {
            out += weight * globals[joint as usize].transform_point3(rig.bones[joint as usize].inverse_bind.transform_point3(p));
        }
    }
    out
}

/// Whether a point (model space) is inside the body with its bones at `globals`: how much
/// of all that can be seen from there its skin fills (its winding number), which is right
/// for a body made of skins run through one another, open tufts of fur and all.
pub fn contains(rig: &Rig, globals: &[Affine3A], point: Vec3) -> bool {
    let at: Vec<Vec3> = (0..rig.mesh.positions.len()).map(|v| skinned(rig, globals, v) - point).collect();
    let filled: f32 = rig
        .mesh
        .indices
        .chunks_exact(3)
        .map(|t| {
            let [a, b, c] = [t[0], t[1], t[2]].map(|i| at[i as usize]);
            let (x, y, z) = (a.length(), b.length(), c.length());
            2.0 * a.dot(b.cross(c)).atan2(x * y * z + a.dot(b) * z + b.dot(c) * x + c.dot(a) * y)
        })
        .sum();
    filled > 2.0 * std::f32::consts::PI
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shipped() -> Vec<(String, Rig)> {
        let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/models/creatures");
        let mut rigs: Vec<(String, Rig)> = std::fs::read_dir(folder)
            .unwrap()
            .flatten()
            .filter(|f| f.path().extension().is_some_and(|e| e == "glb"))
            .map(|f| {
                let name = f.file_name().to_string_lossy().into_owned();
                let rig = Rig::read(&std::fs::read(f.path()).unwrap()).unwrap_or_else(|e| panic!("{name}: {e}"));
                (name, rig)
            })
            .collect();
        rigs.sort_by(|a, b| a.0.cmp(&b.0));
        assert!(!rigs.is_empty(), "no models");
        rigs
    }

    /// Every model stands on the ground at rest, faces −Z, is made of few enough triangles
    /// for a herd, and says what its colours are.
    #[test]
    fn the_shipped_models_stand_on_the_ground_facing_forward() {
        for (name, rig) in shipped() {
            let m = &rig.mesh;
            // What has no feet hangs in the air.
            assert!(m.min.y.abs() < 0.03 || rig.legs.is_empty() && (0.0..0.6).contains(&m.min.y), "{name} stands {} off the ground", m.min.y);
            let head = Vec3::from(rig.rest().globals(&rig)[*rig.neck.last().unwrap()].translation);
            assert!(head.z < 0.0, "{name}'s head is behind it");
            assert!(m.indices.len() / 3 < if name == "rootmother.glb" { 2600 } else { 2200 }, "{name} has {} triangles", m.indices.len() / 3);
            assert!(rig.slots.is_some() && rig.palette.iter().any(|s| s.of == Some(0)), "{name} cannot wear another coat");
            assert!(rig.legs.len() % 2 == 0, "{name}'s legs");
            // At rest the skinning moves nothing.
            let globals = rig.rest().globals(&rig);
            for v in (0..m.positions.len()).step_by(37) {
                assert!(skinned(&rig, &globals, v).distance(m.positions[v].into()) < 2e-3, "{name}: vertex {v} moves at rest");
            }
        }
    }

    /// Through the part of a gait a foot is down, it goes back under the body as fast as
    /// the body goes on (its clip's `stride` a cycle): a body going its way slides no foot.
    #[test]
    fn a_foot_down_in_a_gait_goes_back_with_the_ground() {
        for (name, rig) in shipped() {
            let mut gaits = 0;
            for clip in rig.clips.iter() {
                let Some(stride) = clip.meta.stride else { continue };
                gaits += 1;
                for (leg, &(fall, duty)) in rig.legs.iter().zip(&clip.falls) {
                    let toe = |phase: f32| {
                        let mut pose = rig.rest();
                        clip.sample(phase * clip.seconds, &mut pose);
                        Vec3::from(pose.globals(&rig)[leg.toe].translation) - Vec3::Z * phase * stride
                    };
                    let rest = Vec3::from(rig.rest().globals(&rig)[leg.toe].translation);
                    let start = toe(fall + duty * 0.12);
                    for i in 0..=8 {
                        let at = toe(fall + duty * (0.12 + 0.72 * i as f32 / 8.0));
                        let slid = (at - start).with_y(0.0).length();
                        assert!(slid < stride * 0.07, "{name} {}: a foot slides {slid:.3} of a {stride:.2} stride", clip.name);
                        assert!((at.y - rest.y).abs() < 0.07 * (rig.mesh.max.y).max(0.4), "{name} {}: a foot that is down is {:.3} up", clip.name, at.y - rest.y);
                    }
                }
            }
            assert!(gaits >= 1 || rig.clip("fly").is_some(), "{name} has no gait and does not fly");
        }
    }

    /// Inside a body is inside what is drawn of it, however it stands: its chest, and not
    /// the air over its back or beside it.
    #[test]
    fn inside_a_body_is_inside_what_is_drawn() {
        for (name, rig) in shipped() {
            let mut pose = rig.rest();
            rig.clips[rig.clip("idle").unwrap()].sample(0.5, &mut pose);
            let globals = pose.globals(&rig);
            let Some(chest) = rig.bone("chest").map(|b| Vec3::from(globals[b].translation)) else { continue };
            let tall = rig.mesh.max.y;
            assert!(contains(&rig, &globals, chest + Vec3::new(0.003, -0.02 * tall, 0.002)), "{name}: outside its own chest");
            for off in [Vec3::Y * tall, Vec3::X * tall, Vec3::NEG_Z * (rig.mesh.max.z - rig.mesh.min.z), Vec3::NEG_Y * tall] {
                assert!(!contains(&rig, &globals, chest + off), "{name}: inside {off} from its chest");
            }
        }
    }

    #[test]
    fn what_is_wrong_with_a_file_is_said() {
        assert!(Rig::read(b"hello").unwrap_err().contains("not a binary glTF"));
        let mut cut = b"glTF".to_vec();
        cut.extend([2, 0, 0, 0, 99, 0, 0, 0, 50, 0, 0, 0]);
        assert!(Rig::read(&cut).unwrap_err().contains("cut short"));
    }

    /// A leg is bent to put its foot where it is asked, within its reach, its foot keeping
    /// its turn.
    #[test]
    fn a_leg_reaches_where_its_foot_is_put() {
        for (name, rig) in shipped() {
            for leg in &rig.legs {
                let mut pose = rig.rest();
                let mut placed = Vec::new();
                pose.placed_in(&rig, &mut placed);
                let (toe, turn) = (placed[leg.toe].place, placed[leg.foot].turn);
                let by = Vec3::new(0.01, 0.06, -0.05) * rig.mesh.max.y;
                super::super::pose::step(&rig, &mut pose, &mut placed, leg, by);
                pose.placed_in(&rig, &mut placed);
                assert!(placed[leg.toe].place.distance(toe + by) < 5e-3, "{name}: {:?} for {:?}", placed[leg.toe].place, toe + by);
                assert!(placed[leg.foot].turn.angle_between(turn) < 1e-2, "{name}: its foot turned");
            }
        }
    }
}
