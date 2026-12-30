//! Two people playing together for a while: felling the same trees, fighting the same
//! creatures, trading through the same chests, boarding up doors, one of them on a bad
//! connection, either leaving in the middle of things and coming back.
//!
//! Each keeps a world of their own made only of what the server sends them (`Mirror`), as
//! their game does. Whenever things settle it must be the server's: a message that never
//! went shows up here as a block, a creature, a drop or a pack that differs. And the goods
//! they pass about are neither made nor lost.

use std::collections::{BTreeMap, VecDeque};
use std::time::{Duration, Instant};

use voxmar_engine::action::ActionTarget;
use voxmar_engine::block::BlockId;
use voxmar_engine::coords::Face;
use voxmar_engine::creature::mix;
use voxmar_engine::glam::{IVec3, Vec3};
use voxmar_engine::inventory::{Inventory, ItemStack, STORE};
use voxmar_engine::world::VoxelWorld;
use voxmar_protocol::{ClientConnection, ClientMessage, CreatureView, ItemView, PROTOCOL_VERSION, PlayerId, PlayerInput, PlayerView, ServerMessage};

use crate::Server;
use crate::fuzz::{Dice, FLOOR, everything, flat, sound, times};

/// The world as one player's game has it.
#[derive(Default)]
struct Mirror {
    world: VoxelWorld,
    creatures: BTreeMap<u32, CreatureView>,
    items: BTreeMap<u32, ItemView>,
    players: BTreeMap<PlayerId, PlayerView>,
    shown: BTreeMap<(i32, i32), Vec<(IVec3, Vec<Option<BlockId>>)>>,
    inventory: Option<Inventory>,
    position: Vec3,
    teleports: u32,
}

impl Mirror {
    fn take(&mut self, message: ServerMessage) {
        match message {
            ServerMessage::Welcome { position, .. } => self.position = position,
            ServerMessage::Rejected { reason } => panic!("turned away: {reason:?}"),
            ServerMessage::Column { pos, column } => {
                self.world.insert(pos, column);
            }
            ServerMessage::Unload { pos } => {
                self.world.remove(pos);
                self.shown.remove(&(pos.0.x, pos.0.y));
            }
            ServerMessage::BlockChanged { pos, block } => {
                self.world.set_block(pos, block);
            }
            ServerMessage::Blocks { changes } => changes.into_iter().for_each(|(pos, block)| {
                self.world.set_block(pos, block);
            }),
            ServerMessage::PlayerState { inventory, .. } => self.inventory = Some(inventory),
            ServerMessage::Teleport { position, seq } => (self.position, self.teleports) = (position, seq),
            ServerMessage::Players { seen, gone, .. } => {
                for id in gone {
                    self.players.remove(&id);
                }
                for view in seen {
                    self.players.insert(view.id, view);
                }
            }
            ServerMessage::Items { changed, gone } => {
                for item in gone {
                    self.items.remove(&item.id);
                }
                for item in changed {
                    self.items.insert(item.id, item);
                }
            }
            ServerMessage::Creatures { changed, gone } => {
                for creature in gone {
                    self.creatures.remove(&creature.id);
                }
                for creature in changed {
                    self.creatures.insert(creature.id, creature);
                }
            }
            ServerMessage::Shown { column, at } => {
                self.shown.insert((column.0.x, column.0.y), at);
            }
            _ => {}
        }
    }

    /// What differs from the server's world, for player `id`, just after an even tick.
    fn wrong(&self, server: &Server, id: PlayerId) -> Option<String> {
        let player = &server.players[&id];
        for pos in &player.sent {
            let (Some(theirs), Some(ours)) = (self.world.column(*pos), server.world.column(*pos)) else {
                if server.world.column(*pos).is_some() {
                    return Some(format!("{pos:?} was never sent"));
                }
                continue;
            };
            let origin = pos.origin();
            for y in FLOOR - 4..FLOOR + 24 {
                for i in 0..32 * 32 {
                    let at = IVec3::new(i % 32, y, i / 32);
                    if theirs.block(at) != ours.block(at) {
                        let name = |b: BlockId| server.content.blocks.def(b).name.clone();
                        return Some(format!("{} is {} and shown as {}", origin + at, name(ours.block(at)), name(theirs.block(at))));
                    }
                }
            }
            let shown = self.shown.get(&(pos.0.x, pos.0.y)).filter(|at| !at.is_empty());
            if shown != server.shown.get(pos).filter(|at| !at.is_empty()) {
                return Some(format!("what stands on {pos:?}: {:?}, shown as {shown:?}", server.shown.get(pos)));
            }
        }
        let name = |species| &server.content.creatures.get(species).def.name;
        for (&creature, live) in &server.creatures.live {
            let far = live.body.position.distance(player.position);
            match self.creatures.get(&creature) {
                None if far < crate::creatures::SEEN_WITHIN - 1.0 => return Some(format!("a {} {far:.0} blocks off is not shown", name(live.species))),
                // What a fight changed after creatures were told of goes with the next tick.
                Some(view) if live.moved_since(view) && !live.changed => return Some(format!("a {} is {:?}, shown as {view:?}", name(live.species), live.view(creature))),
                _ => {}
            }
        }
        if let Some((_, view)) = self.creatures.iter().find(|(id, _)| !server.creatures.live.contains_key(id)) {
            return Some(format!("a {} that is gone is still shown: {view:?}", name(view.species)));
        }
        // Drops within 48 blocks are shown (`items::SEEN_WITHIN`).
        let items: BTreeMap<u32, ItemView> = server.items.views().map(|v| (v.id, v)).collect();
        for (item, view) in &self.items {
            if items.get(item).is_none_or(|v| v.stack != view.stack) {
                return Some(format!("a drop shown as {view:?} is {:?}", items.get(item)));
            }
        }
        if let Some(view) = items.values().find(|v| v.position.distance(player.position) < 47.0 && !self.items.contains_key(&v.id)) {
            return Some(format!("{view:?} is not shown"));
        }
        for other in server.players.values().filter(|p| p.id != id && p.joined) {
            match self.players.get(&other.id) {
                None => return Some(format!("player {} is not shown", other.id)),
                Some(view) if view.position != other.position || view.held != other.held() => return Some(format!("player {} at {} holding {:?}, shown as {view:?}", other.id, other.position, other.held())),
                _ => {}
            }
        }
        if let Some(gone) = self.players.keys().find(|id| !server.players.contains_key(id)) {
            return Some(format!("player {gone}, who left, is still shown"));
        }
        (self.inventory.as_ref() != Some(&player.inventory)).then(|| format!("their pack: {:?}, shown as {:?}", player.inventory, self.inventory))
    }
}

/// One of the two at their game.
struct Person {
    id: PlayerId,
    name: &'static str,
    connection: ClientConnection,
    mirror: Mirror,
    /// What they sent that has not arrived, and the step it does.
    late: VecDeque<(u64, ClientMessage)>,
    /// Steps their messages take.
    lag: u64,
    /// Where they walk, and until when they stand still at something.
    going: Vec3,
    busy: u64,
}

impl Person {
    fn join(server: &mut Server, id: PlayerId, name: &'static str) -> Self {
        let (connection, theirs) = voxmar_protocol::local_pair();
        let limits = server.config.limits.clone();
        server.players.insert(id, crate::player::Player::new(id, theirs, server.spawn, 2, server.tick, server.survival.max_health, &limits));
        let content = server.content.fingerprint();
        server.hello(id, name.into(), PROTOCOL_VERSION, content, None);
        assert!(server.players[&id].joined, "{name} was turned away");
        let player = server.players.get_mut(&id).unwrap();
        // Playing to live: creatures leave a creative player be.
        (player.view_distance, player.allow_flight, player.flying) = (2, false, false);
        Self { id, name, connection, mirror: Mirror::default(), late: VecDeque::new(), lag: 0, going: server.spawn, busy: 0 }
    }

    fn listen(&mut self) {
        while let Ok(Some(message)) = self.connection.try_recv() {
            self.mirror.take(message);
        }
    }

    fn say(&mut self, step: u64, message: ClientMessage) {
        // In order: nothing overtakes what was sent before it.
        let due = (step + self.lag).max(self.late.back().map_or(0, |m| m.0));
        self.late.push_back((due, message));
    }

    /// A step's walk towards where they are going, as far as the world they see lets them.
    fn walk(&mut self, server: &Server, step: u64) {
        let to = (self.going - self.mirror.position).with_y(0.0);
        if to.length() < 0.5 {
            return;
        }
        let next = self.mirror.position + to.normalize() * 0.18;
        let feet = next.floor().as_ivec3();
        let clear = |cell: IVec3| self.mirror.world.block(cell).is_some_and(|b| !server.content.blocks.info(b).solid);
        let around = [Vec3::new(0.35, 0.0, 0.35), Vec3::new(-0.35, 0.0, 0.35), Vec3::new(0.35, 0.0, -0.35), Vec3::new(-0.35, 0.0, -0.35)];
        if around.iter().all(|&by| (0..2).all(|y| clear((next + by).floor().as_ivec3() + IVec3::Y * y))) && !clear(feet - IVec3::Y) {
            self.mirror.position = next;
        } else {
            self.going = self.mirror.position;
        }
        let selected_slot = server.players[&self.id].selected as u8;
        self.say(step, ClientMessage::Input(PlayerInput { position: self.mirror.position, yaw: 0.0, pitch: 0.0, flying: false, selected_slot, teleport: self.mirror.teleports }));
    }
}

/// An oak five logs high over `foot`, with its crown.
fn oak(server: &mut Server, foot: IVec3) {
    let (log, leaf) = (server.content.blocks.expect("base:oak_log"), server.content.blocks.expect("base:oak_leaves"));
    for y in 3..=5 {
        for i in 0..25 {
            server.set_block(foot + IVec3::new(i % 5 - 2, y, i / 5 - 2), leaf);
        }
    }
    for y in 0..5 {
        server.set_block(foot + IVec3::Y * y, log);
    }
}

/// How much of the goods they pass about is with players, in chests or on the ground.
fn goods(server: &Server, of: &[BlockId]) -> Vec<u32> {
    let all = everything(server);
    of.iter().map(|&item| all.iter().filter(|((i, _), _)| *i == item).map(|(_, n)| n).sum()).collect()
}

/// See the module's docs.
#[test]
fn two_people_play_together_and_see_the_same_world() {
    let done = (0..times(2)).map(|seed| play(seed, 6000)).fold([0; 6], |all, some| std::array::from_fn(|i| all[i] + some[i]));
    assert!(done.iter().zip([8, 40, 20, 4, 1, 6]).all(|(&n, least)| n >= least), "they hardly played: {done:?}");
}

/// A session of `steps` ticks, and how much came of it: trees grown again, goods put in or
/// taken from chests, doorways changed, creatures killed, deaths, and times one left.
fn play(seed: u64, steps: u64) -> [usize; 6] {
    let mut dice = Dice(mix(0x2be5, seed), 0);
    let (mut server, _) = flat();
    server.players.clear();
    server.spawn = Vec3::new(16.5, (FLOOR + 1) as f32, 16.5);
    let dir = std::env::temp_dir().join(format!("voxmar-together-{seed}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let save = crate::save::WorldSave::new(&dir);
    save.create(&server.meta).unwrap();
    server.save = Some(save);
    let id = |name: &str| server.content.blocks.expect(name);
    let (axe, sword, planks, iron, gold, door) = (id("base:stone_axe"), id("base:iron_sword"), id("base:oak_planks"), id("base:iron_ingot"), id("base:bronze_ingot"), id("base:wooden_door"));
    let (chest, log) = (id("base:chest"), id("base:oak_log"));
    let action = |server: &Server, name: &str| server.content.actions.expect(name);
    let foes: Vec<_> = ["base:wolf", "base:wild_boar", "base:scarred_wolf", "base:shambler", "base:cave_crawler", "base:rabbit"].iter().filter_map(|name| server.content.creatures.id(name)).collect();
    assert!(foes.len() >= 3, "the creatures they fight");
    let chests = [IVec3::new(14, FLOOR + 1, 14), IVec3::new(18, FLOOR + 1, 18)];
    let trees = [IVec3::new(8, FLOOR + 1, 16), IVec3::new(24, FLOOR + 1, 16)];
    let doors = [IVec3::new(16, FLOOR + 1, 10), IVec3::new(16, FLOOR + 1, 24)];
    for at in chests {
        server.set_block(at, chest);
    }
    let mut people = vec![Person::join(&mut server, 1, "Ann"), Person::join(&mut server, 2, "Ben")];
    let mut next_id = 3;
    for person in &people {
        let player = server.players.get_mut(&person.id).unwrap();
        player.inventory = Inventory::default();
        for (slot, item, count) in [(0, axe, 1), (1, sword, 1), (2, planks, 64), (3, door, 8), (10, iron, 40), (11, gold, 40)] {
            player.inventory.slots[slot] = Some(ItemStack::new(item, count));
        }
        player.changed(voxmar_engine::traits::INVENTORY);
    }
    // Metal is made by nothing they do, and placed nowhere, so what there is of it stays.
    let traded = [iron, gold];
    let before = goods(&server, &traded);
    let mut arrival = Instant::now();
    let (mut felled, mut rejoined) = (0, 0);
    // What came of it: goods put in or taken from chests, doors and boards changed, creatures
    // killed and deaths, so a day they only stood about shows.
    let (mut traded_times, mut doorways, mut killed, mut deaths) = (0, 0, 0, 0);
    let mut stood = (Vec::new(), Vec::new());
    for step in 0..steps {
        arrival += Duration::from_millis(50);
        let what = format!("seed {seed} step {step}");
        for person in &mut people {
            person.listen();
            let p = server.players.get_mut(&person.id).unwrap();
            // Learnt to fell; mended, but not every time, so they die now and then.
            p.modifiers.fells = 16;
            if dice.below(400) == 0 {
                p.health.heal(6);
            }
            // Their tools again, if they left them where they died.
            for (slot, tool) in [(0, axe), (1, sword)] {
                if p.health.alive() && dice.below(100) == 0 && p.inventory.slots[slot].is_none() {
                    p.inventory.slots[slot] = Some(ItemStack::new(tool, 1));
                    p.changed(voxmar_engine::traits::INVENTORY);
                }
            }
            if !p.health.alive() {
                let respawn = action(&server, "core:respawn");
                person.say(step, ClientMessage::Propose { action: respawn, target: ActionTarget::None });
                person.busy = step + 20;
            }
        }
        if step % 100 == 0 {
            for foot in trees {
                let clear = (0..6).all(|y| !server.block(foot + IVec3::Y * y).is_some_and(|b| b == log)) && !server.player_in(foot);
                if clear {
                    oak(&mut server, foot);
                    felled += 1;
                }
            }
            while server.creatures.live.len() < 5 {
                let at = Vec3::new(6.5 + dice.below(20) as f32, (FLOOR + 1) as f32, 6.5 + dice.below(20) as f32);
                server.spawn_creature(dice.one(&foes), at, dice.next());
            }
        }
        // Ben's connection comes and goes.
        if step % 500 == 0 {
            people[1].lag = dice.one(&[0, 4, 12, 30]);
        }
        for person in &mut people {
            if step < person.busy {
                continue;
            }
            person.walk(&server, step);
            let here = person.mirror.position;
            let near = |at: IVec3| (at.as_vec3() + 0.5).distance(here + Vec3::Y) < 4.0;
            let select = |person: &mut Person, slot: u8| {
                let input = PlayerInput { position: person.mirror.position, yaw: 0.0, pitch: 0.0, flying: false, selected_slot: slot, teleport: person.mirror.teleports };
                person.say(step, ClientMessage::Input(input));
            };
            let act = |person: &mut Person, name: &str, target| person.say(step, ClientMessage::Propose { action: action(&server, name), target });
            match dice.below(30) {
                0 => person.going = Vec3::new(4.5 + dice.below(24) as f32, here.y, 4.5 + dice.below(24) as f32),
                1 => {
                    let to = dice.one(&[chests[0], chests[1], trees[0], trees[1], doors[0], doors[1]]);
                    person.going = to.as_vec3() + Vec3::new(1.9, 0.0, 0.5);
                }
                // A tree, the log at their eyes or the foot, seen through no leaf.
                2..=5 => {
                    if let Some(foot) = trees.into_iter().find(|&t| near(t)) {
                        select(person, 0);
                        let block = foot + IVec3::Y * dice.below(2) as i32;
                        act(person, "core:mine", ActionTarget::Block { block, face: Face::PosX });
                        person.busy = step + dice.below(160) as u64;
                    }
                }
                // Goods in and out of a chest.
                6..=9 => {
                    if let Some(block) = chests.into_iter().find(|&t| near(t)) {
                        act(person, "base:open_store", ActionTarget::Block { block, face: Face::PosX });
                        for _ in 0..1 + dice.below(4) {
                            let slot = |dice: &mut Dice| if dice.below(2) == 0 { STORE as u8 + dice.below(27) as u8 } else { 9 + dice.below(6) as u8 };
                            let target = ActionTarget::Slots { from: slot(&mut dice), to: slot(&mut dice), count: 1 + dice.below(40) as u8 };
                            act(person, "core:transfer", target);
                        }
                        if dice.below(3) > 0 {
                            act(person, "base:put_away", ActionTarget::None);
                        }
                    }
                }
                // A door set in, opened, boarded up and broken out.
                10..=14 => {
                    if let Some(at) = doors.into_iter().find(|&t| near(t)) {
                        match dice.below(5) {
                            0 | 1 => {
                                select(person, if dice.below(2) == 0 { 2 } else { 3 });
                                act(person, "core:place", ActionTarget::Block { block: at - IVec3::Y, face: Face::PosY });
                            }
                            2 => act(person, "base:open", ActionTarget::Block { block: at, face: Face::PosX }),
                            _ => {
                                select(person, 0);
                                act(person, "core:mine", ActionTarget::Block { block: at + IVec3::Y * dice.below(2) as i32, face: Face::PosX });
                                person.busy = step + dice.below(60) as u64;
                            }
                        }
                    }
                }
                // Whichever is in reach, and at it again and again.
                15..=20 => {
                    if let Some((&foe, _)) = person.mirror.creatures.iter().find(|(_, c)| c.position.distance(here) < 3.5) {
                        select(person, 1);
                        act(person, "core:attack", ActionTarget::Creature(foe));
                    }
                }
                21 => act(person, "core:drop", ActionTarget::Stack { slot: 10 + dice.below(2) as u8, count: dice.one(&[1, 5, 64]) }),
                22 => person.say(step, ClientMessage::Cancel),
                // After whatever is nearest, the same creature as the other as often as not.
                23..=25 => {
                    if let Some(foe) = person.mirror.creatures.values().min_by(|a, b| a.position.distance(here).total_cmp(&b.position.distance(here))) {
                        let to = foe.position + (here - foe.position).with_y(0.0).normalize_or_zero() * 1.2;
                        person.going = to.clamp(Vec3::splat(3.0), Vec3::new(29.0, 200.0, 29.0));
                    }
                }
                _ => {}
            }
        }
        for i in 0..people.len() {
            while let Some((due, _)) = people[i].late.front()
                && *due <= step
            {
                let (_, message) = people[i].late.pop_front().expect("just seen");
                server.handle_message(people[i].id, message, arrival);
            }
            // Gone in the middle of whatever they were at, and back.
            if dice.below(1500) == 0 {
                let name = people[i].name;
                server.leave(people[i].id);
                people[i] = Person::join(&mut server, next_id, name);
                next_id += 1;
                rejoined += 1;
            }
        }
        let alive = |server: &Server| (server.creatures.live.len(), server.players.values().filter(|p| p.health.alive()).count());
        let were = alive(&server);
        server.complete_actions(arrival);
        server.tick();
        let now = alive(&server);
        killed += were.0.saturating_sub(now.0);
        deaths += were.1.saturating_sub(now.1);
        let stands = (chests.map(|at| server.factory.get(at).map(|(_, state)| state.bin.clone())).to_vec(), doors.map(|at| (server.block(at), server.block(at + IVec3::Y))).to_vec());
        traded_times += usize::from(stands.0 != stood.0);
        doorways += usize::from(stands.1 != stood.1);
        stood = stands;
        sound(&server, &what);
        assert_eq!(goods(&server, &traded), before, "{what}: goods made or lost");
        if server.tick.is_multiple_of(2) && step % 10 < 2 {
            // What came about after its kind was told of goes with the next tick; what is still
            // wrong then stays wrong.
            for more in 0..=2 {
                let wrong = people.iter_mut().find_map(|person| {
                    person.listen();
                    Some((person.name, person.id, person.mirror.wrong(&server, person.id)?))
                });
                let Some((name, id, wrong)) = wrong else { break };
                assert!(more < 2, "{what}: {name} (player {id}) is not shown the world as it is: {wrong}");
                server.tick();
                server.tick();
            }
        }
    }
    println!("seed {seed}: {felled} trees grown, {traded_times} trades, {doorways} doorways changed, {killed} creatures killed or gone, {deaths} deaths, {rejoined} times left and came back");
    drop(people);
    let _ = std::fs::remove_dir_all(&dir);
    [felled, traded_times, doorways, killed, deaths, rejoined]
}
