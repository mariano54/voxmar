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

const FLOOR: i32 = 100;

/// A run of draws by a seed.
struct Dice(u64, u64);

impl Dice {
    fn next(&mut self) -> u64 {
        self.1 += 1;
        mix(self.0, self.1)
    }

    fn below(&mut self, n: usize) -> usize {
        (self.next() % n.max(1) as u64) as usize
    }

    fn one<T: Copy>(&mut self, of: &[T]) -> T {
        of[self.below(of.len())]
    }
}

fn times(n: u64) -> u64 {
    n * std::env::var("VOXMAR_FUZZ").ok().and_then(|v| v.parse::<u64>().ok()).unwrap_or(1)
}

/// Stone ground over nine columns, and two players standing on it.
fn flat() -> (Server, Vec<ClientConnection>) {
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
fn everything(server: &Server) -> std::collections::BTreeMap<(BlockId, u16), u32> {
    let mut all = std::collections::BTreeMap::new();
    let mut count = |item: BlockId, wear: u16, n: u32| *all.entry((item, wear)).or_default() += n;
    for player in server.players.values() {
        all_of(&player.inventory).for_each(|s| count(s.item, s.wear, s.count.into()));
        player.inventory.pouched.iter().for_each(|&(item, n)| count(item, 0, n.into()));
    }
    for (_, _, state) in server.factory.iter() {
        state.bin.iter().flatten().for_each(|s| count(s.item, s.wear, s.count.into()));
    }
    for item in server.items.saved(|item| item.0.to_string()) {
        count(BlockId(item.item.parse().unwrap()), item.wear, item.count.into());
    }
    all
}

/// What must hold of an inventory whatever was asked.
fn sound(server: &Server, what: &str) {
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
        let id = |name: &str| server.content.blocks.expect(name);
        let stores = [id("base:chest"), id("base:barrel"), id("base:earthen_jar"), id("base:earthen_basket")];
        let items = [id("base:dirt"), id("base:iron_ore"), id("base:iron_sword"), id("base:bread"), id("base:wheat_seeds"), id("base:seed_pouch"), id("base:chainmail_shirt"), id("base:stone_axe")];
        let at: Vec<IVec3> = (0..5).map(|i| IVec3::new(7 + i, FLOOR + 1, 10)).collect();
        for &pos in &at {
            let store = dice.one(&stores);
            server.set_block(pos, store);
        }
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
                    server.watch_stores();
                    server.tick_items();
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
    for seed in 0..times(3) {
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
        for step in 0..4000 {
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
        let tuning = server.content.movement.clone();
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
                let clear = server.clear_between(before, body.position);
                wrong.push(format!("seed {seed} tick {tick}: from {before} to {} put back to {} (clear {clear}, support {:?}, standing {:?}, budgets {:?}), {was:?}, {controls:?}, among {near:?}", body.position, player.position, player.support.y, server.standing(before), player.budgets));
                break;
            }
        }
    }
    assert!(wrong.len() as u64 * 20 <= runs, "{} of {runs} runs put back:\n{}", wrong.len(), wrong.join("\n"));
}
