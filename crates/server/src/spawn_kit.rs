//! What lies by every world's spawn (`spawn_kit.ron`): enough for a new player's first flint
//! tools however poor the land, since bare hands break neither stone nor a living tree. Laid
//! once per world (`WorldMeta::spawn_kit`), on new worlds and old saves alike, through the
//! normal block path but not marked placed, so it counts as wild (loose flint regrows); only
//! into air on natural ground no player placed.
//!
//! A new world opens well besides: a new player wakes looking at the best view about
//! (`view`), the kit lies before them, a stranger's fire smokes a little way ahead with a
//! chest by it (`camp`), and the first minutes' weather is fair (`fair`).

use serde::Deserialize;
use voxmar_engine::block::{BlockId, BlockRegistry, RenderKind};
use voxmar_engine::content::ContentFile;
use voxmar_engine::coords::{CHUNK_SIZE, ColumnPos};
use voxmar_engine::creature::mix;
use voxmar_engine::glam::{IVec2, IVec3, Quat, Vec3};
use voxmar_engine::world::VoxelWorld;
use voxmar_worldgen::{Overworld, SEA_LEVEL};

/// How far above a spot the kit looks for a block a player placed: a roof, a floor above, a
/// wall top. Higher than any room, low enough to stay a few lookups a column.
const ROOF: i32 = 24;
/// How far from its middle a camp's pieces may stand.
const CAMP: i32 = 3;
/// The nearest a tall piece (a snag) stands to a player who wakes facing it.
const TALL: f32 = 4.2;
/// Ways looked from the spawn for the best view, evenly round.
const WAYS: usize = 32;

pub const FILE: &str = "spawn_kit.ron";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct KitFile {
    /// How far from the spawn, in blocks across the ground, the pieces lie.
    near: (f32, f32),
    pieces: Vec<PieceDef>,
    /// The camp left ahead of where a new world's players wake, if any.
    #[serde(default)]
    camp: Option<CampDef>,
    /// The weather a new world opens with, by `weather.ron`'s name, and for how many
    /// minutes before its own takes over.
    #[serde(default)]
    fair: Option<(String, f32)>,
    /// The wandering party that comes to a player at a new world's first dusk, once.
    #[serde(default)]
    guest: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CampDef {
    /// How far ahead of the spawn it lies, in blocks.
    away: (f32, f32),
    /// Its blocks and where each stands from its middle, east and south; each on the ground
    /// of its own column.
    pieces: Vec<(String, (i32, i32))>,
    /// What its first store (a chest) holds.
    #[serde(default)]
    holds: Vec<(String, u8)>,
}

/// A camp, its names resolved.
#[derive(Clone, Debug, Default)]
pub struct Camp {
    away: (f32, f32),
    pieces: Vec<(BlockId, i32, i32)>,
    pub holds: Vec<(BlockId, u8)>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PieceDef {
    block: String,
    /// How many, at least and at most (drawn from the world's seed).
    count: (u8, u8),
    /// Blocks stacked at each (a snag's trunk).
    #[serde(default = "one")]
    height: u8,
}

fn one() -> u8 {
    1
}

#[derive(Clone, Debug, Default)]
pub struct SpawnKit {
    near: (f32, f32),
    pieces: Vec<(BlockId, u8, u8, u8)>,
    pub camp: Option<Camp>,
    pub fair: Option<(String, f32)>,
    pub guest: Option<String>,
}

impl SpawnKit {
    /// The kit from every package's `spawn_kit.ron`, a later package's replacing an earlier's.
    pub fn load(files: &[ContentFile], registry: &BlockRegistry) -> Result<Self, String> {
        let mut kit = SpawnKit::default();
        for file in files.iter().filter(|f| f.name == FILE) {
            let at = |e: &dyn std::fmt::Display| format!("{}/{FILE}: {e}", file.package);
            let def: KitFile = ron::from_str(&file.source).map_err(|e| at(&e))?;
            let (lo, hi) = def.near;
            if !(lo >= 1.0 && lo <= hi && hi <= 12.0) {
                return Err(at(&format!("near ({lo}, {hi}) must be in order, from 1 to 12 blocks")));
            }
            let mut pieces = Vec::new();
            for piece in def.pieces {
                let name = if piece.block.contains(':') { piece.block.clone() } else { format!("{}:{}", file.package, piece.block) };
                let block = registry.id(&name).ok_or_else(|| at(&format!("unknown block `{name}`")))?;
                let (least, most) = piece.count;
                if !(1..=8).contains(&least) || least > most || most > 8 || !(1..=4).contains(&piece.height) {
                    return Err(at(&format!("`{name}`: count ({least}, {most}) must be in order from 1 to 8, height from 1 to 4")));
                }
                pieces.push((block, least, most, piece.height));
            }
            let id = |name: &str| {
                let name = if name.contains(':') { name.to_owned() } else { format!("{}:{name}", file.package) };
                registry.id(&name).ok_or_else(|| at(&format!("unknown block `{name}`")))
            };
            let camp = match def.camp {
                Some(camp) if !(camp.away.0 >= 8.0 && camp.away.0 <= camp.away.1 && camp.away.1 <= 40.0) || camp.pieces.iter().any(|&(_, (x, z))| x.abs().max(z.abs()) > CAMP) => {
                    return Err(at(&format!("a camp lies from 8 to 40 blocks away, its pieces within {CAMP} of its middle")));
                }
                Some(camp) => Some(Camp {
                    away: camp.away,
                    pieces: camp.pieces.iter().map(|(name, (x, z))| Ok((id(name)?, *x, *z))).collect::<Result<_, String>>()?,
                    holds: camp.holds.iter().map(|(name, n)| Ok((id(name)?, *n))).collect::<Result<_, String>>()?,
                }),
                None => None,
            };
            if def.fair.as_ref().is_some_and(|(_, minutes)| !(0.0..=60.0).contains(minutes)) {
                return Err(at(&"fair weather opens a world for 0 to 60 minutes"));
            }
            kit = SpawnKit { near: def.near, pieces, camp, fair: def.fair, guest: def.guest.map(|name| if name.contains(':') { name } else { format!("{}:{name}", file.package) }) };
        }
        Ok(kit)
    }

    /// The fewest of `block` the kit lays (0 if it lays none): what every spawn is sure of.
    pub fn least(&self, block: BlockId) -> u8 {
        self.pieces.iter().filter(|p| p.0 == block).map(|p| p.1).sum()
    }

    /// The columns the kit may lie in by `spawn`: those within its far edge (`near`), to be
    /// loaded before `plan`.
    pub fn columns(&self, spawn: Vec3) -> Vec<ColumnPos> {
        let reach = self.near.1.ceil() as i32;
        let feet = spawn.floor().as_ivec3();
        let mut columns: Vec<ColumnPos> = [(-reach, -reach), (reach, -reach), (-reach, reach), (reach, reach)].iter().map(|&(dx, dz)| ColumnPos::of_block(feet + IVec3::new(dx, 0, dz))).collect();
        columns.sort_unstable_by_key(|c| c.origin().to_array());
        columns.dedup();
        columns
    }

    /// Where the kit goes by `spawn` (the player's feet) in `world`, whose `columns` must be
    /// loaded: each piece's cells, from the world's `seed`. A spot is the first solid block
    /// down from a little over the feet, natural and opaque, that no player `touched` (placed,
    /// or changed from what the land was made with), with nothing touched above it either (an
    /// older save's house on unbuilt ground keeps its rooms clear), and room for
    /// the piece's own height (air, or meadow grass it lies over); the band `near` first, in an
    /// order drawn from the seed, then nearest first out to the columns' edges, so a small
    /// islet still takes it. Each piece takes the next spots tall enough for it; pieces that
    /// find none are left out. With `ahead`, the way a new player wakes facing, spots before
    /// them come first, and what stands tall is kept from the very middle of their view.
    pub fn plan(&self, world: &VoxelWorld, registry: &BlockRegistry, spawn: Vec3, ahead: Option<Vec3>, seed: u64, touched: impl Fn(IVec3) -> bool) -> Vec<(IVec3, BlockId)> {
        let feet = spawn.floor().as_ivec3();
        let tallest = self.pieces.iter().map(|p| p.3).max().unwrap_or(1) as i32;
        let def = |p: IVec3| world.block(p).map(|b| (b, registry.def(b), registry.info(b)));
        // Room for a piece: air, or a low meadow plant (never one two high).
        let room = |p: IVec3| def(p).is_some_and(|(b, d, i)| b.is_air() || !i.solid && d.has_tag("grass") && !d.has_tag("tall") && !touched(p));
        let spot = |x: i32, z: i32| -> Option<(IVec3, u8)> {
            // Down from a little above the feet to the first solid block, past a tree's own
            // leaves (a spawn may stand on a crown) but never past anything built: a roof or
            // a floor is the end of the search, not a spot.
            let top = (feet.y - 32..=feet.y + 8)
                .rev()
                .map(|y| IVec3::new(x, y, z))
                .find(|&p| def(p).is_some_and(|(_, d, i)| i.solid && !(d.has_tag("leaves") && !touched(p))))?;
            let (_, ground, info) = def(top)?;
            // Ground, not a stump, a fallen trunk or a cactus top.
            let firm = info.render == RenderKind::Opaque && ground.has_tag("natural") && !["log", "plant"].iter().any(|t| ground.has_tag(t)) && !touched(top);
            let built_over = (1..=ROOF).any(|dy| touched(top + IVec3::Y * dy));
            let free = (1..=tallest).take_while(|&dy| room(top + IVec3::Y * dy)).count() as u8;
            (firm && !built_over && free > 0).then_some((top + IVec3::Y, free))
        };
        let (lo, hi) = self.near;
        // How far round from straight ahead a spot lies, in the cosine.
        let facing = |at: IVec3| ahead.map_or(1.0, |way| (at.as_vec3() + 0.5 - spawn).with_y(0.0).normalize_or_zero().dot(way));
        let mut spots: Vec<(bool, bool, u64, IVec3, u8)> = self
            .columns(spawn)
            .into_iter()
            .filter(|c| world.contains(*c))
            .flat_map(|c| {
                let origin = c.origin();
                (0..CHUNK_SIZE).flat_map(move |dz| (0..CHUNK_SIZE).map(move |dx| (origin.x + dx, origin.z + dz)))
            })
            .filter_map(|(x, z)| {
                let d = Vec3::new(x as f32 + 0.5 - spawn.x, 0.0, z as f32 + 0.5 - spawn.z).length();
                // Never on the spawn spot itself or right beside it.
                if d < lo {
                    return None;
                }
                let (at, free) = spot(x, z)?;
                let order = if d > hi { (d * 16.0) as u64 } else { mix(seed ^ 0x5b17, (x as u64) << 32 ^ z as u32 as u64) };
                Some((d > hi, facing(at) < 0.5, order, at, free))
            })
            .collect();
        spots.sort_unstable_by_key(|&(far, behind, order, at, _)| (far, behind, order, at.x, at.z));
        let mut spots: Vec<(IVec3, u8)> = spots.into_iter().map(|(_, _, _, at, free)| (at, free)).collect();
        let mut laid = Vec::new();
        for (i, &(block, least, most, height)) in self.pieces.iter().enumerate() {
            let count = least + (mix(seed ^ 0x5b18, i as u64) % u64::from(most - least + 1)) as u8;
            for _ in 0..count {
                // Nor so near that it fills the view's edge.
                let near = |at: IVec3| (at.as_vec3() + 0.5 - spawn).with_y(0.0).length() < TALL;
                let central = |at: IVec3| ahead.is_some() && height > 1 && (facing(at) > 0.93 || near(at));
                let Some(next) = spots.iter().position(|&(at, free)| free >= height && !central(at)).or_else(|| spots.iter().position(|&(_, free)| free >= height)) else { break };
                let (at, _) = spots.remove(next);
                laid.extend((0..height as i32).map(|dy| (at + IVec3::Y * dy, block)));
            }
        }
        laid
    }

    /// Where the camp's middle may go, best first: ahead of `spawn` along `ahead` or a little
    /// to either side, on dry, level ground near the spawn's own height, from the land's
    /// heights alone.
    pub fn camp_sites(&self, land: &Overworld, spawn: Vec3, ahead: Vec3) -> Vec<IVec2> {
        let Some(camp) = &self.camp else { return Vec::new() };
        let mut sites: Vec<(i32, IVec2)> = Vec::new();
        let (near, far) = camp.away;
        // Every two blocks out, past the range it is meant for if need be, and every way
        // round, a little off the middle of the view first: straight ahead is the vista's. One
        // to the side, out of the view a player wakes to, only for want of any before them, be
        // it further out or down the hill they look over.
        for out in (near as i32 / 2 * 2 - 4..=far as i32 + 18).step_by(2) {
            for turn in 0..24 {
                let bend = 14.0 + 15.0 * (turn / 2) as f32;
                let bend = if turn % 2 == 0 { bend } else { -bend };
                let at = spawn + Quat::from_rotation_y(bend.to_radians()) * ahead * out as f32;
                let middle = IVec2::new(at.x.floor() as i32, at.z.floor() as i32);
                let height = land.height(middle.x, middle.y);
                let off = (height + 1 - spawn.y as i32).abs();
                let level = |&(_, x, z): &(BlockId, i32, i32)| (land.height(middle.x + x, middle.y + z) - height).abs();
                let before = turn < 6;
                if height < SEA_LEVEL || off > if before { 14 } else { 7 } || camp.pieces.iter().any(|p| level(p) > 1) {
                    continue;
                }
                let steps: i32 = camp.pieces.iter().map(level).sum();
                let wide = (near as i32 - out).max(out - far as i32).max(0);
                sites.push((steps * 3 + off * 2 + turn * 2 + wide * 2 + if before { 0 } else { 60 }, middle));
            }
        }
        sites.sort_unstable_by_key(|&(cost, at)| (cost, at.x, at.y));
        sites.into_iter().map(|(_, at)| at).collect()
    }

    /// Whether a player at `spawn` facing `ahead` would have the camp before them, by the land's
    /// heights: always, with no camp to leave.
    pub fn in_view(&self, land: &Overworld, spawn: Vec3, ahead: Vec3) -> bool {
        self.camp.is_none() || self.camp_sites(land, spawn, ahead).first().is_some_and(|at| (Vec3::new(at.x as f32, spawn.y, at.y as f32) - spawn).with_y(0.0).normalize_or_zero().dot(ahead) > 0.7)
    }

    /// The camp's cells about `middle` in `world`, whose columns must be loaded; none unless
    /// every piece has firm natural ground no player `touched` within a step of the middle's.
    pub fn plan_camp(&self, world: &VoxelWorld, registry: &BlockRegistry, land: &Overworld, middle: IVec2, touched: impl Fn(IVec3) -> bool) -> Option<Vec<(IVec3, BlockId)>> {
        let camp = self.camp.as_ref()?;
        let height = land.height(middle.x, middle.y);
        let on = |x: i32, z: i32| -> Option<IVec3> {
            (height - 1..=height + 1).rev().map(|y| IVec3::new(middle.x + x, y, middle.y + z)).find_map(|ground| {
                let above = ground + IVec3::Y;
                let (def, info) = world.block(ground).map(|b| (registry.def(b), registry.info(b)))?;
                let firm = info.render == RenderKind::Opaque && def.has_tag("natural") && !["log", "plant", "leaves"].iter().any(|t| def.has_tag(t)) && !touched(ground);
                let free = world.block(above).is_some_and(|b| b.is_air() || !registry.info(b).solid && !registry.def(b).has_tag("water") && registry.fluid(b).is_none()) && !touched(above) && world.block(above + IVec3::Y).is_some_and(|b| !registry.info(b).solid);
                (firm && free).then_some(above)
            })
        };
        camp.pieces.iter().map(|&(block, x, z)| on(x, z).map(|at| (at, block))).collect()
    }

    /// The pieces `laid` (from `plan`) holds fewer of than their least count: name, laid and
    /// least, for a warning.
    pub fn short(&self, registry: &BlockRegistry, laid: &[(IVec3, BlockId)]) -> Vec<(String, usize, u8)> {
        self.pieces
            .iter()
            .filter_map(|&(block, least, _, height)| {
                let cells = laid.iter().filter(|&&(_, b)| b == block).count() / height as usize;
                (cells < least as usize).then(|| (registry.def(block).name.clone(), cells, least))
            })
            .collect()
    }
}

impl crate::Server {
    /// At a new world's first dusk, whoever left the fire by the spawn comes to a player
    /// (`guest`): out of the dark a little way off, where nobody is looking. Once a world.
    pub(crate) fn first_dusk(&mut self) {
        const SOON: f32 = 0.35;
        if self.meta.first_guest || self.day < f64::from(voxmar_protocol::TICKS_PER_DAY as u32) * 0.4 {
            return;
        }
        if self.day >= voxmar_protocol::TICKS_PER_DAY as f64 {
            self.meta.first_guest = true;
            return;
        }
        if self.daylight() > SOON {
            return;
        }
        let kit = SpawnKit::load(&self.content.files, &self.content.blocks).expect("checked by load_content");
        let Some(event) = kit.guest.and_then(|name| self.content.wandering.iter().position(|(_, event)| event.def.name == name)) else {
            self.meta.first_guest = true;
            return;
        };
        let callers: Vec<Vec3> = self.players.values().filter(|p| p.joined && p.health.alive() && !p.allow_flight).map(|p| p.position).collect();
        for at in callers {
            for i in 0..12u64 {
                let turn = (mix(self.meta.seed ^ self.tick, i) % 628) as f32 / 100.0;
                let far = 10.0 + i as f32 * 0.5;
                let Some(spot) = self.standing_spot((at.x + turn.cos() * far).floor() as i32, (at.z + turn.sin() * far).floor() as i32, at.y as i32) else { continue };
                if (spot.y as f32 - at.y).abs() > 5.0 || self.seen_by_a_player(spot, 60.0) {
                    continue;
                }
                let player = self.players.iter().find(|(_, p)| p.position == at).map(|(&id, _)| id);
                if self.begin_event_at(player, event, spot, self.meta.seed, true).is_some() {
                    self.meta.first_guest = true;
                    return;
                }
            }
        }
    }
}

/// The way worth waking to from `from` (a player's feet), as a unit direction over the
/// ground: open before them, with far land in sight, a height or water on the skyline, and
/// no slope or wood in their face, nor a bush or a trunk that `stands` close before their
/// eyes. Of the ways nearly as fine as the finest (`WORTH`), one that `holds` something to walk
/// to (the camp's smoke) comes first. From the land's heights and what is loaded about them, so it is quick and the same on
/// every machine.
pub fn view(land: &Overworld, from: Vec3, stands: impl Fn(IVec3) -> bool, holds: impl Fn(Vec3) -> bool) -> Vec3 {
    const FAR: [f32; 12] = [6.0, 10.0, 15.0, 22.0, 32.0, 46.0, 66.0, 95.0, 135.0, 190.0, 270.0, 380.0];
    let eye = from.y + voxmar_engine::physics::player::EYE_HEIGHT;
    let way = |i: usize| Quat::from_rotation_y(i as f32 / WAYS as f32 * std::f32::consts::TAU) * Vec3::NEG_Z;
    let score = |i: usize| -> f32 {
        let (mut score, mut skyline, mut water) = (0.0f32, f32::MIN, false);
        for (k, far) in FAR.into_iter().enumerate() {
            let at = from + way(i) * far;
            let (x, z) = (at.x.floor() as i32, at.z.floor() as i32);
            let ground = land.height(x, z);
            let rises = (ground.max(SEA_LEVEL - 1) as f32 + 1.0 - eye) / far;
            if far <= 46.0 {
                // Ground climbing in their face, and trees close by, shut the view.
                score -= 5.0 * (rises - 0.06).max(0.0);
                if k % 2 == 1 {
                    score -= 1.2 * (land.site(x, z).forest - 0.35).max(0.0);
                }
            }
            if rises > skyline {
                skyline = rises;
                // In sight: the further, the better, and a far height standing up best.
                score += 0.12 * k as f32;
                if far >= 95.0 {
                    score += 7.0 * rises.clamp(0.0, 0.35);
                }
                water |= ground < SEA_LEVEL - 1 && far >= 15.0;
            }
        }
        // What stands right before them, a glance down to a glance up: the nearer, the worse.
        for pitch in [-0.25f32, -0.08, 0.08] {
            let look = way(i) + Vec3::Y * pitch;
            let shut = (2..=20).map(|k| k as f32 * 0.5).find(|&d| stands((from.with_y(eye) + look * d).floor().as_ivec3()));
            score -= shut.map_or(0.0, |d| 1.1 * (1.0 - d / 11.0));
        }
        score + if water { 1.0 } else { 0.0 }
    };
    let scores: Vec<f32> = (0..WAYS).map(score).collect();
    // A view is as wide as the eye's: its neighbours count with it.
    let wide = |i: usize| (-3i32..=3).map(|d| scores[(i as i32 + d).rem_euclid(WAYS as i32) as usize] * (4 - d.abs()) as f32).sum::<f32>();
    let mut ways: Vec<(f32, usize)> = (0..WAYS).map(|i| (wide(i), i)).collect();
    ways.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
    let best = ways[0];
    way(ways.iter().take_while(|(worth, _)| best.0 - worth <= WORTH).map(|&(_, i)| i).find(|&i| holds(way(i))).unwrap_or(best.1))
}

/// How much less fine (of a view's weighed score, some 16 to 60) a way may be than the finest and
/// be taken for the camp in it.
const WORTH: f32 = 22.0;

#[cfg(test)]
mod tests {
    use super::*;
    use rayon::prelude::*;
    use std::sync::Arc;
    use voxmar_worldgen::Generator;

    /// The seeds of `seeds` whose spawn would not get enough flint for two tools and a stick
    /// source (three snag blocks) within six blocks.
    fn short_of_the_kit(seeds: Vec<u64>) -> Vec<String> {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/content");
        let content = voxmar_engine::content::Content::load(&dir).unwrap();
        let world_content = voxmar_worldgen::WorldContent::load(&content).unwrap();
        let blocks = &content.blocks;
        let kit = SpawnKit::load(&content.files, blocks).unwrap();
        let (flint, snag) = (blocks.expect("base:loose_flint"), blocks.expect("base:dead_log"));
        seeds
            .into_par_iter()
            .filter_map(|seed| {
                let overworld = voxmar_worldgen::Overworld::shared(seed, &content, &world_content);
                let start = overworld.spawn_point();
                let mut world = VoxelWorld::default();
                world.insert(ColumnPos::of_block(start), Arc::new(overworld.generate(ColumnPos::of_block(start))));
                let spawn = crate::find_ground(&world, blocks, start);
                for at in kit.columns(spawn) {
                    if world.contains(at) {
                        continue;
                    }
                    world.insert(at, Arc::new(overworld.generate(at)));
                }
                let laid = kit.plan(&world, blocks, spawn, None, seed, |_| false);
                let on: Vec<String> = laid
                    .iter()
                    .filter(|&&(p, _)| !laid.iter().any(|&(q, _)| q == p - IVec3::Y))
                    .filter_map(|&(p, _)| world.block(p - IVec3::Y).map(|b| blocks.def(b)))
                    .filter(|d| ["log", "leaves", "plant"].iter().any(|t| d.has_tag(t)))
                    .map(|d| d.name.clone())
                    .collect();
                if !on.is_empty() {
                    return Some(format!("seed {seed} at {spawn}: a piece stands on {on:?}"));
                }
                let within = |block: BlockId| laid.iter().filter(|&&(p, b)| b == block && Vec3::new(p.x as f32 + 0.5 - spawn.x, 0.0, p.z as f32 + 0.5 - spawn.z).length() <= 6.0).count();
                let (flints, snags) = (within(flint), within(snag));
                (flints < 4 || snags < 3).then(|| format!("seed {seed} at {spawn}: {flints} flint, {snags} snag blocks within 6"))
            })
            .collect()
    }

    /// However poor the land the spawn search lands on, the kit lays enough flint for two
    /// tools and a stick source within reach of the spawn: spawns that once had none (seed
    /// 90 an islet in the sea, 116 by a column's corner, 157 on a tree's crown).
    #[test]
    fn hard_spawns_get_flint_and_sticks() {
        let short = short_of_the_kit(vec![90, 116, 157]);
        assert!(short.is_empty(), "{short:?}");
    }

    /// Every one of the first 64 worlds' spawns gets the kit (all of the first 200 did, once,
    /// when it was written), four seeds a test: a spawn search takes about a second of one
    /// core, so the shards run side by side, each in the budget.
    macro_rules! every_spawn {
        ($($name:ident: $first:literal),* $(,)?) => {$(
            #[test]
            fn $name() {
                let short = short_of_the_kit(($first..$first + 4).collect());
                assert!(short.is_empty(), "{short:?}");
            }
        )*};
    }
    every_spawn! {
        every_spawn_gets_flint_and_sticks_001: 1, every_spawn_gets_flint_and_sticks_005: 5,
        every_spawn_gets_flint_and_sticks_009: 9, every_spawn_gets_flint_and_sticks_013: 13,
        every_spawn_gets_flint_and_sticks_017: 17, every_spawn_gets_flint_and_sticks_021: 21,
        every_spawn_gets_flint_and_sticks_025: 25, every_spawn_gets_flint_and_sticks_029: 29,
        every_spawn_gets_flint_and_sticks_033: 33, every_spawn_gets_flint_and_sticks_037: 37,
        every_spawn_gets_flint_and_sticks_041: 41, every_spawn_gets_flint_and_sticks_045: 45,
        every_spawn_gets_flint_and_sticks_049: 49, every_spawn_gets_flint_and_sticks_053: 53,
        every_spawn_gets_flint_and_sticks_057: 57, every_spawn_gets_flint_and_sticks_061: 61,
    }

    /// A new world opens well: the player wakes to a view that is open before them, a camp's
    /// fire burns a little way ahead, on the ground and not dead in the middle, its chest
    /// holds what the file says, the kit lies in front, and the sky is the fair one asked for.
    #[test]
    fn a_new_world_opens_on_a_view_a_camp_and_a_fair_sky() {
        let mut server = crate::test_server();
        let (spawn, ahead) = (server.spawn, server.spawn_view());
        assert!((ahead.length() - 1.0).abs() < 1e-3 && ahead.y.abs() < 1e-3, "{ahead}");
        let id = |name: &str| server.content.blocks.expect(name);
        let (fire, chest, flint) = (id("base:campfire"), id("base:chest"), id("base:loose_flint"));
        let feet = spawn.floor().as_ivec3();
        let find = |block: BlockId, reach: i32| -> Vec<IVec3> {
            (-reach..=reach).flat_map(|x| (-reach..=reach).flat_map(move |z| (-8..=8).map(move |y| feet + IVec3::new(x, y, z)))).filter(|&p| server.world.block(p) == Some(block)).collect()
        };
        let [fire] = find(fire, 26)[..] else { panic!("no camp, or more than one") };
        let to = (fire.as_vec3() + 0.5 - spawn).with_y(0.0);
        assert!((8.0..26.0).contains(&to.length()) && to.normalize().dot(ahead) > 0.8, "the fire {to} of a player facing {ahead}");
        let [store] = find(chest, 26)[..] else { panic!("no chest by the fire") };
        assert!((store - fire).abs().max_element() <= 2);
        let held: u32 = server.factory.get(store).unwrap().1.bin.iter().flatten().map(|s| u32::from(s.count)).sum();
        let kit = SpawnKit::load(&server.content.files, &server.content.blocks).unwrap();
        assert_eq!(held, kit.camp.as_ref().unwrap().holds.iter().map(|&(_, n)| u32::from(n)).sum::<u32>());
        let before = find(flint, 7).iter().filter(|p| (p.as_vec3() + 0.5 - spawn).with_y(0.0).dot(ahead) > 0.0).count();
        assert!(before >= 3, "{before} flint before the player");
        let (at, tick) = (voxmar_engine::glam::Vec2::new(spawn.x, spawn.z), server.tick);
        assert_eq!(server.weather.forced_at(at, tick).map(|(preset, _)| preset.short_name().to_owned()), kit.fair.map(|(name, _)| name));
    }

    /// Which seeds' spawns have a camp, how far off and how far from straight ahead: `SEEDS=5,7
    /// cargo test --profile iter -p voxmar_server camp_census -- --ignored --nocapture`.
    #[test]
    #[ignore = "a census: prints where the camp lies from real spawns"]
    fn camp_census() {
        let seeds: Vec<u64> = std::env::var("SEEDS").map_or_else(|_| (1..=12).collect(), |s| s.split(',').map(|s| s.trim().parse().unwrap()).collect());
        let content = crate::test_content();
        let fire = content.blocks.expect("base:campfire");
        for seed in seeds {
            let mut config = crate::ServerConfig { seed, draw_key: Some(crate::TEST_DRAW_KEY), ..Default::default() };
            let (save, meta) = crate::open_world(&mut config).expect("no save to open");
            let (_, incoming) = crossbeam_channel::unbounded();
            let (_, console) = crossbeam_channel::unbounded();
            let mut server = crate::Server::new(config, meta, save, crate::save::WorldState::default(), content.clone(), incoming, console);
            let (spawn, ahead) = (server.spawn, server.spawn_view());
            let feet = spawn.floor().as_ivec3();
            let lit = (-44..=44).flat_map(|x| (-44..=44).flat_map(move |z| (-18..=18).map(move |y| feet + IVec3::new(x, y, z)))).find(|&p| server.world.block(p) == Some(fire));
            let to = lit.map(|p| (p.as_vec3() + 0.5 - spawn).with_y(0.0));
            println!("camp: seed {seed} faces {:.2}, {:.2}: {}", ahead.x, ahead.z, to.map_or("none".into(), |to| format!("{:.0} blocks off, {:.0} degrees from ahead", to.length(), to.angle_between(ahead).to_degrees())));
        }
    }

    /// Whoever left the fire comes at the first dusk, once, near a player and out of their
    /// sight; not by day, nor in a world past its first.
    #[test]
    fn the_camper_comes_back_at_the_first_dusk() {
        let mut server = crate::test_server();
        let at = server.spawn;
        crate::creatures::cornered_tests::join(&mut server, at);
        server.day = 6_000.0;
        server.first_dusk();
        assert!(server.creatures.live.is_empty() && !server.meta.first_guest);
        let dusk = (12_000..24_000).step_by(50).find(|&t| voxmar_engine::creature::daylight(t) < 0.3).unwrap();
        server.day = dusk as f64;
        for _ in 0..40 {
            server.tick += 1;
            server.first_dusk();
        }
        let came: Vec<f32> = server.creatures.live.values().map(|c| c.body.position.distance(at)).collect();
        assert!(server.meta.first_guest && came.len() == 1 && (8.0..20.0).contains(&came[0]), "{came:?}");
        let mut later = crate::test_server();
        crate::creatures::cornered_tests::join(&mut later, at);
        later.day = dusk as f64 + voxmar_protocol::TICKS_PER_DAY as f64;
        later.first_dusk();
        assert!(later.creatures.live.is_empty() && later.meta.first_guest);
    }

    /// The kit lays only into air on natural ground, never on what a player placed.
    /// Where the band by the spawn is all built over, the kit still goes down: in the next
    /// columns for a spawn on a column's corner, and past the band's far edge.
    #[test]
    fn the_kit_reaches_past_a_built_spawn() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/content");
        let content = voxmar_engine::content::Content::load(&dir).unwrap();
        let world_content = voxmar_worldgen::WorldContent::load(&content).unwrap();
        let blocks = &content.blocks;
        let kit = SpawnKit::load(&content.files, blocks).unwrap();
        let overworld = voxmar_worldgen::Overworld::shared(7, &content, &world_content);
        let start = overworld.spawn_point();
        let mut world = VoxelWorld::default();
        let corner = ColumnPos::of_block(start).origin();
        world.insert(ColumnPos::of_block(start), Arc::new(overworld.generate(ColumnPos::of_block(start))));
        let ground = crate::find_ground(&world, blocks, IVec3::new(corner.x, start.y, corner.z));
        // On the corner of its column, a quarter of the band each way.
        let spawn = Vec3::new(corner.x as f32, ground.y, corner.z as f32);
        for at in kit.columns(spawn) {
            if !world.contains(at) {
                world.insert(at, Arc::new(overworld.generate(at)));
            }
        }
        let own = ColumnPos::of_block(spawn.floor().as_ivec3());
        let next = kit.plan(&world, blocks, spawn, None, 7, |p| ColumnPos::of_block(p) == own);
        assert!(kit.short(blocks, &next).is_empty() && next.iter().all(|&(p, _)| ColumnPos::of_block(p) != own), "{next:?}");
        let across = |p: IVec3| Vec3::new(p.x as f32 + 0.5 - spawn.x, 0.0, p.z as f32 + 0.5 - spawn.z).length();
        let far = kit.plan(&world, blocks, spawn, None, 7, |p| across(p) <= kit.near.1);
        assert!(kit.short(blocks, &far).is_empty() && far.iter().all(|&(p, _)| across(p) > kit.near.1), "{far:?}");
    }

    #[test]
    fn the_kit_keeps_off_placed_ground() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/content");
        let content = voxmar_engine::content::Content::load(&dir).unwrap();
        let world_content = voxmar_worldgen::WorldContent::load(&content).unwrap();
        let blocks = &content.blocks;
        let kit = SpawnKit::load(&content.files, blocks).unwrap();
        let overworld = voxmar_worldgen::Overworld::shared(7, &content, &world_content);
        let start = overworld.spawn_point();
        let mut world = VoxelWorld::default();
        world.insert(ColumnPos::of_block(start), Arc::new(overworld.generate(ColumnPos::of_block(start))));
        let spawn = crate::find_ground(&world, blocks, start);
        for at in kit.columns(spawn) {
            if world.contains(at) {
                continue;
            }
            world.insert(at, Arc::new(overworld.generate(at)));
        }
        let free = kit.plan(&world, blocks, spawn, None, 7, |_| false);
        let grounds: Vec<IVec3> = free.iter().map(|&(p, _)| p - IVec3::Y).collect();
        let kept = kit.plan(&world, blocks, spawn, None, 7, |p| grounds.contains(&p));
        assert!(!kept.is_empty() && kept.iter().all(|&(p, _)| !grounds.contains(&(p - IVec3::Y))), "{free:?} then {kept:?}");
        assert!(free.iter().all(|&(p, _)| world.block(p).is_some_and(|b| b.is_air() || content.blocks.def(b).has_tag("grass"))));
        // A roof a player set over a spot (an older save's house on unbuilt ground) keeps the
        // kit out from under it.
        let roofs: Vec<IVec3> = grounds.iter().map(|&g| g + IVec3::Y * 6).collect();
        let sheltered = kit.plan(&world, blocks, spawn, None, 7, |p| roofs.contains(&p));
        assert!(!sheltered.is_empty() && sheltered.iter().all(|&(p, _)| !grounds.contains(&(p - IVec3::Y))), "{free:?} then {sheltered:?}");
        // A spot with room for one block only still takes a flint, where the snag would not fit.
        let (flint, snag) = (blocks.expect("base:loose_flint"), blocks.expect("base:dead_log"));
        let first_flint = free.iter().find(|&&(_, b)| b == flint).map(|&(p, _)| p).unwrap();
        let snag_bases: Vec<IVec3> = free.iter().filter(|&&(p, b)| b == snag && !free.contains(&(p - IVec3::Y, snag))).map(|&(p, _)| p).collect();
        for &base in snag_bases.iter().chain([&first_flint]) {
            // Tall grass: no ground, so the search goes on down past it, but no room for a piece.
            world.set_block(base + IVec3::Y, blocks.expect("base:tall_grass"));
        }
        let squeezed = kit.plan(&world, blocks, spawn, None, 7, |_| false);
        // A stump where a flint would lie: its top is no ground, the flint goes elsewhere.
        // Room above it for a flint, so only the log keeps one off.
        let stump = free.iter().find(|&&(p, b)| b == flint && p != first_flint && world.block(p + IVec3::Y) == Some(BlockId::AIR)).map(|&(p, _)| p).unwrap();
        world.set_block(stump, blocks.expect("base:oak_log"));
        let around = kit.plan(&world, blocks, spawn, None, 7, |_| false);
        assert!(!around.iter().any(|&(p, _)| p == stump + IVec3::Y), "a piece on the stump: {around:?}");
        world.set_block(stump, BlockId::AIR);
        assert!(squeezed.contains(&(first_flint, flint)), "a one-high spot still takes its flint: {squeezed:?}");
        assert!(snag_bases.iter().all(|&b| !squeezed.iter().any(|&(p, k)| p == b && k == snag)), "no snag under a ceiling: {squeezed:?}");
        assert!(squeezed.iter().any(|&(_, k)| k == snag), "the snag finds another spot: {squeezed:?}");
    }
}

/// What a new player walks to in the first hour, measured on real land rather than the bot's
/// plot (docs/first-days.md, "The first hour on real land").
#[cfg(test)]
mod census {
    use rayon::prelude::*;
    use std::sync::Arc;
    use voxmar_engine::coords::{CHUNK_SIZE, ColumnPos, WORLD_HEIGHT};
    use voxmar_engine::glam::{IVec2, IVec3};
    use voxmar_engine::world::VoxelWorld;
    use voxmar_worldgen::Generator;

    /// Columns looked at every way from the spawn's.
    const REACH: i32 = 6;

    /// How far from the spawn, in blocks across the ground, the nearest of each thing the
    /// opening quests ask for lies within sight of the surface: `SEEDS=1,2 cargo test
    /// --profile iter -p voxmar_server first_hour_census -- --ignored --nocapture`.
    #[test]
    #[ignore = "a census: prints how far the opening's materials lie from real spawns"]
    fn first_hour_census() {
        let seeds: Vec<u64> = std::env::var("SEEDS").map_or_else(|_| (1..=12).collect(), |s| s.split(',').map(|s| s.trim().parse().unwrap()).collect());
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/content");
        let content = voxmar_engine::content::Content::load(&dir).unwrap();
        let world_content = voxmar_worldgen::WorldContent::load(&content).unwrap();
        let blocks = &content.blocks;
        let wants: [(&str, &dyn Fn(&voxmar_engine::block::BlockDef) -> bool); 11] = [
            ("log", &|d| d.has_tag("log") && !d.name.contains("dead")),
            ("stone", &|d| d.name == "base:stone" || d.has_tag("stone") && d.has_tag("natural")),
            ("toolstone", &|d| d.has_tag("toolstone")),
            ("coal sample", &|d| d.name == "base:coal_ore_sample"),
            ("coal", &|d| d.name == "base:coal_ore"),
            ("copper sample", &|d| d.name == "base:copper_ore_sample"),
            ("sand", &|d| d.name == "base:sand"),
            ("clay", &|d| d.name == "base:clay"),
            ("wild wheat", &|d| d.name == "base:wild_wheat"),
            ("carrot", &|d| d.name == "base:wild_carrot"),
            ("chest", &|d| d.name.ends_with("treasure_chest")),
        ];
        println!("{:>6} {}  village  biomes(300)  weather-side", "seed", wants.iter().map(|(n, _)| format!("{n:>13}")).collect::<String>());
        let rows: Vec<(u64, Vec<Option<f32>>, Option<f32>, usize, String)> = seeds
            .iter()
            .map(|&seed| {
                let overworld = voxmar_worldgen::Overworld::shared(seed, &content, &world_content);
                let start = overworld.spawn_point();
                let centre = ColumnPos::of_block(start);
                let columns: Vec<(ColumnPos, voxmar_engine::world::Column)> = (-REACH..=REACH).flat_map(|z| (-REACH..=REACH).map(move |x| (x, z))).collect::<Vec<_>>().into_par_iter().map(|(x, z)| ColumnPos::of_block(centre.origin() + IVec3::new(x, 0, z) * CHUNK_SIZE)).map(|at| (at, overworld.generate(at))).collect();
                let mut world = VoxelWorld::default();
                for (at, column) in columns {
                    world.insert(at, Arc::new(column));
                }
                let mut nearest: Vec<Option<f32>> = vec![None; wants.len()];
                let half = REACH * CHUNK_SIZE;
                for z in start.z - half..start.z + half {
                    for x in start.x - half..start.x + half {
                        let far = (IVec2::new(x - start.x, z - start.z)).as_vec2().length();
                        if nearest.iter().all(|n| n.is_some_and(|n| n <= far)) {
                            continue;
                        }
                        let ground = overworld.height(x, z);
                        // Coal and chests anywhere a dig or a cave reaches; the rest at the surface.
                        for y in (ground - 40).max(1)..(ground + 24).min(WORLD_HEIGHT - 1) {
                            let Some(block) = world.block(IVec3::new(x, y, z)).filter(|b| !b.is_air()) else { continue };
                            let def = blocks.def(block);
                            for (i, (name, is)) in wants.iter().enumerate() {
                                let deep = matches!(*name, "coal" | "chest");
                                let depth = if *name == "clay" || *name == "sand" { 3 } else { 4 };
                                if (deep || y >= ground - depth) && nearest[i].is_none_or(|n| far < n) && is(def) {
                                    nearest[i] = Some(far);
                                }
                            }
                        }
                    }
                }
                let at = IVec2::new(start.x, start.z);
                let village = overworld.nearest_settlement(at, 1500, |_| true).map(|s| (IVec2::new(s.centre.x, s.centre.z) - at).as_vec2().length());
                let mut biomes: Vec<String> = Vec::new();
                for z in (-300..=300).step_by(20) {
                    for x in (-300..=300).step_by(20) {
                        let name = overworld.biome_at(start.x + x, start.z + z).name.clone();
                        if !biomes.contains(&name) {
                            biomes.push(name);
                        }
                    }
                }
                (seed, nearest, village, biomes.len(), overworld.biome_at(start.x, start.z).name.clone())
            })
            .collect();
        let show = |d: Option<f32>| d.map_or("-".to_owned(), |d| format!("{d:.0}"));
        for (seed, nearest, village, biomes, here) in &rows {
            println!("{seed:>6} {}  {:>7}  {biomes:>5}  {here}", nearest.iter().map(|&d| format!("{:>13}", show(d))).collect::<String>(), show(*village));
        }
        for (i, (name, _)) in wants.iter().enumerate() {
            let mut d: Vec<f32> = rows.iter().map(|r| r.1[i].unwrap_or(f32::INFINITY)).collect();
            d.sort_by(f32::total_cmp);
            println!("{name}: median {:.0}, worst {:.0}", d[d.len() / 2], d[d.len() - 1]);
        }
    }
}
