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
use bevy::math::{Mat4, Quat, Vec2, Vec3};
use bevy::prelude::{App, Assets, Color, Component, Handle, Image, ImageNode, IntoScheduleConfigs, Node, Plugin, PostUpdate, Query, Ref, Res, ResMut, Resource, Val, default, DetectChanges};
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use bevy::tasks::{AsyncComputeTaskPool, Task, block_on, futures_lite::future};
use rustc_hash::FxHashMap;
use voxmar_engine::creature::skin::{self, TEXELS};
use voxmar_engine::creature::volume::{self, BodyMesh, Shape};
use voxmar_engine::creature::coat::{Coat, Pixels};
use voxmar_engine::creature::rig::{self, Rig};
use voxmar_engine::creature::{BodyDef, CreatureId, CreatureRegistry, Creature, Part, Role, Swing, anatomy};
use voxmar_engine::genes::Traits;
use crate::creature_rig::Rigs;
use crate::session::Launch;

/// The dark ring round a figure, and the flat fill of one not found yet with its lit edge.
const OUTLINE: [u8; 4] = [10, 11, 20, 255];
const UNKNOWN: [u8; 4] = [58, 46, 38, 255];
const UNKNOWN_EDGE: [u8; 4] = [96, 76, 58, 255];
/// Shades a lit face falls into, so light reads as pixel art's few tones.
const TONES: f32 = 6.0;

/// A body ready to be drawn: its mesh, its parts to pose it by, and its painted skin.
pub struct Figure {
    mesh: BodyMesh,
    parts: Vec<Part>,
    /// The skin's volume: RGBA texels, its corner and its size.
    skin: Vec<u8>,
    origin: Vec3,
    dims: [usize; 3],
    glows: bool,
}

/// Something flat held in a figure's hand: its art, and where its middle, right and up lie.
pub struct Held<'a> {
    pub pixels: &'a [u8],
    pub side: u32,
    /// Places its art, a block across and centred, in the frame of the part that holds it.
    pub place: Mat4,
    /// The part that holds it, by its place in the body.
    pub part: usize,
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
    pub fn new(def: &BodyDef, parts: Vec<Part>, seed: u32) -> Self {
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

    pub fn parts(&self) -> &[Part] {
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

    /// Draws the figure in `pose` (a matrix a part) and what it holds, as RGBA pixels.
    pub fn draw(&self, pose: &[Mat4], held: &[Held], view: &View, finish: Finish) -> Vec<u8> {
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
        for held in held {
            canvas.sprite(held, turn * pose[held.part], &place, LIGHT.normalize());
        }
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
        move |p| Vec3::new((p.x - middle.x) * scale + width / 2.0, height / 2.0 - (p.y - middle.y) * scale, p.z)
    }
}

/// Lit from above and to the left, over the viewer's shoulder.
const LIGHT: Vec3 = Vec3::new(-0.45, 0.75, 0.6);

/// A modelled body (`creature::rig`) standing idle in `skin`, with all its kind may have (a
/// stag its antlers).
fn draw_rig(rig: &Rig, skin: &Pixels, glows: bool, view: &View, finish: Finish) -> Vec<u8> {
    let mut pose = rig.rest();
    if let Some(idle) = rig.clip("idle") {
        rig.clips[idle].sample(0.0, &mut pose);
    }
    let (globals, turn) = (pose.globals(rig), view.turn());
    let seen: Vec<Vec3> = (0..rig.mesh.positions.len()).map(|i| turn.transform_point3(rig::skinned(rig, &globals, i))).collect();
    let mut canvas = Canvas::new(view.size);
    let (wide, high) = (skin.width as i32, skin.height as i32);
    canvas.body(&seen, &rig.mesh.indices, &view.framing(&seen), glows, |corners, w| {
        let [a, b, c] = corners.map(|i| Vec2::from_array(rig.mesh.uvs[i]));
        let at = a * w.x + b * w.y + c * w.z;
        let (x, y) = ((at.x * wide as f32).floor() as i32, (at.y * high as f32).floor() as i32);
        let i = ((y.rem_euclid(high) * wide + x.rem_euclid(wide)) * 4) as usize;
        let p = &skin.data[i..i + 4];
        // A model's skin has no holes: its alpha says how far a texel glows (`coat::paint`).
        let glow = f32::from(255 - p[3]) / 255.0;
        Some([p[0], p[1], p[2]].map(|c| f32::from(c) * (1.0 + 0.4 * glow)))
    });
    canvas.finish(finish)
}

/// A channel lit by `shade`; what is brighter than its colour turns toward white, not flat.
fn lit(channel: f32, shade: f32) -> u8 {
    let bright = channel * shade.min(1.0) + (255.0 - channel) * (shade - 1.0).max(0.0);
    bright.clamp(0.0, 255.0) as u8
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
        let light = LIGHT.normalize();
        for t in indices.chunks_exact(3) {
            let corners = [t[0], t[1], t[2]].map(|i| i as usize);
            let [a, b, c] = corners.map(|i| seen[i]);
            let normal = (b - a).cross(c - a).normalize_or_zero();
            if normal.z <= 0.0 {
                continue;
            }
            let shade = if glows { 1.05 } else { ((0.5 + 0.62 * normal.dot(light).max(0.0) + 0.08 * normal.y) * TONES).round() / TONES };
            self.triangle([a, b, c].map(place), |w| {
                let [r, g, b] = colour(corners, w)?;
                Some([lit(r, shade), lit(g, shade), lit(b, shade), 255])
            });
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

    /// Draws flat art as a thin slab: its picture at the front and the back, and its edge
    /// between them in its own colours, darker.
    fn sprite(&mut self, held: &Held, frame: Mat4, place: &impl Fn(Vec3) -> Vec3, light: Vec3) {
        const THICK: f32 = 1.0 / 14.0;
        const SLICES: i32 = 5;
        let at = frame * held.place;
        let normal = at.transform_vector3(Vec3::Z).normalize_or_zero();
        let shade = 0.72 + 0.4 * normal.dot(light).abs();
        let side = held.side as f32;
        for slice in 0..SLICES {
            let z = (slice as f32 / (SLICES - 1) as f32 - 0.5) * THICK;
            let face = slice == 0 || slice == SLICES - 1;
            let shade = if face { shade } else { shade * 0.7 };
            let corner = |x: f32, y: f32| place(at.transform_point3(Vec3::new(x - 0.5, 0.5 - y, z)));
            let art = |u: f32, v: f32| {
                let (x, y) = ((u * side) as usize, (v * side) as usize);
                let i = (y.min(held.side as usize - 1) * held.side as usize + x.min(held.side as usize - 1)) * 4;
                let p = &held.pixels[i..i + 4];
                (p[3] > 100).then(|| [lit(p[0] as f32, shade), lit(p[1] as f32, shade), lit(p[2] as f32, shade), 255])
            };
            let (tl, tr, bl, br) = (corner(0.0, 0.0), corner(1.0, 0.0), corner(0.0, 1.0), corner(1.0, 1.0));
            self.triangle([tl, tr, br], |w| art(w.y + w.z, w.z));
            self.triangle([tl, br, bl], |w| art(w.y, w.y + w.z));
        }
    }

    /// The picture with its outline, or flat for one not found yet.
    fn finish(self, finish: Finish) -> Vec<u8> {
        let (w, h) = (self.width as i32, self.height as i32);
        let filled = |x: i32, y: i32| x >= 0 && y >= 0 && x < w && y < h && self.colour[(y * w + x) as usize][3] > 0;
        let mut out = Vec::with_capacity(self.colour.len() * 4);
        for y in 0..h {
            for x in 0..w {
                let around = || [(1, 0), (-1, 0), (0, 1), (0, -1)].into_iter().any(|(dx, dy)| filled(x + dx, y + dy));
                let texel = match (filled(x, y), finish) {
                    (true, Finish::Painted) => self.colour[(y * w + x) as usize],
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
pub fn about(part: &Part, turn: Quat) -> Mat4 {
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
    fn of(&mut self, creature: CreatureId, known: bool, creatures: &CreatureRegistry, rigs: &Rigs) -> Option<Pair> {
        let key = (creature, known);
        if let Some(pair) = self.ready.get(&key) {
            return Some(pair.clone());
        }
        self.drawing.entry(key).or_insert_with(|| {
            let sitter = Sitter::of(creatures.get(creature), rigs);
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
fn hang(launch: Option<Res<Launch>>, rigs: Res<Rigs>, mut portraits: ResMut<Portraits>, mut images: ResMut<Assets<Image>>, mut frames: Query<(Ref<Portrait>, &mut ImageNode)>) {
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
        let picture = portraits.of(portrait.creature, portrait.known, &launch.content.creatures, &rigs).map(|pair| pair[portrait.large as usize].clone()).unwrap_or_default();
        // Clear while it waits: a node with no image is drawn as a white square.
        node.color = if picture == Handle::default() { Color::NONE } else { Color::WHITE };
        node.image = picture;
    }
}

/// All it takes to draw a creature, to be done off the frame's thread: the body the game
/// shows it in, modelled if it has a model.
enum Sitter {
    Planned(BodyDef, Vec<Part>),
    Modelled { rig: Arc<Rig>, skin: Pixels, glows: bool },
}

impl Sitter {
    fn of(species: &Creature, rigs: &Rigs) -> Self {
        let body = &species.def.body;
        match body.rig.as_deref().and_then(|name| rigs.get(name)) {
            Some(model) => Self::Modelled { rig: model.rig.clone(), skin: model.painted(&Coat::new(&body.colours, &Traits::default(), 0)), glows: body.glows },
            None => Self::Planned(body.clone(), species.parts.clone()),
        }
    }

    fn portrait(self, finish: Finish) -> [Vec<u8>; 2] {
        let view = |size| View { yaw: 0.85, pitch: 0.2, size, frame: None };
        match self {
            Self::Modelled { rig, skin, glows } => [TILE, PLATE].map(|size| draw_rig(&rig, &skin, glows, &view(size), finish)),
            Self::Planned(body, parts) => {
                let figure = Figure::new(&body, parts, 7);
                let pose = posed(figure.parts());
                [TILE, PLATE].map(|size| figure.draw(&pose, &[], &view(size), finish))
            }
        }
    }
}

/// What a player wears, by the colours of its pieces: each worn piece's own (its icon's),
/// over the part of the body it covers.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Outfit {
    pub head: Option<[u8; 3]>,
    pub body: Option<[u8; 3]>,
    pub legs: Option<[u8; 3]>,
    pub hands: Option<[u8; 3]>,
    pub feet: Option<[u8; 3]>,
}

/// `body` dressed in `outfit`: the parts a piece covers take its colour and stand a little
/// proud of what is under them.
pub fn dressed(body: &BodyDef, outfit: &Outfit) -> (BodyDef, Vec<Part>) {
    let mut def = body.clone();
    let mut parts = def.model.parts(def.scale);
    let mut paint = |colour: [u8; 3]| {
        def.colours.push(colour);
        (def.colours.len() - 1) as u8
    };
    // Each piece in two shades: its own, and a darker one for its plates and rims.
    let mut shades = |colour: Option<[u8; 3]>| colour.map(|c| (paint(c), paint(c.map(|c| (c as f32 * 0.62) as u8))));
    let [body_piece, legs, hands, head, feet] = [outfit.body, outfit.legs, outfit.hands, outfit.head, outfit.feet].map(&mut shades);
    let mut plates: Vec<Part> = Vec::new();
    for part in &mut parts {
        let covered = match part.role {
            // The belt (the thin band of the torso) is the body piece's, in its darker shade.
            Role::Torso => body_piece.map(|(own, dark)| if part.size.y > 0.2 { (own, 0.05) } else { (dark, 0.06) }),
            Role::Arm => body_piece.map(|(own, _)| (own, 0.03)),
            Role::Leg => legs.map(|(own, _)| (own, 0.03)),
            // The hands are the arms' ends.
            Role::Neck => hands.map(|(own, _)| (own, 0.03)),
            Role::Crest => head.map(|(own, _)| (own, 0.06)),
            _ => None,
        };
        let bare = *part;
        if let Some((colour, proud)) = covered {
            part.colour = colour;
            part.size += Vec3::splat(proud);
            if part.role == Role::Neck {
                // The body's skin colour would paint over a hand.
                part.role = Role::Arm;
            }
        }
        let mut plate = |role: Role, colour: u8, size: Vec3, centre: Vec3| plates.push(Part { role, colour, size, centre, ..bare });
        match bare.role {
            // Over each shoulder, moving with its arm.
            Role::Arm => {
                if let Some((_, dark)) = body_piece {
                    plate(Role::Shell, dark, Vec3::new(bare.size.x + 0.09, 0.13, bare.size.z + 0.09), bare.pivot + Vec3::new(0.02 * bare.pivot.x.signum(), 0.01, 0.0));
                }
            }
            Role::Leg => {
                if let Some((_, dark)) = legs {
                    plate(Role::Shell, dark, Vec3::new(bare.size.x * 0.8, 0.13, 0.08), bare.centre + Vec3::new(0.0, 0.04, -bare.size.z / 2.0 - 0.02));
                }
                if let Some((own, _)) = feet {
                    plate(Role::Foot, own, Vec3::new(bare.size.x + 0.05, 0.2, bare.size.z + 0.12), Vec3::new(bare.centre.x, 0.1, bare.centre.z - 0.03));
                }
            }
            _ => {}
        }
    }
    parts.extend(plates);
    (def, parts)
}

/// An icon's own colour: the mean of its texels, leaving out the darkest (its outline) and
/// what is clear.
pub fn icon_colour(pixels: &[u8]) -> [u8; 3] {
    let mut sum = [0u32; 3];
    let mut count = 0;
    for p in pixels.as_chunks::<4>().0.iter().filter(|p| p[3] > 128 && p[0] as u32 + p[1] as u32 + p[2] as u32 > 150) {
        (0..3).for_each(|c| sum[c] += p[c] as u32);
        count += 1;
    }
    sum.map(|s| (s / count.max(1)) as u8)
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

    fn covered(pixels: &[u8]) -> usize {
        pixels.as_chunks::<4>().0.iter().filter(|p| p[3] > 0).count()
    }

    #[test]
    fn a_creature_fills_its_portrait_and_its_silhouette_says_nothing_more_than_its_shape() {
        let content = content();
        let rigs = rigs(&content);
        // One with a model and one drawn from its plan.
        for name in ["base:wolf", "base:rootmother"] {
            let species = content.creatures.get(content.creatures.find(name).unwrap_or_else(|| panic!("no {name}")));
            assert_eq!(matches!(Sitter::of(species, &rigs), Sitter::Modelled { .. }), species.def.body.rig.is_some(), "{name} sits in the body it is met in");
            let [tile, plate] = Sitter::of(species, &rigs).portrait(Finish::Painted);
            assert_eq!(tile.len(), (TILE.0 * TILE.1 * 4) as usize);
            assert!(covered(&plate) * 5 > (PLATE.0 * PLATE.1) as usize, "it fills a fair part of the picture");
            let edge = |x: u32, y: u32| plate[((y * PLATE.0 + x) * 4 + 3) as usize];
            assert!((0..PLATE.0).all(|x| edge(x, 0) == 0 && edge(x, PLATE.1 - 1) == 0), "and stands clear of its edges");
            let [_, dark] = Sitter::of(species, &rigs).portrait(Finish::Silhouette);
            assert!(dark.as_chunks::<4>().0.iter().all(|p| p[3] == 0 || *p == UNKNOWN || *p == UNKNOWN_EDGE));
        }
    }

    #[test]
    fn what_is_worn_shows_on_the_body() {
        let content = content();
        let look = crate::figures::PlayerLook::load(&content.files).unwrap();
        let bare = look.body_of("someone");
        let steel = [200, 205, 215];
        let view = View { yaw: 0.4, pitch: 0.1, size: (56, 112), frame: None };
        let draw = |outfit: Outfit| {
            let (def, parts) = dressed(&bare, &outfit);
            let figure = Figure::new(&def, parts, 1);
            figure.draw(&vec![Mat4::IDENTITY; figure.parts().len()], &[], &view, Finish::Painted)
        };
        let steely = |pixels: &[u8]| pixels.as_chunks::<4>().0.iter().filter(|p| p[3] > 0 && p[2] > 120 && p[2].abs_diff(p[0]) < 30).count();
        let (plain, armoured) = (draw(Outfit::default()), draw(Outfit { body: Some(steel), legs: Some(steel), head: Some(steel), ..Outfit::default() }));
        assert!(steely(&armoured) > steely(&plain) + 200, "{} against {}", steely(&armoured), steely(&plain));
    }

    /// Writes a sheet of portraits to look at: `VOXMAR_SHEET=out.png cargo test portrait_sheet`.
    #[test]
    fn portrait_sheet() {
        let Ok(path) = std::env::var("VOXMAR_SHEET") else { return };
        let content = content();
        let (creatures, rigs) = (&content.creatures, rigs(&content));
        let columns = 8;
        let ids: Vec<CreatureId> = (0..creatures.len()).map(|i| CreatureId(i as u16)).collect();
        let (w, h) = (PLATE.0 * columns, PLATE.1 * (ids.len() as u32).div_ceil(columns));
        let mut sheet = vec![0u8; (w * h * 4) as usize];
        for (n, &id) in ids.iter().enumerate() {
            let species = creatures.get(id);
            let finish = if n % 5 == 4 { Finish::Silhouette } else { Finish::Painted };
            let [_, plate] = Sitter::of(species, &rigs).portrait(finish);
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
