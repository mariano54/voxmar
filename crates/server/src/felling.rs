//! A felled tree coming down (`voxmar_engine::felling`): the log cut breaks as any does, then
//! the logs over it go one after another, quickly and from the bottom, and the crown nothing
//! holds up follows a layer at a time. Each log gives, wears the axe and counts as if broken
//! on its own; now and then the leaves shake out a stick.

use voxmar_engine::block::BlockId;
use voxmar_engine::felling;
use voxmar_engine::glam::IVec3;
use voxmar_protocol::PlayerId;

use crate::Server;
use crate::actions::Tool;

/// Leaves that come down in one tick, at most.
const LEAVES_A_TICK: usize = 16;
/// Of the leaves that come down, one in this many is shaken for a stick and looked through
/// for a nest (`finds`), as one pulled is.
const SHAKEN: usize = 4;

/// A tree on its way down.
pub(crate) struct Felled {
    agent: PlayerId,
    /// The logs still standing, highest first, and the wood they were.
    logs: Vec<(IVec3, BlockId)>,
    /// The leaves they held, highest first; found as the last log goes.
    leaves: Vec<IVec3>,
    /// Every log that went, whose leaves they were.
    gone: Vec<IVec3>,
    /// What cut it, and the slot it wears in.
    tool: Tool,
    held: Option<BlockId>,
}

impl Server {
    /// `agent` cut the log at `cut`, still standing: what it brings down is set falling.
    pub(crate) fn fell(&mut self, agent: PlayerId, cut: IVec3, held: Option<Option<BlockId>>, tool: Tool) {
        let logs = {
            let context = crate::actions::holding(self, agent, held);
            felling::felled(&context, cut)
        };
        if logs.is_empty() {
            return;
        }
        let logs = logs.into_iter().rev().filter_map(|at| Some((at, self.block(at)?))).collect();
        let held = held.unwrap_or_else(|| self.players.get(&agent).and_then(|p| p.held()));
        self.felled.push(Felled { agent, logs, leaves: Vec::new(), gone: vec![cut], tool, held });
    }

    /// Brings what was felled further down: a log a tick each tree, then its leaves.
    pub(crate) fn tick_felled(&mut self) {
        for mut tree in std::mem::take(&mut self.felled) {
            if !self.players.contains_key(&tree.agent) {
                continue;
            }
            if let Some((at, wood)) = tree.logs.pop() {
                // Someone else's by now (another log set there, one already cut): left be.
                if self.block(at) == Some(wood) {
                    self.wear_on_block(tree.agent, at, false, tree.tool);
                    self.break_loot(tree.agent, at, Some(tree.held));
                    self.set_block(at, BlockId::AIR);
                    tree.gone.push(at);
                }
                if tree.logs.is_empty() {
                    let leaves = felling::unheld_leaves(&crate::actions::context(self, tree.agent), &tree.gone);
                    tree.leaves = leaves.into_iter().rev().collect();
                }
            } else {
                let from = tree.leaves.len().saturating_sub(LEAVES_A_TICK);
                let falling: Vec<IVec3> = tree.leaves.drain(from..).filter(|&at| self.block(at).is_some_and(|b| self.content.blocks.def(b).has_tag("leaves"))).collect();
                for &at in falling.iter().step_by(SHAKEN) {
                    if let Some(leaf) = self.block(at) {
                        self.seek(tree.agent, at, leaf, tree.held);
                    }
                    self.reward_break(tree.agent, at, Some(tree.held));
                }
                self.set_blocks(&falling.into_iter().map(|at| (at, BlockId::AIR)).collect::<Vec<_>>());
            }
            if !(tree.logs.is_empty() && tree.leaves.is_empty()) {
                self.felled.push(tree);
            }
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
    /// log drops, the axe wears once a log, and the crown comes down after it.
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
        for _ in 0..40 {
            server.tick_felled();
        }
        assert!(server.felled.is_empty(), "still falling after two seconds");
        let left = (0..8).flat_map(|y| (-3..=3).flat_map(move |x| (-3..=3).map(move |z| IVec3::new(x, y, z)))).filter(|&p| server.block(centre + p).is_some_and(|b| !b.is_air())).count();
        assert_eq!(left, 0, "blocks of the tree left hanging");
        let logs: u32 = server.items.take_all().filter(|d| d.stack.item == log).map(|d| u32::from(d.stack.count)).sum();
        // One for each, and the stone axe's yield now and then one more.
        assert!((6..=8).contains(&logs), "{logs} logs of six");
        assert!((3..=5).contains(&server.players[&player].inventory.slots[0].unwrap().wear), "five more logs wore the axe {}", server.players[&player].inventory.slots[0].unwrap().wear);
    }
}
