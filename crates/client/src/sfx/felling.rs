//! Blocks breaking, heard from where they were; and a tree coming down heard as one thing,
//! not as a hundred.
//!
//! The server takes a felled tree apart a log a tick from the cut upward, then its crown, many
//! leaves at once. The first log to go while others stand on it is the tree starting to go: it
//! creaks (`tree.creak.<size>`), and the logs after it are quiet. As the last of the trunk has
//! gone and the crown starts to, it lands (`tree.crash.<size>`) at its foot, and the crown is
//! quiet too. A log cut by hand breaks as any block does.

use bevy::prelude::*;
use voxmar_engine::block::BlockId;

use super::events::Event;
use super::{Cue, SoundCue};
use crate::breaking::BlockBroken;
use crate::world::ClientWorld;

/// Blocks heard breaking in a frame, at most, so a command that clears a room does not roar.
const MAX_SOUNDS: usize = 4;
/// Logs above a cut that make it a tree going, not a post.
const TREE: usize = 2;
/// Seconds without another of its logs or leaves going after which a tree is down.
const DOWN_AFTER: f32 = 0.45;
/// Blocks from its trunk a tree's leaves are its own.
const CROWN: f32 = 9.0;

/// A tree coming down.
pub(crate) struct Falling {
    foot: IVec3,
    /// The last log to go, and when anything of it last went.
    top: IVec3,
    last: f32,
    logs: usize,
    size: &'static str,
    landed: bool,
}

/// How big a tree of so many logs is.
fn size(logs: usize) -> &'static str {
    match logs {
        ..6 => "small",
        6..12 => "medium",
        _ => "large",
    }
}

/// The logs standing on `cut`: up its trunk, and round each step of it as trunks lean and fork.
fn standing(cut: IVec3, is_log: impl Fn(IVec3) -> bool) -> usize {
    let (mut found, mut at) = (0, cut);
    while found < 64 {
        let above = at + IVec3::Y;
        let next = [IVec3::ZERO, IVec3::X, IVec3::NEG_X, IVec3::Z, IVec3::NEG_Z].map(|side| above + side).into_iter().find(|&p| is_log(p));
        let Some(next) = next else { break };
        (found, at) = (found + 1, next);
    }
    found
}

pub(crate) fn hear_breaks(
    time: Res<Time>,
    mut broken: MessageReader<BlockBroken>,
    world: Res<ClientWorld>,
    mut cues: MessageWriter<SoundCue>,
    mut events: MessageWriter<Event>,
    mut trees: Local<Vec<Falling>>,
) {
    let now = time.elapsed_secs();
    let tagged = |block: BlockId, tag: &str| world.registry.def(block).has_tag(tag);
    let mut heard = 0;
    for &BlockBroken { pos, block } in broken.read() {
        let (log, leaf) = (tagged(block, "log"), tagged(block, "leaves"));
        let near = |tree: &&mut Falling| if log { (pos - tree.top).abs().max_element() <= 2 } else { (pos - tree.top).as_vec3().length() < CROWN };
        if (log || leaf)
            && let Some(tree) = trees.iter_mut().find(near)
        {
            tree.last = now;
            if log {
                (tree.top, tree.logs) = (pos, tree.logs + 1);
                // Its second log going is the tree going, not one log cut from under it.
                if tree.logs == 1 {
                    events.write(Event::new(format!("tree.creak.{}", tree.size)).at(tree.foot.as_vec3() + Vec3::new(0.5, 1.5, 0.5)));
                }
            } else if tree.logs == 0 {
                // One log gone and a leaf by it: nothing is coming down.
                cues.write(SoundCue::for_block(&world, block, Cue::Break).at(pos.as_vec3() + 0.5));
            } else if !tree.landed {
                tree.landed = true;
                events.write(landing(tree));
            }
            continue;
        }
        let above = if log { standing(pos, |p| world.block(p).is_some_and(|b| tagged(b, "log"))) } else { 0 };
        if heard < MAX_SOUNDS {
            heard += 1;
            cues.write(SoundCue::for_block(&world, block, Cue::Break).at(pos.as_vec3() + 0.5));
        }
        if above >= TREE {
            trees.push(Falling { foot: pos, top: pos, last: now, logs: 0, size: size(above + 1), landed: false });
        }
    }
    trees.retain(|tree| {
        if now - tree.last <= DOWN_AFTER {
            return true;
        }
        // Down without a leaf on it.
        if tree.logs > 0 && !tree.landed {
            events.write(landing(tree));
        }
        false
    });
}

fn landing(tree: &Falling) -> Event {
    Event::new(format!("tree.crash.{}", tree.size)).at(tree.foot.as_vec3() + Vec3::new(0.5, 1.0, 0.5))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sfx::events::EventsAsked;

    /// A tree taken apart as the server does it creaks once and lands once, by its size, its
    /// logs and leaves quiet but for the cut; one log cut from a stack, or a leaf plucked, just
    /// breaks.
    #[test]
    fn a_tree_comes_down_as_one() {
        let logs = |high: i32| move |p: IVec3| p.x == 0 && p.z == 0 && (0..high).contains(&p.y);
        assert_eq!(standing(IVec3::ZERO, logs(7)), 6);
        assert_eq!(standing(IVec3::ZERO, |p| logs(3)(p) || p == IVec3::new(1, 3, 0) || p == IVec3::new(1, 4, 0)), 4, "a leaning trunk");
        assert_eq!([size(3), size(7), size(20)], ["small", "medium", "large"]);

        let content = voxmar_server::load_content(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets")).unwrap();
        let blocks = content.blocks.clone();
        let (log, leaf) = (blocks.expect("base:oak_log"), blocks.expect("base:oak_leaves"));
        let run = |high: i32, falls: bool| -> (usize, Vec<String>) {
            let mut world = ClientWorld::new(blocks.clone(), 2, crate::render::terrain::Terrain::detached());
            world.voxels.insert(voxmar_engine::coords::ColumnPos::of_block(IVec3::ZERO), std::sync::Arc::new(voxmar_engine::world::Column::default()));
            for y in 0..high {
                world.voxels.set_block(IVec3::new(4, 60 + y, 4), log);
            }
            let mut app = App::new();
            app.add_plugins(MinimalPlugins).add_message::<BlockBroken>().add_message::<SoundCue>().add_message::<Event>().init_resource::<EventsAsked>().insert_resource(world);
            app.add_systems(Update, (hear_breaks, crate::sfx::events::ask).chain());
            app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(std::time::Duration::from_millis(50)));
            app.update();
            let mut broken = 0;
            let mut tick = |app: &mut App, gone: Vec<(IVec3, BlockId)>| {
                for (pos, block) in gone {
                    app.world_mut().resource_mut::<ClientWorld>().voxels.set_block(pos, BlockId::AIR);
                    app.world_mut().write_message(BlockBroken { pos, block });
                }
                app.update();
                broken += app.world_mut().resource_mut::<Messages<SoundCue>>().drain().count();
            };
            for y in 0..if falls { high } else { 1 } {
                tick(&mut app, vec![(IVec3::new(4, 60 + y, 4), log)]);
            }
            for y in 0..if falls { 3 } else { 0 } {
                tick(&mut app, (0..9).map(|i| (IVec3::new(3 + i % 3, 60 + high - y, 3 + i / 3), leaf)).collect());
            }
            (0..20).for_each(|_| tick(&mut app, Vec::new()));
            (broken, app.world().resource::<EventsAsked>().0.iter().map(|(name, times)| format!("{name} {times}")).collect())
        };
        assert_eq!(run(7, true), (1, vec!["tree.crash.medium 1".to_owned(), "tree.creak.medium 1".to_owned()]));
        assert_eq!(run(7, false), (1, Vec::new()), "one log cut from under the rest");
    }
}
