//! Tests of what a player leaving, a failed save and an unreadable file do with what the
//! player and the world hold.

use std::path::PathBuf;
use std::time::Instant;

use voxmar_engine::action::ActionTarget;
use voxmar_engine::block::BlockId;
use voxmar_engine::coords::{ColumnPos, Face};
use voxmar_engine::glam::{IVec3, Vec3};
use voxmar_engine::inventory::{HOTBAR_SLOTS, ItemStack, STORE};
use voxmar_engine::lang::Words;
use voxmar_protocol::{ChatKind, ClientConnection, PROTOCOL_VERSION, PlayerId, ServerMessage};

use crate::Server;
use crate::save::WorldSave;

/// A server saving to a directory of its own, a chest standing three blocks from spawn.
fn saved_world(name: &str) -> (Server, PathBuf, IVec3) {
    let mut server = crate::test_server();
    let dir = std::env::temp_dir().join(format!("voxmar-leaving-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let save = WorldSave::new(&dir);
    save.create(&server.meta).unwrap();
    server.save = Some(save);
    let chest = (server.spawn + Vec3::new(2.0, 1.0, 0.0)).floor().as_ivec3();
    server.set_block(chest, server.content.blocks.expect("base:chest"));
    (server, dir, chest)
}

fn join(server: &mut Server, id: PlayerId, name: &str) -> ClientConnection {
    let (client, connection) = voxmar_protocol::local_pair();
    let limits = server.config.limits.clone();
    server.players.insert(id, crate::player::Player::new(id, connection, server.spawn, 2, server.tick, server.survival.max_health, &limits));
    let content = server.content.fingerprint();
    server.hello(id, name.into(), PROTOCOL_VERSION, content, None);
    assert!(server.players[&id].joined, "{name} was turned away");
    client
}

fn act(server: &mut Server, action: &str, target: ActionTarget) {
    let action = server.content.actions.expect(action);
    server.propose(1, action, target, Instant::now());
}

/// How many of `item` the first player and the machines hold.
fn held(server: &Server, item: BlockId) -> (u32, u32) {
    let count = |stacks: &[Option<ItemStack>]| stacks.iter().flatten().filter(|s| s.item == item).map(|s| u32::from(s.count)).sum::<u32>();
    let pack = server.players.values().next().map_or(0, |p| count(&p.inventory.slots) + count(&p.inventory.craft) + count(&[p.inventory.cursor]));
    (pack, server.factory.iter().map(|(_, _, state)| count(&state.bin)).sum())
}

/// Makes the next `n` saves fail, as a full disk would: where each would write the dropped
/// items there is a directory.
fn fail_saves(server: &Server, dir: &std::path::Path, n: u64) {
    for generation in 1..=n {
        std::fs::create_dir_all(dir.join(format!("items.ron.{}.tmp", server.generation + generation))).unwrap();
    }
}

/// A player fills a chest and leaves while the disk takes no save: the next save that counts
/// holds them as they left, not only the chest, so the ore is not in both.
#[test]
fn one_who_leaves_as_a_save_fails_is_saved_by_the_next() {
    let (mut server, dir, chest) = saved_world("failed");
    let ore = server.content.blocks.expect("base:iron_ore");
    let _bob = join(&mut server, 1, "Bob");
    server.players.get_mut(&1).unwrap().inventory.slots[3] = Some(ItemStack::new(ore, 64));
    server.save();
    act(&mut server, "base:open_store", ActionTarget::Block { block: chest, face: Face::NegX });
    act(&mut server, "core:transfer", ActionTarget::Slots { from: 3, to: STORE as u8, count: 64 });
    assert_eq!(held(&server, ore), (0, 64), "the ore is in the chest");
    fail_saves(&server, &dir, 1);
    server.leave(1);
    server.save_leavers();
    server.save();
    let bob = server.save.as_ref().unwrap().read_player("bob", &server.content.blocks).unwrap().expect("a file");
    assert!(bob.inventory.slots.iter().flatten().all(|s| s.item != ore), "the chest was saved with the ore and Bob's file still held it");
    std::fs::remove_dir_all(&dir).unwrap();
}

/// A world that stops being saved says so to whoever plays in it, once, and says when it is
/// saved again.
#[test]
fn players_are_told_when_the_world_cannot_be_saved() {
    let (mut server, dir, _) = saved_world("told");
    let bob = join(&mut server, 1, "Bob");
    let told = || -> Vec<ChatKind> { std::iter::from_fn(|| bob.try_recv().ok().flatten()).filter_map(|m| match m { ServerMessage::Chat { kind, text: Words::Key(key, _) } if key.starts_with("save.") => Some(kind), _ => None }).collect() };
    server.save();
    assert_eq!(told(), []);
    fail_saves(&server, &dir, 2);
    server.save();
    server.save();
    assert_eq!(told(), [ChatKind::Error]);
    server.save();
    server.save();
    assert_eq!(told(), [ChatKind::Info]);
    std::fs::remove_dir_all(&dir).unwrap();
}

/// Joining again before any save since has counted takes them as they left.
#[test]
fn one_who_rejoins_before_a_save_counts_is_as_they_left() {
    let (mut server, dir, _) = saved_world("rejoin");
    let ore = server.content.blocks.expect("base:iron_ore");
    let _bob = join(&mut server, 1, "Bob");
    server.save();
    server.players.get_mut(&1).unwrap().inventory.slots[3] = Some(ItemStack::new(ore, 64));
    fail_saves(&server, &dir, 1);
    server.leave(1);
    server.save_leavers();
    let _bob = join(&mut server, 1, "bob");
    assert_eq!(server.players[&1].name, "Bob");
    assert_eq!(held(&server, ore), (64, 0), "what Bob gained since the last save that counted is gone");
    server.save();
    assert!(server.leavers.is_empty());
    std::fs::remove_dir_all(&dir).unwrap();
}

/// One who leaves after several others within a second is told of before a save holds them:
/// the files still have what she had before, and the server says she is not saved yet. Back
/// before that save, she has her tally as it is, not as the file has it; and the save that
/// comes a second on holds her as she left.
#[test]
fn one_who_leaves_after_many_is_not_saved_yet_when_the_others_are_told() {
    let (mut server, dir, _) = saved_world("late");
    let trough = server.content.blocks.expect("base:feed_trough");
    let cell = (server.spawn + Vec3::new(3.0, 1.0, 0.0)).floor().as_ivec3();
    let bob = join(&mut server, 1, "bob");
    let _ada = join(&mut server, 2, "ada");
    // Set down for a quest, as `core:place` counts it.
    server.set_block(cell, trough);
    server.quest_placed.insert(cell, ("ada".into(), "base:feed_trough".into()));
    server.recount_placed(2);
    let counted = |server: &Server, id: PlayerId| server.players[&id].tallies.get("placed:base:feed_trough").copied().unwrap_or(0);
    let saved = |server: &Server| {
        let save = server.save.as_ref().unwrap();
        let ada = save.read_player("ada", &server.content.blocks).unwrap().expect("ada's file");
        let count = ada.tallies.iter().find(|(key, _)| key == "placed:base:feed_trough").map_or(0, |(_, n)| *n);
        (count, save.read_meta().unwrap().quest_placed.len())
    };
    for _ in 0..crate::LEAVING_SAVES {
        let _client = join(&mut server, 9, "guest");
        server.leave(9);
        server.save_leavers();
    }
    assert_eq!((counted(&server, 2), saved(&server)), (1, (1, 1)), "saved with the trough standing");
    server.set_block(cell, BlockId::AIR);
    assert_eq!(counted(&server, 2), 0, "broken, it comes off");
    // She leaves within the second: bob is told, and no save holds her.
    while bob.try_recv().is_ok_and(|m| m.is_some()) {}
    server.broadcast_players();
    while bob.try_recv().is_ok_and(|m| m.is_some()) {}
    server.leave(2);
    server.save_leavers();
    server.broadcast_players();
    let told = std::iter::from_fn(|| bob.try_recv().ok().flatten()).any(|m| matches!(m, ServerMessage::Players { gone, .. } if gone.contains(&2)));
    assert!(told, "bob was not told she is gone");
    assert_eq!(saved(&server), (1, 1), "saved at once: this proves nothing");
    assert_eq!(server.unsaved.load(std::sync::atomic::Ordering::Acquire), 1);
    // Back before the save, she plays on as she left.
    let _ada = join(&mut server, 3, "ada");
    assert_eq!(counted(&server, 3), 0, "a broken trough counted again for one who came back quickly");
    assert_eq!(server.unsaved.load(std::sync::atomic::Ordering::Acquire), 0, "in play, and saved with the players");
    server.leave(3);
    server.tick += crate::LEAVING_SAVE_EVERY;
    server.save_leavers();
    assert_eq!(server.unsaved.load(std::sync::atomic::Ordering::Acquire), 0);
    assert_eq!(saved(&server), (0, 0), "the save that holds her");
    std::fs::remove_dir_all(&dir).unwrap();
}

/// One who left with a chest open comes back without it: the slots they saw were the
/// chest's, and taking from a copy of them would double what it holds.
#[test]
fn a_store_open_as_one_leaves_is_not_theirs_when_they_join_again() {
    let (mut server, dir, chest) = saved_world("open-store");
    let ore = server.content.blocks.expect("base:iron_ore");
    let _bob = join(&mut server, 1, "Bob");
    let machines = server.content.machines.clone();
    server.factory.put(chest, ItemStack::new(ore, 64), &machines);
    act(&mut server, "base:open_store", ActionTarget::Block { block: chest, face: Face::NegX });
    fail_saves(&server, &dir, 1);
    server.leave(1);
    server.save_leavers();
    let _bob = join(&mut server, 1, "Bob");
    act(&mut server, "core:quick_move", ActionTarget::Slot(STORE as u8));
    assert_eq!(held(&server, ore), (0, 64), "ore came out of a chest nobody has open");
    std::fs::remove_dir_all(&dir).unwrap();
}

/// Many leaving at once share a save, and one joining and leaving over and over brings a few
/// and then one a second; whoever is not saved at once is by the next.
#[test]
fn many_leaving_together_share_a_save() {
    let (mut server, dir, _) = saved_world("together");
    let clients: Vec<_> = (1..=6).map(|id| join(&mut server, id, &format!("guest{id}"))).collect();
    let before = server.generation;
    (1..=6).for_each(|id| server.leave(id));
    server.save_leavers();
    assert_eq!(server.generation - before, 1, "six leaving at once");
    for id in 1..=6 {
        assert!(dir.join(format!("players/guest{id}.ron")).is_file(), "guest{id} was never saved");
    }
    for _ in 0..20 {
        let _client = join(&mut server, 1, "flapping");
        server.leave(1);
        server.save_leavers();
    }
    assert_eq!(server.generation - before, crate::LEAVING_SAVES, "one leaving over and over in a moment");
    assert!(server.save_wanted && server.leavers.contains_key("flapping"));
    server.tick += crate::LEAVING_SAVE_EVERY;
    server.save_leavers();
    assert_eq!(server.generation - before, crate::LEAVING_SAVES + 1);
    server.save_leavers();
    assert!(server.leavers.is_empty() && server.generation - before == crate::LEAVING_SAVES + 1, "saved again with nobody left to save");
    drop(clients);
    std::fs::remove_dir_all(&dir).unwrap();
}

/// What a full pack leaves on the pointer and in the crafting grid lies at the player's feet
/// as they join again, theirs alone.
#[test]
fn what_a_full_pack_has_no_room_for_is_not_lost_by_leaving() {
    let (mut server, dir, _) = saved_world("loose");
    let (dirt, ore, sand) = (server.content.blocks.expect("base:dirt"), server.content.blocks.expect("base:iron_ore"), server.content.blocks.expect("base:sand"));
    let _bob = join(&mut server, 1, "Bob");
    let inventory = &mut server.players.get_mut(&1).unwrap().inventory;
    inventory.slots.fill(Some(ItemStack::new(dirt, 64)));
    inventory.cursor = Some(ItemStack::new(ore, 20));
    inventory.craft[4] = Some(ItemStack::new(sand, 7));
    server.leave(1);
    server.save_leavers();
    let _bob = join(&mut server, 1, "Bob");
    let blocks = server.content.blocks.clone();
    let lying: Vec<_> = server.items.saved(|item| blocks.def(item).name.clone()).into_iter().filter(|i| i.owner.is_some()).map(|i| (i.item, i.count)).collect();
    for want in [("base:iron_ore".to_owned(), 20), ("base:sand".to_owned(), 7)] {
        assert!(lying.contains(&want), "{want:?} was lost by leaving: {lying:?}");
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

/// A chest's things lie in the slots they were put in after the world opens again.
#[test]
fn a_chest_keeps_its_arrangement_through_a_save() {
    let (mut server, dir, chest) = saved_world("arranged");
    let id = |name: &str| server.content.blocks.expect(name);
    let (ore, sword) = (ItemStack::new(id("base:iron_ore"), 9), ItemStack { wear: 12, ..ItemStack::new(id("base:iron_sword"), 1) });
    let bin = &mut server.factory.state_mut(chest).unwrap().bin;
    (bin[2], bin[HOTBAR_SLOTS + 4], bin[26]) = (Some(ore), Some(sword), Some(ore));
    let before = bin.clone();
    let saved = server.saved_machines();
    server.restore_machines(saved);
    assert_eq!(server.factory.get(chest).unwrap().1.bin, before);
    std::fs::remove_dir_all(&dir).unwrap();
}

/// Land made in place of a column file that cannot be read says nothing of the chest that
/// stands there: it keeps what it holds, instead of spilling it over land never saved.
#[test]
fn a_column_that_cannot_be_read_spills_no_chest() {
    let (mut server, dir, chest) = saved_world("unreadable");
    let ore = server.content.blocks.expect("base:iron_ore");
    let machines = server.content.machines.clone();
    server.factory.put(chest, ItemStack::new(ore, 64), &machines);
    let column = ColumnPos::of_block(chest);
    server.world.remove(column);
    let made = server.generator.generate(column);
    server.insert_column(column, crate::Loaded { column: made, saved: false, keep_file: true });
    assert_eq!(held(&server, ore).1, 64, "the chest was emptied onto the ground");
    std::fs::remove_dir_all(&dir).unwrap();
}

/// How long a save holds the server up with many columns edited and much set down:
/// `cargo test --release -p voxmar_server --lib how_long_a_save_takes -- --ignored --nocapture`.
#[test]
#[ignore]
fn how_long_a_save_takes() {
    let (mut server, dir, _) = saved_world("timed");
    let clients: Vec<_> = (1..=2).map(|id| join(&mut server, id, &format!("guest{id}"))).collect();
    let around = ColumnPos::of_block(server.spawn.floor().as_ivec3());
    let planks = server.content.blocks.expect("base:oak_planks");
    for reach in [0, 1, 3, 5] {
        for z in -reach..=reach {
            for x in -reach..=reach {
                let at = around.offset(x, z).origin() + IVec3::new(5, 300, 5);
                server.load_area(at, at);
                server.set_block(at, planks);
                (0..200).for_each(|i| _ = server.placed.insert(at + IVec3::Y * i));
            }
        }
        for _ in 0..3 {
            let dirty = server.dirty.clone();
            let started = Instant::now();
            server.save();
            println!("{} columns, {} cells set down: {:?}", dirty.len(), server.placed.len(), started.elapsed());
            server.dirty = dirty;
        }
    }
    drop(clients);
    std::fs::remove_dir_all(&dir).unwrap();
}
