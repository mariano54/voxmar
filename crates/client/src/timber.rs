//! A felled tree going over (`ServerMessage::Timber`): its logs and leaves leave the terrain
//! and tip as one body, each drawn as a block of its own turned with the rest
//! (`render::items`, one instance a block, no mesh to build), as the server worked the fall
//! out (`voxmar_engine::felling::Fall`). It creaks as it goes, strews leaves on the way,
//! comes down with dust, chips and a shake of the view by how big and how near it is, lies a
//! moment and comes apart where it lies, as what it gave appears there. Only the look of it:
//! the blocks are gone and the drops are the server's. Items cast no shadow, so a mesh of the
//! tree's outer faces that only the sun sees goes over with it.

use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::RenderLayers;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use rustc_hash::FxHashSet;
use voxmar_engine::block::{BlockId, ParticleBlend, RenderKind};
use voxmar_engine::coords::Face;
use voxmar_engine::felling::{Fall, LIE};

use crate::breaking::{Dice, light_at, piece};
use crate::menu::Screen;
use crate::player::LocalPlayer;
use crate::render::SHADOW_ONLY;
use crate::render::items::{CAPACITY, ItemModel, ItemModels, Shape};
use crate::render::particles::{Motion, Particle, Particles, TexturePieces};
use crate::world::ClientWorld;

pub struct TimberPlugin;

impl Plugin for TimberPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Timbers>()
            .add_message::<TimberHeard>()
            .add_systems(Update, show.after(crate::drops::shelf_things).run_if(in_state(Screen::InGame)))
            .add_systems(OnExit(Screen::InGame), clear);
    }
}

fn clear(mut commands: Commands, mut timbers: ResMut<Timbers>) {
    for shadow in timbers.falling.drain(..).filter_map(|tree| tree.shadow) {
        commands.entity(shadow).despawn();
    }
}

/// Blocks of falling trees drawn at once, at most: the nearest trees whole, and room left
/// for what lies about.
const MOST: usize = CAPACITY / 2;
/// Trees further than this are not drawn (nor are their blocks missed from there).
const DRAWN_WITHIN: f32 = 96.0;
/// The furthest a tree coming down is felt.
const FELT_WITHIN: f32 = 24.0;
/// Leaves strewn a second from a falling crown at full tilt.
const STREWN: f32 = 60.0;

/// What of a falling tree is heard, and where (`sfx`): `sounds.ron`'s `tree_creak` as it
/// goes and `tree_crash` as it lands, louder and deeper the more logs came down.
#[derive(Message, Clone, Copy, Debug, PartialEq)]
pub struct TimberHeard {
    pub at: Vec3,
    pub crash: bool,
    pub logs: usize,
}

/// One block of a falling tree: where it stood and how it looks.
struct Part {
    cell: IVec3,
    block: BlockId,
    layers: [u16; 6],
    tinted: u8,
    tint: [u8; 3],
    leaf: bool,
    /// Its faces no other block of the tree covers, a bit each.
    open: u8,
}

struct Timber {
    fall: Fall,
    /// When it was cut, in seconds since startup.
    at: f32,
    parts: Vec<Part>,
    logs: usize,
    light: [u8; 2],
    creaked: bool,
    landed: bool,
    owed: f32,
    /// What casts its shadow, once it is there.
    shadow: Option<Entity>,
}

impl Timber {
    /// The tree's outer faces, about its hinge as it stood.
    fn outside(&self) -> Mesh {
        let (mut positions, mut normals, mut indices) = (Vec::new(), Vec::new(), Vec::new());
        for part in &self.parts {
            let middle = part.cell.as_vec3() + 0.5 - self.fall.hinge;
            for face in Face::ALL.into_iter().filter(|f| part.open & 1 << *f as u8 != 0) {
                let out = face.normal().as_vec3();
                let u = out.yzx();
                let v = out.cross(u);
                let first = positions.len() as u32;
                positions.extend([-u - v, u - v, u + v, v - u].map(|c| (middle + (out + c) * 0.5).to_array()));
                normals.extend([out.to_array(); 4]);
                indices.extend([0, 1, 2, 0, 2, 3].map(|i| first + i));
            }
        }
        let uvs = vec![[0.0f32; 2]; positions.len()];
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
            .with_inserted_indices(Indices::U32(indices))
    }

    /// Where `outside` is, `t` seconds into the fall.
    fn stands(&self, t: f32) -> Transform {
        let (middle, turn) = self.fall.place(self.parts[0].cell, t);
        let stood = self.parts[0].cell.as_vec3() + 0.5 - self.fall.hinge;
        Transform { translation: middle - turn * stood, rotation: turn, scale: Vec3::ONE }
    }
}

/// The trees going over now.
#[derive(Resource, Default)]
pub struct Timbers {
    falling: Vec<Timber>,
    /// How many have come down, ever, for the gate and captures.
    pub down: u32,
}

impl Timbers {
    /// A tree was felled: takes its look from the world, before its blocks go.
    pub fn fell(&mut self, fall: Fall, blocks: &[(IVec3, BlockId)], world: &ClientWorld, pieces: Option<&TexturePieces>, now: f32) {
        let tree: FxHashSet<IVec3> = blocks.iter().map(|&(at, _)| at).collect();
        // A leaf with the tree on every side of it is never seen.
        let open = |at: IVec3| Face::ALL.iter().filter(|f| !tree.contains(&(at + f.normal()))).fold(0u8, |open, &f| open | 1 << f as u8);
        let registry = &world.registry;
        let parts: Vec<Part> = blocks
            .iter()
            .filter(|&&(_, block)| registry.info(block).render != RenderKind::Plant)
            .map(|&(cell, block)| (cell, block, registry.def(block).has_tag("leaves")))
            .filter(|&(cell, _, leaf)| !(leaf && open(cell) == 0))
            .map(|(cell, block, leaf)| {
                let look = crate::drops::look_of(world, pieces, block, cell);
                Part { cell, block, layers: look.layers, tinted: look.tinted, tint: look.tint, leaf, open: open(cell) }
            })
            .collect();
        if parts.is_empty() {
            return;
        }
        let logs = parts.iter().filter(|p| !p.leaf).count();
        // Lit as the ground it falls to is: one light for all of it.
        let light = light_at(world, (fall.hinge + fall.way() * 2.0 + Vec3::Y * 0.5).floor().as_ivec3());
        self.falling.push(Timber { fall, at: now, parts, logs, light: [light[0].max(8), light[1]], creaked: false, landed: false, owed: 0.0, shadow: None });
    }
}

#[allow(clippy::too_many_arguments)]
fn show(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    time: Res<Time>,
    player: Res<LocalPlayer>,
    world: Res<ClientWorld>,
    pieces: Option<Res<TexturePieces>>,
    mut timbers: ResMut<Timbers>,
    mut models: ResMut<ItemModels>,
    mut particles: ResMut<Particles>,
    mut kick: ResMut<crate::fight_fx::CameraKick>,
    mut heard: MessageWriter<TimberHeard>,
    settings: Res<crate::settings::Settings>,
    mut dice: Local<Dice>,
) {
    if timbers.falling.is_empty() {
        return;
    }
    let (now, dt, eye) = (time.elapsed_secs(), time.delta_secs(), player.eye());
    let amount = particles.amount;
    let mut drawn = Vec::new();
    let mut down = 0;
    timbers.falling.sort_by(|a, b| a.fall.hinge.distance_squared(eye).total_cmp(&b.fall.hinge.distance_squared(eye)));
    timbers.falling.retain_mut(|tree| {
        let t = now - tree.at;
        let (fall, light) = (tree.fall, tree.light);
        let near = fall.hinge.distance(eye);
        let base = fall.hinge + fall.way() * (tree.logs as f32 * 0.3).min(6.0);
        if !tree.creaked {
            tree.creaked = true;
            heard.write(TimberHeard { at: fall.hinge + Vec3::Y * 2.0, crash: false, logs: tree.logs });
        }
        let throw = |part: &Part, dice: &mut Dice, particles: &mut Particles, speed: Vec3, size: f32, life: f32| {
            let Some(pieces) = pieces.as_deref() else { return };
            let at = fall.place(part.cell, t).0 + dice.spread() * 0.45;
            let speed = speed + dice.spread() * 1.5;
            let mut chip = piece(&world, pieces, dice, at.floor().as_ivec3(), world.registry.info(part.block), Face::PosZ, light, at, speed, size);
            chip.life = life;
            particles.spawn(&chip);
        };
        // Leaves torn loose on the way, more the faster it goes, drifting down behind it.
        if !tree.landed && t < fall.seconds && near < DRAWN_WITHIN {
            let speed = (fall.angle(t + 0.05) - fall.angle(t)) / 0.05;
            tree.owed += STREWN * speed.min(2.0) * amount * dt;
            while tree.owed >= 1.0 {
                tree.owed -= 1.0;
                let part = &tree.parts[((dice.roll() * tree.parts.len() as f32) as usize).min(tree.parts.len() - 1)];
                if part.leaf {
                    throw(part, &mut dice, &mut particles, Vec3::Y * 0.6, 0.12, 1.6);
                }
            }
        }
        if !tree.landed && t >= fall.seconds {
            tree.landed = true;
            down += 1;
            heard.write(TimberHeard { at: base, crash: true, logs: tree.logs });
            if settings.screen_shake && near < FELT_WITHIN {
                let share = (1.0 - near / FELT_WITHIN) * (tree.logs as f32 / 12.0).clamp(0.35, 1.0);
                kick.shake(now, 1.5 * share, 0.38);
            }
            // Dust pressed out along the trunk, low and to both sides of it.
            let side = fall.way().cross(Vec3::Y);
            for part in tree.parts.iter().filter(|p| !p.leaf) {
                for _ in 0..3 {
                    if dice.roll() >= amount {
                        continue;
                    }
                    let at = fall.place(part.cell, t).0;
                    let out = side * if dice.roll() < 0.5 { 1.0 } else { -1.0 } * (0.8 + 1.4 * dice.roll());
                    let shade = 150 + (dice.roll() * 40.0) as u8;
                    particles.spawn(&Particle {
                        position: at + out * 0.35 - Vec3::Y * 0.2,
                        velocity: out + Vec3::Y * (0.4 + 0.5 * dice.roll()),
                        motion: Motion::Rise,
                        drag: 1.8,
                        size: 0.45 + 0.35 * dice.roll(),
                        grow: 2.2,
                        wander: 0.15,
                        life: 0.9 + 0.6 * dice.roll(),
                        color: [shade, shade - 14, shade - 34, 120],
                        light: tree.light,
                        blend: ParticleBlend::Veil,
                        ..default()
                    });
                }
            }
            for part in tree.parts.iter().filter(|p| p.leaf).step_by(2) {
                if dice.roll() < amount {
                    throw(part, &mut dice, &mut particles, Vec3::Y * 2.2, 0.14, 1.3);
                }
            }
        }
        if t >= fall.seconds + LIE {
            // Apart, where it lies: chips of each log and the last of its leaves.
            for part in &tree.parts {
                for _ in 0..if part.leaf { 2 } else { 9 } {
                    if dice.roll() < amount {
                        throw(part, &mut dice, &mut particles, Vec3::Y * 1.6, 0.13, 0.9);
                    }
                }
            }
            if let Some(shadow) = tree.shadow {
                commands.entity(shadow).despawn();
            }
            return false;
        }
        if near < DRAWN_WITHIN {
            let stands = tree.stands(t);
            match tree.shadow {
                Some(shadow) => {
                    commands.entity(shadow).insert(stands);
                }
                None => {
                    let look = StandardMaterial { unlit: true, cull_mode: None, ..default() };
                    let shadow = (Mesh3d(meshes.add(tree.outside())), MeshMaterial3d(materials.add(look)), stands, RenderLayers::layer(SHADOW_ONLY));
                    tree.shadow = Some(commands.spawn(shadow).id());
                }
            }
        }
        if near < DRAWN_WITHIN && drawn.len() + tree.parts.len() <= MOST {
            drawn.extend(tree.parts.iter().map(|part| {
                let (center, turn) = fall.place(part.cell, t);
                ItemModel { center, phase: 0.0, offset: Vec3::ZERO, size: 1.0, shape: Shape::Cube, layers: part.layers, tinted: part.tinted, tint: part.tint, light: tree.light, held: None, posed: Some(turn.to_scaled_axis()) }
            }));
        }
        true
    });
    timbers.down += down;
    // Before the drops, whose furthest are what the renderer leaves out if it must.
    drawn.append(&mut models.0);
    models.0 = drawn;
}

#[cfg(test)]
mod tests {
    use bevy::mesh::VertexAttributeValues;

    use super::*;

    /// What casts the shadow lies where the blocks are drawn, all the way down, and is the
    /// tree's outside alone.
    #[test]
    fn the_shadow_goes_over_with_the_tree() {
        let fall = Fall { hinge: Vec3::new(4.5, 70.0, -2.5), heading: 0.7, rest: 1.5, seconds: 1.6 };
        let cells = [IVec3::new(4, 70, -3), IVec3::new(4, 71, -3)];
        let part = |cell: IVec3, covered: Face| Part { cell, block: BlockId::AIR, layers: [0; 6], tinted: 0, tint: [0; 3], leaf: false, open: 63 & !(1 << covered as u8) };
        let parts = vec![part(cells[0], Face::PosY), part(cells[1], Face::NegY)];
        let tree = Timber { fall, at: 0.0, parts, logs: 2, light: [15, 0], creaked: false, landed: false, owed: 0.0, shadow: None };
        let mesh = tree.outside();
        let Some(VertexAttributeValues::Float32x3(corners)) = mesh.attribute(Mesh::ATTRIBUTE_POSITION) else { panic!("no corners") };
        assert_eq!(corners.len(), 10 * 4);
        for t in [0.0, 0.5, 1.2, 1.6, 2.0] {
            let at = tree.stands(t);
            for (i, corner) in corners.iter().enumerate() {
                let (middle, turn) = fall.place(cells[i / 20], t);
                let from = turn.inverse() * (at.transform_point(Vec3::from(*corner)) - middle);
                assert!((from.abs() - 0.5).abs().max_element() < 1e-3, "{t}: corner {i} is {from} from its block's middle");
            }
        }
    }
}
