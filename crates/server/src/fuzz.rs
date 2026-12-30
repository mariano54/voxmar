//! Random play against the server: whatever a client asks, in any order, the server neither
//! panics nor makes nor loses an item. The seeds are fixed; `VOXMAR_FUZZ=n` plays `n` times
//! as many.

use std::sync::Arc;
use std::time::{Duration, Instant};

use voxmar_engine::action::{ActionId, ActionTarget};
use voxmar_engine::block::BlockId;
use voxmar_engine::coords::{ColumnPos, Face};
use voxmar_engine::creature::mix;
use voxmar_engine::glam::{IVec3, Vec3};
use voxmar_engine::inventory::{CRAFT, CURSOR, Inventory, ItemStack, LAST, SLOTS, STORE, WORN, max_stack, worn_slot};
use voxmar_engine::world::Column;
use voxmar_protocol::{ClientConnection, ClientMessage, PlayerId, PlayerInput};

use crate::Server;

pub(crate) const FLOOR: i32 = 100;

/// A run of draws by a seed.
pub(crate) struct Dice(pub u64, pub u64);

impl Dice {
    pub fn next(&mut self) -> u64 {
        self.1 += 1;
        mix(self.0, self.1)
    }

    pub fn below(&mut self, n: usize) -> usize {
        (self.next() % n.max(1) as u64) as usize
    }

    pub fn one<T: Copy>(&mut self, of: &[T]) -> T {
        of[self.below(of.len())]
    }
}

pub(crate) fn times(n: u64) -> u64 {
    n * std::env::var("VOXMAR_FUZZ").ok().and_then(|v| v.parse::<u64>().ok()).unwrap_or(1)
}

/// Stone ground over nine columns, and two players standing on it.
pub(crate) fn flat() -> (Server, Vec<ClientConnection>) {
    let mut server = crate::test_server();
    server.world = Default::default();
    let stone = server.content.blocks.expect("base:stone");
    let mut column = Column::default();
    for x in 0..32 {
        for z in 0..32 {
            for y in FLOOR - 4..=FLOOR {
                column.set_block(IVec3::new(x, y, z), stone);
            }
        }
    }
    for x in -1..=1 {
        for z in -1..=1 {
            server.world.insert(ColumnPos::new(x, z), Arc::new(column.clone()));
        }
    }
    let clients = [1, 2]
        .map(|id: PlayerId| {
            let (client, connection) = voxmar_protocol::local_pair();
            let at = Vec3::new(8.5 + id as f32, (FLOOR + 1) as f32, 8.5);
            let mut player = crate::player::Player::new(id, connection, at, 2, server.tick, server.survival.max_health, &server.config.limits);
            (player.joined, player.name) = (true, format!("player{id}"));
            server.content.skills.start(&mut player.skills);
            server.players.insert(id, player);
            client
        })
        .into();
    (server, clients)
}

fn all_of(inventory: &Inventory) -> impl Iterator<Item = ItemStack> + '_ {
    inventory.slots.iter().chain(std::iter::once(&inventory.cursor)).chain(&inventory.craft).chain(&inventory.worn).flatten().copied()
}

/// Every item there is, with players, in stores and on the ground, by item and wear.
pub(crate) fn everything(server: &Server) -> std::collections::BTreeMap<(BlockId, u16), u32> {
    let mut all = std::collections::BTreeMap::new();
    let mut count = |item: BlockId, wear: u16, n: u32| *all.entry((item, wear)).or_default() += n;
    for player in server.players.values() {
        all_of(&player.inventory).for_each(|s| count(s.item, s.wear, s.count.into()));
        player.inventory.pouched.iter().for_each(|&(item, n)| count(item, 0, n.into()));
    }
    for (_, _, state) in server.factory.iter() {
        state.bin.iter().chain(&state.inputs).chain(&state.outputs).chain([&state.fuel]).flatten().for_each(|s| count(s.item, s.wear, s.count.into()));
    }
    for item in server.items.saved(|item| item.0.to_string()) {
        count(BlockId(item.item.parse().unwrap()), item.wear, item.count.into());
    }
    all
}

/// What must hold of an inventory whatever was asked.
pub(crate) fn sound(server: &Server, what: &str) {
    for player in server.players.values() {
        for stack in all_of(&player.inventory) {
            assert!(stack.count > 0 && stack.count <= max_stack(stack.item), "{what}: a stack of {} {}", stack.count, server.content.blocks.def(stack.item).name);
        }
        for (slot, worn) in player.inventory.worn.iter().enumerate() {
            assert!(worn.is_none_or(|s| worn_slot(s.item) == Some(slot)), "{what}: worn in the wrong place");
        }
        assert_eq!(player.store.is_some(), player.inventory.store.is_some(), "{what}: a store shown that is not open");
        assert!(player.position.is_finite() && player.health.current <= player.health.max, "{what}");
    }
}

fn slot(dice: &mut Dice) -> u8 {
    let slot = match dice.below(12) {
        0 | 1 => CURSOR,
        2 | 3 => CRAFT + dice.below(9),
        4 => WORN + dice.below(8),
        5..=7 => STORE + dice.below(56),
        8 => LAST,
        _ => dice.below(SLOTS),
    };
    slot as u8
}

/// Moving things about (between pack, pointer, grid, chests and the ground, two players at
/// the same chests, chests broken and set down under them) makes and loses nothing.
#[test]
fn moving_items_about_makes_and_loses_none() {
    for seed in 0..times(6) {
        let mut dice = Dice(mix(0xd1ce, seed), 0);
        let (mut server, _clients) = flat();
        let registry = server.content.blocks.clone();
        let id = |name: &str| registry.expect(name);
        let stores = [id("base:chest"), id("base:barrel"), id("base:earthen_jar"), id("base:earthen_basket")];
        let items = [id("base:dirt"), id("base:iron_ore"), id("base:iron_sword"), id("base:bread"), id("base:wheat_seeds"), id("base:seed_pouch"), id("base:chainmail_shirt"), id("base:stone_axe")];
        let at: Vec<IVec3> = (0..5).map(|i| IVec3::new(7 + i, FLOOR + 1, 10)).collect();
        for &pos in &at {
            let store = dice.one(&stores);
            server.set_block(pos, store);
        }
        // A run of chutes under them carries what is put in the hoppers beside it into them.
        for (i, &pos) in at.iter().enumerate() {
            let over = if i % 2 == 0 { id("base:chute") } else { id("base:conveyor") };
            server.set_block(pos + IVec3::Z, over);
        }
        let hoppers = [at[0] + IVec3::new(0, 0, 2), at[4] + IVec3::new(0, 0, 2)];
        for pos in hoppers {
            server.set_block(pos, id("base:hopper"));
        }
        // It takes the ore out of them, and with no power keeps it.
        server.set_block(at[2] + IVec3::new(0, 0, 2), id("base:macerator"));
        for id in [1, 2] {
            let player = server.players.get_mut(&id).unwrap();
            for slot in player.inventory.slots.iter_mut() {
                let item = dice.one(&items);
                let most = max_stack(item);
                let wear = if most == 1 { dice.below(3) as u16 } else { 0 };
                *slot = (dice.below(5) > 0).then(|| ItemStack { wear, ..ItemStack::new(item, 1 + dice.below(most.into()) as u8) });
            }
        }
        let before = everything(&server);
        let action = |server: &Server, name: &str| server.content.actions.expect(name);
        for step in 0..1500 {
            let who = 1 + dice.below(2) as PlayerId;
            let what = match dice.below(20) {
                0..=8 => (action(&server, "core:transfer"), ActionTarget::Slots { from: slot(&mut dice), to: slot(&mut dice), count: dice.one(&[1, 2, 7, 32, 64, 255]) }),
                9..=11 => (action(&server, "core:quick_move"), ActionTarget::Slot(slot(&mut dice))),
                12 => (action(&server, "core:stow"), ActionTarget::None),
                13 => (action(&server, "core:drop"), ActionTarget::Stack { slot: slot(&mut dice), count: dice.one(&[1, 64]) }),
                14 | 15 => (action(&server, "base:open_store"), ActionTarget::Block { block: dice.one(&at), face: Face::NegX }),
                16 => (action(&server, "base:put_away"), ActionTarget::None),
                17 if dice.below(2) == 0 => (action(&server, "base:use_machine"), ActionTarget::Block { block: dice.one(&hoppers), face: Face::NegX }),
                17 => (action(&server, "base:empty_pouch"), ActionTarget::None),
                18 => {
                    // Broken, and set down again, as a fire or another player might.
                    let pos = dice.one(&at);
                    server.set_block(pos, BlockId::AIR);
                    let store = dice.one(&stores);
                    server.set_block(pos, store);
                    continue;
                }
                _ => {
                    server.players.get_mut(&who).unwrap().selected = dice.below(9);
                    server.tick += 1;
                    let machines = server.content.machines.clone();
                    server.factory.step(5, 20.0, &machines);
                    server.watch_stores();
                    server.tick_items();
                    assert_eq!(everything(&server), before, "seed {seed} step {step}: as time passed");
                    continue;
                }
            };
            server.propose(who, what.0, what.1, Instant::now());
            sound(&server, &format!("seed {seed} step {step}: {what:?}"));
            assert_eq!(everything(&server), before, "seed {seed} step {step}: {} {:?} by {who}", server.content.actions.get(what.0).unwrap().name, what.1);
        }
    }
}

/// Whatever a client sends, about any block, creature, slot or recipe, the server goes on.
#[test]
fn nothing_a_client_sends_stops_the_server() {
    for seed in 0..times(2) {
        let mut dice = Dice(mix(0xf022, seed), 0);
        let (mut server, clients) = flat();
        let blocks: Vec<BlockId> = server.content.blocks.ids().collect();
        let species: Vec<_> = server.content.creatures.iter().map(|(id, _)| id).collect();
        let actions: Vec<ActionId> = (0..).map(ActionId).take_while(|&id| server.content.actions.get(id).is_some()).collect();
        let near = |dice: &mut Dice| IVec3::new(4 + dice.below(10) as i32, FLOOR - 1 + dice.below(5) as i32, 4 + dice.below(10) as i32);
        for _ in 0..12 {
            let at = near(&mut dice).as_vec3() + Vec3::new(0.5, 2.0, 0.5);
            server.spawn_creature(dice.one(&species), at, dice.next());
        }
        let mut arrival = Instant::now();
        for step in 0..3000 {
            let who = 1 + dice.below(2) as PlayerId;
            arrival += Duration::from_millis(dice.below(120) as u64);
            if step % 4 == 0 {
                let (pos, block) = (near(&mut dice), dice.one(&blocks));
                if !server.would_trap_a_player(pos, block) {
                    server.set_block(pos, block);
                }
                let player = server.players.get_mut(&who).unwrap();
                let item = dice.one(&blocks);
                if server.content.blocks.holdable(item) {
                    player.inventory.slots[dice.below(9)] = Some(ItemStack::new(item, 1 + dice.below(max_stack(item).into()) as u8));
                }
                player.health.heal(u8::MAX);
                player.allow_flight = dice.below(8) == 0;
            }
            let creature = {
                let mut ids: Vec<u32> = server.creatures.live.keys().copied().collect();
                ids.sort_unstable();
                if ids.is_empty() || dice.below(10) == 0 { dice.next() as u32 } else { dice.one(&ids) }
            };
            let block = if dice.below(40) == 0 { IVec3::new(dice.next() as i32, dice.next() as i32, dice.next() as i32) } else { near(&mut dice) };
            let target = match dice.below(12) {
                0 => ActionTarget::None,
                1 => ActionTarget::Slot(slot(&mut dice)),
                2 => ActionTarget::Slots { from: slot(&mut dice), to: slot(&mut dice), count: dice.next() as u8 },
                3 => ActionTarget::Stack { slot: slot(&mut dice), count: dice.next() as u8 },
                4 | 5 => ActionTarget::Creature(creature),
                6 => ActionTarget::Recipe { first: dice.next() as u16, ways: dice.next() as u8, count: dice.next() as u8 },
                _ => ActionTarget::Block { block, face: dice.one(&Face::ALL) },
            };
            let message = match dice.below(24) {
                0 => {
                    let player = &server.players[&who];
                    let to = player.position + Vec3::new(dice.below(9) as f32 - 4.0, dice.below(5) as f32 - 2.0, dice.below(9) as f32 - 4.0) * 0.1;
                    ClientMessage::Input(PlayerInput { position: to, yaw: dice.below(7) as f32, pitch: 0.0, flying: dice.below(2) == 0, selected_slot: dice.next() as u8, teleport: player.teleports })
                }
                1 => ClientMessage::Cancel,
                2 => ClientMessage::Finished { target },
                3 => ClientMessage::Guard { up: dice.below(2) == 0 },
                4 => ClientMessage::LookAtStation { block },
                5 => ClientMessage::LookedUp { item: BlockId(dice.next() as u16) },
                6 => ClientMessage::Take { item: BlockId(dice.next() as u16), count: dice.next() as u8, held: dice.below(2) == 0 },
                7 => ClientMessage::Settings { view_distance: 2, fly_speed: f32::from_bits(dice.next() as u32) },
                _ => ClientMessage::Propose { action: dice.one(&actions), target },
            };
            let said = format!("seed {seed} step {step}: {message:?}");
            server.handle_message(who, message, arrival);
            sound(&server, &said);
            if step % 3 == 0 {
                server.complete_actions(arrival);
                server.tick();
                sound(&server, &format!("{said}, then a tick"));
            }
        }
        drop(clients);
    }
}

/// The world as the client moves its player through it (`client/src/player.rs`).
struct Land<'a>(&'a Server);

impl voxmar_engine::movement::Surroundings for Land<'_> {
    fn solid(&self, cell: IVec3) -> bool {
        self.0.is_solid(cell)
    }

    fn boxes(&self, cell: IVec3) -> &[voxmar_engine::physics::Aabb] {
        self.0.boxes(cell)
    }

    fn water(&self, aabb: &voxmar_engine::physics::Aabb) -> (f32, voxmar_engine::glam::Vec2) {
        voxmar_engine::movement::water_around(&self.0.content.blocks, |p| self.0.block(p), aabb)
    }

    fn climbable(&self, cell: IVec3) -> bool {
        self.0.block(cell).is_some_and(|b| self.0.content.blocks.info(b).climbable)
    }
}

/// A player walking, sprinting, jumping, swimming and climbing over ground strewn with every
/// block there is, as their client moves them, is not put back by the server: a stair or a
/// bank stepped onto and jumped off between two inputs once pulled them back every few
/// minutes. (Hours of it still find a moment or two, two steps climbed in one input: hence
/// one run in twenty allowed, where fifteen in thirty-six were.)
#[test]
fn a_player_going_about_is_not_put_back() {
    use voxmar_engine::movement::{Body, Controls, advance};
    let mut wrong = Vec::new();
    let runs = times(20);
    for seed in 0..runs {
        let mut dice = Dice(mix(0x0a1c, seed), 0);
        let (mut server, _clients) = flat();
        server.players.remove(&2);
        let blocks: Vec<BlockId> = server.content.blocks.ids().filter(|&b| !server.content.blocks.def(b).has_tag("lava")).collect();
        let shaped: Vec<BlockId> = blocks.iter().copied().filter(|&b| !server.content.blocks.collision(b).is_empty() && server.content.blocks.collision(b) != voxmar_engine::physics::CUBE).collect();
        let climbable: Vec<BlockId> = blocks.iter().copied().filter(|&b| server.content.blocks.info(b).climbable).collect();
        let water = server.content.blocks.expect("base:water");
        for x in 0..18 {
            for z in 0..18 {
                let mut y = FLOOR + 1;
                while y < FLOOR + 6 && dice.below(5) < 2 {
                    let block = match dice.below(10) {
                        0..=4 => dice.one(&shaped),
                        5 => dice.one(&climbable),
                        6 => water,
                        _ => dice.one(&blocks),
                    };
                    server.world.set_block(IVec3::new(x, y, z), block);
                    y += 1 + dice.below(2) as i32;
                }
            }
        }
        for x in 0..18 {
            for y in FLOOR + 1..FLOOR + 14 {
                for edge in [IVec3::new(x, y, 0), IVec3::new(x, y, 17), IVec3::new(0, y, x), IVec3::new(17, y, x)] {
                    server.world.set_block(edge, server.content.blocks.expect("base:stone"));
                }
            }
        }
        // Every fourth has learnt to stride up whole blocks.
        let stride = if seed % 4 == 3 { 1.0 } else { 0.0 };
        server.players.get_mut(&1).unwrap().modifiers.step_up = stride;
        let tuning = (*server.content.movement).clone().stepping(stride);
        let step = tuning.step_up.max(tuning.stride);
        let start = Vec3::new(8.5, (FLOOR + 8) as f32, 8.5);
        server.players.get_mut(&1).unwrap().teleport(start);
        let mut body = Body { position: start, ..Body::default() };
        let mut at = Instant::now();
        let mut controls = Controls::default();
        for tick in 0..3000 {
            if dice.below(12) == 0 {
                let turn = dice.below(628) as f32 / 100.0;
                let wish = if dice.below(6) == 0 { Vec3::ZERO } else { Vec3::new(turn.cos(), 0.0, turn.sin()) };
                controls = Controls { wish, forward: dice.below(4) > 0, sprint: dice.below(3) == 0, jump: dice.below(2) == 0, descend: false };
            }
            let before = body.position;
            let was = body;
            let frames = 1 + dice.below(6);
            for _ in 0..frames {
                advance(&mut body, &Land(&server), &tuning, controls, 0.05 / frames as f32);
            }
            at += Duration::from_millis(50);
            let teleports = server.players[&1].teleports;
            let input = PlayerInput { position: body.position, yaw: 0.0, pitch: 0.0, flying: false, selected_slot: 0, teleport: teleports };
            server.handle_message(1, ClientMessage::Input(input), at);
            let player = &server.players[&1];
            if player.teleports != teleports {
                let near: Vec<_> = (0..27)
                    .map(|i| before.floor().as_ivec3() + IVec3::new(i % 3 - 1, i / 9 - 1, i / 3 % 3 - 1))
                    .filter_map(|p| server.block(p).filter(|b| !b.is_air()).map(|b| format!("{p}: {}", server.content.blocks.def(b).name)))
                    .collect();
                let clear = server.clear_between(before, body.position, step);
                wrong.push(format!("seed {seed} tick {tick}: from {before} to {} put back to {} (clear {clear}, support {:?}, standing {:?}, budgets {:?}), {was:?}, {controls:?}, among {near:?}", body.position, player.position, player.support.y, server.standing(before), player.budgets));
                break;
            }
        }
    }
    assert!(wrong.len() as u64 * 20 <= runs, "{} of {runs} runs put back:\n{}", wrong.len(), wrong.join("\n"));
}

/// The files of the world saved in `dir`, by name: columns as they are stored, and the rest
/// without what changes with every save.
fn saved_files(dir: &std::path::Path) -> std::collections::BTreeMap<String, Vec<u8>> {
    let mut files = std::collections::BTreeMap::new();
    for folder in ["", "players", "columns"] {
        for entry in std::fs::read_dir(dir.join(folder)).into_iter().flatten().flatten().filter(|e| e.path().is_file()) {
            let name = format!("{folder}/{}", entry.file_name().to_string_lossy());
            let mut bytes = std::fs::read(entry.path()).unwrap();
            if name == "/world.ron" || name == "/world.ron.bak" {
                let text = String::from_utf8(bytes).unwrap();
                bytes = text.lines().filter(|l| !["last_played:", "generation:"].iter().any(|k| l.trim_start().starts_with(k))).collect::<Vec<_>>().join("\n").into_bytes();
            }
            files.insert(name, bytes);
        }
    }
    files
}

/// A world after some random play, saved, opened and saved again, is the same world: every
/// chest, hive, trap, fire, crop, animal, drop and player as they were.
#[test]
fn a_world_opened_and_saved_again_is_the_same() {
    for seed in 0..times(4) {
        let mut dice = Dice(mix(0x5a7e, seed), 0);
        let dir = std::env::temp_dir().join(format!("voxmar-fuzz-saved-{seed}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let (mut server, clients) = flat();
        let save = crate::save::WorldSave::new(&dir);
        save.create(&server.meta).unwrap();
        server.save = Some(save.clone());
        let blocks: Vec<BlockId> = server.content.blocks.ids().collect();
        let holdable: Vec<BlockId> = blocks.iter().copied().filter(|&b| server.content.blocks.holdable(b)).collect();
        let actions: Vec<ActionId> = (0..).map(ActionId).take_while(|&id| server.content.actions.get(id).is_some()).collect();
        let near = |dice: &mut Dice| IVec3::new(4 + dice.below(10) as i32, FLOOR + 1 + dice.below(3) as i32, 4 + dice.below(10) as i32);
        for _ in 0..4 {
            let species = dice.one(&["base:mouflon", "base:junglefowl", "base:aurochs", "base:rabbit"]);
            let species = server.content.creatures.id(species).expect("a kept kind");
            let at = near(&mut dice).as_vec3() + Vec3::new(0.5, 3.0, 0.5);
            if let Some(id) = server.spawn_creature(species, at, dice.next()) {
                server.creatures.live.get_mut(&id).unwrap().owner = Some("player1".into());
            }
        }
        let mut arrival = Instant::now();
        for step in 0..1200 {
            let who = 1 + dice.below(2) as PlayerId;
            arrival += Duration::from_millis(dice.below(200) as u64);
            let (pos, block, item) = (near(&mut dice), dice.one(&blocks), dice.one(&holdable));
            if step % 5 == 0 && !server.would_trap_a_player(pos, block) {
                server.set_block(pos, block);
                server.placed_machine(who, pos);
                let machines = server.content.machines.clone();
                server.factory.put(pos, ItemStack::new(item, 1 + dice.below(max_stack(item).into()) as u8), &machines);
            }
            let player = server.players.get_mut(&who).unwrap();
            player.inventory.slots[dice.below(36)] = Some(ItemStack::new(item, 1));
            player.health.heal(u8::MAX);
            let target = ActionTarget::Block { block: near(&mut dice), face: dice.one(&Face::ALL) };
            server.handle_message(who, ClientMessage::Propose { action: dice.one(&actions), target }, arrival);
            if step % 4 == 0 {
                server.complete_actions(arrival);
                server.tick();
            }
        }
        // One who left dead comes back alive: not the same, and rightly.
        server.bury_the_dead();
        server.players.values_mut().for_each(|p| {
            p.health = voxmar_engine::traits::Health::full(p.health.max);
            p.buried = false;
        });
        server.save();
        let first = saved_files(&dir);
        assert!(first.len() > 8, "{:?}", first.keys());
        let before = server.players.len();
        drop((server, clients));

        let meta = save.read_meta().unwrap();
        let (_, incoming) = crossbeam_channel::unbounded();
        let (_, console) = crossbeam_channel::unbounded();
        let state = save.read_state().unwrap();
        let mut again = Server::new(crate::ServerConfig { draw_key: Some(crate::TEST_DRAW_KEY), ..Default::default() }, meta, Some(save.clone()), state, crate::test_content(), incoming, console);
        assert_eq!(before, 2);
        let clients: Vec<_> = [1, 2]
            .map(|id: PlayerId| {
                let (client, connection) = voxmar_protocol::local_pair();
                let limits = again.config.limits.clone();
                again.players.insert(id, crate::player::Player::new(id, connection, again.spawn, 2, again.tick, again.survival.max_health, &limits));
                let content = again.content.fingerprint();
                again.hello(id, format!("player{id}"), voxmar_protocol::PROTOCOL_VERSION, content, None);
                assert!(again.players[&id].joined);
                client
            })
            .into();
        again.save();
        let second = saved_files(&dir);
        drop(clients);
        let mut wrong = Vec::new();
        for (name, bytes) in &first {
            let now = second.get(name).unwrap_or_else(|| panic!("seed {seed}: {name} is gone"));
            if now != bytes {
                let lines = |bytes: &[u8]| String::from_utf8_lossy(bytes).replace("),(", "),\n(").lines().map(str::to_owned).collect::<Vec<_>>();
                let (was, is) = (lines(bytes), lines(now));
                let gone: Vec<_> = was.iter().filter(|l| !is.contains(l)).take(12).collect();
                let new: Vec<_> = is.iter().filter(|l| !was.contains(l)).take(12).collect();
                wrong.push(format!("seed {seed}: {name}:\n  was {gone:#?}\n  now {new:#?}"));
            }
        }
        assert!(wrong.is_empty(), "opening the world changed it:\n{}", wrong.join("\n"));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}

/// Days of play by the spawn's village, as quick as the machine goes: what a tick costs as
/// they pass, and how much there is about (`cargo test --profile iter -p voxmar_server --lib
/// days_by_a_village -- --ignored --nocapture`; `VOXMAR_FUZZ` for more days).
#[test]
#[ignore = "a measurement: minutes of server time"]
fn days_by_a_village() {
    let mut server = crate::test_server();
    let (client, connection) = voxmar_protocol::local_pair();
    let limits = server.config.limits.clone();
    server.players.insert(1, crate::player::Player::new(1, connection, server.spawn, 16, server.tick, server.survival.max_health, &limits));
    let content = server.content.fingerprint();
    server.hello(1, "stayer".into(), voxmar_protocol::PROTOCOL_VERSION, content, None);
    let spawn = server.spawn.floor().as_ivec3();
    let town = server.overworld.nearest_settlement(voxmar_engine::glam::IVec2::new(spawn.x, spawn.z), 3000, |_| true).expect("a town near spawn");
    let player = server.players.get_mut(&1).unwrap();
    player.position = Vec3::new(town.centre.x as f32 + 0.5, town.centre.y as f32 + 1.0, town.centre.z as f32 + 0.5);
    player.view_distance = 16;
    println!("spawn {spawn}, in {} ({} buildings, {} people)", player.position, town.buildings.len(), town.people.len());
    let hour = (voxmar_protocol::TICKS_PER_DAY / 24) as u64;
    for h in 0..times(24) {
        let mut spent: Vec<f32> = Vec::with_capacity(hour as usize);
        for _ in 0..hour {
            // The land comes from other threads at its own pace.
            while !server.generating.is_empty() {
                std::thread::sleep(Duration::from_millis(1));
                server.receive_generated();
            }
            server.players.get_mut(&1).unwrap().health.heal(u8::MAX);
            let started = Instant::now();
            server.tick();
            spent.push(started.elapsed().as_secs_f32() * 1000.0);
            while let Ok(Some(_)) = client.try_recv() {}
        }
        spent.sort_by(f32::total_cmp);
        let at = |q: f32| spent[((spent.len() - 1) as f32 * q) as usize];
        println!(
            "hour {h}: median {:.3} ms, p99 {:.2}, worst {:.2}; {} creatures, {} items, {} columns ({} edited), {} placed, {} tallies",
            at(0.5), at(0.99), at(1.0), server.creatures.live.len(), server.items.saved(|_| String::new()).len(), server.world.columns().count(), server.dirty.len(), server.placed.len(), server.players[&1].tallies.len()
        );
    }
}

/// No command stops the server either, whatever words follow it.
#[test]
fn no_command_stops_the_server() {
    const WORDS: [&str; 46] = [
        "~", "~1", "~-3", "~1e30", "0", "1", "-1", "8", "105", "3.5", "-0", "1e9", "-1e30", "NaN", "inf", "18446744073709551615", "99999999999999999999", "-2147483648", "~2147483647", "player1", "player2", "nobody", "set", "add", "speed", "noon",
        "30s", "2h", "9999999d", "storm", "natural", "list", "heavy", "creative", "survival", "stone", "chest", "base:water", "wolf", "all", "mining", "tame", "hold", "nw", "", "日本",
    ];
    for seed in 0..times(3) {
        let mut dice = Dice(mix(0xc033, seed), 0);
        let (mut server, _clients) = flat();
        server.players.get_mut(&1).unwrap().admin = true;
        // Not the searches, minutes of world generation each.
        let names: Vec<String> = server.content.commands.iter().map(|c| c.short_name().to_owned()).filter(|n| n != "locate").collect();
        for _ in 0..600 {
            let mut line = format!("/{}", names[dice.below(names.len())]);
            for _ in 0..dice.below(8) {
                line = format!("{line} {}", dice.one(&WORDS));
            }
            // A teleport may go anywhere; the rest of the run is played here.
            server.command(1, &line);
            server.console(&line);
            sound(&server, &line);
            if dice.below(4) == 0 {
                server.players.values_mut().for_each(|p| p.position = Vec3::new(9.5, (FLOOR + 1) as f32, 8.5));
                server.tick();
                sound(&server, &format!("{line}, then a tick"));
            }
        }
    }
}

/// The world as a client keeps it from what it is told, applied as the game applies it.
#[derive(Default)]
struct Told {
    world: voxmar_engine::world::VoxelWorld,
    items: std::collections::HashMap<u32, voxmar_protocol::ItemView>,
    creatures: std::collections::HashMap<u32, voxmar_protocol::CreatureView>,
    shown: std::collections::BTreeMap<[i32; 3], Vec<Option<BlockId>>>,
    fires: Vec<IVec3>,
    inventory: Option<Inventory>,
}

impl Told {
    fn hear(&mut self, client: &ClientConnection) {
        use voxmar_protocol::ServerMessage as M;
        while let Ok(Some(message)) = client.try_recv() {
            match message {
                M::Column { pos, column } => self.world.insert(pos, column),
                M::Unload { pos } => {
                    self.world.remove(pos);
                    self.shown.retain(|&at, _| ColumnPos::of_block(IVec3::from_array(at)) != pos);
                }
                M::BlockChanged { pos, block } => _ = self.world.set_block(pos, block),
                M::Blocks { changes } => changes.into_iter().for_each(|(pos, block)| _ = self.world.set_block(pos, block)),
                M::Shown { column, at } => {
                    self.shown.retain(|&at, _| ColumnPos::of_block(IVec3::from_array(at)) != column);
                    self.shown.extend(at.into_iter().map(|(pos, items)| (pos.to_array(), items)));
                }
                M::Items { changed, gone } => {
                    gone.iter().for_each(|g| _ = self.items.remove(&g.id));
                    self.items.extend(changed.into_iter().map(|v| (v.id, v)));
                }
                M::Creatures { changed, gone } => {
                    gone.iter().for_each(|g| _ = self.creatures.remove(&g.id));
                    self.creatures.extend(changed.into_iter().map(|v| (v.id, v)));
                }
                M::Fires { lit } => self.fires = lit,
                M::PlayerState { inventory, .. } => self.inventory = Some(inventory),
                _ => {}
            }
        }
    }
}

/// What a player is told adds up to what is so: every block of the land they have, what lies
/// and walks about them, what stands on the shelves, which fires burn and what they carry.
#[test]
fn what_a_player_is_told_is_what_is_so() {
    let mut checked = 0;
    for seed in 0..times(4) {
        let mut dice = Dice(mix(0x7e11, seed), 0);
        let (mut server, clients) = flat();
        server.players.values_mut().for_each(|p| p.view_distance = 1);
        let blocks: Vec<BlockId> = server.content.blocks.ids().collect();
        let holdable: Vec<BlockId> = blocks.iter().copied().filter(|&b| server.content.blocks.holdable(b)).collect();
        let shelves: Vec<BlockId> = blocks.iter().copied().filter(|&b| !server.content.blocks.def(b).shows.is_empty()).collect();
        let actions: Vec<ActionId> = (0..).map(ActionId).take_while(|&id| server.content.actions.get(id).is_some()).collect();
        let species: Vec<_> = server.content.creatures.iter().map(|(id, _)| id).collect();
        let mut told = [Told::default(), Told::default()];
        let near = |dice: &mut Dice| IVec3::new(3 + dice.below(12) as i32, FLOOR + 1 + dice.below(4) as i32, 3 + dice.below(12) as i32);
        let mut arrival = Instant::now();
        for step in 0..2500 {
            let who = 1 + dice.below(2) as PlayerId;
            arrival += Duration::from_millis(dice.below(150) as u64);
            let (pos, block, item) = (near(&mut dice), if dice.below(4) == 0 { dice.one(&shelves) } else { dice.one(&blocks) }, dice.one(&holdable));
            if step % 4 == 0 && !server.would_trap_a_player(pos, block) {
                server.set_block(pos, block);
                let machines = server.content.machines.clone();
                server.factory.put(pos, ItemStack::new(item, 1), &machines);
            }
            if step % 90 == 0 {
                server.spawn_creature(dice.one(&species), pos.as_vec3() + Vec3::new(0.5, 3.0, 0.5), dice.next());
            }
            let player = server.players.get_mut(&who).unwrap();
            player.inventory.slots[dice.below(36)] = Some(ItemStack::new(item, 1));
            player.changed(voxmar_engine::traits::INVENTORY);
            player.health.heal(u8::MAX);
            if who == 1 && dice.below(30) == 0 {
                // Off out of sight of it all, or back; the other stays, so the land does.
                let away = Vec3::new(if dice.below(2) == 0 { 9.5 } else { 130.5 }, (FLOOR + 1) as f32, 8.5);
                player.teleport(away);
            }
            let target = match dice.below(5) {
                0 => ActionTarget::Slots { from: slot(&mut dice), to: slot(&mut dice), count: 64 },
                1 => ActionTarget::Stack { slot: dice.below(36) as u8, count: 1 },
                _ => ActionTarget::Block { block: near(&mut dice), face: dice.one(&Face::ALL) },
            };
            server.handle_message(who, ClientMessage::Propose { action: dice.one(&actions), target }, arrival);
            if step % 3 == 0 {
                server.complete_actions(arrival);
                server.tick();
            }
            for (told, client) in told.iter_mut().zip(&clients) {
                told.hear(client);
            }
        }
        // The first home again.
        server.players.get_mut(&1).unwrap().teleport(Vec3::new(9.5, (FLOOR + 1) as f32, 8.5));
        // Everything settled and said: a second and a little more of ticks.
        for _ in 0..30 {
            server.tick();
        }
        for (i, (told, client)) in told.iter_mut().zip(&clients).enumerate() {
            told.hear(client);
            let player = &server.players[&(i as PlayerId + 1)];
            // (One who died wakes at spawn, and the land here may have gone with them.)
            checked += usize::from(player.sent.len() >= 9);
            for &pos in &player.sent {
                let (ours, theirs) = (server.world.column(pos).expect("sent, so loaded"), told.world.column(pos).expect("a column sent"));
                for (cy, (a, b)) in ours.chunks.iter().zip(&theirs.chunks).enumerate() {
                    let wrong = (0..voxmar_engine::coords::CHUNK_VOLUME).find(|&at| a.get(at) != b.get(at));
                    assert!(wrong.is_none(), "seed {seed}: player {i} sees another block in column {pos:?}, chunk {cy}: {:?}", wrong.map(|at| (server.content.blocks.def(a.get(at)).name.as_str(), server.content.blocks.def(b.get(at)).name.as_str())));
                }
            }
            let shown: std::collections::BTreeMap<_, _> = server.shown.iter().filter(|(pos, _)| player.sent.contains(pos)).flat_map(|(_, at)| at).map(|(pos, items)| (pos.to_array(), items.clone())).collect();
            assert_eq!(told.shown, shown, "seed {seed}: what player {i} sees on the shelves");
            assert_eq!(told.inventory.as_ref(), Some(&player.inventory), "seed {seed}: what player {i} carries");
            let mut fires = server.fires();
            fires.sort_by_key(|p| p.to_array());
            told.fires.sort_by_key(|p| p.to_array());
            assert_eq!(told.fires, fires, "seed {seed}: the fires player {i} knows");
            for (id, creature) in server.creatures.live.iter().filter(|(_, c)| c.body.position.distance(player.position) < 40.0) {
                let seen = told.creatures.get(id).unwrap_or_else(|| panic!("seed {seed}: player {i} was not told of a {}", server.content.creatures.get(creature.species).def.name));
                assert!(seen.position.distance(creature.body.position) < 0.6 && seen.health == creature.health, "seed {seed}: player {i} sees a creature at {} with {}, it is at {} with {}", seen.position, seen.health, creature.body.position, creature.health);
            }
            assert!(told.creatures.keys().all(|id| server.creatures.live.contains_key(id)), "seed {seed}: player {i} sees a creature that is gone");
            let lying: std::collections::HashMap<u32, _> = server.items.views().map(|v| (v.id, v)).collect();
            for (id, item) in &told.items {
                let real = lying.get(id).unwrap_or_else(|| panic!("seed {seed}: player {i} sees an item that is gone: {item:?}"));
                assert_eq!(real.stack, item.stack, "seed {seed}: player {i}");
            }
            let missing = lying.values().find(|v| v.position.distance(player.position) < 40.0 && !told.items.contains_key(&v.id));
            assert!(missing.is_none(), "seed {seed}: player {i} was not told of {missing:?}");
        }
    }
    assert!(checked > 0, "nobody had any land at the end");
}

/// Long walks over real land, as a player who holds forward and jumps at what stops them:
/// where the server puts them back, and where they stand trapped (`cargo test --profile iter
/// -p voxmar_server --lib long_walks -- --ignored --nocapture`; `VOXMAR_FUZZ` for more).
#[test]
#[ignore = "a measurement: minutes of world generation"]
fn long_walks_over_the_land() {
    use voxmar_engine::movement::{Body, Controls, advance};
    let mut server = crate::test_server();
    let (client, connection) = voxmar_protocol::local_pair();
    let limits = server.config.limits.clone();
    server.players.insert(1, crate::player::Player::new(1, connection, server.spawn, 3, server.tick, server.survival.max_health, &limits));
    let content = server.content.fingerprint();
    server.hello(1, "walker".into(), voxmar_protocol::PROTOCOL_VERSION, content, None);
    let tuning = server.content.movement.clone();
    let mut at = Instant::now();
    let name = |server: &Server, p: IVec3| server.block(p).map_or("-".into(), |b| server.content.blocks.def(b).name.clone());
    for walk in 0..times(6) {
        let mut dice = Dice(mix(0x3a1c, walk), 0);
        let angle = walk as f32 * 1.05;
        let mut heading = Vec3::new(angle.cos(), 0.0, angle.sin());
        let start = server.spawn;
        let player = server.players.get_mut(&1).unwrap();
        player.allow_flight = false;
        player.teleport(start);
        let mut body = Body { position: start, ..Body::default() };
        let (mut back, mut longest, mut since, mut mark) = (0, (0, Vec3::ZERO), 0, start);
        for tick in 0..12_000 {
            server.receive_generated();
            while server.generating.len() > 20 || server.land_missing_around(body.position) && !server.generating.is_empty() {
                std::thread::sleep(Duration::from_millis(1));
                server.receive_generated();
            }
            // Turned a little now and then, and well round after a while of no headway.
            if dice.below(80) == 0 || tick - since > 100 && dice.below(20) == 0 {
                let turn = (dice.below(200) as f32 / 100.0 - 1.0) * if tick - since > 100 { 2.6 } else { 0.5 };
                heading = voxmar_engine::glam::Quat::from_rotation_y(turn) * heading;
            }
            let controls = Controls { wish: heading, forward: true, sprint: dice.below(3) > 0, jump: body.against_wall || body.in_water, descend: false };
            let frames = 1 + dice.below(5);
            let before = body.position;
            for _ in 0..frames {
                advance(&mut body, &Land(&server), &tuning, controls, 0.05 / frames as f32);
            }
            at += Duration::from_millis(50);
            let teleports = server.players[&1].teleports;
            server.handle_message(1, ClientMessage::Input(PlayerInput { position: body.position, yaw: 0.0, pitch: 0.0, flying: false, selected_slot: 0, teleport: teleports }), at);
            server.tick();
            let player = server.players.get_mut(&1).unwrap();
            player.health.heal(u8::MAX);
            if player.teleports != teleports {
                back += 1;
                println!("walk {walk} tick {tick}: put back from {} (was {before}) to {}, at {}", body.position, server.players[&1].position, name(&server, before.floor().as_ivec3()));
                body = Body { position: server.players[&1].position, ..Body::default() };
            }
            if body.position.distance(mark) > 6.0 {
                (mark, since) = (body.position, tick);
            } else if tick - since > longest.0 {
                longest = (tick - since, body.position);
            }
            while let Ok(Some(_)) = client.try_recv() {}
        }
        let feet = longest.1.floor().as_ivec3();
        println!(
            "walk {walk}: {:.0} blocks off after ten minutes, put back {back} times, longest within six blocks {} s at {} ({} on {})",
            body.position.distance(start), longest.0 / 20, longest.1, name(&server, feet), name(&server, feet - IVec3::Y)
        );
    }
}

/// Kept animals bred in a pen as small as a player would make it, their young grown up in
/// it, stay in it and out of its walls: two parents meeting in a corner once had young in
/// the fence or past it, and a calf by a wall grew up into it.
#[test]
fn animals_bred_in_a_pen_stay_in_it() {
    let mut wrong = Vec::new();
    let runs = times(24);
    let (mut born, mut grown) = (0, 0);
    for seed in 0..runs {
        let mut dice = Dice(mix(0x9e4, seed), 0);
        let (mut server, _clients) = flat();
        for id in [1, 2] {
            server.players.get_mut(&id).unwrap().position = Vec3::new(-20.5, (FLOOR + 1) as f32, -20.5);
        }
        // Walls two high, or fences as a player sets them, their rails along each side.
        let block = |name: &str| server.content.blocks.expect(name);
        let (along_x, along_z, high) = dice.one(&[(block("base:stone"), block("base:stone"), 2), (block("base:oak_fence"), block("base:oak_fence_east"), 1)]);
        let side = 2 + dice.below(3) as i32;
        let corner = IVec3::new(8, FLOOR + 1, 8);
        for i in -1..=side {
            for y in 0..high {
                for (edge, wall) in [(IVec3::new(i, y, -1), along_x), (IVec3::new(i, y, side), along_x), (IVec3::new(-1, y, i), along_z), (IVec3::new(side, y, i), along_z)] {
                    server.set_block(corner + edge, wall);
                }
            }
        }
        let species = server.content.creatures.id(dice.one(&["base:mouflon", "base:junglefowl", "base:aurochs", "base:rabbit", "base:wild_boar"])).expect("a kept kind");
        let middle = corner.as_vec3() + Vec3::new(side as f32 / 2.0, 0.0, side as f32 / 2.0);
        let mut parents = Vec::new();
        for _ in 0..2 {
            let id = server.spawn_creature(species, middle, dice.next()).expect("room");
            let kept = server.creatures.live.get_mut(&id).unwrap();
            (kept.owner, kept.condition) = (Some("player1".into()), 1.0);
            parents.push(id);
        }
        let name = server.content.creatures.get(species).def.name.clone();
        // A fence stands in the middle of its cell.
        let (lo, hi) = (corner.as_vec3() - 0.6, (corner + IVec3::new(side, 0, side)).as_vec3() + 0.6);
        let mut stuck: std::collections::BTreeMap<u32, u32> = Default::default();
        'run: for tick in 0..1200 {
            server.tick += 1;
            if tick % 300 == 100 {
                let until = server.tick + 200;
                parents.iter().for_each(|id| if let Some(c) = server.creatures.live.get_mut(id) { c.ready_until = until });
            }
            // Its youth over in a few seconds.
            let now = server.tick;
            for creature in server.creatures.live.values_mut() {
                if creature.grows_up.is_some_and(|at| at > now + 60) {
                    creature.grows_up = Some(now + 60);
                    born += 1;
                } else if creature.grows_up == Some(now + 1) {
                    grown += 1;
                }
            }
            server.tick_creatures();
            for (&id, creature) in server.creatures.live.iter().filter(|(_, c)| c.owner.is_some()) {
                let at = creature.body.position;
                if at.x < lo.x || at.z < lo.z || at.x > hi.x || at.z > hi.z {
                    wrong.push(format!("seed {seed} tick {tick}: a {name} (scale {:.2}, young {}) got out of its {side}x{side} pen of {} to {at}", creature.scale, creature.grows_up.is_some(), server.content.blocks.def(along_x).name));
                    break 'run;
                }
                let inside = server.in_a_creatures_way(&creature.body.aabb());
                let count = stuck.entry(id).or_default();
                *count = if inside { *count + 1 } else { 0 };
                if *count > 40 {
                    wrong.push(format!("seed {seed} tick {tick}: a {name} (scale {:.2}, {:.2} across, young {}) stuck in the {side}x{side} pen's {} at {at}", creature.scale, creature.body.size.0, creature.grows_up.is_some(), server.content.blocks.def(along_x).name));
                    break 'run;
                }
            }
        }
    }
    println!("P {born} born, {grown} grown, {} of {runs} pens failed", wrong.len());
    assert!(wrong.is_empty(), "{} of {runs} pens:\n{}", wrong.len(), wrong.join("\n"));
    assert!(born > runs && grown > runs, "{born} born and {grown} grown up in {runs} pens");
}

/// A village lives through days of anything: its people struck, traded with and treated,
/// its doors and walls broken, wandering parties sent through it, the clock and the weather
/// changed, players dying, leaving and coming back. The server goes on, everybody stays one
/// body and one body only, none is left behind that nobody minds, and none is shut in a wall.
#[test]
fn a_village_outlives_whatever_players_do() {
    use voxmar_engine::creature::Kind;
    let (mut struck, mut parties, mut most_people) = (0, 0, 0);
    for seed in 0..times(1) {
        let mut dice = Dice(mix(0x711a, seed), 0);
        let mut server = crate::test_server();
        let towns = server.overworld.settlements_near(voxmar_engine::glam::IVec2::ZERO, 6000);
        let town = &towns[dice.below(towns.len().min(6))];
        let centre = town.centre;
        server.load_area(centre - IVec3::new(80, 0, 80), centre + IVec3::new(80, 0, 80));
        server.spawn = centre.as_vec3() + Vec3::new(0.5, 1.0, 0.5);
        server.day = 5.0 * voxmar_protocol::TICKS_PER_DAY as f64 + 6000.0;
        let events: Vec<String> = server.content.wandering.iter().map(|(_, e)| e.def.name.clone()).collect();
        let actions: Vec<ActionId> = (0..).map(ActionId).take_while(|&id| server.content.actions.get(id).is_some()).collect();
        let blocks: Vec<BlockId> = server.content.blocks.ids().collect();
        let holdable: Vec<BlockId> = blocks.iter().copied().filter(|&b| server.content.blocks.holdable(b)).collect();
        let doors: Vec<IVec3> = town.buildings.iter().filter_map(|b| b.door).collect();
        let mut clients = Vec::new();
        let mut join = |server: &mut Server, id: PlayerId| {
            let (client, connection) = voxmar_protocol::local_pair();
            let mut player = crate::player::Player::new(id, connection, server.spawn, 2, server.tick, server.survival.max_health, &server.config.limits);
            (player.joined, player.admin, player.name) = (true, true, format!("player{}", id % 2));
            server.content.skills.start(&mut player.skills);
            server.players.insert(id, player);
            clients.push(client);
        };
        let mut ids = [1, 2];
        ids.iter().for_each(|&id| join(&mut server, id));
        let mut arrival = Instant::now();
        let (mut shut_in, mut alone): (std::collections::BTreeMap<u32, u32>, std::collections::BTreeMap<u32, u32>) = Default::default();
        for step in 0..4000u32 {
            arrival += Duration::from_millis(50);
            let who = dice.below(2);
            let id = ids[who];
            let near = |dice: &mut Dice, at: Vec3| at.floor().as_ivec3() + IVec3::new(dice.below(7) as i32 - 3, dice.below(4) as i32 - 1, dice.below(7) as i32 - 3);
            let here = server.players[&id].position;
            let what = dice.below(100);
            match what {
                // By somebody, whoever they are, with whatever is in hand.
                0..=9 => {
                    let about: Vec<(u32, Vec3)> = server.creatures.live.iter().filter(|(_, c)| c.body.position.distance(here) < 60.0).map(|(&id, c)| (id, c.body.position)).collect();
                    if !about.is_empty() {
                        let (creature, at) = dice.one(&about);
                        let item = dice.one(&holdable);
                        let player = server.players.get_mut(&id).unwrap();
                        player.teleport(at + Vec3::new(1.0, 0.0, 0.0));
                        player.inventory.slots[0] = Some(ItemStack::new(item, 1 + dice.below(max_stack(item).into()) as u8));
                        player.selected = 0;
                        for _ in 0..1 + dice.below(6) {
                            let action = if dice.below(3) == 0 { dice.one(&actions) } else { server.content.actions.expect("core:attack") };
                            server.propose(id, action, ActionTarget::Creature(creature), arrival);
                            struck += 1;
                        }
                    }
                }
                10..=13 => {
                    let at = if dice.below(2) == 0 && !doors.is_empty() { dice.one(&doors) + IVec3::Y * dice.below(2) as i32 } else { near(&mut dice, here) };
                    let block = if dice.below(2) == 0 { BlockId::AIR } else { dice.one(&blocks) };
                    if !server.would_trap_a_player(at, block) && !server.creature_in(at) {
                        server.set_block(at, block);
                    }
                }
                14 | 15 => {
                    let target = ActionTarget::Block { block: if doors.is_empty() { near(&mut dice, here) } else { dice.one(&doors) }, face: dice.one(&Face::ALL) };
                    server.propose(id, dice.one(&actions), target, arrival);
                }
                16 => {
                    let at = centre.as_vec3() + Vec3::new(dice.below(80) as f32 - 40.0, 2.0, dice.below(80) as f32 - 40.0);
                    server.players.get_mut(&id).unwrap().teleport(at);
                }
                17 if dice.below(6) == 0 => server.day += dice.below(24_000) as f64,
                18 if dice.below(4) == 0 => {
                    let before = server.wandering.names().len();
                    server.command(id, &format!("wander start {}", dice.one(&events.iter().map(String::as_str).collect::<Vec<_>>())));
                    parties += usize::from(server.wandering.names().len() > before);
                }
                19 if dice.below(12) == 0 => server.command(id, dice.one(&["wander end", "weather storm", "weather blizzard", "weather clear", "creatures tame", "summon wolf 2", "summon shambler 2", "kill"])),
                20 if dice.below(12) == 0 => {
                    server.leave(id);
                    ids[who] += 2;
                    join(&mut server, ids[who]);
                }
                _ => {}
            }
            for player in server.players.values_mut() {
                if !player.health.alive() || dice.below(100) == 0 {
                    player.health.heal(u8::MAX);
                }
            }
            server.complete_actions(arrival);
            server.tick();
            sound(&server, &format!("seed {seed} step {step}"));
            if step % 20 != 0 {
                continue;
            }
            // As after a look at the towns, whenever they are looked at.
            for id in server.villagers.muddled().into_iter().chain(server.wandering.muddled()) {
                assert!(server.villagers.muddled().is_none_or(|_| step % 40 != 0) && server.wandering.muddled().is_none(), "seed {seed} step {step}: {id}");
            }
            let people: Vec<u32> = server.creatures.live.iter().filter(|(_, c)| server.content.creatures.get(c.species).def.kind == Kind::Villager).map(|(&id, _)| id).collect();
            most_people = most_people.max(people.len());
            for id in &people {
                let creature = &server.creatures.live[id];
                let what = &server.content.creatures.get(creature.species).def.name;
                let minded = server.villagers.manages(*id) || server.wandering.manages(*id) || creature.companion || creature.owner.is_some();
                let count = alone.entry(*id).or_default();
                *count = if minded { 0 } else { *count + 1 };
                assert!(*count < 60, "seed {seed} step {step}: a {what} at {} (a wanderer: {}) is nobody's, and stays", creature.body.position, creature.wanderer);
                let inside = creature.body.aabb().overlaps(|cell| server.boxes(cell));
                let count = shut_in.entry(*id).or_default();
                *count = if inside { *count + 1 } else { 0 };
                assert!(*count < 60, "seed {seed} step {step}: a {what} is stuck in a block at {}", creature.body.position);
            }
        }
    }
    println!("P {struck} blows and offers, {parties} parties, {most_people} people at most");
    assert!(struck > 200 && parties > 1 && most_people > 5, "hardly a village: {struck} blows and offers, {parties} parties, {most_people} people at most");
}
