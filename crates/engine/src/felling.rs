//! Felling a tree at a stroke: a player who has learnt it (`Modifiers::fells`), with an axe
//! better than flint, brings down the whole trunk over the log they cut. The chop takes
//! longer the more there is to fall, but far less than cutting it log by log.
//!
//! Only trees: the logs must be the same wood as the one cut, joined to it at its level or
//! above, and carry leaves the world grew. A cabin's wall, a stump or a snag is cut a block
//! at a time, and so is a tree with more logs than the player's skill brings down.
//! The client and the server work it out alike, so the cracks on screen keep the server's
//! time.

use std::f32::consts::{PI, TAU};

use glam::{IVec3, Quat, Vec3};
use rustc_hash::FxHashSet;
use serde::{Deserialize, Serialize};

use crate::action::ActionContext;
use crate::block::BlockId;

/// The least tier of axe that fells: a flint one is too light.
const TIER: u8 = 2;
/// Share of a log's own time each further log adds to the chop.
const EACH: f32 = 0.25;
/// How far across from the log cut a tree's branches are followed.
const SPREAD: i32 = 6;
/// Leaves that must touch the logs for them to be a tree.
const LEAVES: usize = 4;
/// How far a log holds leaves up; further from every log, they come down.
const HOLD: i32 = 4;
/// How far under the cut a stump is followed.
const MOST_STUMP: i32 = 8;
/// Leaves that come down with one tree, at most.
const MOST_LEAVES: usize = 400;

/// The logs that come down with the one at `cut`, lowest first and without it; none unless
/// the actor fells trees, holds an axe fit for it, and the log is a tree's.
pub fn felled(ctx: &impl ActionContext, cut: IVec3) -> Vec<IVec3> {
    let most = usize::from(ctx.actor_fells());
    let Some(wood) = ctx.block(cut).filter(|_| most > 0) else { return Vec::new() };
    let def = ctx.blocks().def(wood);
    if !(def.has_tag("log") && def.has_tag("natural")) || def.has_tag("snag") {
        return Vec::new();
    }
    let axe = ctx.tools().is_some_and(|tools| {
        let tool = tools.tool(ctx.actor_held());
        tool.tier >= TIER && tools.suits(&tool, wood)
    });
    if !axe {
        return Vec::new();
    }
    // A branch lying along x or z drops the same log as the trunk.
    let log = ctx.info(wood).drops;
    let is_wood = |b: BlockId| ctx.info(b).drops == log && ctx.blocks().def(b).has_tag("natural");
    let mut seen = FxHashSet::from_iter([cut]);
    let (mut logs, mut leaves, mut next) = (Vec::new(), FxHashSet::default(), vec![cut]);
    while let Some(at) = next.pop() {
        for by in around() {
            let to = at + by;
            let across = (to - cut).with_y(0).abs().max_element();
            let Some(block) = ctx.block(to) else { continue };
            if is_leaf(ctx, block) {
                leaves.insert(to);
            } else if to.y >= cut.y && across <= SPREAD && is_wood(block) && seen.insert(to) {
                logs.push(to);
                if logs.len() >= most {
                    return Vec::new();
                }
                next.push(to);
            }
        }
    }
    if leaves.len() < LEAVES {
        return Vec::new();
    }
    logs.sort_unstable_by_key(|p| (p.y, p.x, p.z));
    logs
}

/// The leaves that come down once `gone` (a tree's logs, the one cut first) are away: those
/// joined to them that were theirs, nearer a fallen log than any left standing, or that no
/// log stands within `HOLD` of. Lowest first. The stump under the cut holds none up.
pub fn unheld_leaves(ctx: &impl ActionContext, gone: &[IVec3]) -> Vec<IVec3> {
    let fallen: FxHashSet<IVec3> = gone.iter().copied().collect();
    let is_log = |p: IVec3| ctx.block(p).is_some_and(|b| ctx.blocks().def(b).has_tag("log"));
    let mut stump: FxHashSet<IVec3> = FxHashSet::default();
    let mut under: Vec<IVec3> = gone.first().copied().into_iter().collect();
    while let Some(at) = under.pop() {
        for by in around().filter(|by| by.y <= 0) {
            let to = at + by;
            if !fallen.contains(&to) && gone[0].y - to.y <= MOST_STUMP && is_log(to) && stump.insert(to) {
                under.push(to);
            }
        }
    }
    let mut leaves: Vec<IVec3> = Vec::new();
    let mut seen: FxHashSet<IVec3> = fallen.clone();
    let mut edge: Vec<IVec3> = gone.to_vec();
    for _ in 0..HOLD + 2 {
        let mut further = Vec::new();
        for at in edge {
            for by in around() {
                let to = at + by;
                if seen.contains(&to) || !ctx.block(to).is_some_and(|b| is_leaf(ctx, b)) {
                    continue;
                }
                seen.insert(to);
                leaves.push(to);
                further.push(to);
            }
        }
        edge = further;
        if leaves.len() >= MOST_LEAVES {
            break;
        }
    }
    // The logs still standing about, once for all the leaves.
    let (Some(lo), Some(hi)) = (leaves.iter().copied().reduce(IVec3::min), leaves.iter().copied().reduce(IVec3::max)) else { return leaves };
    let (lo, hi) = (lo - HOLD, hi + HOLD);
    let standing: Vec<IVec3> = (lo.y..=hi.y)
        .flat_map(|y| (lo.z..=hi.z).flat_map(move |z| (lo.x..=hi.x).map(move |x| IVec3::new(x, y, z))))
        .filter(|&p| !fallen.contains(&p) && !stump.contains(&p) && is_log(p))
        .collect();
    let away = |from: &[IVec3], leaf: IVec3| from.iter().map(|&log| (log - leaf).length_squared()).min().unwrap_or(i32::MAX);
    leaves.retain(|&leaf| {
        let held = away(&standing, leaf);
        held > HOLD * HOLD || away(gone, leaf) < held
    });
    leaves.sort_unstable_by_key(|p| (p.y, p.x, p.z));
    leaves
}

/// How many times a log's own time the chop takes with `logs` more to come down with it.
pub fn effort(logs: usize) -> f32 {
    1.0 + EACH * logs as f32
}

/// How a cut tree tips over its stump, as one body: what the server worked out once, and all a
/// client needs to draw it. Times are seconds since the cut.
///
/// The tree first drops the block that was cut away, onto the stump; stands a moment, giving;
/// then goes, slowly and faster and faster, as a pole tipping over its foot does, until it
/// lies against the ground or whatever stopped it. It rebounds a little and lies `LIE`
/// seconds before it comes apart into what it gives.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Fall {
    /// The stump's top edge it tips over.
    pub hinge: Vec3,
    /// The way it goes, as a yaw (0 looks along -z).
    pub heading: f32,
    /// How far it has tipped when it comes to rest, in radians.
    pub rest: f32,
    /// When it comes to rest.
    pub seconds: f32,
}

/// Seconds a fallen tree lies before it comes apart.
pub const LIE: f32 = 0.5;
/// Seconds the trunk takes to drop onto its stump, and from the cut until it goes.
const DROP: f32 = 0.22;
const STAND: f32 = 0.55;
/// How far over it is as it goes, in radians.
const LEAN: f32 = 0.05;
/// What pulls it over, in blocks a second squared: a little under a player's, for weight.
const PULL: f32 = 22.0;
/// The furthest a tree tips: past the level, down over a bank.
const FURTHEST: f32 = 2.1;
/// Radians between the places it is looked at on its way down.
const LOOK: f32 = 0.07;
/// Ways it may go, tried from straight away from the axe.
const WAYS: usize = 16;

impl Fall {
    /// The way it goes, along the ground.
    pub fn way(&self) -> Vec3 {
        Vec3::new(-self.heading.sin(), 0.0, -self.heading.cos())
    }

    /// How far it has tipped `t` seconds after the cut.
    pub fn angle(&self, t: f32) -> f32 {
        let lean = LEAN.min(self.rest);
        if t < STAND {
            let t = ((t - DROP) / (STAND - DROP)).clamp(0.0, 1.0);
            return lean * t * t * (3.0 - 2.0 * t);
        }
        if t < self.seconds {
            let quick = (self.rest / lean).max(1.0).acosh() / (self.seconds - STAND).max(1e-3);
            return (lean * (quick * (t - STAND)).cosh()).min(self.rest);
        }
        // It gives and settles.
        let since = t - self.seconds;
        self.rest - 0.035 * (since * 22.0).sin().abs() * (-since * 9.0).exp()
    }

    /// Where the middle of the block that stood at `cell` is at `t`, and how it is turned.
    pub fn place(&self, cell: IVec3, t: f32) -> (Vec3, Quat) {
        let drop = (t / DROP).clamp(0.0, 1.0);
        let stood = cell.as_vec3() + 0.5 - self.hinge - Vec3::Y * drop * drop;
        let turn = Quat::from_axis_angle(Vec3::Y.cross(self.way()), self.angle(t));
        (self.hinge + turn * stood, turn)
    }
}

/// How the tree over the log at `cut` falls: `logs` and `leaves` are what comes down, `away`
/// the way from the axe to it. It goes as near straight away as it can come right down,
/// rather than hang up in the next tree or across a rise, and it never comes down on what
/// somebody `made`: where every way is built on it stops short of the building.
pub fn fall(ctx: &impl ActionContext, cut: IVec3, logs: &[IVec3], leaves: &[IVec3], away: Vec3, made: impl Fn(IVec3) -> bool) -> Fall {
    let tree: FxHashSet<IVec3> = logs.iter().chain(leaves).copied().chain([cut]).collect();
    let solid = |p: IVec3| !tree.contains(&p) && ctx.block(p).is_some_and(|b| ctx.info(b).solid && !is_leaf(ctx, b));
    let away = away.with_y(0.0).try_normalize().unwrap_or(Vec3::NEG_Z);
    let foot = cut.as_vec3() + Vec3::new(0.5, 0.0, 0.5);
    let trunk: Vec<IVec3> = logs.iter().copied().filter(|p| (*p - cut).with_y(0).abs().max_element() <= 1).collect();
    // What is watched for buildings: every log, and leaves enough to show the crown's shape.
    let watched: Vec<IVec3> = logs.iter().copied().chain(leaves.iter().copied().step_by(1 + leaves.len() / 40)).collect();
    let top = logs.iter().map(|p| p.y - cut.y).max().unwrap_or(1).max(1) as f32;
    let try_way = |heading: f32| -> (Fall, bool) {
        let way = Vec3::new(-heading.sin(), 0.0, -heading.cos());
        // Over the edge of the stump, however wide it is.
        let half = trunk.iter().filter(|p| p.y <= cut.y + 1).map(|p| (p.as_vec3() + 0.5 - foot).with_y(0.0).dot(way)).fold(0.0, f32::max) + 0.5;
        let mut fall = Fall { hinge: foot + way * half, heading, rest: FURTHEST, seconds: STAND };
        // Tipped by exactly `angle`, as it will be once dropped.
        let at = |cell: IVec3, angle: f32| Fall { rest: angle, seconds: 0.0, ..fall }.place(cell, 60.0);
        let mut angle = LEAN;
        let mut stopped_by_made = false;
        while angle < FURTHEST {
            if watched.iter().any(|&p| made(at(p, angle).0.floor().as_ivec3())) {
                stopped_by_made = true;
                break;
            }
            // The underside of the trunk, but for its foot, which turns on the stump.
            let lands = trunk.iter().filter(|p| p.y - cut.y >= 2 || top < 2.0).any(|&p| {
                let (middle, turn) = at(p, angle);
                solid((middle + turn * way * 0.42).floor().as_ivec3())
            });
            if lands {
                break;
            }
            angle += LOOK;
        }
        fall.rest = if stopped_by_made { (angle - 2.0 * LOOK).max(LEAN) } else { (angle - LOOK / 2.0).min(FURTHEST) };
        fall.seconds = STAND + (fall.rest / LEAN).max(1.0).acosh() / (1.5 * PULL / (top + 1.0)).sqrt();
        (fall, stopped_by_made)
    };
    let straight = f32::atan2(-away.x, -away.z);
    let mut best: Option<(f32, Fall)> = None;
    for i in 0..WAYS {
        // Straight away, then a little to one side and the other, and at last back over.
        let turn = (i.div_ceil(2) as f32) * TAU / WAYS as f32;
        let (fall, short) = try_way((straight + if i % 2 == 0 { turn } else { -turn } + PI).rem_euclid(TAU) - PI);
        // Down flat is worth going a quarter round for; a building in the way, half round.
        let score = fall.rest.min(1.4) - 0.35 * turn - if short { 1.2 } else { 0.0 };
        if best.as_ref().is_none_or(|(most, _)| score > *most) {
            best = Some((score, fall));
        }
        if best.as_ref().is_some_and(|(most, _)| *most >= 1.4 - 0.35 * turn - 0.14) {
            break;
        }
    }
    best.expect("a way was tried").1
}

fn is_leaf(ctx: &impl ActionContext, block: BlockId) -> bool {
    let def = ctx.blocks().def(block);
    def.has_tag("leaves") && def.has_tag("natural")
}

/// The 26 cells about one.
fn around() -> impl Iterator<Item = IVec3> {
    (-1..=1).flat_map(|y| (-1..=1).flat_map(move |z| (-1..=1).map(move |x| IVec3::new(x, y, z)))).filter(|&d| d != IVec3::ZERO)
}

#[cfg(test)]
mod tests {
    use rustc_hash::FxHashMap;

    use super::*;
    use crate::action::{ActionContext, ActionTarget};
    use crate::block::{BlockInfo, BlockRegistry};
    use crate::content::Content;
    use crate::coords::Face;
    use crate::crop::CropRegistry;
    use crate::skill::SkillId;

    struct Wood<'a> {
        content: &'a Content,
        cells: FxHashMap<IVec3, BlockId>,
        held: Option<BlockId>,
        fells: u8,
    }

    impl ActionContext for Wood<'_> {
        fn block(&self, pos: IVec3) -> Option<BlockId> {
            Some(self.cells.get(&pos).copied().unwrap_or(BlockId::AIR))
        }
        fn info(&self, block: BlockId) -> &BlockInfo {
            self.content.blocks.info(block)
        }
        fn blocks(&self) -> &BlockRegistry {
            &self.content.blocks
        }
        fn crops(&self) -> &CropRegistry {
            &self.content.crops
        }
        fn actor_level(&self, _: SkillId) -> u8 {
            1
        }
        fn actor_eye(&self) -> glam::Vec3 {
            glam::Vec3::new(2.5, 1.6, 0.5)
        }
        fn actor_alive(&self) -> bool {
            true
        }
        fn actor_held(&self) -> Option<BlockId> {
            self.held
        }
        fn actor_fells(&self) -> u8 {
            self.fells
        }
        fn tools(&self) -> Option<&crate::tool::ToolRegistry> {
            Some(&self.content.tools)
        }
        fn occupied(&self, _: IVec3) -> bool {
            false
        }
    }

    /// An oak six logs high with a crown, and a second trunk ten blocks off.
    fn grove(content: &Content) -> Wood<'_> {
        let id = |name: &str| content.blocks.expect(name);
        let (log, leaf) = (id("base:oak_log"), id("base:oak_leaves"));
        let mut cells = FxHashMap::default();
        for x in [0, 10] {
            for y in 4..=7 {
                for (dx, dz) in (-2..=2).flat_map(|dx| (-2..=2).map(move |dz| (dx, dz))) {
                    cells.insert(IVec3::new(x + dx, y, dz), leaf);
                }
            }
            for y in 0..6 {
                cells.insert(IVec3::new(x, y, 0), log);
            }
        }
        Wood { content, cells, held: Some(id("base:stone_axe")), fells: 16 }
    }

    /// A stone axe in a woodcutter's hand brings down the trunk over the cut, what is under
    /// it stays, and its crown comes with it while the next tree's stays up.
    #[test]
    fn a_learnt_axe_fells_the_tree_over_the_cut() {
        let content = crate::content::Content::load(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/content")).unwrap();
        let mut wood = grove(&content);
        let logs = felled(&wood, IVec3::new(0, 1, 0));
        assert_eq!(logs, (2..6).map(|y| IVec3::new(0, y, 0)).collect::<Vec<_>>());
        let gone: Vec<IVec3> = [IVec3::new(0, 1, 0)].into_iter().chain(logs.iter().copied()).collect();
        let leaves = unheld_leaves(&wood, &gone);
        assert_eq!(leaves.len(), 4 * 25 - 2, "the whole crown, the stump left under it holding none: {leaves:?}");
        assert!(leaves.iter().all(|p| p.x < 5), "the next tree's crown came too");
        // It takes longer than a log and far less than the logs one by one.
        let mine = content.actions.get(content.actions.id("core:mine").unwrap()).unwrap();
        let time = |wood: &Wood| mine.seconds(wood, ActionTarget::Block { block: IVec3::ZERO, face: Face::PosX });
        let whole = time(&wood);
        wood.fells = 0;
        let one = time(&wood);
        assert!(whole > one * 2.0 && whole < one * 6.0 * 0.5, "a log {one} s, the tree {whole} s");
        assert!(felled(&wood, IVec3::ZERO).is_empty(), "felled without having learnt it");
    }

    /// A tree on open ground goes over away from the axe, lies down along the ground clear of
    /// it, gathers speed all the way, and takes longer the taller it is.
    #[test]
    fn a_tree_tips_away_from_the_axe_and_lies_down() {
        let content = crate::content::Content::load(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/content")).unwrap();
        let mut wood = grove(&content);
        let dirt = content.blocks.expect("base:dirt");
        for (x, z) in (-24..=24).flat_map(|x| (-24..=24).map(move |z| (x, z))) {
            wood.cells.insert(IVec3::new(x, -1, z), dirt);
        }
        let cut = IVec3::new(0, 1, 0);
        let logs = felled(&wood, cut);
        let gone: Vec<IVec3> = [cut].into_iter().chain(logs.iter().copied()).collect();
        let leaves = unheld_leaves(&wood, &gone);
        let open = |_: IVec3| false;
        let down = fall(&wood, cut, &logs, &leaves, glam::Vec3::NEG_X, open);
        assert!(down.way().dot(glam::Vec3::NEG_X) > 0.99 && (1.5..2.0).contains(&down.rest), "{down:?}");
        assert!((1.2..3.0).contains(&down.seconds), "{down:?}");
        let tip = down.place(IVec3::new(0, 5, 0), down.seconds).0;
        assert!(tip.x < -3.0 && (0.0..1.6).contains(&tip.y), "its top lies at {tip}");
        let mut last = (0.0, 0.0);
        for i in 0..200 {
            let t = i as f32 / 200.0 * down.seconds;
            let angle = down.angle(t);
            assert!(angle >= last.0 && (t < STAND || angle - last.0 >= last.1 - 1e-4), "it slowed at {t}: {angle} after {last:?}");
            last = (angle, if t < STAND { 0.0 } else { angle - last.0 });
        }
        // A wall somebody made where it would land: it goes another way, and touches none of it.
        let wall = |p: IVec3| p.x <= -3 && (0..4).contains(&p.y);
        let round = fall(&wood, cut, &logs, &leaves, glam::Vec3::NEG_X, wall);
        for i in 0..=100 {
            let t = i as f32 / 100.0 * round.seconds;
            assert!(!gone.iter().chain(&leaves).any(|&p| wall(round.place(p, t).0.floor().as_ivec3())), "through the wall at {t} s: {round:?}");
        }
        assert!(round.rest > 1.3, "{round:?}");
        // Built all round, it stops short.
        let shut = |p: IVec3| p.with_y(0).abs().max_element() >= 3 && (0..9).contains(&p.y);
        let held = fall(&wood, cut, &logs, &leaves, glam::Vec3::NEG_X, shut);
        assert!(held.rest < 0.6 && !logs.iter().any(|&p| shut(held.place(p, held.seconds).0.floor().as_ivec3())), "{held:?}");
    }

    /// Not with a flint axe or a pickaxe, not a wall of logs with no leaves, and not a tree
    /// past what the player brings down.
    #[test]
    fn walls_small_axes_and_giants_are_cut_a_block_at_a_time() {
        let content = crate::content::Content::load(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/content")).unwrap();
        let id = |name: &str| content.blocks.expect(name);
        for held in [None, Some(id("base:flint_axe")), Some(id("base:stone_pickaxe"))] {
            assert!(felled(&Wood { held, ..grove(&content) }, IVec3::ZERO).is_empty(), "{held:?}");
        }
        assert!(felled(&Wood { fells: 4, ..grove(&content) }, IVec3::ZERO).is_empty(), "a tree past the axe's most");
        let log = id("base:oak_log");
        let wall = (0..5).flat_map(|x| (0..3).map(move |y| (IVec3::new(x, y, 0), log))).collect();
        assert!(felled(&Wood { cells: wall, ..grove(&content) }, IVec3::ZERO).is_empty(), "a cabin's wall came down");
    }
}
