//! A felled tree coming down (`voxmar_engine::felling`): the log cut breaks as any does, and
//! the trunk over it and its crown leave the world at once and go over as one body, which the
//! clients draw (`ServerMessage::Timber`). Each log gives, wears the axe and counts as if
//! broken on its own; one leaf in a few is shaken for a stick and looked through for a nest.
//! What it all gave lies where each piece came down, once the tree is down and comes apart.

use voxmar_engine::block::BlockId;
use voxmar_engine::coords::ColumnPos;
use voxmar_engine::dropped::{self, Loose};
use voxmar_engine::felling;
use voxmar_engine::glam::{IVec3, Vec3};
use voxmar_engine::inventory::ItemStack;
use voxmar_protocol::{PlayerId, ServerMessage, TICKS_PER_SECOND};

use crate::Server;
use crate::actions::Tool;

/// Of the leaves that come down, one in this many is shaken for a stick and looked through
/// for a nest (`finds`), as one pulled is.
const SHAKEN: usize = 4;

/// What a tree on its way down will leave, and when: each stack where its piece will lie.
pub(crate) struct Felled {
    due: u64,
    drops: Vec<(ItemStack, Vec3)>,
}

impl Server {
    /// `agent` cut the log at `cut`, still standing: what it brings down goes over.
    pub(crate) fn fell(&mut self, agent: PlayerId, cut: IVec3, held: Option<Option<BlockId>>, tool: Tool) {
        let Some(from) = self.players.get(&agent).map(|p| p.position) else { return };
        let (logs, leaves, fall) = {
            let context = crate::actions::holding(self, agent, held);
            let logs = felling::felled(&context, cut);
            if logs.is_empty() {
                return;
            }
            let gone: Vec<IVec3> = std::iter::once(cut).chain(logs.iter().copied()).collect();
            let leaves = felling::unheld_leaves(&context, &gone);
            // What somebody made: anything solid the land does not grow or lay, or that a
            // player set down.
            let made = |p: IVec3| self.block(p).is_some_and(|b| self.content.blocks.info(b).solid && (self.placed.contains(&p) || !self.content.blocks.def(b).has_tag("natural")));
            let away = cut.as_vec3() + 0.5 - from;
            let fall = felling::fall(&context, cut, &logs, &leaves, away, made);
            (logs, leaves, fall)
        };
        let held = held.unwrap_or_else(|| self.players.get(&agent).and_then(|p| p.held()));
        let mut drops: Vec<(ItemStack, Vec3)> = Vec::new();
        let mut take = |server: &mut Server, mark: u32, at: IVec3| {
            let lies = server.clear_of_ground(fall.place(at, fall.seconds).0);
            drops.extend(server.items.take_since(mark).into_iter().map(|stack| (stack, lies)));
        };
        for &at in &logs {
            let mark = self.items.mark();
            self.wear_on_block(agent, at, false, tool);
            self.break_loot(agent, at, Some(held));
            take(self, mark, at);
        }
        for &at in leaves.iter().step_by(SHAKEN) {
            let mark = self.items.mark();
            if let Some(leaf) = self.block(at) {
                self.seek(agent, at, leaf, held);
            }
            self.reward_break(agent, at, Some(held));
            take(self, mark, at);
        }
        let blocks: Vec<(IVec3, BlockId)> = logs.iter().chain(&leaves).filter_map(|&at| Some((at, self.block(at)?))).collect();
        // Told before the blocks go, so nobody sees them simply vanish.
        let column = ColumnPos::of_block(cut);
        for player in self.players.values().filter(|p| p.joined && p.sent.contains(&column)) {
            player.connection.send(ServerMessage::Timber { fall, blocks: blocks.clone() });
        }
        self.set_blocks(&blocks.into_iter().map(|(at, _)| (at, BlockId::AIR)).collect::<Vec<_>>());
        let due = self.tick + ((fall.seconds + felling::LIE) * TICKS_PER_SECOND as f32).ceil() as u64;
        self.felled.push(Felled { due, drops });
    }

    /// Where something that would lie at `at` can: there, or the first clear cell over it.
    fn clear_of_ground(&self, at: Vec3) -> Vec3 {
        (0..12).map(|up| at + Vec3::Y * up as f32).find(|p| !self.is_solid(p.floor().as_ivec3())).unwrap_or(at)
    }

    /// Leaves what the trees that are down gave where they lie; with `all`, those still on
    /// their way too (the world is being saved).
    pub(crate) fn tick_felled(&mut self, all: bool) {
        let tick = self.tick;
        let (down, falling): (Vec<Felled>, Vec<Felled>) = std::mem::take(&mut self.felled).into_iter().partition(|tree| all || tree.due <= tick);
        self.felled = falling;
        for (stack, at) in down.into_iter().flat_map(|tree| tree.drops) {
            let [a, b, _] = self.meta.next_pop(at.floor().as_ivec3(), 0xfe11);
            let body = Loose::new(at - Vec3::Y * 0.3, Vec3::new((a - 0.5) * 1.6, 2.2, (b - 0.5) * 1.6));
            self.items.spawn(stack, body, dropped::PICKUP_DELAY * 0.5);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::creatures::cornered_tests::{join, pen};
    use voxmar_engine::glam::Vec3;
    use voxmar_engine::inventory::ItemStack;

    /// One who has made stone tools and cuts an oak's foot with a stone axe has it all: every
    /// log drops, the axe wears once a log, and the crown goes with it. The tree is gone at
    /// once, told as one body going away from the axe, and what it gave lies along the
    /// ground on that side once it is down.
    #[test]
    fn a_tree_cut_at_its_foot_comes_down_whole() {
        let mut server = crate::test_server();
        let centre = pen(&mut server, 10);
        let player = join(&mut server, centre.as_vec3() + Vec3::new(2.5, 0.0, 0.5));
        let id = |server: &Server, name: &str| server.content.blocks.expect(name);
        let (log, leaf, axe) = (id(&server, "base:oak_log"), id(&server, "base:oak_leaves"), id(&server, "base:stone_axe"));
        for y in 4..=6 {
            for (x, z) in (-2..=2).flat_map(|x| (-2..=2).map(move |z| (x, z))) {
                server.set_block(centre + IVec3::new(x, y, z), leaf);
            }
        }
        for y in 0..6 {
            server.set_block(centre + IVec3::Y * y, log);
        }
        let p = server.players.get_mut(&player).unwrap();
        p.inventory.slots[0] = Some(ItemStack::new(axe, 1));
        p.modifiers.fells = 16;
        let tool = server.tool_in_hand(player);
        server.fell(player, centre, None, tool);
        server.break_loot(player, centre, None);
        server.set_block(centre, BlockId::AIR);
        server.tick_felled(false);
        assert_eq!((server.felled.len(), server.items.take_all().count()), (1, 1), "only the log cut has dropped while the tree is falling");
        server.tick += 5 * TICKS_PER_SECOND as u64;
        server.tick_felled(false);
        assert!(server.felled.is_empty(), "still falling after five seconds");
        let left = (0..8).flat_map(|y| (-3..=3).flat_map(move |x| (-3..=3).map(move |z| IVec3::new(x, y, z)))).filter(|&p| server.block(centre + p).is_some_and(|b| !b.is_air())).count();
        assert_eq!(left, 0, "blocks of the tree left hanging");
        let lying: Vec<_> = server.items.take_all().filter(|d| d.stack.item == log).collect();
        let logs: u32 = lying.iter().map(|d| u32::from(d.stack.count)).sum();
        // One for each over the cut, and the stone axe's yield now and then one more.
        assert!((5..=7).contains(&logs), "{logs} logs of the five over the cut");
        let away = |d: &crate::items::Dropped| centre.x as f32 + 0.5 - d.body.position.x;
        assert!(lying.iter().all(|d| away(d) > 0.0) && lying.iter().any(|d| away(d) > 3.0), "the logs do not lie away from the axe: {:?}", lying.iter().map(away).collect::<Vec<_>>());
        assert!((3..=5).contains(&server.players[&player].inventory.slots[0].unwrap().wear), "five more logs wore the axe {}", server.players[&player].inventory.slots[0].unwrap().wear);
    }

    /// One who fells a tree and is gone before it is down leaves what it gave all the same.
    #[test]
    fn a_tree_whose_feller_leaves_still_gives_its_logs() {
        let mut server = crate::test_server();
        let centre = pen(&mut server, 10);
        let player = join(&mut server, centre.as_vec3() + Vec3::new(2.5, 0.0, 0.5));
        let id = |server: &Server, name: &str| server.content.blocks.expect(name);
        let (log, leaf, axe) = (id(&server, "base:oak_log"), id(&server, "base:oak_leaves"), id(&server, "base:stone_axe"));
        for i in 0..25 {
            server.set_block(centre + IVec3::new(i % 5 - 2, 5, i / 5 - 2), leaf);
        }
        for y in 0..5 {
            server.set_block(centre + IVec3::Y * y, log);
        }
        let p = server.players.get_mut(&player).unwrap();
        p.inventory.slots[0] = Some(ItemStack::new(axe, 1));
        p.modifiers.fells = 16;
        let tool = server.tool_in_hand(player);
        server.fell(player, centre, None, tool);
        server.leave(player);
        server.tick += 5 * TICKS_PER_SECOND as u64;
        server.tick_felled(false);
        let logs: u32 = server.items.take_all().filter(|d| d.stack.item == log).map(|d| u32::from(d.stack.count)).sum();
        assert!((4..=6).contains(&logs), "{logs} logs of the four over the cut");
    }
}
