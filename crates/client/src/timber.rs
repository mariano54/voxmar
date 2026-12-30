//! A felled tree going over (`ServerMessage::Timber`): its logs and leaves leave the terrain
//! and tip as one body, drawn as the terrain drew them where they stood
//! (`render::terrain::falling`), as the server worked the fall out
//! (`voxmar_engine::felling::Fall`). It creaks as it goes, strews leaves on the way,
//! comes down with dust, chips and a shake of the view by how big and how near it is, lies a
//! moment and comes apart where it lies, as what it gave appears there. Only the look of it:
//! the blocks are gone and the drops are the server's.
//!
//! The change from blocks to body is never seen: the tree is meshed as it stands before its
//! blocks go, stands as that until the terrain without it is on screen, and only then goes.

use std::sync::Arc;

use bevy::prelude::*;
use crossbeam_channel::Receiver;
use voxmar_engine::block::{BlockId, ParticleBlend};
use voxmar_engine::coords::{ColumnPos, Face};
use voxmar_engine::felling::{Fall, LIE};

use crate::breaking::{Dice, light_at, piece};
use crate::menu::Screen;
use crate::player::LocalPlayer;
use crate::render::particles::{Motion, Particle, Particles, TexturePieces};
use crate::render::terrain::falling::{FallingTree, FallingTrees, TreeMesh};
use crate::sfx::events::Event;
use crate::sfx::felling::size;
use crate::world::ClientWorld;

pub struct TimberPlugin;

impl Plugin for TimberPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Timbers>()
            .add_systems(Update, show.run_if(in_state(Screen::InGame)))
            .add_systems(OnExit(Screen::InGame), clear);
    }
}

fn clear(mut timbers: ResMut<Timbers>, mut shown: ResMut<FallingTrees>) {
    timbers.falling.clear();
    shown.0.clear();
}

/// The longest a felled tree waits to be meshed, and for the terrain to be without it, in
/// seconds: past it, it goes over as it is, or unseen.
const READY_WITHIN: f32 = 0.4;
/// Trees further than this are not drawn (nor are their blocks missed from there).
const DRAWN_WITHIN: f32 = 96.0;
/// The furthest a tree coming down is felt.
const FELT_WITHIN: f32 = 24.0;
/// Leaves strewn a second from a falling crown at full tilt.
const STREWN: f32 = 60.0;

/// One block of a falling tree.
struct Part {
    cell: IVec3,
    block: BlockId,
    leaf: bool,
}

/// How far a felled tree has got.
enum Stage {
    /// Being meshed as it stands, its blocks still in the world.
    Meshed(Receiver<TreeMesh>),
    /// Drawn as it stood, its blocks gone, until the terrain is drawn without them.
    Standing,
    /// Going over, since so many seconds after startup.
    Going(f32),
}

struct Timber {
    id: u64,
    fall: Fall,
    /// When it was cut, in seconds since startup, by which its drops come.
    at: f32,
    stage: Stage,
    parts: Vec<Part>,
    /// The columns it stood in.
    columns: Vec<ColumnPos>,
    mesh: Arc<TreeMesh>,
    logs: usize,
    light: [u8; 2],
    creaked: bool,
    landed: bool,
    owed: f32,
}

impl Timber {
    /// It as the renderer draws it, `t` seconds into the fall.
    fn drawn(&self, t: f32) -> FallingTree {
        let (middle, turn) = self.fall.place(self.parts[0].cell, t);
        let stood = self.parts[0].cell.as_vec3() + 0.5 - self.fall.hinge;
        FallingTree { id: self.id, mesh: self.mesh.clone(), turn, hinge: self.fall.hinge, moved: middle - turn * stood }
    }
}

/// The trees going over now.
#[derive(Resource, Default)]
pub struct Timbers {
    falling: Vec<Timber>,
    /// How many have been felled and how many have come down, ever.
    felled: u64,
    pub down: u32,
}

impl Timbers {
    /// A tree was felled: starts meshing it as it stands. Its blocks leave the world once that is
    /// done (`show`).
    pub fn fell(&mut self, fall: Fall, blocks: Vec<(IVec3, BlockId)>, world: &ClientWorld, now: f32) {
        let registry = &world.registry;
        let parts: Vec<Part> = blocks.into_iter().map(|(cell, block)| Part { cell, block, leaf: registry.def(block).has_tag("leaves") }).collect();
        if parts.is_empty() {
            return;
        }
        let cells: Vec<IVec3> = parts.iter().map(|part| part.cell).collect();
        let mut columns: Vec<ColumnPos> = Vec::new();
        for &cell in &cells {
            let column = ColumnPos::of_block(cell);
            if !columns.contains(&column) {
                columns.push(column);
            }
        }
        // Copies by reference: the world may change while the tree is meshed.
        let around: Vec<_> = columns.iter().filter_map(|&column| Some((column, world.neighborhood(column)?))).collect();
        let (done, meshed) = crossbeam_channel::bounded(1);
        let blocks = registry.clone();
        crate::world::mesh_soon(move || {
            let _ = done.send(TreeMesh::new(&blocks, &around, &cells));
        });
        let logs = parts.iter().filter(|p| !p.leaf).count();
        // What flies off it is lit as the ground it falls to is.
        let light = light_at(world, (fall.hinge + fall.way() * 2.0 + Vec3::Y * 0.5).floor().as_ivec3());
        self.felled += 1;
        self.falling.push(Timber {
            id: self.felled,
            fall,
            at: now,
            stage: Stage::Meshed(meshed),
            parts,
            columns,
            mesh: default(),
            logs,
            light: [light[0].max(8), light[1]],
            creaked: false,
            landed: false,
            owed: 0.0,
        });
    }
}

#[allow(clippy::too_many_arguments)]
fn show(
    time: Res<Time>,
    player: Res<LocalPlayer>,
    mut world: ResMut<ClientWorld>,
    pieces: Option<Res<TexturePieces>>,
    mut timbers: ResMut<Timbers>,
    mut shown: ResMut<FallingTrees>,
    mut particles: ResMut<Particles>,
    mut kick: ResMut<crate::fight_fx::CameraKick>,
    mut heard: MessageWriter<Event>,
    settings: Res<crate::settings::Settings>,
    mut dice: Local<Dice>,
) {
    if timbers.falling.is_empty() {
        if !shown.0.is_empty() {
            shown.0.clear();
        }
        return;
    }
    let (now, dt, eye) = (time.elapsed_secs(), time.delta_secs(), player.eye());
    let amount = particles.amount;
    shown.0.clear();
    let mut down = 0;
    timbers.falling.retain_mut(|tree| {
        let late = now - tree.at > READY_WITHIN;
        if let Stage::Meshed(meshed) = &tree.stage {
            match meshed.try_recv() {
                Ok(mesh) => tree.mesh = Arc::new(mesh),
                Err(_) if late => {}
                Err(_) => return true,
            }
            tree.stage = Stage::Standing;
            for part in &tree.parts {
                // Unless something else has come there since.
                if world.block(part.cell) == Some(part.block) {
                    world.set_block(part.cell, BlockId::AIR);
                }
            }
        }
        if let Stage::Standing = tree.stage {
            if !late && tree.columns.iter().any(|&column| world.meshing(column)) {
                shown.0.push(tree.drawn(0.0));
                return true;
            }
            tree.stage = Stage::Going(now);
        }
        let Stage::Going(since) = tree.stage else { return true };
        let world = &*world;
        let t = now - since;
        let (fall, light) = (tree.fall, tree.light);
        let near = fall.hinge.distance(eye);
        let base = fall.hinge + fall.way() * (tree.logs as f32 * 0.3).min(6.0);
        if !tree.creaked {
            tree.creaked = true;
            heard.write(Event::new(format!("tree.creak.{}", size(tree.logs + 1))).at(fall.hinge + Vec3::Y * 2.0));
        }
        let throw = |part: &Part, dice: &mut Dice, particles: &mut Particles, speed: Vec3, size: f32, life: f32| {
            let Some(pieces) = pieces.as_deref() else { return };
            let at = fall.place(part.cell, t).0 + dice.spread() * 0.45;
            let speed = speed + dice.spread() * 1.5;
            let mut chip = piece(world, pieces, dice, at.floor().as_ivec3(), world.registry.info(part.block), Face::PosZ, light, at, speed, size);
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
            heard.write(Event::new(format!("tree.crash.{}", size(tree.logs + 1))).at(base));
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
        if now - tree.at >= fall.seconds + LIE && tree.landed {
            // Apart, where it lies: chips of each log and the last of its leaves.
            for part in &tree.parts {
                for _ in 0..if part.leaf { 2 } else { 9 } {
                    if dice.roll() < amount {
                        throw(part, &mut dice, &mut particles, Vec3::Y * 1.6, 0.13, 0.9);
                    }
                }
            }
            return false;
        }
        if near < DRAWN_WITHIN {
            shown.0.push(tree.drawn(t));
        }
        true
    });
    timbers.down += down;
}

#[cfg(test)]
mod tests {
    use voxmar_engine::world::Column;

    use super::*;

    fn world() -> ClientWorld {
        let content = voxmar_server::load_content(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets")).unwrap();
        let mut world = ClientWorld::new(content.blocks, 2, crate::render::terrain::Terrain::detached());
        for column in (-1..=1).flat_map(|x| (-1..=1).map(move |z| ColumnPos::new(x, z))) {
            world.insert_column(column, Arc::new(Column::default()));
        }
        world
    }

    /// The body is the tree as the terrain meshes it: with nothing round it, face for face and
    /// card for card, in the same light.
    #[test]
    fn a_felled_tree_is_meshed_as_it_stood() {
        let mut world = world();
        let (log, leaf) = (world.registry.expect("base:oak_log"), world.registry.expect("base:oak_leaves"));
        let mut cells = Vec::new();
        for y in 60..67 {
            cells.push((IVec3::new(6, y, 6), log));
        }
        for (x, y, z) in (4..=8).flat_map(|x| (64..68).flat_map(move |y| (4..=8).map(move |z| (x, y, z)))) {
            if (x, z) != (6, 6) || y > 66 {
                cells.push((IVec3::new(x, y, z), leaf));
            }
        }
        for &(at, block) in &cells {
            world.set_block(at, block);
        }
        let column = ColumnPos::new(0, 0);
        let around = world.neighborhood(column).unwrap();
        let region = voxmar_engine::light::LitRegion::compute(&world.registry, &around);
        let stood = voxmar_engine::mesh::mesh_chunk(&world.registry, &region, &around[4], 2, 1);
        let only: Vec<IVec3> = cells.iter().map(|&(at, _)| at).collect();
        let body = TreeMesh::new(&world.registry, &[(column, around)], &only);
        // (Its layer from 64 up; the trunk's foot is in the one under it.)
        assert_eq!(body.of(column.chunk(2)), Some([&stood.opaque, &stood.cutout, &stood.inner, &stood.fringe]));
        assert!(!stood.fringe.is_empty() && !stood.inner.is_empty());
        assert!(body.of(column.chunk(1)).is_some_and(|foot| !foot[0].is_empty()));
    }

    /// Its middle goes where the fall says every block does.
    #[test]
    fn it_is_drawn_where_the_fall_has_it() {
        let fall = Fall { hinge: Vec3::new(4.5, 70.0, -2.5), heading: 0.7, rest: 1.5, seconds: 1.6 };
        let cells = [IVec3::new(4, 70, -3), IVec3::new(4, 75, -2)];
        let parts = cells.map(|cell| Part { cell, block: BlockId::AIR, leaf: false }).into();
        let tree = Timber { id: 1, fall, at: 0.0, stage: Stage::Standing, parts, columns: Vec::new(), mesh: default(), logs: 2, light: [15, 0], creaked: false, landed: false, owed: 0.0 };
        for t in [0.0, 0.5, 1.2, 1.6, 2.0] {
            let drawn = tree.drawn(t);
            for cell in cells {
                let at = drawn.moved + drawn.turn * (cell.as_vec3() + 0.5 - drawn.hinge);
                assert!(at.distance(fall.place(cell, t).0) < 1e-3, "{t}");
            }
        }
    }
}
