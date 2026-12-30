//! Pictures of creatures and of the player, drawn from their real bodies: the journal's
//! portraits and the figure in the inventory that wears what the player wears.
//!
//! They are drawn here, on the CPU, as pixel art: the body's mesh (engine
//! `creature::volume`), posed and turned, a few dozen texels across, lit in a handful of
//! steps and ringed by a dark outline, so a portrait sits among the interface's icons as one
//! of them. A second camera would draw the body smooth, and every pass of the renderer would
//! have to be told to leave it out; a portrait instead is one small image, made once (a
//! creature's) or a few dozen times a second only while it is looked at (the player's), and
//! costs nothing else. It reads only the engine's bodies and skins, planned (`creature::volume`)
//! or modelled (`creature::rig`), so a creature a mod adds has its portrait as it has its body.

use std::sync::Arc;

use bevy::asset::RenderAssetUsages;
use bevy::image::ImageSampler;
use bevy::math::{Affine3A, Mat4, Quat, Vec2, Vec3};
use bevy::prelude::{App, Assets, Color, Component, Handle, Image, ImageNode, IntoScheduleConfigs, Node, Plugin, PostUpdate, Query, Ref, Res, ResMut, Resource, Val, default, DetectChanges};
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use bevy::tasks::{AsyncComputeTaskPool, Task, block_on, futures_lite::future};
use rustc_hash::FxHashMap;
use voxmar_engine::creature::skin::{self, TEXELS};
use voxmar_engine::creature::volume::{self, BodyMesh, Shape};
use voxmar_engine::creature::coat::{Coat, Pixels};
use voxmar_engine::creature::rig::{self, Rig};
use voxmar_engine::creature::{BodyDef, CreatureId, CreatureRegistry, Creature, Part, Swing, anatomy};
use voxmar_engine::genes::{Population, Traits, express};
use crate::creature_anim::{Animator, Frame};
use crate::creature_rig::Rigs;
use crate::people::{Dyed, Wardrobe};
use crate::render::models::{ModelBank, ModelInstance};
use crate::session::Launch;

/// The dark ring round a figure, and the flat fill of one not found yet with its lit edge.
const OUTLINE: [u8; 4] = [10, 11, 20, 255];
const UNKNOWN: [u8; 4] = [58, 46, 38, 255];
const UNKNOWN_EDGE: [u8; 4] = [96, 76, 58, 255];
/// Shades a lit face falls into, so light reads as pixel art's few tones.
const TONES: f32 = 6.0;

/// A body ready to be drawn: its mesh, its parts to pose it by, and its painted skin.
struct Figure {
    mesh: BodyMesh,
    parts: Vec<Part>,
    /// The skin's volume: RGBA texels, its corner and its size.
    skin: Vec<u8>,
    origin: Vec3,
    dims: [usize; 3],
    glows: bool,
}

/// Something held in a hand, in the space of the body that holds it.
pub enum Held<'a> {
    /// Flat art, `side` texels across: `place` puts it, a block across and centred.
    Art { pixels: &'a [u8], side: u32, place: Mat4 },
    /// A thing with a model of its own.
    Thing(&'a ModelBank, ModelInstance),
}

/// How a figure is looked at.
#[derive(Clone, Copy, Debug)]
pub struct View {
    /// Turned this far to its left, and seen from this far above, in radians.
    pub yaw: f32,
    pub pitch: f32,
    pub size: (u32, u32),
    /// What fills the picture: the middle of it and half its height, in blocks; the whole
    /// body, with a margin, when none.
    pub frame: Option<(Vec3, f32)>,
}

/// How it is filled in.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Finish {
    Painted,
    /// Its outline alone, for a creature not found yet.
    Silhouette,
}

impl Figure {
    /// The body `def` describes, its coat varied by `seed`. Some tens of milliseconds: off
    /// the frame's thread.
    fn new(def: &BodyDef, parts: Vec<Part>, seed: u32) -> Self {
        let anatomy = anatomy::of(&def.model, &parts);
        let mesh = volume::build(&parts, anatomy.as_ref());
        let shape = Shape::new(&parts, anatomy.as_ref());
        let texel = 1.0 / TEXELS;
        let origin = ((mesh.min / texel).floor() - 1.0) * texel;
        let dims = (((mesh.max - origin) / texel).ceil() + 1.0).as_uvec3().to_array();
        let shell = shape.cell * 0.75 + 1.5 / TEXELS;
        let skin = skin::paint_volume(def, &parts, seed, origin, dims, shell, |p| shape.nearest(p).map(|(i, _)| (i, shape.distance(p))));
        Self { mesh, parts, skin, origin, dims: dims.map(|n| n as usize), glows: def.glows }
    }

    fn parts(&self) -> &[Part] {
        &self.parts
    }

    /// The skin's colour at `rest`, a point of the body as it was made, or of the nearest
    /// painted texel where the coarse mesh cuts a corner of the painting.
    fn colour(&self, rest: Vec3) -> Option<[f32; 3]> {
        let at = ((rest - self.origin) * TEXELS).floor().as_ivec3();
        let [w, h, d] = self.dims.map(|n| n as i32);
        let texel = |x: i32, y: i32, z: i32| {
            if x < 0 || y < 0 || z < 0 || x >= w || y >= h || z >= d {
                return None;
            }
            let i = (((z * h + y) * w + x) * 4) as usize;
            let p = &self.skin[i..i + 4];
            (p[3] > 0).then(|| [p[0] as f32, p[1] as f32, p[2] as f32])
        };
        texel(at.x, at.y, at.z).or_else(|| {
            (1..=2).flat_map(|r| [(r, 0, 0), (-r, 0, 0), (0, r, 0), (0, -r, 0), (0, 0, r), (0, 0, -r)]).find_map(|(x, y, z)| texel(at.x + x, at.y + y, at.z + z))
        })
    }

    /// Draws the figure in `pose` (a matrix a part), as RGBA pixels.
    fn draw(&self, pose: &[Mat4], view: &View, finish: Finish) -> Vec<u8> {
        let turn = view.turn();
        // Every vertex posed as the game's skinning does, then seen from the front.
        let seen: Vec<Vec3> = self
            .mesh
            .positions
            .iter()
            .zip(self.mesh.joints.iter().zip(&self.mesh.weights))
            .map(|(p, (joints, weights))| {
                let p = Vec3::from_array(*p);
                let posed: Vec3 = joints.iter().zip(weights).filter(|(_, w)| **w > 0.0).map(|(&j, &w)| pose[j as usize].transform_point3(p) * w).sum();
                turn.transform_point3(posed)
            })
            .collect();
        let place = view.framing(&seen);
        let mut canvas = Canvas::new(view.size);
        canvas.body(&seen, &self.mesh.indices, &place, self.glows, |corners, w| {
            let rest = corners.map(|i| Vec3::from_array(self.mesh.positions[i]));
            self.colour(rest[0] * w.x + rest[1] * w.y + rest[2] * w.z)
        });
        canvas.finish(finish)
    }
}

impl View {
    /// Model space, facing −Z, to the viewer's: X right, Y up, Z nearer.
    fn turn(&self) -> Mat4 {
        Mat4::from_rotation_x(self.pitch) * Mat4::from_rotation_y(std::f32::consts::PI - self.yaw)
    }

    /// Where on the picture a point as seen (turned already) falls, `seen` being the body's.
    fn framing(&self, seen: &[Vec3]) -> impl Fn(Vec3) -> Vec3 + use<> {
        let (width, height) = (self.size.0 as f32, self.size.1 as f32);
        let (middle, scale) = match self.frame {
            Some((at, half)) => (self.turn().transform_point3(at).truncate(), height / 2.0 / half),
            None => {
                let (min, max) = seen.iter().fold((Vec2::MAX, Vec2::MIN), |(a, b), p| (a.min(p.truncate()), b.max(p.truncate())));
                let span = (max - min).max(Vec2::splat(1e-3));
                // Two texels clear of every edge: one for the outline, one for air.
                ((min + max) / 2.0, ((width - 4.0) / span.x).min((height - 4.0) / span.y))
            }
        };
        move |p| Vec3::new((p.x - middle.x) * scale + width / 2.0, height / 2.0 - (p.y - middle.y) * scale, p.z * scale)
    }
}

/// Lit from above and to the left, over the viewer's shoulder.
const LIGHT: Vec3 = Vec3::new(-0.45, 0.75, 0.6);

/// What a modelled body is coloured by: a skin of its own, or the one people share.
pub enum Paint {
    Skin(Pixels),
    Person(Dyed),
}

/// A modelled body (`creature::rig`), to be drawn as it is posed.
pub struct Model {
    pub rig: Arc<Rig>,
    pub paint: Paint,
    pub glows: bool,
}

impl Model {
    /// Its bones as it stands about, with all its kind may have (a stag its antlers).
    fn standing(&self) -> Vec<Affine3A> {
        let mut pose = self.rig.rest();
        if let Some(idle) = self.rig.clip("idle") {
            self.rig.clips[idle].sample(0.0, &mut pose);
        }
        pose.globals(&self.rig)
    }

    /// Draws it with its bones at `globals`, and what it holds, as RGBA pixels.
    pub fn draw(&self, globals: &[Affine3A], held: &[Held], view: &View, finish: Finish) -> Vec<u8> {
        let (rig, turn) = (&*self.rig, view.turn());
        let seen: Vec<Vec3> = (0..rig.mesh.positions.len()).map(|i| turn.transform_point3(rig::skinned(rig, globals, i))).collect();
        let place = view.framing(&seen);
        let mut canvas = Canvas::new(view.size);
        canvas.body(&seen, &rig.mesh.indices, &place, self.glows, |corners, w| {
            let [a, b, c] = corners.map(|i| Vec2::from_array(rig.mesh.uvs[i]));
            let at = a * w.x + b * w.y + c * w.z;
            match &self.paint {
                Paint::Person(dyed) => Some(dyed.texel(at, corners[0])),
                Paint::Skin(skin) => {
                    let (wide, high) = (skin.width as i32, skin.height as i32);
                    let (x, y) = ((at.x * wide as f32).floor() as i32, (at.y * high as f32).floor() as i32);
                    let i = ((y.rem_euclid(high) * wide + x.rem_euclid(wide)) * 4) as usize;
                    let p = &skin.data[i..i + 4];
                    // A model's skin has no holes: its alpha says how far a texel glows (`coat::paint`).
                    let glow = f32::from(255 - p[3]) / 255.0;
                    Some([p[0], p[1], p[2]].map(|c| f32::from(c) * (1.0 + 0.4 * glow)))
                }
            }
        });
        for held in held {
            match held {
                Held::Art { pixels, side, place: at } => canvas.sprite(pixels, *side, turn * *at, &place),
                Held::Thing(bank, instance) => canvas.thing(bank, instance, turn, &place),
            }
        }
        canvas.finish(finish)
    }
}

/// The light on a face, a share of its colour for each channel: warm where the key light
/// falls and cool out of it, in one of a few tones, with a pale edge on what turns away
/// against the dark behind.
fn light_on(normal: Vec3) -> Vec3 {
    const KEY: Vec3 = Vec3::new(0.66, 0.62, 0.55);
    const SHADE: Vec3 = Vec3::new(0.42, 0.46, 0.56);
    let falls = (normal.dot(LIGHT.normalize()).max(0.0) * TONES).round() / TONES;
    let edge = if normal.z < 0.42 && normal.x > 0.25 { 0.22 * (0.42 - normal.z) / 0.42 } else { 0.0 };
    SHADE * (1.0 + 0.12 * normal.y) + KEY * falls + Vec3::new(0.8, 0.95, 1.2) * edge
}

/// A colour lit by `light`; what is brighter than its colour turns toward white, not flat.
fn lit(colour: [f32; 3], light: Vec3) -> [u8; 4] {
    let channel = |c: f32, light: f32| (c * light.min(1.0) + (255.0 - c) * (light - 1.0).max(0.0)).clamp(0.0, 255.0) as u8;
    [channel(colour[0], light.x), channel(colour[1], light.y), channel(colour[2], light.z), 255]
}

struct Canvas {
    width: usize,
    height: usize,
    colour: Vec<[u8; 4]>,
    /// Nearer is greater.
    depth: Vec<f32>,
}

impl Canvas {
    fn new((width, height): (u32, u32)) -> Self {
        let (width, height) = (width as usize, height as usize);
        Self { width, height, colour: vec![[0; 4]; width * height], depth: vec![f32::MIN; width * height] }
    }

    /// Fills a body's triangles, each flat in one of a few tones by how it faces the light;
    /// `colour` gives its skin's colour from a triangle's corners and their weights.
    fn body(&mut self, seen: &[Vec3], indices: &[u32], place: &impl Fn(Vec3) -> Vec3, glows: bool, colour: impl Fn([usize; 3], Vec3) -> Option<[f32; 3]>) {
        for t in indices.chunks_exact(3) {
            let corners = [t[0], t[1], t[2]].map(|i| i as usize);
            let [a, b, c] = corners.map(|i| seen[i]);
            let normal = (b - a).cross(c - a).normalize_or_zero();
            if normal.z <= 0.0 {
                continue;
            }
            let light = if glows { Vec3::splat(1.05) } else { light_on(normal) };
            self.triangle([a, b, c].map(place), |w| Some(lit(colour(corners, w)?, light)));
        }
    }

    /// Fills a triangle, each texel by its middle; `paint` gives its colour from the corners'
    /// weights there, or nothing to leave it.
    fn triangle(&mut self, [a, b, c]: [Vec3; 3], paint: impl Fn(Vec3) -> Option<[u8; 4]>) {
        let area = (b - a).truncate().perp_dot((c - a).truncate());
        if area.abs() < 1e-6 {
            return;
        }
        let min = a.min(b).min(c).truncate().floor().max(Vec2::ZERO);
        let max = a.max(b).max(c).truncate().ceil().min(Vec2::new(self.width as f32, self.height as f32));
        for y in min.y as usize..max.y.max(0.0) as usize {
            for x in min.x as usize..max.x.max(0.0) as usize {
                let p = Vec2::new(x as f32 + 0.5, y as f32 + 0.5);
                let w0 = (b.truncate() - p).perp_dot(c.truncate() - p) / area;
                let w1 = (c.truncate() - p).perp_dot(a.truncate() - p) / area;
                let w2 = 1.0 - w0 - w1;
                if w0 < 0.0 || w1 < 0.0 || w2 < 0.0 {
                    continue;
                }
                let z = a.z * w0 + b.z * w1 + c.z * w2;
                let i = y * self.width + x;
                if z > self.depth[i]
                    && let Some(colour) = paint(Vec3::new(w0, w1, w2))
                {
                    self.depth[i] = z;
                    self.colour[i] = colour;
                }
            }
        }
    }

    /// Draws a thing by its own model, lit as the body is.
    fn thing(&mut self, bank: &ModelBank, instance: &ModelInstance, turn: Mat4, place: &impl Fn(Vec3) -> Vec3) {
        for corners in bank.triangles(instance) {
            let seen = corners.map(|(at, _)| turn.transform_point3(at));
            let normal = (seen[1] - seen[0]).cross(seen[2] - seen[0]).normalize_or_zero();
            if normal.z <= 0.0 {
                continue;
            }
            let light = light_on(normal);
            let [a, b, c] = corners.map(|(_, texel)| Vec2::from_array(texel));
            self.triangle(seen.map(place), |w| {
                let [r, g, b, _] = bank.colour(instance.palette, (a * w.x + b * w.y + c * w.z).to_array());
                Some(lit([r, g, b].map(f32::from), light))
            });
        }
    }

    /// Draws flat art as a thin slab: its picture at the front and the back, and its edge
    /// between them in its own colours, darker.
    fn sprite(&mut self, pixels: &[u8], across: u32, at: Mat4, place: &impl Fn(Vec3) -> Vec3) {
        const THICK: f32 = 1.0 / 14.0;
        const SLICES: i32 = 5;
        let normal = at.transform_vector3(Vec3::Z).normalize_or_zero();
        let shade = 0.72 + 0.4 * normal.dot(LIGHT.normalize()).abs();
        let side = across as f32;
        for slice in 0..SLICES {
            let z = (slice as f32 / (SLICES - 1) as f32 - 0.5) * THICK;
            let face = slice == 0 || slice == SLICES - 1;
            let shade = if face { shade } else { shade * 0.7 };
            let corner = |x: f32, y: f32| place(at.transform_point3(Vec3::new(x - 0.5, 0.5 - y, z)));
            let art = |u: f32, v: f32| {
                let (x, y) = ((u * side) as usize, (v * side) as usize);
                let i = (y.min(across as usize - 1) * across as usize + x.min(across as usize - 1)) * 4;
                let p = &pixels[i..i + 4];
                (p[3] > 100).then(|| lit([p[0], p[1], p[2]].map(f32::from), Vec3::splat(shade)))
            };
            let (tl, tr, bl, br) = (corner(0.0, 0.0), corner(1.0, 0.0), corner(0.0, 1.0), corner(1.0, 1.0));
            self.triangle([tl, tr, br], |w| art(w.y + w.z, w.z));
            self.triangle([tl, br, bl], |w| art(w.y, w.y + w.z));
        }
    }

    /// How much nearer than what is beside it a thing stands, in texels, for a line of its
    /// shadow to part them: an arm over a chest, a blade over a coat.
    const PARTS: f32 = 6.0;

    /// The picture with its outline, or flat for one not found yet.
    fn finish(self, finish: Finish) -> Vec<u8> {
        let (w, h) = (self.width as i32, self.height as i32);
        let filled = |x: i32, y: i32| x >= 0 && y >= 0 && x < w && y < h && self.colour[(y * w + x) as usize][3] > 0;
        let mut out = Vec::with_capacity(self.colour.len() * 4);
        for y in 0..h {
            for x in 0..w {
                let around = || [(1, 0), (-1, 0), (0, 1), (0, -1)].into_iter().any(|(dx, dy)| filled(x + dx, y + dy));
                let texel = match (filled(x, y), finish) {
                    (true, Finish::Painted) => {
                        let i = (y * w + x) as usize;
                        let under = [(1, 0), (-1, 0), (0, 1), (0, -1)].into_iter().any(|(dx, dy)| filled(x + dx, y + dy) && self.depth[((y + dy) * w + x + dx) as usize] - self.depth[i] > Self::PARTS);
                        let [r, g, b, a] = self.colour[i];
                        if under { [r / 5 * 2, g / 5 * 2, b / 5 * 2, a] } else { [r, g, b, a] }
                    }
                    // Lit along its top, so a dark shape still reads as a body.
                    (true, Finish::Silhouette) => if filled(x, y - 1) { UNKNOWN } else { UNKNOWN_EDGE },
                    (false, Finish::Painted) if around() => OUTLINE,
                    (false, _) => [0; 4],
                };
                out.extend(texel);
            }
        }
        out
    }
}

/// An image of `pixels`, `size` texels across and down, drawn crisp.
pub fn image(pixels: Vec<u8>, size: (u32, u32)) -> Image {
    let extent = Extent3d { width: size.0, height: size.1, depth_or_array_layers: 1 };
    let mut image = Image::new(extent, TextureDimension::D2, pixels, TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::all());
    image.sampler = ImageSampler::nearest();
    image
}

/// A part turned by `turn` about its pivot.
fn about(part: &Part, turn: Quat) -> Mat4 {
    Mat4::from_translation(part.pivot) * Mat4::from_quat(turn) * Mat4::from_translation(-part.pivot)
}

/// How creatures stand for their portraits: turned to show head and flank, a step taken.
fn posed(parts: &[Part]) -> Vec<Mat4> {
    parts
        .iter()
        .map(|part| match part.swing {
            Swing::Leg { phase, .. } => about(part, Quat::from_rotation_x(if phase < 0.25 { 0.22 } else { -0.22 })),
            Swing::Head => about(part, Quat::from_rotation_y(-0.28)),
            Swing::Wing { side } => about(part, Quat::from_rotation_z(side * 0.35)),
            _ => Mat4::IDENTITY,
        })
        .collect()
}

/// A portrait's sides, in texels: a tile on a page, and the picture of the one picked.
pub const TILE: (u32, u32) = (88, 64);
pub const PLATE: (u32, u32) = (264, 176);
/// How many screen pixels a portrait's texel is drawn: half the interface's, as fine as the
/// skins it is made of.
pub const TEXEL: f32 = crate::ui::skin::PX / 2.0;

/// Both pictures of a creature: small and large.
type Pair = [Handle<Image>; 2];

/// Every creature's portrait asked for so far, painted and as a silhouette, drawn off the
/// frame's thread as pages want them and kept.
#[derive(Resource, Default)]
pub struct Portraits {
    ready: FxHashMap<(CreatureId, bool), Pair>,
    #[allow(clippy::type_complexity)]
    drawing: FxHashMap<(CreatureId, bool), Task<[Vec<u8>; 2]>>,
}

impl Portraits {
    /// The pictures of `creature` (its silhouette unless `known`), once drawn; asking starts
    /// them.
    fn of(&mut self, creature: CreatureId, known: bool, creatures: &CreatureRegistry, bodies: (&Rigs, &Wardrobe)) -> Option<Pair> {
        let key = (creature, known);
        if let Some(pair) = self.ready.get(&key) {
            return Some(pair.clone());
        }
        self.drawing.entry(key).or_insert_with(|| {
            let sitter = Sitter::of(creatures.get(creature), bodies);
            AsyncComputeTaskPool::get().spawn(async move { sitter.portrait(if known { Finish::Painted } else { Finish::Silhouette }) })
        });
        None
    }

    /// Whether any is still being drawn.
    fn busy(&self) -> bool {
        !self.drawing.is_empty()
    }
}

/// A creature's picture on a screen: whose, whether the player knows it, and which of its
/// two pictures ([`TILE`], [`PLATE`]). It is hung as soon as it is drawn.
#[derive(Component, Clone, Copy, PartialEq)]
pub struct Portrait {
    pub creature: CreatureId,
    pub known: bool,
    pub large: bool,
}

impl Portrait {
    /// The picture's place, at its own size: empty until it is hung.
    pub fn framed(self) -> (Self, Node, ImageNode) {
        let (width, height) = if self.large { PLATE } else { TILE };
        (self, Node { width: Val::Px(width as f32 * TEXEL), height: Val::Px(height as f32 * TEXEL), flex_shrink: 0.0, ..default() }, ImageNode::default().with_color(Color::NONE))
    }
}

pub struct PortraitsPlugin;

impl Plugin for PortraitsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Portraits>().add_systems(PostUpdate, hang.before(bevy::ui::UiSystems::Prepare));
    }
}

/// Hangs every picture that is drawn, new places and those waiting alike, and asks for the
/// rest.
fn hang(launch: Option<Res<Launch>>, rigs: Res<Rigs>, wardrobe: Res<Wardrobe>, mut portraits: ResMut<Portraits>, mut images: ResMut<Assets<Image>>, mut frames: Query<(Ref<Portrait>, &mut ImageNode)>) {
    let mut fresh = false;
    if portraits.busy() {
        let done: Vec<_> = portraits.drawing.iter_mut().filter_map(|(key, task)| block_on(future::poll_once(task)).map(|pair| (*key, pair))).collect();
        fresh = !done.is_empty();
        for (key, [tile, plate]) in done {
            portraits.drawing.remove(&key);
            let pair = [images.add(image(tile, TILE)), images.add(image(plate, PLATE))];
            portraits.ready.insert(key, pair);
        }
    }
    let Some(launch) = launch else { return };
    for (portrait, mut node) in &mut frames {
        if !portrait.is_changed() && !fresh {
            continue;
        }
        let picture = portraits.of(portrait.creature, portrait.known, &launch.content.creatures, (&rigs, &wardrobe)).map(|pair| pair[portrait.large as usize].clone()).unwrap_or_default();
        // Clear while it waits: a node with no image is drawn as a white square.
        node.color = if picture == Handle::default() { Color::NONE } else { Color::WHITE };
        node.image = picture;
    }
}

/// All it takes to draw a creature, to be done off the frame's thread: the body the game
/// shows it in, modelled if it has a model.
enum Sitter {
    Planned(BodyDef, Vec<Part>),
    /// A model, its bones as it sits.
    Modelled(Model, Vec<Affine3A>),
}

impl Sitter {
    fn of(species: &Creature, (rigs, wardrobe): (&Rigs, &Wardrobe)) -> Self {
        let body = &species.def.body;
        if let Some(model) = body.rig.as_deref().and_then(|name| rigs.get(name)) {
            let model = Model { rig: model.rig.clone(), paint: Paint::Skin(model.painted(&Coat::new(&body.colours, &Traits::default(), 0))), glows: body.glows };
            let stands = model.standing();
            return Self::Modelled(model, stands);
        }
        // One of their calling, as they stand in the world.
        // Someone of a mild land: a person without genes has no colour of skin.
        let own = Population::of(&species.def.genes, 0, 0, (0, 0), 14.0, 0.0).individual(&species.def.genes, 11);
        let traits = express(&species.def.genes, &own);
        if let Some(look) = body.person.as_deref().and_then(|kind| wardrobe.people.villager(kind, &body.colours, &traits, 11, 0)) {
            let (rig, moves, dyed) = wardrobe.sitter(&look);
            let mut animator = Animator::new(&rig, &moves, 11, false);
            animator.frame(&rig, &moves, &Frame { dt: 1e-3, ..Default::default() });
            let stands = animator.placed.iter().map(|at| at.affine()).collect();
            return Self::Modelled(Model { rig, paint: Paint::Person(dyed), glows: body.glows }, stands);
        }
        Self::Planned(body.clone(), species.parts.clone())
    }

    fn portrait(self, finish: Finish) -> [Vec<u8>; 2] {
        let view = |size| View { yaw: 0.85, pitch: 0.2, size, frame: None };
        match self {
            Self::Modelled(model, stands) => [TILE, PLATE].map(|size| model.draw(&stands, &[], &view(size), finish)),
            Self::Planned(body, parts) => {
                let figure = Figure::new(&body, parts, 7);
                let pose = posed(figure.parts());
                [TILE, PLATE].map(|size| figure.draw(&pose, &view(size), finish))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn content() -> voxmar_engine::content::Content {
        voxmar_server::load_content(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets")).unwrap()
    }

    fn rigs(content: &voxmar_engine::content::Content) -> Rigs {
        Rigs::load(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets"), &content.creatures).unwrap()
    }

    fn wardrobe(content: &voxmar_engine::content::Content) -> Wardrobe {
        Wardrobe::load(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets"), &content.files).unwrap()
    }

    fn covered(pixels: &[u8]) -> usize {
        pixels.as_chunks::<4>().0.iter().filter(|p| p[3] > 0).count()
    }

    #[test]
    fn a_creature_fills_its_portrait_and_its_silhouette_says_nothing_more_than_its_shape() {
        let content = content();
        let (rigs, wardrobe) = (rigs(&content), wardrobe(&content));
        let bodies = (&rigs, &wardrobe);
        // One with a model, one a person and one drawn from its plan.
        for name in ["base:wolf", "base:smith", "base:rootmother"] {
            let species = content.creatures.get(content.creatures.find(name).unwrap_or_else(|| panic!("no {name}")));
            assert_eq!(matches!(Sitter::of(species, bodies), Sitter::Modelled(..)), species.def.body.rig.is_some() || species.def.body.person.is_some(), "{name} sits in the body it is met in");
            let [tile, plate] = Sitter::of(species, bodies).portrait(Finish::Painted);
            assert_eq!(tile.len(), (TILE.0 * TILE.1 * 4) as usize);
            // A person standing is tall and narrow in a wide picture.
            let part = if species.def.body.person.is_some() { 14 } else { 5 };
            assert!(covered(&plate) * part > (PLATE.0 * PLATE.1) as usize, "{name} fills a fair part of the picture");
            let edge = |x: u32, y: u32| plate[((y * PLATE.0 + x) * 4 + 3) as usize];
            assert!((0..PLATE.0).all(|x| edge(x, 0) == 0 && edge(x, PLATE.1 - 1) == 0), "and stands clear of its edges");
            let [_, dark] = Sitter::of(species, bodies).portrait(Finish::Silhouette);
            assert!(dark.as_chunks::<4>().0.iter().all(|p| p[3] == 0 || *p == UNKNOWN || *p == UNKNOWN_EDGE));
        }
    }

    /// Writes a sheet of portraits to look at: `VOXMAR_SHEET=out.png cargo test portrait_sheet`.
    #[test]
    fn portrait_sheet() {
        let Ok(path) = std::env::var("VOXMAR_SHEET") else { return };
        let content = content();
        let (creatures, rigs, wardrobe) = (&content.creatures, rigs(&content), wardrobe(&content));
        let bodies = (&rigs, &wardrobe);
        let columns = 8;
        let ids: Vec<CreatureId> = (0..creatures.len()).map(|i| CreatureId(i as u16)).collect();
        let (w, h) = (PLATE.0 * columns, PLATE.1 * (ids.len() as u32).div_ceil(columns));
        let mut sheet = vec![0u8; (w * h * 4) as usize];
        for (n, &id) in ids.iter().enumerate() {
            let species = creatures.get(id);
            let finish = if n % 5 == 4 { Finish::Silhouette } else { Finish::Painted };
            let [_, plate] = Sitter::of(species, bodies).portrait(finish);
            let (x0, y0) = (n as u32 % columns * PLATE.0, n as u32 / columns * PLATE.1);
            for y in 0..PLATE.1 {
                let from = (y * PLATE.0 * 4) as usize;
                let to = (((y0 + y) * w + x0) * 4) as usize;
                sheet[to..to + (PLATE.0 * 4) as usize].copy_from_slice(&plate[from..from + (PLATE.0 * 4) as usize]);
            }
        }
        let image = image(sheet, (w, h));
        image.try_into_dynamic().unwrap().save(path).unwrap();
    }
}
