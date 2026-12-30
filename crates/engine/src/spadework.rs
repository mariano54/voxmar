//! Digging a patch at a stroke: a player who has learnt it (`Modifiers::digs`), with a shovel
//! better than a digging stick, lifts the clay or gravel that joins the block dug as well.
//! The dig takes a little longer for each block more, far less than digging it on its own.
//! Only patches the land laid (`patch` blocks: clay and gravel), and only what touches; the
//! client and the server work it out alike, so the cracks keep the server's time.

use glam::IVec3;

use crate::action::ActionContext;

/// The least tier of shovel that lifts a patch.
const TIER: u8 = 2;
/// Share of a block's own time each further block adds to the dig.
const EACH: f32 = 0.3;
/// The tag of blocks dug by the patch.
const PATCH: &str = "patch";

/// The blocks lifted with the one at `dug`, nearest first and without it; none unless the
/// actor digs patches, with a shovel fit for it, and it is a patch's.
pub fn lifted(ctx: &impl ActionContext, dug: IVec3) -> Vec<IVec3> {
    let most = usize::from(ctx.actor_digs());
    let Some(earth) = ctx.block(dug).filter(|&b| most > 0 && ctx.blocks().def(b).has_tag(PATCH)) else { return Vec::new() };
    let shovel = ctx.tools().is_some_and(|tools| {
        let tool = tools.tool(ctx.actor_held());
        tool.tier >= TIER && tools.suits(&tool, earth)
    });
    if !shovel {
        return Vec::new();
    }
    // The cells touching it by a face, then by an edge: what one spade reaches.
    let mut around: Vec<IVec3> = (-1..=1).flat_map(|y| (-1..=1).flat_map(move |z| (-1..=1).map(move |x| IVec3::new(x, y, z)))).filter(|d| (1..=2).contains(&d.length_squared())).collect();
    around.sort_by_key(|d| (d.length_squared(), -d.y, d.x, d.z));
    around.into_iter().map(|d| dug + d).filter(|&at| ctx.block(at) == Some(earth)).take(most).collect()
}

/// How many times a block's own time the dig takes with `blocks` more lifted with it.
pub fn effort(blocks: usize) -> f32 {
    1.0 + EACH * blocks as f32
}
