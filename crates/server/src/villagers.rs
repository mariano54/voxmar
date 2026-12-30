//! The people of settlements (`people` in settlements.ron, planned by worldgen's
//! `settlements::people`), alive near players.
//!
//! A settlement comes to life when a player comes within `active` blocks of it (every
//! number here is `people.live` in settlements.ron): at most `per_settlement` residents
//! within `nearby` of a player appear where their day has them now (asleep at home at
//! night, at work by day), as a creature of
//! their species (`creatures_villagers.ron`, kind `Villager`) with the looks their seed
//! gives, the same each visit. When every player is `release` blocks away they go again,
//! and come back where their day has them by then.
//!
//! Each person's routine sends them from place to place through the day (`place_at`);
//! the server finds their way there through the settlement's lanes, doors and yards
//! (`way`, an A* over the cells a body can stand in) and hands the brain the next turn of
//! it as an errand, which the `Routine` behaviour walks. At a place where people stay a
//! while (the square, a field, the yard) they move to another spot of it now and then.
//!
//! Someone killed is gone until a newcomer takes their place `newcomer` days later, with
//! looks of their own, a settlement taking `newcomers_per_day` at most. Who died is kept
//! apart from the settlements near players and saved with the world (`villagers.ron`), so
//! leaving, walking far or a restart brings no one back sooner. A villager struck by a
//! player calls the guards near: they fight the one who did it (`Defend`), and one that
//! comes no nearer them for `give_up` seconds (they stand where it cannot go) breaks off,
//! goes home a while, teaching that player nothing during the cooldown. It heals only
//! after a further `give_up` seconds without being struck.
//!
//! They react to what is about them (`people.react`): a player who comes near is greeted
//! (they stop, turn to them and hum, then go on with their day), a monster or a hunter
//! near sends them home crying out a while (guards stand), one struck cries out, rain
//! sends them in from the square, the yards and the fields, neighbours who meet stop
//! a while to talk, and they sigh content as they reach their bed. What they say is a
//! bark (`Server::bark`).

use std::collections::BTreeMap;

use rustc_hash::FxHashMap;
use voxmar_engine::block::BlockId;
use voxmar_engine::coords::ColumnPos;
use voxmar_engine::creature::brain::{Errand, Pose};
use voxmar_engine::creature::{Bark, Behaviour, CreatureId, Kind, mix, unit_from};
use voxmar_engine::genes;
use voxmar_engine::glam::{IVec2, IVec3, Vec2, Vec3, Vec3Swizzles};
use voxmar_protocol::{CreatureGone, TICKS_PER_DAY, TICKS_PER_SECOND};
use voxmar_worldgen::people::{LiveDef, Place, ReactDef, is, place_at};
use voxmar_worldgen::{BuildingKind, SettlementInfo, SettlementLevers};

use crate::Server;
use crate::save::SavedDead;

/// `seconds` in server ticks, at least one.
fn ticks(seconds: f32) -> u64 {
    ((seconds * TICKS_PER_SECOND as f32).round() as u64).max(1)
}

/// Every settlement near players, who of their people is alive as which creature, and who
/// of anyone's died.
#[derive(Default)]
pub struct Villagers {
    callings: Callings,
    towns: BTreeMap<u64, Town>,
    by_creature: FxHashMap<u32, (u64, usize)>,
    /// Cells searched for ways this tick, so a whole village waking at once spreads its
    /// ways over ticks.
    searched: u32,
    /// Ways not found, by settlement, from where and to where, and the tick they may be
    /// searched for again: the same search from the same cell finds the same nothing, and
    /// one from anywhere else (another person, or this one moved on) still looks.
    failed: FxHashMap<(u64, IVec3, IVec3), u64>,
    /// Who died, by settlement and resident: kept whether or not the settlement is near
    /// anyone, and saved with the world.
    dead: BTreeMap<(u64, usize), Dead>,
    /// A short-lived guard cooldown outlives a forgotten town, so leaving/rejoining
    /// cannot reset a safe-spot fight. Entries expire on the server's clock.
    recovering: BTreeMap<(u64, usize), Recovery>,
    /// Who last talked to whom (player, creature), when, and when they last said what they
    /// trade (`townsfolk`): clicked at again and again, they do not say it all again.
    pub(crate) talked: FxHashMap<(u32, u32), (u64, u64)>,
    /// Who barked what to which player, until the tick they may again
    /// (`Barking::every`, `Server::bark`).
    pub(crate) barked: FxHashMap<(u32, u32, Bark), u64>,
    /// Villagers (not guards) a player killed since the guards were last called: by
    /// settlement, where they fell and who killed them (`call_guards`).
    slain: Vec<(u64, Vec3, u32)>,
}

/// What the peoples' data (`people.ron`, `cultures.ron`) says that their days go by: the
/// blocks each calling works at, first choices first, and the peoples by number.
#[derive(Default)]
pub(crate) struct Callings {
    stations: FxHashMap<CreatureId, Vec<Vec<BlockId>>>,
    folk: FxHashMap<String, u8>,
}

impl Callings {
    pub(crate) fn of(content: &voxmar_engine::content::Content) -> Self {
        use voxmar_engine::creature::people::People;
        let people = match People::load(&content.files) {
            Ok(people) => people,
            Err(why) => {
                tracing::warn!("settlement people have no stations nor dress of their own: {why}");
                return Self::default();
            }
        };
        let blocks = &content.blocks;
        let named = |want: &String| {
            let is = move |id: &BlockId| {
                let def = blocks.def(*id);
                def.has_tag(want) || def.name.rsplit(':').next().is_some_and(|name| name == want)
            };
            blocks.ids().filter(is).collect::<Vec<_>>()
        };
        let stations = content
            .creatures
            .iter()
            .filter_map(|(id, species)| {
                let kind = people.kinds.get(species.def.body.person.as_deref()?)?;
                let works: Vec<Vec<BlockId>> = kind.works.iter().map(|w| w.at.iter().flat_map(&named).collect::<Vec<_>>()).filter(|w: &Vec<_>| !w.is_empty()).collect();
                (!works.is_empty()).then_some((id, works))
            })
            .collect();
        let folk = people.folk.iter().map(|(name, _)| (name.clone(), people.folk_number(name))).collect();
        Self { stations, folk }
    }
}

/// How much faster than they walk they go home from a threat, and in out of the rain.
const FLIGHT: f32 = 2.6;
const HURRY: f32 = 1.5;
/// The share of their time sat at their own table they are at a meal.
const MEALS: f32 = 0.4;
/// The share of their time at work they are at their station, if there is one.
const AT_STATION: f32 = 0.85;
/// How often one on the square stays where they are when a spell there is over.
const STAY_PUT: f32 = 0.7;
/// The share of those on the square who stand in one of its rounds of talk.
const GATHER: f32 = 0.8;
/// Seconds they take to hand over what was traded for.
const HANDS_OVER: f32 = 2.6;

/// One of a settlement's people who died.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Dead {
    /// Newcomers who have taken their place, each with looks of their own.
    generation: u64,
    /// The day (in days since the world began) the next newcomer comes.
    away_until: f64,
}

#[derive(Clone)]
struct Recovery {
    calm_until: u64,
    calm_players: BTreeMap<String, u64>,
    heal_after: Option<u64>,
    health: Option<u16>,
}

impl Villagers {
    /// The settlement one of its people belongs to.
    pub(crate) fn town_of(&self, id: u32) -> Option<u64> {
        self.by_creature.get(&id).map(|&(town, _)| town)
    }

    fn remember_town(&mut self, info: SettlementInfo, margin: i32) {
        let mut town = Town::new(info, margin);
        for (i, person) in town.people.iter_mut().enumerate() {
            if let Some(r) = self.recovering.get(&(town.info.id, i)) {
                person.calm_until = r.calm_until;
                person.calm_players = r.calm_players.clone();
                person.heal_after = r.heal_after;
                person.health = r.health;
            }
        }
        self.towns.insert(town.info.id, town);
    }

    /// From who died, as saved.
    pub(crate) fn restore(saved: Vec<SavedDead>, callings: Callings) -> Self {
        let dead = saved.into_iter().map(|d| ((d.town, d.person), Dead { generation: d.generation, away_until: d.away_until })).collect();
        Self { dead, callings, ..Self::default() }
    }

    /// Who died, to save. One entry a person ever killed (their newcomers' looks hang on
    /// how many came), so it grows with the people of the places players fight in, not
    /// with every death.
    pub(crate) fn saved(&self) -> Vec<SavedDead> {
        self.dead.iter().map(|(&(town, person), d)| SavedDead { town, person, generation: d.generation, away_until: d.away_until }).collect()
    }

    fn generation(&self, town: u64, i: usize) -> u64 {
        self.dead.get(&(town, i)).map_or(0, |d| d.generation)
    }

    /// Whether a settlement's centre is within `reach` blocks of `at` (settlements that are
    /// loaded: those near a player).
    pub(crate) fn town_within(&self, at: Vec3, reach: f32) -> bool {
        self.towns.values().any(|t| Vec2::new(t.info.centre.x as f32 - at.x, t.info.centre.z as f32 - at.z).length() < reach)
    }

    /// Whether creature `id` is someone's, kept here rather than by the land.
    pub(crate) fn manages(&self, id: u32) -> bool {
        self.by_creature.contains_key(&id)
    }

    /// Creature `id` is kept here, as if one of its own (a test's).
    #[cfg(test)]
    pub(crate) fn keep_for_test(&mut self, id: u32) {
        self.by_creature.insert(id, (0, 0));
    }

    /// Where creature `id`'s routine sends it now, if it is someone's; a guard after
    /// someone goes straight at them within `handoff` blocks.
    pub(crate) fn errand(&self, id: u32, handoff: f32) -> Option<Errand> {
        let &(town, i) = self.by_creature.get(&id)?;
        let trip = self.towns.get(&town)?.people[i].trip.as_ref()?;
        let to = *trip.path.get(trip.step)?;
        let last = trip.step + 1 >= trip.path.len();
        Some(Errand { to: to.as_vec3() + Vec3::new(0.5, 0.0, 0.5), last, pose: trip.pose, face: trip.face, chase: trip.pursuit.map(|_| handoff), pace: trip.pace, steady: false })
    }
}

struct Town {
    info: SettlementInfo,
    levers: SettlementLevers,
    /// The blocks its buildings stand on, grown by a margin: where ways are searched.
    min: IVec2,
    max: IVec2,
    people: Vec<Person>,
    alive: bool,
    /// Rain heavy enough to send people in falls on its square (looked at every
    /// `scan_every`).
    raining: bool,
}

#[derive(Default)]
struct Person {
    species: Option<CreatureId>,
    creature: Option<u32>,
    /// What a greeting or a talk took them from where they stood: what they were at, when they
    /// would leave it, and what they faced.
    left_off: Option<(Pose, Option<u64>, Option<Vec3>)>,
    /// Handing a player what they traded for: where the player's eyes were, till when.
    trading: Option<(Vec3, u64)>,
    trip: Option<Trip>,
    /// A guard's quarry: the player, the nearest it has come to them, and when.
    quarry: Option<(u32, f32, u64)>,
    /// A guard that broke off a chase stays home, heeding no call, until this tick.
    calm_until: u64,
    /// Each quarry keeps its own expiry by `player_key`; alternating players cannot
    /// replace another's cooldown.
    calm_players: BTreeMap<String, u64>,
    /// Recovery is postponed by every blow while the guard walks home.
    heal_after: Option<u64>,
    /// Injuries survive releasing the body until its quiet recovery time.
    health: Option<u16>,
    /// Spots looked for in a row and none found: each miss draws its next pick otherwise.
    misses: u64,
    /// Greeting a player, until a tick.
    greeting: Option<(u32, u64)>,
    /// Each player greeted, by `player_key`, is greeted again no sooner than this tick.
    greet_after: BTreeMap<String, u64>,
    /// Frightened home by a monster or a hunter until this tick.
    afraid_until: u64,
    /// Struck, they cry out again no sooner than this tick.
    alarm_after: u64,
    /// The tick they last sighed content reaching their bed: once a night, however a
    /// night's sleep runs past midnight (its trip planned again on the new day).
    sighed: Option<u64>,
    /// Talking with a neighbour (their creature) until a tick.
    chat: Option<(u32, u64)>,
    /// They stop to talk with a neighbour again no sooner than this tick.
    chat_after: u64,
    /// Each player found in their home at night, by `player_key`, is told to leave again
    /// no sooner than this tick.
    shooed: BTreeMap<String, u64>,
    /// Come to stand by a player holding out food they like (`coax`), and the cell their
    /// way there was found to.
    coaxed: Option<u32>,
    coax_to: Option<IVec3>,
    /// Given a treat, they want another no sooner than this tick.
    treated_after: u64,
    /// Each player seen breaking their things, by `player_key`, is told off again no
    /// sooner than this tick.
    scolded: BTreeMap<String, u64>,
}

/// What came of looking for a way.
enum Way {
    Found(Vec<IVec3>),
    /// None within the search, or none found there lately.
    Unreached,
    /// This tick's search is spent: look again next time.
    Later,
}

impl Person {
    /// A greeting or a talk over: back to what it took them from, or off to their next spot.
    fn go_back(&mut self, tick: u64) {
        let Some(trip) = self.trip.as_mut() else { return };
        (trip.pose, trip.next_spot, trip.face) = self.left_off.take().unwrap_or((trip.pose, Some(tick), None));
    }
}

/// Where someone is going and the way there.
#[derive(Clone)]
struct Trip {
    place: Place,
    slot: usize,
    day: u64,
    /// The cells the way turns at, the last where they are going.
    path: Vec<IVec3>,
    step: usize,
    pose: Pose,
    /// How fast they go there, as a share of their walk.
    pace: f32,
    face: Option<Vec3>,
    /// Tick to move to another spot of the place, for places one stays at a while.
    next_spot: Option<u64>,
    /// Patrols: which gate is next.
    leg: usize,
    /// The nearest the body has come to the next turn, and when.
    best: (f32, u64),
    /// Tick after which to find the way again when none was found.
    retry: u64,
    /// The player an angry guard is going after, by the way found to them.
    pursuit: Option<u32>,
}

impl Trip {
    /// Whether one at `at` has come where the trip leads.
    fn there(&self, at: Vec3) -> bool {
        self.step + 1 >= self.path.len() && self.path.last().is_some_and(|c| (c.as_vec3() + Vec3::new(0.5, 0.0, 0.5)).with_y(at.y).distance(at) < 1.0)
    }
}

impl Town {
    fn new(info: SettlementInfo, margin: i32) -> Self {
        let (mut min, mut max) = (IVec2::splat(i32::MAX), IVec2::splat(i32::MIN));
        for b in &info.buildings {
            min = min.min(b.min);
            max = max.max(b.max);
        }
        for g in &info.gates {
            min = min.min(*g);
            max = max.max(*g);
        }
        let centre = IVec2::new(info.centre.x, info.centre.z);
        let (min, max) = (min.min(centre) - margin, max.max(centre) + margin);
        let people = info.people.iter().map(|_| Person::default()).collect();
        Self { levers: info.levers, info, min, max, people, alive: false, raining: false }
    }

    /// Blocks from `at` to the nearest of its ground.
    fn distance(&self, at: Vec3) -> f32 {
        let p = Vec2::new(at.x, at.z);
        let clamped = p.clamp(self.min.as_vec2(), self.max.as_vec2());
        p.distance(clamped)
    }

    /// Whether it has anywhere for `place`; `shrine` names the building Shrine is.
    fn has(&self, place: Place, shrine: &str) -> bool {
        let b = &self.info.buildings;
        match place {
            Place::Inn => b.iter().any(|b| b.kind == BuildingKind::Inn),
            Place::Shrine => b.iter().any(|b| is(b, shrine)),
            Place::Well => b.iter().any(|b| b.kind == BuildingKind::Well),
            Place::Gate | Place::Patrol => !self.info.gates.is_empty(),
            Place::Neighbour => b.iter().filter(|b| b.kind == BuildingKind::House && b.door.is_some()).count() > 1,
            Place::Wander => self.info.lanes.iter().any(|l| !l.is_empty()),
            _ => true,
        }
    }

    /// Outdoor errands use the ground around these features, never their walls or pool.
    fn outdoor_column(&self, at: IVec3) -> bool {
        !self.info.buildings.iter().any(|b| {
            matches!(b.kind, BuildingKind::Well | BuildingKind::Centrepiece | BuildingKind::Shrine)
                && at.x >= b.min.x && at.x <= b.max.x && at.z >= b.min.y && at.z <= b.max.y
        })
    }

    /// Whether `cell` stands up on a building, over its ground floor: on its walls, its
    /// roof or a counter, where no way up or down may go.
    fn up_on_a_building(&self, cell: IVec3) -> bool {
        self.info.buildings.iter().any(|b| cell.y > b.floor + 1 && cell.x >= b.min.x && cell.x <= b.max.x && cell.z >= b.min.y && cell.z <= b.max.y)
    }
}

/// Days since the world began, from the server's clock.
fn days(day: f64) -> f64 {
    day / TICKS_PER_DAY as f64
}

/// What person `seed` draws the spot for a trip by: the day, the place's slot, the trip's
/// leg there and the tries in a row that found none, never the tick it sets out on.
fn spot_pick(seed: u64, day: u64, slot: usize, leg: usize, misses: u64) -> u64 {
    mix(mix(mix(seed, day), (slot as u64) << 32 | leg as u64), misses)
}

impl Server {
    /// How settlements' people are kept alive (`people.live`).
    fn live(&self) -> LiveDef {
        self.overworld.settlement_people().live
    }

    /// Brings settlements near players to life and lets them go, notes who died, and
    /// moves everyone along their day.
    pub(crate) fn tick_villagers(&mut self) {
        let _span = tracing::info_span!("villagers").entered();
        self.villagers.searched = 0;
        let live = self.live();
        let tick = self.tick;
        if tick.is_multiple_of(ticks(live.scan_every)) {
            self.villagers.failed.retain(|_, until| *until > tick);
            self.scan_towns(&live);
            self.look_at_the_sky();
        }
        let ids: Vec<(u32, u64, usize)> = self.villagers.by_creature.iter().map(|(&id, &(t, i))| (id, t, i)).collect();
        for (id, town, i) in ids {
            if (tick + id as u64).is_multiple_of(ticks(live.errand_every)) {
                self.follow_day(id, town, i, &live);
            }
        }
        if tick.is_multiple_of(ticks(live.call_every)) {
            self.call_guards(&live);
        }
    }

    /// Whether rain heavy enough to send people in falls on each living settlement's square.
    fn look_at_the_sky(&mut self) {
        let rain = self.overworld.settlement_people().react.rain;
        let (tick, day) = (self.tick, self.day);
        for town in self.villagers.towns.values_mut().filter(|t| t.alive) {
            let at = Vec2::new(town.info.centre.x as f32 + 0.5, town.info.centre.z as f32 + 0.5);
            town.raining = self.weather.local(&mut self.temperature, at, tick, day).weather.precipitation >= rain;
        }
    }

    /// Notes the death of creature `id`, if it was someone's, as it dies: `slain`, by a
    /// player at a place, calls the guards as a blow that wounds does.
    pub(crate) fn villager_died(&mut self, id: u32, slain: Option<(u32, Vec3)>) {
        if let Some(&(town, i)) = self.villagers.by_creature.get(&id) {
            self.note_death(town, i, days(self.day));
            if let Some((player, at)) = slain.filter(|_| !self.villagers.towns[&town].info.people[i].guard) {
                self.villagers.slain.push((town, at, player));
            }
        }
    }

    /// Notes who of every settlement near players died, for the save.
    pub(crate) fn note_all_deaths(&mut self) {
        let today = days(self.day);
        let ids: Vec<u64> = self.villagers.towns.keys().copied().collect();
        for id in ids {
            self.note_deaths(id, today);
        }
    }

    fn scan_towns(&mut self, live: &LiveDef) {
        let players: Vec<Vec3> = self.players.values().filter(|p| p.joined).map(|p| p.position).collect();
        for town in self.villagers.towns.values_mut() {
            for person in &mut town.people {
                person.calm_players.retain(|_, until| *until > self.tick);
            }
        }
        for recovery in self.villagers.recovering.values_mut() {
            recovery.calm_players.retain(|_, until| *until > self.tick);
        }
        self.villagers.recovering.retain(|_, r| r.calm_until > self.tick || r.heal_after.is_some_and(|due| due > self.tick));
        // Settlements coming into reach.
        for at in &players {
            for info in self.overworld.settlements_near(IVec2::new(at.x as i32, at.z as i32), live.active as i32 + live.scan_pad) {
                if !self.villagers.towns.contains_key(&info.id) {
                    self.villagers.remember_town(info, live.margin);
                }
            }
        }
        let today = days(self.day);
        let ids: Vec<u64> = self.villagers.towns.keys().copied().collect();
        for id in ids {
            // Who died since the last look, before anyone is let go: a death is kept
            // whether or not the players are still about.
            self.note_deaths(id, today);
            let town = &self.villagers.towns[&id];
            let nearest = players.iter().map(|&p| town.distance(p)).fold(f32::MAX, f32::min);
            // Let go of altogether (who died there is kept apart).
            if nearest > live.forget {
                self.release_town(id);
                self.villagers.towns.remove(&id);
                continue;
            }
            let alive = if town.alive { nearest < live.release } else { nearest < live.active };
            if !alive {
                if town.alive {
                    self.release_town(id);
                }
                continue;
            }
            self.villagers.towns.get_mut(&id).expect("listed").alive = true;
            let nearby = self.nearby(id, &players, live);
            for i in 0..self.villagers.towns[&id].people.len() {
                if nearby.contains(&i) {
                    self.bring_out(id, i);
                } else {
                    self.release_person(id, i);
                }
            }
        }
    }

    /// Who of settlement `id`'s people live, near `players`: only nearby residents, closest
    /// first, with an independent town cap.
    fn nearby(&self, id: u64, players: &[Vec3], live: &LiveDef) -> Vec<usize> {
        let t = &self.villagers.towns[&id];
        let mut nearby: Vec<(usize, f32)> = (0..t.people.len()).filter_map(|i| {
            let at = match t.people[i].creature.and_then(|c| self.creatures.live.get(&c)) {
                Some(c) => c.body.position,
                None => self.spot_for(id, i, mix(t.info.people[i].seed, self.villagers.generation(id, i)))?.0.as_vec3(),
            };
            let distance = players.iter().map(|p| p.with_y(0.0).distance(at.with_y(0.0))).fold(f32::MAX, f32::min);
            (distance <= live.nearby).then_some((i, distance))
        }).collect();
        nearby.sort_by(|a, b| a.1.total_cmp(&b.1).then(a.0.cmp(&b.0)));
        nearby.truncate(live.per_settlement);
        nearby.into_iter().map(|(i, _)| i).collect()
    }

    /// Of the people of every living settlement near players, how many are out and how
    /// many are due out (those who live and are not dead, where the land under them is
    /// held), and which of those out a player at `at` is told of (`/creatures people`, for a
    /// test to wait on rather than guess).
    pub(crate) fn people_out(&self, at: Vec3) -> (usize, usize, Vec<u32>) {
        let live = self.live();
        let players: Vec<Vec3> = self.players.values().filter(|p| p.joined).map(|p| p.position).collect();
        let today = days(self.day);
        let (mut out, mut due, mut seen) = (0, 0, Vec::new());
        for (&id, town) in self.villagers.towns.iter().filter(|(_, t)| t.alive) {
            for i in self.nearby(id, &players, &live) {
                if self.villagers.dead.get(&(id, i)).is_some_and(|d| d.away_until > today) {
                    continue;
                }
                if let Some(creature) = town.people[i].creature {
                    (out, due) = (out + 1, due + 1);
                    if self.creatures.live.get(&creature).is_some_and(|c| c.body.position.distance(at) < crate::creatures::SEEN_WITHIN) {
                        seen.push(creature);
                    }
                } else if self.spot_for(id, i, mix(town.info.people[i].seed, self.villagers.generation(id, i))).is_some_and(|(spot, _)| self.world.contains(ColumnPos::of_block(spot))) {
                    due += 1;
                }
            }
        }
        seen.sort_unstable();
        (out, due, seen)
    }

    /// A disappearance without `creature_dies` releases a resident, never starts the
    /// newcomer clock (for example a body that fell out of the world).
    fn note_deaths(&mut self, id: u64, _today: f64) {
        let Some(town) = self.villagers.towns.get(&id) else { return };
        let gone: Vec<usize> = town.people.iter().enumerate().filter(|(_, p)| p.creature.is_some_and(|c| !self.creatures.live.contains_key(&c))).map(|(i, _)| i).collect();
        for i in gone {
            self.release_person(id, i);
        }
    }

    /// Person `i` of settlement `town` died: gone until a newcomer takes their place
    /// `newcomer` days on, and no sooner than a day's share (`newcomers_per_day`) after
    /// the settlement's last newcomer due, so several dead come back one by one.
    fn note_death(&mut self, town: u64, i: usize, today: f64) {
        let people = self.overworld.settlement_people();
        let (newcomer, apart) = (people.newcomer as f64, 1.0 / people.newcomers_per_day as f64);
        let Some(t) = self.villagers.towns.get_mut(&town) else { return };
        let person = &mut t.people[i];
        let Some(c) = person.creature.take() else { return };
        self.villagers.by_creature.remove(&c);
        self.villagers.recovering.remove(&(town, i));
        person.trip = None;
        person.quarry = None;
        person.health = None;
        person.heal_after = None;
        person.calm_until = 0;
        person.calm_players.clear();
        let last = self.villagers.dead.range((town, 0)..=(town, usize::MAX)).map(|(_, d)| d.away_until).fold(f64::MIN, f64::max);
        let dead = self.villagers.dead.entry((town, i)).or_insert(Dead { generation: 0, away_until: 0.0 });
        dead.generation += 1;
        dead.away_until = (today + newcomer).max(last + apart);
        tracing::debug!(town = %t.info.name.0, person = i, back = dead.away_until, "a villager died");
    }

    fn release_person(&mut self, town: u64, i: usize) {
        let person = &mut self.villagers.towns.get_mut(&town).expect("listed").people[i];
        person.trip = None;
        person.quarry = None;
        if let Some(c) = person.creature.take() {
            person.health = self.creatures.live.get(&c).map(|c| c.health);
            if person.calm_until > self.tick || person.heal_after.is_some_and(|due| due > self.tick) {
                self.villagers.recovering.insert((town, i), Recovery {
                    calm_until: person.calm_until, calm_players: person.calm_players.clone(),
                    heal_after: person.heal_after, health: person.health,
                });
            } else {
                self.villagers.recovering.remove(&(town, i));
            }
            self.villagers.by_creature.remove(&c);
            if self.creatures.live.remove(&c).is_some() {
                self.creatures.gone.push(CreatureGone { id: c, died: false });
            }
        }
    }

    /// Everyone of settlement `id` goes.
    fn release_town(&mut self, id: u64) {
        let Some(town) = self.villagers.towns.get_mut(&id) else { return };
        town.alive = false;
        for i in 0..town.people.len() {
            self.release_person(id, i);
        }
    }

    /// Puts person `i` of settlement `town` where their day has them, if they are not about
    /// and not gone.
    fn bring_out(&mut self, town: u64, i: usize) {
        let today = days(self.day);
        let t = &self.villagers.towns[&town];
        let person = &t.people[i];
        if person.creature.is_some() || self.villagers.dead.get(&(town, i)).is_some_and(|d| d.away_until > today) {
            return;
        }
        let resident = &t.info.people[i];
        let species = match person.species {
            Some(s) => s,
            None => {
                let Some(s) = self.content.creatures.id(&resident.species) else {
                    tracing::warn!(species = %resident.species, "settlement person of no species");
                    return;
                };
                s
            }
        };
        let seed = mix(resident.seed, self.villagers.generation(town, i));
        let home = t.info.buildings[resident.home].door.unwrap_or(t.info.centre).as_vec3();
        let Some(spot) = self.spot_for(town, i, seed) else { return };
        if !self.world.contains(ColumnPos::of_block(spot.0)) {
            return;
        }
        let Some(id) = self.spawn_seeded(species, spot.0.as_vec3() + Vec3::new(0.5, 0.0, 0.5), seed) else { return };
        self.start_rolls(id);
        // Looks from the people of the land about, the same each visit.
        let genome = self.wild_genome(species, home, seed);
        let def = &self.content.creatures.get(species).def;
        let traits = genes::express(&def.genes, &genome);
        let scale = self.overworld.settlement_people().live.scale;
        let creature = self.creatures.live.get_mut(&id).expect("just put");
        // Releasing an injured guard must not instantly heal it on the next visit.
        let p = &self.villagers.towns[&town].people[i];
        if p.heal_after.is_none_or(|due| self.tick < due)
            && let Some(health) = p.health
        {
            creature.health = health;
        }
        creature.home = home;
        creature.folk = self.villagers.callings.folk.get(&self.villagers.towns[&town].info.culture.family).copied().unwrap_or(0);
        creature.scale = traits.scale * (scale.0 + (scale.1 - scale.0) * unit_from(mix(seed, 0x5ca1e)));
        creature.adult_scale = creature.scale;
        creature.body.size = (def.body.size.0 * creature.scale, def.body.size.1 * creature.scale);
        creature.genome = genome;
        creature.traits = traits;
        let person = &mut self.villagers.towns.get_mut(&town).expect("listed").people[i];
        person.species = Some(species);
        person.creature = Some(id);
        person.trip = Some(spot.1);
        self.villagers.by_creature.insert(id, (town, i));
    }

    /// Where person `i` is meant to be now, and the trip that leaves them there.
    fn spot_for(&self, town: u64, i: usize, seed: u64) -> Option<(IVec3, Trip)> {
        let (place, slot, day) = self.place_now(town, i, seed);
        let mut trip = Trip { place, slot, day, path: Vec::new(), step: 0, pose: Pose::Idle, face: None, next_spot: None, leg: 0, pace: 1.0, best: (f32::MAX, self.tick), retry: 0, pursuit: None };
        let target = self.target(town, i, seed, &mut trip, &self.live())?;
        trip.path = vec![target];
        Some((target, trip))
    }

    /// Where person `i`'s routine sends them at this moment: the place, the slot of the
    /// day and the day.
    fn place_now(&self, town: u64, i: usize, seed: u64) -> (Place, usize, u64) {
        let t = &self.villagers.towns[&town];
        let resident = &t.info.people[i];
        let now = days(self.day);
        let day = now.floor() as u64;
        let people = self.overworld.settlement_people();
        // A guard who broke off a chase stays home a while.
        if t.people[i].calm_until > self.tick {
            return (Place::Home, usize::MAX, day);
        }
        let (place, slot) = place_at(people, resident.routine, seed, &t.levers, day, now.fract() as f32, |p| t.has(p, &people.shrine));
        // So does anyone frightened, a while; one abed or at home already stays there.
        if t.people[i].afraid_until > self.tick && !matches!(place, Place::Sleep | Place::Home) {
            return (Place::Home, usize::MAX, day);
        }
        // Rain sends everyone but the guards in from the open.
        let react = &people.react;
        let open = react.shelter.contains(&place)
            || (place == Place::Work && resident.work.map_or(react.shelter.contains(&Place::Yard), |w| react.outdoor.iter().any(|o| is(&t.info.buildings[w], o))));
        if t.raining && !resident.guard && open {
            return (Place::Home, slot, day);
        }
        (place, slot, day)
    }

    /// Moves person `i` along their day: a new place when the day says, another spot of a
    /// place they stay at, the next turn of the way, and a new way when stuck.
    fn follow_day(&mut self, id: u32, town: u64, i: usize, live: &LiveDef) {
        let Some(creature) = self.creatures.live.get(&id) else { return };
        let at = creature.body.position;
        let seed = creature.seed;
        let tick = self.tick;
        if let Some(due) = self.villagers.towns[&town].people[i].heal_after
            && tick >= due
        {
            if let Some(c) = self.creatures.live.get_mut(&id) {
                c.health = self.content.creatures.get(c.species).def.health;
                c.changed = true;
            }
            self.villagers.towns.get_mut(&town).expect("listed").people[i].heal_after = None;
        }
        // An angry guard goes after the one it is angry with, by the lanes.
        let creature = &self.creatures.live[&id];
        let chasing = creature.mind.attacker().filter(|_| creature.mind.anger > 0.0 && self.villagers.towns[&town].info.people[i].guard);
        if let Some(player) = chasing {
            self.pursue(id, town, i, at, player, live);
            return;
        }
        self.villagers.towns.get_mut(&town).expect("listed").people[i].quarry = None;
        let react = self.overworld.settlement_people().react.clone();
        if self.react(id, town, i, at, &react, live) {
            return;
        }
        self.rest_gone(town, i);
        let (place, slot, day) = self.place_now(town, i, seed);
        let fresh = {
            let trip = self.villagers.towns[&town].people[i].trip.as_ref();
            match trip {
                None => true,
                Some(t) if t.pursuit.is_some() => true,
                Some(t) => t.place != place || t.slot != slot || t.day != day || t.next_spot.is_some_and(|n| tick >= n) || (t.path.len() <= 1 && t.retry != 0 && tick >= t.retry),
            }
        };
        if fresh {
            let leg = self.villagers.towns[&town].people[i].trip.as_ref().filter(|t| t.place == place).map_or(0, |t| t.leg + 1);
            let mut trip = Trip { place, slot, day, path: Vec::new(), step: 0, pose: Pose::Idle, face: None, next_spot: None, leg, pace: 1.0, best: (f32::MAX, tick), retry: 0, pursuit: None };
            // Which spot, by the day, the place's slot and the trip's leg there, never the tick
            // it sets out on; a miss draws the next try otherwise.
            let misses = self.villagers.towns[&town].people[i].misses;
            let pick = spot_pick(seed, day, slot, leg, misses);
            let found = self.target(town, i, pick, &mut trip, live);
            self.villagers.towns.get_mut(&town).expect("listed").people[i].misses = if found.is_some() { 0 } else { misses + 1 };
            let Some(target) = found else { return };
            let start = at.floor().as_ivec3();
            match self.find_way(start, target, town, live) {
                Way::Found(path) => trip.path = path,
                Way::Unreached => {
                    // No way found: stay put, and look again in a while.
                    trip.path = vec![start];
                    trip.pose = Pose::Idle;
                    trip.retry = tick + ticks(live.no_way_retry);
                }
                Way::Later => return,
            }
            self.villagers.towns.get_mut(&town).expect("listed").people[i].trip = Some(trip);
            return;
        }
        let person = &mut self.villagers.towns.get_mut(&town).expect("listed").people[i];
        let sighed = person.sighed;
        let trip = person.trip.as_mut().expect("checked");
        let Some(&next) = trip.path.get(trip.step) else { return };
        let to = next.as_vec3() + Vec3::new(0.5, 0.0, 0.5);
        let d = to.with_y(0.0).distance(at.with_y(0.0));
        let last = trip.step + 1 >= trip.path.len();
        if d < 0.9 && !last {
            trip.step += 1;
            trip.best = (f32::MAX, tick);
        } else if d < 1.0 && last && trip.place == Place::Sleep && sighed.is_none_or(|at| tick >= at + TICKS_PER_DAY as u64 / 2) {
            // In bed at last: a content sigh, once a night.
            person.sighed = Some(tick);
            self.bark(id, Bark::Content);
        } else if d < 1.0 && last && trip.place == Place::Patrol && trip.next_spot.is_none() {
            // A patrol stops a moment at each stop, then walks on.
            trip.next_spot = Some(tick + ticks(live.patrol_pause));
        } else if d + 0.2 < trip.best.0 {
            trip.best = (d, tick);
        } else if d > 1.0 && tick - trip.best.1 > ticks(live.stuck) {
            // Stuck: find the way again from here.
            trip.next_spot = Some(tick);
        }
    }

    /// Person `i` (creature `id`, at `at`) reacts to what is about them (`people.react`),
    /// by the one sight rule every creature looks by (`Server::in_view`: where they face,
    /// nothing hiding it): a monster or a hunter seen near frightens anyone but a guard home
    /// crying out, and a player near they have noticed and see is greeted: they stop where
    /// they stand, turn to them and hum. Whether they stand greeting, their day waiting.
    fn react(&mut self, id: u32, town: u64, i: usize, at: Vec3, react: &ReactDef, live: &LiveDef) -> bool {
        let tick = self.tick;
        let guard = self.villagers.towns[&town].info.people[i].guard;
        let Some(me) = self.creatures.live.get(&id) else { return false };
        let (body, field) = (me.body, self.content.creatures.get(me.species).def.senses.field);
        let sees = |c: &crate::creatures::Live| self.in_view(&body, field, c.body.position + Vec3::Y * c.body.size.1 * 0.8);
        let threat = |c: &crate::creatures::Live| {
            let species = self.content.creatures.get(c.species);
            c.owner.is_none() && !c.companion && (species.def.kind == Kind::Monster || species.behaviours.iter().any(|b| matches!(b.behaviour, Behaviour::Hunt { .. })))
        };
        // Abed (in bed at last, not on the way to it), they sleep on; on the way, they take
        // fright and hurry on to bed (`place_now` keeps them going there).
        let abed = self.villagers.towns[&town].people[i].trip.as_ref().is_some_and(|t| {
            t.place == Place::Sleep && t.step + 1 >= t.path.len() && t.path.last().is_some_and(|c| (c.as_vec3() + Vec3::new(0.5, 0.0, 0.5)).with_y(0.0).distance(at.with_y(0.0)) < 1.0)
        });
        let frightened = !guard && !abed && self.creatures.live.iter().any(|(&other, c)| other != id && c.body.position.distance(at) <= react.fear && threat(c) && sees(c));
        let person = &mut self.villagers.towns.get_mut(&town).expect("listed").people[i];
        if frightened {
            let was = person.afraid_until > tick;
            person.afraid_until = tick + ticks(react.afraid);
            // A greeting or a talk cut short: off home from where they stand.
            let talking = person.chat.take().is_some() | person.coaxed.take().is_some();
            if let Some(trip) = person.trip.as_mut().filter(|_| person.greeting.take().is_some() || talking) {
                trip.next_spot = Some(tick);
                trip.face = None;
            }
            if !was {
                if let Some(trip) = person.trip.as_mut() {
                    trip.next_spot = Some(tick);
                }
                self.bark(id, Bark::Alarm);
            }
            return false;
        }
        self.shoo(id, town, i, react);
        if let Some((eye, until)) = self.villagers.towns[&town].people[i].trading {
            let person = &mut self.villagers.towns.get_mut(&town).expect("listed").people[i];
            let Some(trip) = person.trip.as_mut() else { return false };
            let over = tick >= until;
            if over {
                (person.trading, trip.next_spot) = (None, Some(tick));
            }
            (trip.path, trip.step) = (vec![at.floor().as_ivec3()], 0);
            (trip.pose, trip.face) = if over { (Pose::Working, None) } else { (Pose::Trading, Some(eye)) };
            return !over;
        }
        let person = &self.villagers.towns[&town].people[i];
        // One struck, running from whoever struck them, greets no one.
        let afraid = person.afraid_until > tick || self.creatures.live.get(&id).is_some_and(|c| c.mind.attacker().is_some());
        let asleep = person.trip.as_ref().is_none_or(|t| t.place == Place::Sleep || t.pursuit.is_some());
        if self.coax(id, town, i, at, react, live, !afraid && !asleep && !guard) {
            return true;
        }
        let person = &self.villagers.towns[&town].people[i];
        let due = |p: &crate::player::Player| person.greet_after.get(&crate::player_key(&p.name)).is_none_or(|&after| tick >= after);
        let me = &self.creatures.live[&id];
        let noticed = |p: &crate::player::Player| me.mind.noticed.iter().any(|n| n.0 == p.id) && self.in_view(&body, field, p.eye());
        let near = |p: &crate::player::Player| p.joined && p.position.with_y(0.0).distance(at.with_y(0.0)) <= react.greet && (p.position.y - at.y).abs() <= react.greet && noticed(p);
        let greeted = match person.greeting {
            Some((player, until)) if tick < until && !afraid => self.players.get(&player).filter(|p| p.joined).map(|p| (player, p.position, false)),
            Some(_) => None,
            None if !afraid && !asleep => self
                .players
                .values()
                .filter(|p| near(p) && due(p))
                .min_by(|a, b| a.position.distance(at).total_cmp(&b.position.distance(at)))
                .map(|p| (p.id, p.position, true)),
            None => None,
        };
        let person = &mut self.villagers.towns.get_mut(&town).expect("listed").people[i];
        let Some((player, eyes, new)) = greeted else {
            // A greeting over: back to their day from where they stand, no longer turned to
            // the player.
            if person.greeting.take().is_some() {
                person.go_back(tick);
            }
            return self.talk(id, town, i, at, react, !afraid && !asleep && !guard);
        };
        let key = self.players.get(&player).map(|p| crate::player_key(&p.name));
        // A player met ends any talk with a neighbour (the neighbour walks on alone).
        person.chat = None;
        let Some(trip) = person.trip.as_mut() else { return false };
        let there = trip.there(at);
        if new && there && matches!(trip.pose, Pose::Resting | Pose::Eating) {
            // One sat down greets from their seat, and stays on it.
            if let Some(name) = key {
                person.greet_after.retain(|_, after| *after > tick);
                person.greet_after.insert(name, tick + ticks(react.greet_every));
            }
            self.bark(id, Bark::Greet);
            return false;
        }
        if new {
            person.left_off = there.then_some((trip.pose, trip.next_spot, trip.face));
        }
        trip.path = vec![at.floor().as_ivec3()];
        trip.step = 0;
        trip.pose = Pose::Talking;
        trip.face = Some(eyes + Vec3::new(0.0, 1.6, 0.0));
        if new {
            person.greeting = Some((player, tick + ticks(react.greet_for)));
            if let Some(name) = key {
                person.greet_after.retain(|_, after| *after > tick);
                person.greet_after.insert(name, tick + ticks(react.greet_every));
            }
            self.bark(id, Bark::Greet);
        }
        true
    }

    /// Person `i` (creature `id`, at `at`), `free` (not afraid, abed nor a guard), of a
    /// kind that likes a food (`diet.favourite`: children), comes to a player they have
    /// noticed and see within `people.react.treat` (and their sight) holding it out: they
    /// walk up to stand by them, turned to them, with a contented hum, and keep by them while
    /// it is held and they stay within half as far again; given one, they want another no
    /// sooner than `treat_every` (`treat`). Whether they are coming, their day waiting.
    fn coax(&mut self, id: u32, town: u64, i: usize, at: Vec3, react: &ReactDef, live: &LiveDef, free: bool) -> bool {
        let tick = self.tick;
        let Some(me) = self.creatures.live.get(&id) else { return false };
        let species = self.content.creatures.get(me.species);
        let (body, field) = (me.body, species.def.senses.field);
        let reach = react.treat.min(species.def.senses.sight);
        let person = &self.villagers.towns[&town].people[i];
        let wants = free && reach > 0.0 && !species.favourite.is_empty() && tick >= person.treated_after;
        let holds = |p: &crate::player::Player| p.joined && p.health.alive() && p.held().is_some_and(|item| species.favourite.contains(&item));
        let within = |p: &crate::player::Player, d: f32| p.position.with_y(0.0).distance(at.with_y(0.0)) <= d && (p.position.y - at.y).abs() <= d;
        let sees = |p: &crate::player::Player| me.mind.noticed.iter().any(|n| n.0 == p.id) && self.in_view(&body, field, p.eye());
        let kept = person.coaxed.and_then(|p| self.players.get(&p)).filter(|p| holds(p) && within(p, reach * 1.5));
        let target = kept
            .or_else(|| self.players.values().filter(|p| holds(p) && within(p, reach) && sees(p)).min_by(|a, b| a.position.distance(at).total_cmp(&b.position.distance(at))))
            .filter(|_| wants)
            .map(|p| (p.id, p.position));
        let person = &mut self.villagers.towns.get_mut(&town).expect("listed").people[i];
        // A step and a half short of the player, on their side of them, by a way round
        // what stands between (found again once the player has moved on a block).
        let start = at.floor().as_ivec3();
        let (coaxed, coax_to) = (person.coaxed, person.coax_to);
        let way = match target {
            Some((player, eyes)) => {
                let keep = 1.5;
                let stand = if at.with_y(0.0).distance(eyes.with_y(0.0)) <= keep + 0.5 { at } else { eyes + (at - eyes).with_y(0.0).normalize_or(Vec3::X) * keep };
                let goal = IVec3::new(stand.x.floor() as i32, eyes.y.floor() as i32, stand.z.floor() as i32);
                let planned = coaxed == Some(player) && coax_to.is_some_and(|to| (to - goal).abs().max_element() <= 1);
                let way = if goal.xz() == start.xz() {
                    Way::Found(vec![start])
                } else if planned {
                    Way::Later
                } else {
                    self.find_way(start, goal, town, live)
                };
                Some((player, eyes, goal, way))
            }
            None => None,
        };
        let person = &mut self.villagers.towns.get_mut(&town).expect("listed").people[i];
        let Some((player, eyes, goal, way)) = way.filter(|w| !matches!(w.3, Way::Unreached)) else {
            // Put away, gone, or out of reach: back to their day from where they stand.
            person.coax_to = None;
            if person.coaxed.take().is_some()
                && let Some(trip) = person.trip.as_mut()
            {
                trip.next_spot = Some(tick);
                trip.face = None;
            }
            return false;
        };
        let new = person.coaxed != Some(player);
        (person.coaxed, person.greeting, person.chat) = (Some(player), None, None);
        let Some(trip) = person.trip.as_mut() else { return false };
        match way {
            Way::Found(path) => {
                (trip.path, trip.step, person.coax_to) = (path, 0, Some(goal));
            }
            // This tick's search spent: a new comer waits where they stand; one coming keeps on.
            _ if new => (trip.path, trip.step, person.coax_to) = (vec![start], 0, None),
            _ => {}
        }
        trip.pose = Pose::Idle;
        trip.face = Some(eyes + Vec3::new(0.0, 1.6, 0.0));
        if new {
            self.bark(id, Bark::Content);
        }
        true
    }

    /// A player broke the furnishing at `cell` that the world set there (`drop_loot`): each
    /// of the people whose home or work the building it stood in is (in a settlement near
    /// players), out of bed, who sees it within `people.react.scold` and their sight, cries
    /// out and tells the player it was theirs, to each player again no sooner than
    /// `scold_every`.
    pub(crate) fn furnishing_broken(&mut self, player: voxmar_protocol::PlayerId, cell: IVec3) {
        use voxmar_engine::lang::Words;
        let react = self.overworld.settlement_people().react.clone();
        let Some(key) = self.players.get(&player).map(|p| crate::player_key(&p.name)) else { return };
        if react.scold <= 0.0 {
            return;
        }
        let tick = self.tick;
        let seen = cell.as_vec3() + Vec3::splat(0.5);
        let mut owners = Vec::new();
        for (&town, t) in &self.villagers.towns {
            let Some(b) = t.info.buildings.iter().position(|b| cell.y > b.floor && cell.xz().cmpge(b.min).all() && cell.xz().cmple(b.max).all()) else { continue };
            for (i, resident) in t.info.people.iter().enumerate() {
                let person = &t.people[i];
                let theirs = resident.home == b || resident.work == Some(b);
                let abed = person.trip.as_ref().is_some_and(|trip| trip.place == Place::Sleep);
                let due = person.scolded.get(&key).is_none_or(|&after| tick >= after);
                let Some(c) = person.creature.and_then(|id| self.creatures.live.get(&id).map(|c| (id, c))).filter(|_| theirs && !abed && due) else { continue };
                let senses = &self.content.creatures.get(c.1.species).def.senses;
                if c.1.body.position.distance(seen) <= react.scold.min(senses.sight) && self.in_view(&c.1.body, senses.field, seen) {
                    owners.push((town, i, c.0));
                }
            }
        }
        for (town, i, id) in owners {
            let person = &mut self.villagers.towns.get_mut(&town).expect("listed").people[i];
            person.scolded.retain(|_, after| *after > tick);
            person.scolded.insert(key.clone(), tick + ticks(react.scold_every));
            if let (Some(p), Some(who)) = (self.players.get(&player), self.speaker_name(id)) {
                p.connection.send(voxmar_protocol::ServerMessage::Chat { kind: voxmar_protocol::ChatKind::Chat, text: Words::key("wander.said").with("who", who).with("text", Words::key("villager.scold")) });
            }
            self.bark(id, Bark::Alarm);
        }
    }

    /// `base:treat`: the player gives creature `id`, one of a settlement's people who likes
    /// what they hold (`diet.favourite`), one of it; they take it, say thanks and go back to
    /// their day, wanting another no sooner than `people.react.treat_every`. Refused, with
    /// why, for what they do not like or within that wait.
    pub(crate) fn treat(&mut self, player: voxmar_protocol::PlayerId, id: u32) {
        use voxmar_engine::lang::Words;
        let tick = self.tick;
        let (Some(p), Some(c)) = (self.players.get(&player), self.creatures.live.get(&id)) else { return };
        let held = p.held().filter(|item| self.content.creatures.get(c.species).favourite.contains(item));
        let (Some(item), Some(&(town, i))) = (held, self.villagers.by_creature.get(&id)) else {
            self.refuse(player, Words::key("treat.unwanted"));
            return;
        };
        if tick < self.villagers.towns[&town].people[i].treated_after {
            self.refuse(player, Words::key("treat.not_now"));
            return;
        }
        let p = self.players.get_mut(&player).expect("checked");
        let first = p.selected;
        if !p.inventory.take_all(&[(item, 1)], first) {
            return;
        }
        p.changed(voxmar_engine::traits::INVENTORY);
        let every = self.overworld.settlement_people().react.treat_every;
        let person = &mut self.villagers.towns.get_mut(&town).expect("listed").people[i];
        person.treated_after = tick + ticks(every);
        if person.coaxed.take().is_some()
            && let Some(trip) = person.trip.as_mut()
        {
            trip.next_spot = Some(tick);
            trip.face = None;
        }
        if let (Some(p), Some(who)) = (self.players.get(&player), self.speaker_name(id)) {
            p.connection.send(voxmar_protocol::ServerMessage::Chat { kind: voxmar_protocol::ChatKind::Chat, text: Words::key("wander.said").with("who", who).with("text", Words::key("treat.thanks")) });
        }
        self.bark(id, Bark::Content);
    }

    /// Person `i` (creature `id`), at night (by the sky) bound for bed or in it, tells any
    /// player they see within their sight standing in their home to leave, with a cry: each
    /// again no sooner than `people.react.intruder_every`. By day a visitor is let be.
    fn shoo(&mut self, id: u32, town: u64, i: usize, react: &ReactDef) {
        let tick = self.tick;
        let t = &self.villagers.towns[&town];
        // Night by the sky, not by bedtime: routines keep some abed past sunrise.
        if !self.night() || t.people[i].trip.as_ref().is_none_or(|trip| trip.place != Place::Sleep) {
            return;
        }
        let Some(me) = self.creatures.live.get(&id) else { return };
        let senses = &self.content.creatures.get(me.species).def.senses;
        let (body, field, sight) = (me.body, senses.field, senses.sight);
        let home = &t.info.buildings[t.info.people[i].home];
        // In the house: on its floor (feet one above it, as every spot inside stands), within
        // its room, not on the roof or flying over it.
        let inside = |p: &crate::player::Player| {
            let feet = p.position.floor().as_ivec3();
            feet.y == home.floor + 1 && home.room.contains(&feet.xz())
        };
        let shooed = &t.people[i].shooed;
        let found: Vec<(u32, String)> = self
            .players
            .values()
            .filter(|p| p.joined && inside(p) && p.eye().distance(body.position) <= sight && self.in_view(&body, field, p.eye()))
            .map(|p| (p.id, crate::player_key(&p.name)))
            .filter(|(_, key)| shooed.get(key).is_none_or(|&after| tick >= after))
            .collect();
        if found.is_empty() {
            return;
        }
        let name = self.speaker_name(id);
        let person = &mut self.villagers.towns.get_mut(&town).expect("listed").people[i];
        person.shooed.retain(|_, after| *after > tick);
        for (player, key) in found {
            person.shooed.insert(key, tick + ticks(react.intruder_every));
            // Said as a wanderer says things (`wander.said`).
            if let (Some(p), Some(who)) = (self.players.get(&player), name.clone()) {
                let words = voxmar_engine::lang::Words::key("wander.said").with("who", who).with("text", voxmar_engine::lang::Words::key("villager.leave"));
                p.connection.send(voxmar_protocol::ServerMessage::Chat { kind: voxmar_protocol::ChatKind::Chat, text: words });
            }
        }
        self.bark(id, Bark::Alarm);
    }

    /// Tells `player` what creature `id` trades today, if they are at their work: what they want
    /// and give, or that the player has had their barter today.
    pub(crate) fn offer(&self, player: voxmar_protocol::PlayerId, id: u32) {
        use voxmar_engine::lang::Words;
        let (Some(trade), Some(p)) = (self.trade_today(id), self.players.get(&player)) else { return };
        let text = if self.traded_today(player) && !self.for_coin(trade) {
            Words::key("inspect.traded")
        } else {
            let item = |&(item, count): &(voxmar_engine::block::BlockId, u8)| Words::key("inspect.trade_item").with("count", Words::text(count)).with("item", Words::Block(self.content.blocks.def(item).name.clone()));
            Words::key("inspect.trade").with("wants", item(&trade.wants)).with("gives", Words::List(trade.gives.iter().map(item).collect()))
        };
        p.connection.send(voxmar_protocol::ServerMessage::Chat { kind: voxmar_protocol::ChatKind::Info, text });
    }

    /// Whether a trade is a sale, for coins: open to anyone with the coins, any time.
    fn for_coin(&self, trade: &voxmar_engine::creature::Trade) -> bool {
        self.content.blocks.def(trade.wants.0).has_tag("coin")
    }

    /// The trade creature `id` offers today, if they are one of a settlement's people at their
    /// work with something to trade (within a block of its lot: a stall, a bakery, a forge): one
    /// of their kind's trades (`CreatureDef::trades`), by the day and who they are.
    pub(crate) fn trade_today(&self, id: u32) -> Option<&voxmar_engine::creature::Trade> {
        let &(town, i) = self.villagers.by_creature.get(&id)?;
        let t = &self.villagers.towns[&town];
        let resident = &t.info.people[i];
        let stall = &t.info.buildings[resident.work?];
        if resident.guard || t.people[i].trip.as_ref().is_none_or(|trip| trip.place != Place::Work) {
            return None;
        }
        let c = self.creatures.live.get(&id)?;
        let at = c.body.position.floor().as_ivec3().xz();
        if at.cmplt(stall.min - IVec2::ONE).any() || at.cmpgt(stall.max + IVec2::ONE).any() {
            return None;
        }
        let trades = &self.content.creatures.get(c.species).trades;
        let day = days(self.day) as u64;
        (!trades.is_empty()).then(|| &trades[(mix(resident.seed, day) % trades.len() as u64) as usize])
    }

    /// Whether `player` has had their trade today, at any stall.
    pub(crate) fn traded_today(&self, player: voxmar_protocol::PlayerId) -> bool {
        self.players.get(&player).is_some_and(|p| p.traded_on == Some(days(self.day) as u64))
    }

    /// `base:trade`: the player trades what they hold with creature `id` at their stall,
    /// today's want for what they give (`trade_today`), once a day, or as often as they like
    /// for coins (`for_coin`); refused, with why,
    /// away from the stall, with the wrong thing or too few in hand, or traded today at any
    /// stall (`Player::traded_on`, saved with the player, so no reload or town let go
    /// trades again).
    pub(crate) fn trade(&mut self, player: voxmar_protocol::PlayerId, id: u32) {
        use voxmar_engine::lang::Words;
        let Some(p) = self.players.get(&player) else { return };
        let held = p.held();
        let Some(trade) = self.trade_today(id).cloned() else {
            self.refuse(player, Words::key("trade.no_stall"));
            return;
        };
        let today = days(self.day) as u64;
        let sale = self.for_coin(&trade);
        if !sale && self.traded_today(player) {
            self.refuse(player, Words::key("trade.done_today"));
            return;
        }
        let (want, count) = trade.wants;
        let wants = || Words::key("trade.wants").with("count", Words::text(count)).with("item", Words::Block(self.content.blocks.def(want).name.clone()));
        let p = self.players.get_mut(&player).expect("checked");
        let first = p.selected;
        if held != Some(want) || !p.inventory.take_all(&[(want, count)], first) {
            let why = wants();
            self.refuse(player, why);
            return;
        }
        for &(item, n) in &trade.gives {
            let left = p.inventory.add(item, n);
            if left > 0 {
                let body = voxmar_engine::dropped::thrown(p.eye(), p.look());
                self.items.spawn(voxmar_engine::inventory::ItemStack::new(item, left), body, voxmar_engine::dropped::PICKUP_DELAY);
            }
        }
        p.changed(voxmar_engine::traits::INVENTORY);
        if !sale {
            p.traded_on = Some(today);
        }
        if let (Some(p), Some(who)) = (self.players.get(&player), self.speaker_name(id)) {
            p.connection.send(voxmar_protocol::ServerMessage::Chat { kind: voxmar_protocol::ChatKind::Chat, text: Words::key("wander.said").with("who", who).with("text", Words::key(if sale { "trade.sold" } else { "trade.thanks" })) });
        }
        // They turn to the player and hand it over.
        let (tick, eye) = (self.tick, self.players[&player].eye());
        if let Some(&(town, i)) = self.villagers.by_creature.get(&id) {
            let person = &mut self.villagers.towns.get_mut(&town).expect("listed").people[i];
            person.trading = Some((eye, tick + ticks(HANDS_OVER)));
            (person.greeting, person.chat) = (None, None);
        }
        self.bark(id, Bark::Content);
    }

    /// Person `i` (creature `id`, at `at`), `free` (not afraid, abed nor a guard) and
    /// greeting no player, stops to pass the time of day with a neighbour of the town: one
    /// as free within `people.react.chat` they see, neither having talked within
    /// `chat_every`. Both stand turned to each other for `chat_for`, each with a contented
    /// hum, then go on with their day. Whether they stand talking.
    fn talk(&mut self, id: u32, town: u64, i: usize, at: Vec3, react: &ReactDef, free: bool) -> bool {
        let tick = self.tick;
        let t = &self.villagers.towns[&town];
        let idle = |j: usize| {
            let p = &t.people[j];
            !t.info.people[j].guard
                && p.greeting.is_none()
                && p.coaxed.is_none()
                && p.afraid_until <= tick
                && p.trip.as_ref().is_some_and(|t| t.place != Place::Sleep && t.pursuit.is_none())
                && p.creature.and_then(|c| self.creatures.live.get(&c)).is_some_and(|c| c.mind.attacker().is_none())
        };
        let head = |c: &crate::creatures::Live| c.body.position + Vec3::Y * c.body.size.1 * 0.8;
        if let Some((other, until)) = t.people[i].chat {
            // Talk goes on while both are still at it: the other still out, talking to them.
            let theirs = t.people.iter().position(|p| p.creature == Some(other));
            let on = free && tick < until && theirs.is_some_and(|j| t.people[j].chat.is_some_and(|(c, _)| c == id));
            let face = self.creatures.live.get(&other).map(head);
            let person = &mut self.villagers.towns.get_mut(&town).expect("listed").people[i];
            let Some(trip) = person.trip.as_mut() else { return false };
            if on && let Some(face) = face {
                trip.face = Some(face);
                return true;
            }
            person.chat = None;
            person.go_back(tick);
            return false;
        }
        if !free || !(react.chat > 0.0) || t.people[i].chat_after > tick || !idle(i) {
            return false;
        }
        let Some(me) = self.creatures.live.get(&id) else { return false };
        let (body, field) = (me.body, self.content.creatures.get(me.species).def.senses.field);
        let mine = at + Vec3::Y * body.size.1 * 0.8;
        let near = (0..t.people.len())
            .filter(|&j| j != i && t.people[j].chat.is_none() && t.people[j].chat_after <= tick && idle(j))
            .filter_map(|j| Some((j, t.people[j].creature?)))
            .filter_map(|(j, c)| Some((j, c, self.creatures.live.get(&c)?)))
            .filter(|(_, _, c)| {
                let p = c.body.position;
                let theirs = self.content.creatures.get(c.species).def.senses.field;
                p.with_y(0.0).distance(at.with_y(0.0)) <= react.chat
                    && (p.y - at.y).abs() <= react.chat
                    && self.in_view(&body, field, head(c))
                    && self.in_view(&c.body, theirs, mine)
            })
            .min_by(|a, b| a.2.body.position.distance(at).total_cmp(&b.2.body.position.distance(at)))
            .map(|(j, c, live)| (j, c, live.body.position));
        let Some((j, other, there)) = near else { return false };
        let theirs = head(&self.creatures.live[&other]);
        let people = &mut self.villagers.towns.get_mut(&town).expect("listed").people;
        for (k, with, stand, face) in [(i, other, at, theirs), (j, id, there, mine)] {
            let person = &mut people[k];
            person.chat = Some((with, tick + ticks(react.chat_for)));
            person.chat_after = tick + ticks(react.chat_every);
            let trip = person.trip.as_mut().expect("idle");
            person.left_off = trip.there(stand).then_some((trip.pose, trip.next_spot, trip.face));
            trip.path = vec![stand.floor().as_ivec3()];
            trip.step = 0;
            trip.pose = Pose::Talking;
            trip.face = Some(face);
        }
        self.bark(id, Bark::Content);
        self.bark(other, Bark::Content);
        true
    }

    /// Person `i` (a guard, creature `id`) at `at` goes after `player`: a way to where they
    /// stand, found again every `repath`; `Defend` strikes once they are in reach. One that
    /// comes no nearer them for `give_up` gives up.
    fn pursue(&mut self, id: u32, town: u64, i: usize, at: Vec3, player: u32, live: &LiveDef) {
        let Some(quarry) = self.players.get(&player).map(|p| p.position) else { return };
        let tick = self.tick;
        // Require both the brain's starting range and the body's scaled striking range:
        // the old reach + 1 let a spear train a guard that could never strike back.
        let c = &self.creatures.live[&id];
        let def = &self.content.creatures.get(c.species).def;
        let reach = def.attack.map_or(1.0, |a| a.reach) + def.body.size.0.min(c.body.size.0) * 0.5 + 0.3;
        let in_reach = at.with_y(0.0).distance(quarry.with_y(0.0)) <= reach && (at.y - quarry.y).abs() < def.body.size.1.min(c.body.size.1) + 1.5;
        let d = at.distance(quarry);
        let person = &mut self.villagers.towns.get_mut(&town).expect("listed").people[i];
        let (best, since) = match person.quarry {
            Some((p, best, since)) if p == player && d + 0.5 >= best && !in_reach => (best, since),
            _ => (d, tick),
        };
        person.quarry = Some((player, best, since));
        if tick - since > ticks(live.give_up) {
            self.give_up(id, town, i, player, live);
            return;
        }
        let target = quarry.floor().as_ivec3();
        let trip = self.villagers.towns[&town].people[i].trip.as_ref();
        let due = trip.is_none_or(|t| t.pursuit != Some(player) || tick >= t.retry);
        let start = at.floor().as_ivec3();
        let way = if due { self.find_way(start, target, town, live) } else { Way::Later };
        let path = match way {
            Way::Found(path) => path,
            // No way there (they stand on a roof, past a wall): the guard holds where it is
            // rather than walk into the wall, and looks again after `repath`.
            Way::Unreached => vec![start],
            Way::Later => {
                if let Some(t) = self.villagers.towns.get_mut(&town).expect("listed").people[i].trip.as_mut() {
                    // Along the way, turn by turn.
                    if let Some(&next) = t.path.get(t.step)
                        && t.step + 1 < t.path.len()
                        && (next.as_vec3() + Vec3::new(0.5, 0.0, 0.5)).with_y(0.0).distance(at.with_y(0.0)) < 0.9
                    {
                        t.step += 1;
                    }
                }
                return;
            }
        };
        let (place, slot, day) = (Place::Patrol, usize::MAX, 0);
        let trip = Trip { place, slot, day, path, step: 0, pose: Pose::Idle, face: None, next_spot: None, leg: 0, pace: 1.0, best: (f32::MAX, tick), retry: tick + ticks(live.repath), pursuit: Some(player) };
        self.villagers.towns.get_mut(&town).expect("listed").people[i].trip = Some(trip);
    }

    /// Guard `id` breaks off its chase, teaches its quarry nothing for `calm`, and
    /// recovers only after another `give_up` seconds without a blow.
    fn give_up(&mut self, id: u32, town: u64, i: usize, player: u32, live: &LiveDef) {
        if let Some(c) = self.creatures.live.get_mut(&id) {
            c.mind.forgive();
            c.fought = None;
        }
        let person = &mut self.villagers.towns.get_mut(&town).expect("listed").people[i];
        person.quarry = None;
        person.trip = None;
        person.calm_until = self.tick + ticks(live.calm);
        person.calm_players.retain(|_, until| *until > self.tick);
        if let Some(player) = self.players.get(&player) {
            person.calm_players.insert(crate::player_key(&player.name), person.calm_until);
        }
        person.heal_after = Some(self.tick + ticks(live.give_up));
        tracing::debug!(person = i, "a guard gave up the chase");
    }

    /// Whether a guard has given up on this player, so safe spots cannot train combat.
    pub(crate) fn villager_calm_for(&self, id: u32, player: u32) -> bool {
        self.villagers.by_creature.get(&id).is_some_and(|&(town, i)| {
            let p = &self.villagers.towns[&town].people[i];
            self.players.get(&player).is_some_and(|player| {
                p.calm_players.get(&crate::player_key(&player.name)).is_some_and(|until| *until > self.tick)
            })
        })
    }

    /// Records a blow (including misses and bleeding) before anger or experience is given.
    pub(crate) fn villager_struck(&mut self, id: u32, player: u32) -> bool {
        let delay = ticks(self.live().give_up);
        if let Some(&(town, i)) = self.villagers.by_creature.get(&id) {
            let person = &mut self.villagers.towns.get_mut(&town).expect("listed").people[i];
            if person.heal_after.is_some() {
                person.heal_after = Some(self.tick + delay);
            }
        }
        self.villager_calm_for(id, player)
    }

    /// The way from `from` to `to` through settlement `town`, within this tick's search.
    fn find_way(&mut self, from: IVec3, to: IVec3, town: u64, live: &LiveDef) -> Way {
        let tick = self.tick;
        if self.villagers.failed.get(&(town, from, to)).is_some_and(|&until| until > tick) {
            return Way::Unreached;
        }
        if self.villagers.searched + live.search > live.search_per_tick {
            return Way::Later;
        }
        let (path, searched) = self.way(from, to, town, live.search);
        self.villagers.searched += searched;
        match path {
            Some(path) => Way::Found(path),
            None => {
                self.villagers.failed.insert((town, from, to), tick + ticks(live.failed_for));
                Way::Unreached
            }
        }
    }

    /// Picks the cell person `i` goes to for `trip`'s place, and how they are once there.
    fn target(&self, town: u64, i: usize, seed: u64, trip: &mut Trip, live: &LiveDef) -> Option<IVec3> {
        let t = &self.villagers.towns[&town];
        let resident = &t.info.people[i];
        let buildings = &t.info.buildings;
        let home = &buildings[resident.home];
        let centre = t.info.centre;
        let people = self.overworld.settlement_people();
        let (linger, r) = (people.linger, &live.spots);
        let stay = |trip: &mut Trip, salt: u64| {
            let seconds = linger.0 + (linger.1 - linger.0) * unit_from(mix(seed, salt));
            trip.next_spot = Some(self.tick + (seconds * TICKS_PER_SECOND as f32) as u64);
        };
        let first = |kind: BuildingKind| buildings.iter().enumerate().filter(|(_, b)| b.kind == kind).min_by_key(|(_, b)| ((b.min + b.max) / 2 - IVec2::new(home.min.x, home.min.y)).length_squared()).map(|(i, _)| i);
        let place = trip.place;
        let spot = match place {
            Place::Sleep | Place::Home => {
                trip.pose = if place == Place::Sleep { Pose::Resting } else { Pose::Idle };
                let afraid = t.people[i].afraid_until > self.tick;
                if place == Place::Home && afraid {
                    // Home at a run, and there they hide.
                    (trip.pose, trip.pace) = (Pose::Cowering, FLIGHT);
                    stay(trip, 1);
                    return self.spot_inside(resident.home, t, seed);
                }
                if t.raining && place == Place::Home {
                    trip.pace = HURRY;
                }
                if place == Place::Sleep
                    && let Some(bed) = self.own_bed(t, i)
                {
                    return Some(bed);
                }
                if place == Place::Home {
                    stay(trip, 1);
                    if unit_from(mix(seed, 0x5ea7)) < people.sit
                        && let Some((seat, face)) = self.own_seat(t, i)
                    {
                        trip.pose = if unit_from(mix(seed, 0xea7)) < MEALS { Pose::Eating } else { Pose::Resting };
                        trip.face = Some(face);
                        return Some(seat);
                    }
                }
                self.spot_inside(resident.home, t, seed)
            }
            Place::Yard => {
                stay(trip, 2);
                let door = home.door.unwrap_or(centre);
                self.near_spot(t, door, r.yard, seed)
            }
            Place::Work => match resident.work {
                Some(w) => {
                    trip.pose = Pose::Working;
                    let b = &buildings[w];
                    // Where they stand at it is one for the day; now and then they go about.
                    let post = mix(t.info.people[i].seed, trip.day);
                    if unit_from(mix(seed, 0x57a8)) < AT_STATION
                        && let Some((cell, station)) = self.station(w, t, i, post)
                    {
                        stay(trip, 3);
                        trip.face = Some(station);
                        return Some(cell);
                    }
                    if matches!(b.kind, BuildingKind::House | BuildingKind::Trader | BuildingKind::Inn) {
                        stay(trip, 3);
                        trip.face = Some(((b.min + b.max).as_vec2() / 2.0).extend(b.floor as f32 + 1.5).xzy());
                        self.spot_inside(w, t, seed)
                    } else {
                        stay(trip, 4);
                        self.about(w, t, seed)
                    }
                }
                None => {
                    stay(trip, 2);
                    self.near_spot(t, home.door.unwrap_or(centre), r.yard, seed)
                }
            },
            Place::Square => {
                stay(trip, 5);
                trip.face = Some(centre.as_vec3() + Vec3::new(0.5, 1.5, 0.5));
                if unit_from(mix(seed, 0x5ea7)) < people.sit {
                    let r = r.square;
                    let round = (-r..=r).flat_map(|x| (-r..=r).map(move |z| (x, z))).flat_map(|(x, z)| (-2..=2).map(move |y| centre + IVec3::new(x, y, z)));
                    if let Some(seat) = self.free_seat(round, t, i, seed) {
                        trip.pose = Pose::Resting;
                        return Some(seat);
                    }
                }
                // Most stay where they stand from one spell to the next.
                let at = t.people[i].creature.and_then(|c| self.creatures.live.get(&c)).map(|c| c.body.position);
                let old = t.people[i].trip.as_ref().filter(|o| o.place == Place::Square && o.face.is_some() && at.is_some_and(|at| o.there(at)));
                if let Some((spot, pose, face)) = old.and_then(|o| Some((*o.path.last()?, o.pose, o.face)))
                    && unit_from(mix(seed, 0x90a8)) < STAY_PUT
                {
                    (trip.pose, trip.face) = (pose, face);
                    return Some(spot);
                }
                // Most stand in one of two rounds of talk, a new pair of places every few
                // hours: everyone turned to its middle.
                let hours = (self.day / TICKS_PER_DAY as f64 * 6.0) as u64;
                let round = mix(mix(town, hours), mix(seed, 0x90a7) & 1);
                if unit_from(mix(seed, 0x90a5)) < GATHER
                    && let Some(middle) = self.near_spot(t, centre, r.square, round)
                {
                    let ring: Vec<IVec3> = (-1..=1).flat_map(|x| (-1..=1).map(move |z| middle + IVec3::new(x, 0, z))).filter(|&c| c != middle && self.stands(c) && !self.spoken_for(t, i, c)).collect();
                    let company = t.people.iter().enumerate().any(|(j, p)| {
                        let to = p.trip.as_ref().filter(|t| t.place == Place::Square).and_then(|t| t.path.last());
                        j != i && p.creature.is_some() && to.is_some_and(|to| (to - middle).abs().max_element() == 1)
                    });
                    if !ring.is_empty() {
                        trip.face = Some(middle.as_vec3() + Vec3::new(0.5, 1.4, 0.5));
                        trip.pose = if company { Pose::Talking } else { Pose::Idle };
                        return Some(ring[(mix(seed, 0x90a6) % ring.len() as u64) as usize]);
                    }
                }
                self.near_spot(t, centre, r.square, seed)
            }
            Place::Well => {
                stay(trip, 6);
                let w = first(BuildingKind::Well)?;
                trip.face = Some(((buildings[w].min + buildings[w].max).as_vec2() / 2.0 + 0.5).extend(buildings[w].floor as f32 + 1.5).xzy());
                self.about(w, t, seed)
            }
            Place::Inn => {
                stay(trip, 7);
                let inn = first(BuildingKind::Inn)?;
                // A meal and a mug, sat down where there is a seat for them.
                trip.pose = Pose::Eating;
                let b = &buildings[inn];
                let round = b.room.iter().map(|p| IVec3::new(p.x, b.floor + 1, p.y));
                self.free_seat(round, t, i, seed).or_else(|| self.spot_inside(inn, t, seed))
            }
            Place::Shrine => {
                stay(trip, 8);
                let s = buildings.iter().position(|b| is(b, &people.shrine))?;
                if buildings[s].kind == BuildingKind::House { self.spot_inside(s, t, seed) } else { self.about(s, t, seed) }
            }
            Place::Neighbour => {
                stay(trip, 9);
                let houses: Vec<usize> = (0..buildings.len()).filter(|&b| b != resident.home && buildings[b].kind == BuildingKind::House && buildings[b].door.is_some()).collect();
                let b = *houses.get((mix(seed, 10) % houses.len().max(1) as u64) as usize)?;
                let door = buildings[b].door?;
                trip.face = Some(door.as_vec3() - buildings[b].facing.step().extend(0).xzy().as_vec3() * 2.0 + Vec3::new(0.5, 1.5, 0.5));
                self.near_spot(t, door, r.neighbour, seed)
            }
            Place::Gate => {
                stay(trip, 11);
                let gates = &t.info.gates;
                let g = gates[(mix(seed, 12) % gates.len() as u64) as usize];
                let out = (g - IVec2::new(centre.x, centre.z)).as_vec2().normalize_or_zero();
                trip.face = Some(Vec3::new(g.x as f32 + out.x * 8.0, centre.y as f32 + 1.5, g.y as f32 + out.y * 8.0));
                self.near_spot(t, IVec3::new(g.x, centre.y, g.y), r.gate, seed)
            }
            Place::Patrol => {
                // Gate to gate by way of the square, a leg at a time.
                let gates = &t.info.gates;
                let stops = gates.len() * 2;
                let leg = (trip.leg + (seed % stops as u64) as usize) % stops;
                if leg % 2 == 1 {
                    self.near_spot(t, centre, r.patrol_square, seed)
                } else {
                    let g = gates[leg / 2];
                    self.near_spot(t, IVec3::new(g.x, centre.y, g.y), r.patrol_gate, seed)
                }
            }
            Place::Wander => {
                stay(trip, 13);
                let lanes: Vec<&Vec<Vec2>> = t.info.lanes.iter().filter(|l| !l.is_empty()).collect();
                let lane = lanes[(mix(seed, 14) % lanes.len() as u64) as usize];
                let p = lane[(mix(seed, 15) % lane.len() as u64) as usize];
                self.near_spot(t, IVec3::new(p.x as i32, centre.y, p.y as i32), r.wander, seed)
            }
        };
        spot
    }

    /// Whether anyone of the town but person `i` is at `cell` or bound for it.
    fn spoken_for(&self, town: &Town, i: usize, cell: IVec3) -> bool {
        town.people.iter().enumerate().any(|(j, p)| j != i && p.creature.is_some() && p.trip.as_ref().and_then(|t| t.path.last()) == Some(&cell))
    }

    /// Where person `i` works at building `w`: beside one of the blocks their calling works at
    /// (`Callings::stations`; the first kind of them there is), or over a counter from it, no
    /// one else there; and that block's middle, to face.
    fn station(&self, w: usize, town: &Town, i: usize, seed: u64) -> Option<(IVec3, Vec3)> {
        let species = self.content.creatures.id(&town.info.people[i].species)?;
        let works = self.villagers.callings.stations.get(&species)?;
        let b = &town.info.buildings[w];
        // The water or the trees worked at may lie a little way off, outdoors.
        let out = if b.room.is_empty() { 3 } else { 0 };
        let (lo, hi) = (b.min - out, b.max + out);
        let mut found: Vec<Vec<(IVec3, IVec3)>> = vec![Vec::new(); works.len()];
        for (x, z) in (lo.x..=hi.x).flat_map(|x| (lo.y..=hi.y).map(move |z| (x, z))) {
            for y in b.floor - 1..=b.floor + 2 {
                let at = IVec3::new(x, y, z);
                let Some(block) = self.block(at) else { continue };
                let Some(k) = works.iter().position(|blocks| blocks.contains(&block)) else { continue };
                for d in [IVec3::X, IVec3::NEG_X, IVec3::Z, IVec3::NEG_Z] {
                    let beside = [d, d + IVec3::Y, d - IVec3::Y].into_iter().map(|d| at + d).find(|&c| self.stands(c));
                    let over = || Some(at + d * 2).filter(|&c| !self.passable(at + d) && self.passable(at + d + IVec3::Y) && self.stands(c));
                    if let Some(cell) = beside.or_else(over).filter(|&c| !self.spoken_for(town, i, c)) {
                        found[k].push((cell, at));
                    }
                }
            }
        }
        let spots = found.into_iter().find(|spots| !spots.is_empty())?;
        let (cell, at) = spots[(mix(seed, 0x57a7) % spots.len() as u64) as usize];
        Some((cell, at.as_vec3() + Vec3::new(0.5, 1.0, 0.5)))
    }

    /// Where person `i` would sit on one of the seats among `cells`, by `seed`, that no one
    /// else has or is bound for.
    fn free_seat(&self, cells: impl Iterator<Item = IVec3>, town: &Town, i: usize, seed: u64) -> Option<IVec3> {
        let seats: Vec<IVec3> = cells
            .filter(|&c| self.block(c).is_some_and(|b| self.content.blocks.def(b).has_tag("seat")) && !self.players.values().any(|p| p.vitals.seated == Some(c)))
            .filter_map(|c| self.block(c).map(|b| voxmar_engine::vitals::seated_feet(c, self.content.blocks.info(b).solid).floor().as_ivec3()))
            .filter(|&feet| self.stands(feet) && !self.spoken_for(town, i, feet))
            .collect();
        (!seats.is_empty()).then(|| seats[(mix(seed, 0x5ea8) % seats.len() as u64) as usize])
    }

    /// A cell a body can stand in inside building `b`, by `seed`.
    /// Where person `i` sits at home: the seat of their own (`Building::seats`, one for each
    /// of the home's people in the order they live there), if it is there to sit on, and
    /// where they look, at the table beside it (or the room's middle with none).
    fn own_seat(&self, town: &Town, i: usize) -> Option<(IVec3, Vec3)> {
        let home = town.info.people[i].home;
        let b = &town.info.buildings[home];
        let k = town.info.people[..i].iter().filter(|p| p.home == home).count();
        let seat = *b.seats.get(k)?;
        // A player sitting there has it.
        if self.players.values().any(|p| p.vitals.seated == Some(seat)) {
            return None;
        }
        let block = self.block(seat)?;
        let info = self.content.blocks.info(block);
        let feet = voxmar_engine::vitals::seated_feet(seat, info.solid).floor().as_ivec3();
        if !self.content.blocks.def(block).has_tag("seat") || !self.stands(feet) {
            return None;
        }
        let table = [IVec3::X, IVec3::NEG_X, IVec3::Z, IVec3::NEG_Z].into_iter().map(|d| seat + d).find(|&c| self.block(c).is_some_and(|t| self.content.blocks.def(t).has_tag("table")));
        let middle = || {
            let (lo, hi) = b.room.iter().fold((IVec2::MAX, IVec2::MIN), |(lo, hi), &c| (lo.min(c), hi.max(c)));
            IVec3::new((lo.x + hi.x) / 2, seat.y, (lo.y + hi.y) / 2)
        };
        let at = table.unwrap_or_else(middle);
        Some((feet, at.as_vec3() + Vec3::new(0.5, 1.0, 0.5)))
    }

    /// Where person `i` sleeps: on the bed of their own (`Building::beds`, one for each of
    /// the home's people in the order they live there), if it is there and no player lies
    /// in it.
    fn own_bed(&self, town: &Town, i: usize) -> Option<IVec3> {
        let home = town.info.people[i].home;
        let b = &town.info.buildings[home];
        let k = town.info.people[..i].iter().filter(|p| p.home == home).count();
        let bed = *b.beds.get(k)?;
        let block = self.block(bed)?;
        let on = if self.content.blocks.info(block).solid { bed + IVec3::Y } else { bed };
        let taken = self.players.values().any(|p| p.joined && p.position.floor().as_ivec3().xz() == bed.xz() && (p.position.y - on.y as f32).abs() < 1.5);
        (self.content.blocks.def(block).has_tag("bed") && self.stands(on) && !taken).then_some(on)
    }

    /// Person `i`, resting on a seat or a bed of their home that is gone (broken) or that a
    /// player has taken, gets up: their trip looks for another spot of its place at once.
    fn rest_gone(&mut self, town: u64, i: usize) {
        let t = &self.villagers.towns[&town];
        let Some(trip) = t.people[i].trip.as_ref() else { return };
        let Some(&end) = trip.path.last() else { return };
        let b = &t.info.buildings[t.info.people[i].home];
        let gone = match trip.place {
            Place::Home if matches!(trip.pose, Pose::Resting | Pose::Eating) => self.own_seat(t, i).is_none_or(|(feet, _)| feet != end),
            Place::Sleep => b.beds.iter().any(|&bed| end == bed || end == bed + IVec3::Y) && self.own_bed(t, i) != Some(end),
            _ => false,
        };
        if gone {
            let tick = self.tick;
            let trip = self.villagers.towns.get_mut(&town).expect("listed").people[i].trip.as_mut().expect("checked");
            trip.next_spot = Some(tick);
        }
    }

    fn spot_inside(&self, b: usize, town: &Town, seed: u64) -> Option<IVec3> {
        let b = &town.info.buildings[b];
        let cells: Vec<IVec3> = b.room.iter()
            // Building::floor is the solid floor block; feet stand one above it.
            .map(|p| IVec3::new(p.x, b.floor + 1, p.y))
            // Not in a chair, on a stool or on a bed: one stands about the room, and sits or
            // lies only on a seat or a bed of their own (`own_seat`, `own_bed`).
            .filter(|&c| self.stands(c) && ![c, c - IVec3::Y].iter().any(|s| b.seats.contains(s) || b.beds.contains(s)))
            .collect();
        if cells.is_empty() {
            return None;
        }
        Some(cells[(mix(seed, 0x1a5) % cells.len() as u64) as usize])
    }

    /// A ground cell about a building. Wells, shrines and centrepieces use only the
    /// ring outside their footprint; nobody stands on their walls or in the pool.
    fn about(&self, b: usize, town: &Town, seed: u64) -> Option<IVec3> {
        let b = &town.info.buildings[b];
        let cells: Vec<IVec3> = (b.min.x - 1..=b.max.x + 1)
            .flat_map(|x| (b.min.y - 1..=b.max.y + 1).map(move |z| (x, z)))
            .filter(|&(x, z)| town.outdoor_column(IVec3::new(x, b.floor, z)))
            .filter_map(|(x, z)| (b.floor..=b.floor + 1).map(|y| IVec3::new(x, y, z)).find(|&c| self.stands(c)))
            .collect();
        if cells.is_empty() {
            return None;
        }
        Some(cells[(mix(seed, 0xab0) % cells.len() as u64) as usize])
    }

    /// A cell a body can stand in within `r` blocks of `at`, by `seed`: on the ground, never
    /// up on a building.
    fn near_spot(&self, town: &Town, at: IVec3, r: i32, seed: u64) -> Option<IVec3> {
        for attempt in 0..12u64 {
            let h = mix(seed, 0x5907 + attempt);
            let dx = (h % (2 * r as u64 + 1)) as i32 - r;
            let dz = ((h >> 20) % (2 * r as u64 + 1)) as i32 - r;
            let column = at + IVec3::new(dx, 0, dz);
            if town.outdoor_column(column) && let Some(c) = self.standing_near(column, 4).filter(|&c| !town.up_on_a_building(c)) {
                return Some(c);
            }
        }
        town.outdoor_column(at).then(|| self.standing_near(at, 6)).flatten().filter(|&c| !town.up_on_a_building(c))
    }

    /// The cell nearest `at`'s height in its column, within `reach` up or down, where a
    /// body can stand.
    fn standing_near(&self, at: IVec3, reach: i32) -> Option<IVec3> {
        (0..=reach).flat_map(|d| [d, -d - 1]).map(|dy| at + IVec3::Y * dy).find(|&c| self.stands(c))
    }

    /// Whether a body can stand in `cell`: ground beneath, room for its head, no water.
    pub(crate) fn stands(&self, cell: IVec3) -> bool {
        let info = |c: IVec3| self.block(c).map(|b| self.content.blocks.info(b));
        let free = |c: IVec3| info(c).is_some_and(|i| !i.solid && i.fluid.is_none());
        free(cell) && free(cell + IVec3::Y) && info(cell - IVec3::Y).is_some_and(|i| i.solid)
    }

    /// The way from `from` to `to` through settlement `town`, as the cells it turns at
    /// (the last `to`): an A* over the cells a body can stand in, stepping up one block
    /// or down two, searching `search` cells at most; and how many it searched.
    fn way(&self, from: IVec3, to: IVec3, town: u64, search: u32) -> (Option<Vec<IVec3>>, u32) {
        let t = &self.villagers.towns[&town];
        let (flat, goal) = (IVec2::new(from.x, from.z), IVec2::new(to.x, to.z));
        // The settlement and a margin, stretched to take in both ends (a guard's quarry may
        // stand outside it); `search` bounds the work whatever the box.
        let (min, max) = (t.min.min(flat).min(goal) - 8, t.max.max(flat).max(goal) + 8);
        let start = [from, from + IVec3::Y, from - IVec3::Y].into_iter().find(|&c| self.stands(c)).unwrap_or(from);
        let h = |c: IVec3| {
            let d = (c - to).abs();
            let (a, b) = (d.x.max(d.z), d.x.min(d.z));
            (a - b) as f32 + b as f32 * 1.414 + d.y as f32 * 0.5
        };
        let mut open = std::collections::BinaryHeap::new();
        let mut came: FxHashMap<IVec3, (IVec3, f32)> = FxHashMap::default();
        came.insert(start, (start, 0.0));
        open.push(Node(h(start), start));
        let mut searched = 0;
        let mut found = None;
        while let Some(Node(_, c)) = open.pop() {
            if c == to || (c.x == to.x && c.z == to.z && (c.y - to.y).abs() <= 1) {
                found = Some(c);
                break;
            }
            searched += 1;
            if searched > search {
                return (None, searched);
            }
            let g = came[&c].1;
            for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)] {
                let side = IVec3::new(dx, 0, dz);
                let n = c + side;
                if n.x < min.x || n.x > max.x || n.z < min.y || n.z > max.y {
                    continue;
                }
                // Up one if there is room overhead to jump, else level, else down: down only
                // where it walks across at its own height first, its head clear (not off a
                // table under a doorway's lintel).
                let across = || self.passable(n) && self.passable(n + IVec3::Y);
                let Some(next) = [n, n + IVec3::Y, n - IVec3::Y, n - IVec3::Y * 2].into_iter().find(|&m| self.stands(m) && if m.y > c.y { self.passable(c + IVec3::Y * 2) } else { m.y == c.y || across() }) else { continue };
                // No cutting corners past walls.
                if dx != 0 && dz != 0 && !(self.passable(c + IVec3::new(dx, 0, 0)) && self.passable(c + IVec3::new(0, 0, dz)) && self.passable(c + IVec3::new(dx, 1, 0)) && self.passable(c + IVec3::new(0, 1, dz))) {
                    continue;
                }
                let cost = g + if dx != 0 && dz != 0 { 1.414 } else { 1.0 } + (next.y - c.y).abs() as f32 * 0.5;
                if came.get(&next).is_none_or(|&(_, old)| cost < old) {
                    came.insert(next, (c, cost));
                    open.push(Node(cost + h(next), next));
                }
            }
        }
        let Some(end) = found else { return (None, searched) };
        let mut cells = vec![end];
        let mut c = end;
        while c != start {
            c = came[&c].0;
            cells.push(c);
        }
        cells.reverse();
        // Only the turns, and the end.
        let mut turns = Vec::new();
        for w in 1..cells.len() {
            let last = w + 1 == cells.len();
            let bends = !last && (cells[w + 1] - cells[w]).xz() != (cells[w] - cells[w - 1]).xz();
            let climbs = !last && cells[w + 1].y != cells[w].y;
            if last || bends || climbs {
                turns.push(cells[w]);
            }
        }
        if turns.is_empty() {
            turns.push(end);
        }
        (Some(turns), searched)
    }

    fn passable(&self, cell: IVec3) -> bool {
        self.block(cell).is_some_and(|b| !self.content.blocks.info(b).solid)
    }

    /// Guards near a villager a player struck, or where one fell to them, fight that
    /// player, but for those home after giving up a chase.
    fn call_guards(&mut self, live: &LiveDef) {
        let tick = self.tick;
        let mut calls: Vec<(u64, Vec3, u32)> = Vec::new();
        let mut alarms: Vec<(u32, u64, usize)> = Vec::new();
        calls.append(&mut self.villagers.slain);
        for (&id, &(town, i)) in &self.villagers.by_creature {
            let Some(c) = self.creatures.live.get(&id) else { continue };
            if self.villagers.towns[&town].info.people[i].guard {
                continue;
            }
            if let Some(player) = c.mind.attacker() {
                calls.push((town, c.body.position, player));
                alarms.push((id, town, i));
            }
        }
        // Struck, they cry out (again no sooner than an `afraid` later).
        let afraid = ticks(self.overworld.settlement_people().react.afraid);
        for (id, town, i) in alarms {
            let person = &mut self.villagers.towns.get_mut(&town).expect("listed").people[i];
            if person.alarm_after <= tick {
                person.alarm_after = tick + afraid;
                self.bark(id, Bark::Alarm);
            }
        }
        for (town, at, player) in calls {
            // One slain where the town has since been let go of calls no one.
            let Some(t) = self.villagers.towns.get(&town) else { continue };
            let guards: Vec<u32> = t
                .people
                .iter()
                .zip(&t.info.people)
                .filter(|(p, r)| r.guard && p.calm_until <= tick)
                .filter_map(|(p, _)| p.creature)
                .collect();
            for g in guards {
                let Some(guard) = self.creatures.live.get_mut(&g) else { continue };
                if guard.body.position.distance(at) > live.help || guard.mind.attacker() == Some(player) {
                    continue;
                }
                let species = self.content.creatures.get(guard.species);
                guard.mind.hurt(species, Some(player), 1.0);
            }
        }
    }
}

/// A cell to search, by its estimated cost, cheapest first.
#[derive(PartialEq)]
struct Node(f32, IVec3);

impl Eq for Node {}

impl PartialOrd for Node {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

#[cfg(test)]
impl Villagers {
    /// What does not add up in who is whose, just after a look at the towns (`scan_towns`):
    /// a body two people share, one nobody has that is still listed, or a person whose body
    /// is not listed as theirs.
    pub(crate) fn muddled(&self) -> Option<String> {
        let mut bodies = BTreeMap::new();
        for (&town, t) in &self.towns {
            for (i, person) in t.people.iter().enumerate() {
                let Some(c) = person.creature else { continue };
                if let Some(other) = bodies.insert(c, (town, i)) {
                    return Some(format!("{other:?} and {:?} are both creature {c}", (town, i)));
                }
                if self.by_creature.get(&c) != Some(&(town, i)) {
                    return Some(format!("{:?} is creature {c}, listed as {:?}'s", (town, i), self.by_creature.get(&c)));
                }
            }
        }
        self.by_creature.iter().find(|(c, _)| !bodies.contains_key(c)).map(|(c, who)| format!("creature {c} is listed as {who:?}'s, who has another"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use voxmar_engine::block::BlockId;

    /// Flat, loaded floor and a one-room settlement: lifecycle tests need no travel,
    /// streaming, wall clock, or expensive settlement search.
    fn fixture(species: &str, count: usize) -> Server {
        use voxmar_engine::world::Column;
        use voxmar_worldgen::{CultureInfo, SettlementBuilding, SettlementFacing, people::Resident};
        let mut server = crate::test_server();
        server.world = Default::default();
        let mut column = Column::default();
        let stone = server.content.blocks.expect("base:stone");
        for x in 0..32 {
            for z in 0..32 {
                column.set_block(IVec3::new(x, 199, z), stone);
                column.set_block(IVec3::new(x, 200, z), BlockId::AIR);
            }
        }
        server.world.insert(ColumnPos::of_block(IVec3::ZERO), std::sync::Arc::new(column));
        server.day = TICKS_PER_DAY as f64 * 0.8;
        let routine = server.overworld.settlement_people().routine("worker").unwrap();
        let info = SettlementInfo {
            id: 1, name: ("Test".into(), "テスト".into()), size: "village".into(), style: "timber".into(), layout: "test".into(),
            centre: IVec3::new(8, 200, 8), levers: SettlementLevers { levers: [0.5; 5], axes: [0.5; 8] }, gates: vec![IVec2::new(8, 12)], lanes: Vec::new(),
            culture: CultureInfo { family: "hearth".into(), title: ("Hearth".into(), "炉辺".into()), second: None,
                quirks: Vec::new(), axes: [0.5; 8], dropped: Vec::new(), borrowed: Vec::new() },
            buildings: vec![SettlementBuilding { kind: BuildingKind::House, min: IVec2::new(4, 4), max: IVec2::new(12, 12), floor: 199,
                room: (6..=10).flat_map(|x| (6..=10).map(move |z| IVec2::new(x, z))).collect(), byre: Vec::new(),
                door: Some(IVec3::new(8, 200, 13)), facing: SettlementFacing::South, what: "cottage".into(), work: None, beds: Vec::new(), seats: Vec::new() }],
            people: (0..count).map(|i| Resident { species: species.into(), home: 0, work: None, routine, guard: species == "base:guard", seed: 100 + i as u64 }).collect(),
            walls: Vec::new(), wall_block: None,
        };
        server.villagers.remember_town(info, 12);
        server
    }

    /// Creature `id` has noticed player `player` (as `brain::think` would, the player in its
    /// sight or close by).
    fn notice(server: &mut Server, id: u32, player: u32) {
        server.creatures.live.get_mut(&id).unwrap().mind.noticed.push((player, 10.0, 0.0));
    }

    fn player(server: &mut Server) {
        let (_, connection) = voxmar_protocol::local_pair();
        let mut player = crate::player::Player::new(1, connection, Vec3::new(8.0, 200.0, 8.0), 2, server.tick, server.survival.max_health, &server.config.limits);
        player.joined = true;
        player.name = "Tëster".into();
        server.players.insert(1, player);
    }

    /// Sets the server's clock to the first time of day person 0 of settlement 1 is out in
    /// the open (not at home nor in bed).
    fn out_in_the_open(server: &mut Server) {
        let seed = mix(server.villagers.towns[&1].info.people[0].seed, 0);
        for step in 0..40 {
            server.day = TICKS_PER_DAY as f64 * step as f64 / 40.0;
            if !matches!(server.place_now(1, 0, seed).0, Place::Home | Place::Sleep) {
                return;
            }
        }
        panic!("never out of doors in a day");
    }

    /// A way down off a block (a table) into a doorway whose lintel is too low to walk
    /// under at the block's height is no way: there is none here, in a lane a block wide
    /// the block stops. Before: the way went over the table and down under the lintel, and
    /// whoever took it stood on the table for good. Without the lintel, it is a way.
    #[test]
    fn no_way_goes_down_off_a_block_under_a_lintel() {
        let mut server = fixture("base:villager", 1);
        let stone = server.content.blocks.expect("base:stone");
        // A lane a block wide along z = 20, walled to its head and shut at both ends, from
        // x = 18 to 24; a stone (the table) at x = 21 in it; a doorway at x = 20, two high
        // under a lintel.
        for x in 18..=24 {
            for y in 200..=202 {
                server.world.set_block(IVec3::new(x, y, 19), stone);
                server.world.set_block(IVec3::new(x, y, 21), stone);
            }
        }
        for y in 200..=202 {
            server.world.set_block(IVec3::new(17, y, 20), stone);
            server.world.set_block(IVec3::new(25, y, 20), stone);
        }
        server.world.set_block(IVec3::new(21, 200, 20), stone);
        server.world.set_block(IVec3::new(20, 202, 20), stone);
        let (from, to) = (IVec3::new(23, 200, 20), IVec3::new(18, 200, 20));
        assert!(server.way(from, to, 1, 8000).0.is_none(), "a way down off the stone under the lintel");
        server.world.set_block(IVec3::new(20, 202, 20), BlockId::AIR);
        assert!(server.way(from, to, 1, 8000).0.is_some(), "no way over the stone with no lintel");
    }

    /// Someone out of doors with a player stepping up to them stops where they stand, turns
    /// to them and greets them, once: their day waits until the greeting is over, and they
    /// greet no one again before `greet_every`.
    #[test]
    fn a_player_near_is_greeted_once_and_the_day_waits() {
        let mut server = fixture("base:villager", 1);
        out_in_the_open(&mut server);
        server.bring_out(1, 0);
        let id = server.villagers.towns[&1].people[0].creature.expect("out");
        let live = server.live();
        let react = server.overworld.settlement_people().react.clone();
        server.tick = 1_000;
        server.follow_day(id, 1, 0, &live);
        assert!(server.villagers.towns[&1].people[0].greeting.is_none(), "greeted no one");
        player(&mut server);
        let at = server.creatures.live[&id].body.position;
        server.players.get_mut(&1).unwrap().position = at + Vec3::new(react.greet - 1.0, 0.0, 0.0);
        // Noticed (close by, they hear them) but behind a wall: not seen, not greeted.
        notice(&mut server, id, 1);
        let wall: Vec<IVec3> = (0..3).map(|y| at.floor().as_ivec3() + IVec3::new(1, y, 0)).collect();
        let stone = server.content.blocks.expect("base:stone");
        wall.iter().for_each(|&cell| server.set_block(cell, stone));
        server.tick += 1;
        server.follow_day(id, 1, 0, &live);
        assert!(server.villagers.towns[&1].people[0].greeting.is_none(), "greeted a player through a wall");
        wall.iter().for_each(|&cell| server.set_block(cell, BlockId::AIR));
        server.tick += 1;
        server.follow_day(id, 1, 0, &live);
        let person = &server.villagers.towns[&1].people[0];
        let (whom, until) = person.greeting.expect("greeted the player");
        assert_eq!(whom, 1);
        let trip = person.trip.as_ref().unwrap();
        assert_eq!(trip.path, [at.floor().as_ivec3()], "walked on while greeting");
        assert!(trip.face.is_some_and(|f| f.x > at.x), "not turned to the player: {:?}", trip.face);
        let after = *person.greet_after.values().next().expect("the player's wait");
        server.tick = until - 1;
        server.follow_day(id, 1, 0, &live);
        assert_eq!(server.villagers.towns[&1].people[0].greet_after.values().copied().collect::<Vec<_>>(), [after], "greeted again within the greeting");
        server.tick = until;
        server.follow_day(id, 1, 0, &live);
        let person = &server.villagers.towns[&1].people[0];
        assert!(person.greeting.is_none(), "the greeting did not end");
        server.tick = after - 1;
        server.follow_day(id, 1, 0, &live);
        assert!(server.villagers.towns[&1].people[0].greeting.is_none(), "greeted again before greet_every");
        server.tick = after;
        server.follow_day(id, 1, 0, &live);
        assert!(server.villagers.towns[&1].people[0].greeting.is_some(), "no greeting once greet_every had passed");
    }

    /// A child who notices and sees a player within `people.react.treat` holding out food
    /// they like (their kind's `diet.favourite`) comes to stand by them, turned to them,
    /// while it is held: not to an empty hand, nor through a wall. Given one (`base:treat`),
    /// they take it, say thanks and go back to their day, and come for another no sooner
    /// than `treat_every`; wanting none just then, or offered what they do not like, they
    /// take nothing.
    #[test]
    fn a_child_comes_to_food_held_out_and_takes_one() {
        let mut server = fixture("base:child", 1);
        out_in_the_open(&mut server);
        server.bring_out(1, 0);
        let id = server.villagers.towns[&1].people[0].creature.expect("out");
        let live = server.live();
        let react = server.overworld.settlement_people().react.clone();
        assert!(react.treat > react.greet, "a treat is seen from no further than a greeting");
        let bread = server.content.blocks.expect("base:bread");
        let stick = server.content.blocks.expect("base:stick");
        assert!(server.content.creatures.get(server.creatures.live[&id].species).favourite.contains(&bread), "children like no bread");
        server.tick = 1_000;
        server.follow_day(id, 1, 0, &live);
        player(&mut server);
        let at = server.creatures.live[&id].body.position;
        let stand = at + Vec3::new(react.treat - 1.0, 0.0, 0.0);
        server.players.get_mut(&1).unwrap().position = stand;
        notice(&mut server, id, 1);
        let step = |server: &mut Server| {
            server.tick += 1;
            server.follow_day(id, 1, 0, &live);
        };
        let hold = |server: &mut Server, item: BlockId| {
            let p = server.players.get_mut(&1).unwrap();
            p.inventory = Default::default();
            p.inventory.add(item, 3);
            p.selected = 0;
        };
        // Empty-handed, or holding a stick: they keep to their day.
        step(&mut server);
        assert!(server.villagers.towns[&1].people[0].coaxed.is_none(), "came to an empty hand");
        hold(&mut server, stick);
        step(&mut server);
        assert!(server.villagers.towns[&1].people[0].coaxed.is_none(), "came to a stick");
        // Bread, behind a wall: not seen, not come to.
        hold(&mut server, bread);
        let wall: Vec<IVec3> = (0..3).map(|y| at.floor().as_ivec3() + IVec3::new(1, y, 0)).collect();
        let stone = server.content.blocks.expect("base:stone");
        wall.iter().for_each(|&cell| server.set_block(cell, stone));
        step(&mut server);
        assert!(server.villagers.towns[&1].people[0].coaxed.is_none(), "came to bread through a wall");
        wall.iter().for_each(|&cell| server.set_block(cell, BlockId::AIR));
        // Seen: they come and stand by the player, turned to them.
        step(&mut server);
        let person = &server.villagers.towns[&1].people[0];
        assert_eq!(person.coaxed, Some(1), "did not come to bread held out");
        let trip = person.trip.as_ref().unwrap();
        let to = trip.path.last().expect("nowhere to go").as_vec3() + Vec3::new(0.5, 0.0, 0.5);
        assert!(to.with_y(0.0).distance(stand.with_y(0.0)) <= 2.5, "not coming to stand by the player: {to}");
        assert!(trip.face.is_some_and(|f| f.x > at.x), "not turned to the player: {:?}", trip.face);
        // A wall between, once coming: they go round it, not into it.
        let wall: Vec<IVec3> = (-3..=3).flat_map(|z| (0..3).map(move |y| at.floor().as_ivec3() + IVec3::new(3, y, z))).collect();
        wall.iter().for_each(|&cell| server.set_block(cell, stone));
        server.players.get_mut(&1).unwrap().position = stand + Vec3::X * 2.0;
        step(&mut server);
        let person = &server.villagers.towns[&1].people[0];
        assert_eq!(person.coaxed, Some(1), "gave up for a wall that has a way round");
        let path = &person.trip.as_ref().unwrap().path;
        assert!(path.iter().all(|c| !wall.contains(c)), "walks into the wall: {path:?}");
        assert!(path.iter().any(|c| (c.z - at.z.floor() as i32).abs() > 3), "no way round the wall: {path:?}");
        wall.iter().for_each(|&cell| server.set_block(cell, BlockId::AIR));
        server.players.get_mut(&1).unwrap().position = stand;
        // Put away: back to their day; held out again, they come again.
        hold(&mut server, stick);
        step(&mut server);
        assert!(server.villagers.towns[&1].people[0].coaxed.is_none(), "kept coming once the bread was put away");
        hold(&mut server, bread);
        step(&mut server);
        assert_eq!(server.villagers.towns[&1].people[0].coaxed, Some(1), "did not come again");
        // Offered a stick: nothing taken.
        hold(&mut server, stick);
        server.treat(1, id);
        assert_eq!(server.players[&1].inventory.count(stick), 3, "took a stick");
        // Given bread: one taken, and back to their day.
        hold(&mut server, bread);
        server.treat(1, id);
        assert_eq!(server.players[&1].inventory.count(bread), 2, "did not take one loaf");
        step(&mut server);
        assert!(server.villagers.towns[&1].people[0].coaxed.is_none(), "still after bread once given some");
        // Another straight away (bread held again): none wanted, nothing taken, and they do
        // not come.
        hold(&mut server, bread);
        server.treat(1, id);
        assert_eq!(server.players[&1].inventory.count(bread), 3, "took a second treat within treat_every");
        let after = server.villagers.towns[&1].people[0].treated_after;
        server.tick = after - 2;
        step(&mut server);
        assert!(server.villagers.towns[&1].people[0].coaxed.is_none(), "came for another before treat_every");
        server.tick = after;
        step(&mut server);
        assert_eq!(server.villagers.towns[&1].people[0].coaxed, Some(1), "never came again after treat_every");
        // Come to the bread, they were not lured as a wild creature is.
        server.players.get_mut(&1).unwrap().position = at + Vec3::X;
        server.tick = server.tick.next_multiple_of(TICKS_PER_SECOND as u64);
        server.note_lured();
        assert!(server.players[&1].tallies.keys().all(|k| !k.contains("lured")), "a child counted as lured: {:?}", server.players[&1].tallies);
    }

    /// Food grown-ups do not care for draws none of them: only a kind that likes it comes.
    #[test]
    fn grown_ups_do_not_come_to_food_held_out() {
        let mut server = fixture("base:villager", 1);
        out_in_the_open(&mut server);
        server.bring_out(1, 0);
        let id = server.villagers.towns[&1].people[0].creature.expect("out");
        let live = server.live();
        let react = server.overworld.settlement_people().react.clone();
        let bread = server.content.blocks.expect("base:bread");
        assert!(server.content.creatures.get(server.creatures.live[&id].species).favourite.is_empty());
        server.tick = 1_000;
        server.follow_day(id, 1, 0, &live);
        player(&mut server);
        let at = server.creatures.live[&id].body.position;
        let p = server.players.get_mut(&1).unwrap();
        p.position = at + Vec3::new(react.treat - 1.0, 0.0, 0.0);
        p.inventory.add(bread, 3);
        p.selected = 0;
        notice(&mut server, id, 1);
        server.tick += 1;
        server.follow_day(id, 1, 0, &live);
        assert!(server.villagers.towns[&1].people[0].coaxed.is_none(), "a grown-up came to bread");
        server.treat(1, id);
        assert_eq!(server.players[&1].inventory.count(bread), 3, "a grown-up took a treat");
    }

    /// One whose home it is who sees a player break a furnishing the world set there (a
    /// village's barrel) within `people.react.scold` cries out and tells them it is theirs:
    /// not for one the player set down, not unseen behind a wall, not for a house that is
    /// not theirs, and to the same player again no sooner than `scold_every`.
    #[test]
    fn one_who_sees_their_furnishing_broken_speaks_up() {
        let mut server = fixture("base:villager", 2);
        // Person 1 lives in another house, out of the way.
        server.villagers.towns.get_mut(&1).unwrap().info.people[1].home = 1;
        {
            use voxmar_worldgen::{SettlementBuilding, SettlementFacing};
            server.villagers.towns.get_mut(&1).unwrap().info.buildings.push(SettlementBuilding { kind: BuildingKind::House, min: IVec2::new(20, 20), max: IVec2::new(26, 26), floor: 199,
                room: (21..=25).flat_map(|x| (21..=25).map(move |z| IVec2::new(x, z))).collect(), byre: Vec::new(),
                door: Some(IVec3::new(23, 200, 27)), facing: SettlementFacing::South, what: "cottage".into(), work: None, beds: Vec::new(), seats: Vec::new() });
        }
        out_in_the_open(&mut server);
        server.bring_out(1, 0);
        let id = server.villagers.towns[&1].people[0].creature.expect("out");
        let react = server.overworld.settlement_people().react.clone();
        assert!(react.scold > 0.0);
        server.tick = 1_000;
        let (client, connection) = voxmar_protocol::local_pair();
        let mut player = crate::player::Player::new(1, connection, Vec3::new(8.0, 200.0, 8.0), 2, server.tick, server.survival.max_health, &server.config.limits);
        player.joined = true;
        player.name = "Tëster".into();
        server.players.insert(1, player);
        // Their own home, in front of them.
        let at = Vec3::new(8.5, 200.0, 8.5);
        server.creatures.live.get_mut(&id).unwrap().body.position = at;
        let barrel = server.content.blocks.expect("base:barrel");
        let cell = at.floor().as_ivec3() + IVec3::new(2, 0, 0);
        let scolded = |server: &mut Server, placed: bool| {
            while let Ok(Some(_)) = client.try_recv() {}
            server.set_block(cell, barrel);
            let placed: Vec<IVec3> = if placed { vec![cell] } else { Vec::new() };
            server.drop_loot(1, &[cell], &placed);
            server.set_block(cell, BlockId::AIR);
            std::iter::from_fn(|| client.try_recv().ok().flatten()).any(|m| format!("{m:?}").contains("\"villager.scold\""))
        };
        // One the player set down: theirs to take.
        assert!(!scolded(&mut server, true), "scolded for the player's own barrel");
        // Behind a wall: unseen.
        let stone = server.content.blocks.expect("base:stone");
        let wall: Vec<IVec3> = (0..3).map(|y| at.floor().as_ivec3() + IVec3::new(1, y, 0)).collect();
        wall.iter().for_each(|&c| server.set_block(c, stone));
        assert!(!scolded(&mut server, false), "scolded for a barrel broken out of sight");
        wall.iter().for_each(|&c| server.set_block(c, BlockId::AIR));
        // Seen: they speak up, and cry out.
        assert!(scolded(&mut server, false), "said nothing seeing their barrel broken");
        // Again straight away: not twice.
        assert!(!scolded(&mut server, false), "scolded again within scold_every");
        server.tick += (react.scold_every * TICKS_PER_SECOND as f32) as u64 + 1;
        assert!(scolded(&mut server, false), "never scolded again after scold_every");
        // Another's house: not theirs, and its own folk are not about.
        server.tick += (react.scold_every * TICKS_PER_SECOND as f32) as u64 + 1;
        let other = IVec3::new(22, 200, 22);
        server.creatures.live.get_mut(&id).unwrap().body.position = other.as_vec3() + Vec3::new(-1.5, 0.0, 0.5);
        server.set_block(other, barrel);
        while let Ok(Some(_)) = client.try_recv() {}
        server.drop_loot(1, &[other], &[]);
        assert!(!std::iter::from_fn(|| client.try_recv().ok().flatten()).any(|m| format!("{m:?}").contains("\"villager.scold\"")), "scolded for another's barrel");
    }

    /// About the house, some stays (`people.sit` of them) are spent sitting at the table:
    /// each of a home's people on a seat of their own (in the order they live there), turned
    /// to the table, resting; the rest about the room as before. A home with no seat for
    /// them keeps them on their feet.
    #[test]
    fn at_home_they_sit_at_their_own_seats_by_the_table() {
        let mut server = fixture("base:villager", 3);
        let sit = server.overworld.settlement_people().sit;
        assert!(sit > 0.0 && sit < 1.0, "no share of stays at home spent sitting: {sit}");
        let stool = server.content.blocks.expect("base:oak_stool");
        let table = server.content.blocks.expect("base:oak_table");
        // Two seats either side of a table: the third person has none.
        let seats = [IVec3::new(7, 200, 8), IVec3::new(9, 200, 8)];
        seats.iter().for_each(|&s| server.set_block(s, stool));
        server.set_block(IVec3::new(8, 200, 8), table);
        server.villagers.towns.get_mut(&1).unwrap().info.buildings[0].seats = seats.to_vec();
        let live = server.live();
        for i in 0..3 {
            let mut sat = 0;
            for pick in 0..200u64 {
                let mut trip = Trip { place: Place::Home, slot: 0, day: 0, path: Vec::new(), step: 0, pose: Pose::Idle, face: None, next_spot: None, leg: 0, pace: 1.0, best: (f32::MAX, 0), retry: 0, pursuit: None };
                let Some(spot) = server.target(1, i, mix(100 + i as u64, pick), &mut trip, &live) else { panic!("nowhere at home") };
                if matches!(trip.pose, Pose::Resting | Pose::Eating) {
                    sat += 1;
                    assert!(i < 2, "person {i} sat with no seat of their own");
                    assert_eq!(spot, seats[i], "person {i} sat on another's seat");
                    let face = trip.face.expect("not turned to the table");
                    assert!((face.x - 8.5).abs() < 0.01 && (face.z - 8.5).abs() < 0.01, "person {i} not turned to the table: {face}");
                } else {
                    assert!(!seats.contains(&spot), "person {i} stood on a seat: {spot}");
                }
            }
            if i < 2 {
                let share = sat as f32 / 200.0;
                assert!((share - sit).abs() < 0.15, "person {i} sat {share} of stays, not about {sit}");
            }
        }
        // Bedtime never sends them to their seat.
        for pick in 0..50u64 {
            let mut trip = Trip { place: Place::Sleep, slot: 0, day: 0, path: Vec::new(), step: 0, pose: Pose::Idle, face: None, next_spot: None, leg: 0, pace: 1.0, best: (f32::MAX, 0), retry: 0, pursuit: None };
            let spot = server.target(1, 0, mix(100, pick), &mut trip, &live);
            assert!(spot.is_none_or(|s| !seats.contains(&s)), "went to sleep on a seat");
        }
    }

    /// At bedtime each of a home's people goes to a bed of their own (`Building::beds`, in
    /// the order they live there), lying on it; one with none, or whose bed is gone, sleeps
    /// about the room as before. Nobody is sent to a bed or a seat a player is in, and one
    /// resting on a seat or a bed that is broken, or that a player takes, gets up.
    #[test]
    fn they_sleep_in_their_own_beds_and_leave_seats_and_beds_players_take() {
        let mut server = fixture("base:villager", 3);
        let bed = server.content.blocks.expect("base:oak_bed");
        let stool = server.content.blocks.expect("base:oak_stool");
        let beds = [IVec3::new(6, 200, 6), IVec3::new(10, 200, 6)];
        beds.iter().for_each(|&b| server.set_block(b, bed));
        let seat = IVec3::new(7, 200, 9);
        server.set_block(seat, stool);
        let home = &mut server.villagers.towns.get_mut(&1).unwrap().info.buildings[0];
        (home.beds, home.seats) = (beds.to_vec(), vec![seat]);
        let live = server.live();
        let trip = |place: Place| Trip { place, slot: 0, day: 0, path: Vec::new(), step: 0, pose: Pose::Idle, face: None, next_spot: None, leg: 0, pace: 1.0, best: (f32::MAX, 0), retry: 0, pursuit: None };
        let sleeps = |server: &Server, i: usize| (0..40u64).map(|pick| server.target(1, i, mix(100 + i as u64, pick), &mut trip(Place::Sleep), &live)).collect::<Vec<_>>();
        for i in 0..2 {
            assert!(sleeps(&server, i).iter().all(|&s| s == Some(beds[i] + IVec3::Y)), "person {i} did not go to their own bed: {:?}", sleeps(&server, i));
        }
        assert!(sleeps(&server, 2).iter().all(|s| s.is_some_and(|s| !beds.iter().any(|&b| s.xz() == b.xz()))), "person 2, with no bed, slept on another's");
        // A player lying in person 1's bed: they sleep elsewhere.
        player(&mut server);
        server.players.get_mut(&1).unwrap().position = (beds[1] + IVec3::Y).as_vec3() + Vec3::new(0.5, -0.4, 0.5);
        assert!(sleeps(&server, 1).iter().all(|s| s.is_some_and(|s| s.xz() != beds[1].xz())), "sent to a bed a player lies in");
        server.players.get_mut(&1).unwrap().position = Vec3::new(20.5, 200.0, 20.5);
        // A player sitting on person 0's seat: they never go to sit there.
        server.players.get_mut(&1).unwrap().vitals.seated = Some(seat);
        assert!(server.own_seat(&server.villagers.towns[&1], 0).is_none(), "sent to a seat a player sits on");
        server.players.get_mut(&1).unwrap().vitals.seated = None;
        let (feet, _) = server.own_seat(&server.villagers.towns[&1], 0).expect("their seat");
        // Sat, then the seat broken under them: up at once.
        let mut sat = trip(Place::Home);
        (sat.path, sat.pose, sat.next_spot) = (vec![feet], Pose::Resting, Some(server.tick + 1_000));
        server.villagers.towns.get_mut(&1).unwrap().people[0].trip = Some(sat);
        server.rest_gone(1, 0);
        assert_eq!(server.villagers.towns[&1].people[0].trip.as_ref().unwrap().next_spot, Some(server.tick + 1_000), "got up from a seat still there");
        server.set_block(seat, BlockId::AIR);
        server.rest_gone(1, 0);
        assert_eq!(server.villagers.towns[&1].people[0].trip.as_ref().unwrap().next_spot, Some(server.tick), "still sitting on a broken seat");
        // Abed, then the bed broken: up, to sleep about the room.
        let mut abed = trip(Place::Sleep);
        (abed.path, abed.pose) = (vec![beds[0] + IVec3::Y], Pose::Resting);
        server.villagers.towns.get_mut(&1).unwrap().people[0].trip = Some(abed);
        server.rest_gone(1, 0);
        assert_eq!(server.villagers.towns[&1].people[0].trip.as_ref().unwrap().next_spot, None, "got up from a bed still there");
        server.set_block(beds[0], BlockId::AIR);
        server.rest_gone(1, 0);
        assert_eq!(server.villagers.towns[&1].people[0].trip.as_ref().unwrap().next_spot, Some(server.tick), "still lying where a broken bed was");
    }

    /// The wait to greet again is each player's own; and one struck stops greeting the
    /// player who struck them, and greets no one while they remember the blow.
    #[test]
    fn the_greeting_wait_is_each_players_and_the_struck_greet_no_one() {
        let mut server = fixture("base:villager", 1);
        out_in_the_open(&mut server);
        server.bring_out(1, 0);
        let id = server.villagers.towns[&1].people[0].creature.expect("out");
        let live = server.live();
        let react = server.overworld.settlement_people().react.clone();
        server.tick = 1_000;
        player(&mut server);
        let at = server.creatures.live[&id].body.position;
        server.players.get_mut(&1).unwrap().position = at + Vec3::new(react.greet - 1.0, 0.0, 0.0);
        notice(&mut server, id, 1);
        server.follow_day(id, 1, 0, &live);
        let (_, until) = server.villagers.towns[&1].people[0].greeting.expect("greeted the first player");
        // The first gone and another come, after the greeting and well within the first's wait.
        server.players.remove(&1);
        server.tick = until;
        server.follow_day(id, 1, 0, &live);
        let (_, connection) = voxmar_protocol::local_pair();
        let mut other = crate::player::Player::new(2, connection, at + Vec3::new(react.greet - 1.0, 0.0, 0.0), 2, server.tick, server.survival.max_health, &server.config.limits);
        other.joined = true;
        other.name = "Other".into();
        server.players.insert(2, other);
        notice(&mut server, id, 2);
        server.tick += 1;
        server.follow_day(id, 1, 0, &live);
        let (whom, _) = server.villagers.towns[&1].people[0].greeting.expect("the second player waited on the first's greeting");
        assert_eq!(whom, 2);
        // Struck by them: the greeting ends there, and no one is greeted while it is remembered.
        server.creatures.live.get_mut(&id).unwrap().mind.remember(voxmar_engine::creature::brain::Memory::HurtBy(2), 30.0);
        server.tick += 1;
        server.follow_day(id, 1, 0, &live);
        let person = &server.villagers.towns[&1].people[0];
        assert!(person.greeting.is_none(), "still greeting the player who struck them");
        let eyes = server.players[&2].position + Vec3::new(0.0, 1.6, 0.0);
        assert!(person.trip.as_ref().is_none_or(|t| t.face != Some(eyes)), "still facing the player who struck them");
        server.tick += ticks(react.greet_every) + 1;
        server.follow_day(id, 1, 0, &live);
        assert!(server.villagers.towns[&1].people[0].greeting.is_none(), "greeted while running from a blow");
    }

    /// Two neighbours out and about who see each other stop and talk: both stand turned to
    /// each other for `chat_for`, then go on with their day, and stop to talk no sooner
    /// than `chat_every`. Guards keep watch and talk to no one.
    #[test]
    fn neighbours_who_meet_stop_to_talk_but_not_guards() {
        for (species, talk) in [("base:villager", true), ("base:guard", false)] {
            let mut server = fixture(species, 2);
            // A time of day both are out of doors.
            let seeds: Vec<u64> = (0..2).map(|i| mix(server.villagers.towns[&1].info.people[i].seed, 0)).collect();
            let out = (0..40).map(|step| TICKS_PER_DAY as f64 * step as f64 / 40.0).find(|&day| {
                server.day = day;
                (0..2).all(|i| !matches!(server.place_now(1, i, seeds[i]).0, Place::Home | Place::Sleep))
            });
            server.day = out.expect("never both out of doors in a day");
            server.bring_out(1, 0);
            server.bring_out(1, 1);
            let ids: Vec<u32> = (0..2).map(|i| server.villagers.towns[&1].people[i].creature.expect("out")).collect();
            let live = server.live();
            let react = server.overworld.settlement_people().react.clone();
            server.tick = 1_000;
            for i in 0..2 {
                server.follow_day(ids[i], 1, i, &live);
            }
            let at = server.creatures.live[&ids[0]].body.position;
            server.creatures.live.get_mut(&ids[1]).unwrap().body.position = at + Vec3::new(react.chat - 0.5, 0.0, 0.0);
            server.tick += 1;
            server.follow_day(ids[0], 1, 0, &live);
            let people = &server.villagers.towns[&1].people;
            if !talk {
                assert!(people.iter().all(|p| p.chat.is_none()), "{species} stopped to talk");
                continue;
            }
            assert_eq!(people[0].chat.map(|c| c.0), Some(ids[1]), "did not stop to talk");
            assert_eq!(people[1].chat.map(|c| c.0), Some(ids[0]), "the neighbour did not stop");
            for i in 0..2 {
                let other = &server.creatures.live[&ids[1 - i]];
                let face = people[i].trip.as_ref().and_then(|t| t.face).expect("turned to no one");
                assert!(face.with_y(0.0).distance(other.body.position.with_y(0.0)) < 0.01, "not turned to the neighbour");
            }
            // Talk goes on while it lasts, then both go on with their day.
            let until = people[0].chat.unwrap().1;
            server.tick = until - 1;
            for i in 0..2 {
                assert!(server.react(ids[i], 1, i, server.creatures.live[&ids[i]].body.position, &react, &server.live()), "stopped talking early");
            }
            server.tick = until;
            for i in 0..2 {
                server.follow_day(ids[i], 1, i, &live);
            }
            let people = &server.villagers.towns[&1].people;
            assert!(people.iter().all(|p| p.chat.is_none() && p.trip.as_ref().is_none_or(|t| t.face.is_none())), "still talking");
            // Still side by side, within `chat_every`: no more talk.
            let at = server.creatures.live[&ids[0]].body.position;
            server.creatures.live.get_mut(&ids[1]).unwrap().body.position = at + Vec3::new(1.0, 0.0, 0.0);
            server.tick += 1;
            server.follow_day(ids[0], 1, 0, &live);
            assert!(server.villagers.towns[&1].people[0].chat.is_none(), "talked again within chat_every");
            // A `chat` of 0 talks never, even side by side on one spot.
            let mut never = react.clone();
            never.chat = 0.0;
            server.creatures.live.get_mut(&ids[1]).unwrap().body.position = at;
            server.tick += ticks(react.chat_every) + 1;
            assert!(!server.talk(ids[0], 1, 0, at, &never, true), "talked with a chat of 0");
            assert!(server.talk(ids[0], 1, 0, at, &react, true), "side by side with the real settings, no talk");
        }
    }

    /// A monster near sends folk home crying out for `afraid`; a guard stands its ground.
    #[test]
    fn a_monster_near_sends_folk_home_but_not_guards() {
        for (species, frightened) in [("base:villager", true), ("base:guard", false)] {
            let mut server = fixture(species, 1);
            out_in_the_open(&mut server);
            server.bring_out(1, 0);
            let id = server.villagers.towns[&1].people[0].creature.expect("out");
            let live = server.live();
            server.tick = 1_000;
            let (before, _, _) = server.place_now(1, 0, server.creatures.live[&id].seed);
            assert_ne!(before, Place::Home, "{species}: home already");
            let monster = server.content.creatures.id("base:shambler").expect("a monster");
            let at = server.creatures.live[&id].body.position;
            server.place_creature(monster, at + Vec3::new(3.0, 0.0, 0.0), 9, 0.0).expect("placed");
            server.follow_day(id, 1, 0, &live);
            let afraid = server.villagers.towns[&1].people[0].afraid_until > server.tick;
            assert_eq!(afraid, frightened, "{species}: afraid {afraid}");
            let (place, _, _) = server.place_now(1, 0, server.creatures.live[&id].seed);
            assert_eq!(place == Place::Home, frightened, "{species} goes to {place:?}");
        }
    }

    /// A smith at the smithy stands beside the anvil (`works` of `people.ron`) turned to it,
    /// each at a side of their own; with none there, about the smithy as anyone would.
    #[test]
    fn they_work_at_their_calling_s_own_station() {
        let mut server = fixture("base:smith", 2);
        let anvil = IVec3::new(8, 200, 8);
        let trip = || Trip { place: Place::Work, slot: 0, day: 0, path: Vec::new(), step: 0, pose: Pose::Idle, face: None, next_spot: None, leg: 0, pace: 1.0, best: (f32::MAX, 0), retry: 0, pursuit: None };
        for person in &mut server.villagers.towns.get_mut(&1).unwrap().info.people {
            person.work = Some(0);
        }
        let live = server.live();
        let mut about = trip();
        assert!(server.target(1, 0, 5, &mut about, &live).is_some() && about.pose == Pose::Working);
        let block = server.content.blocks.expect("base:polished_basalt");
        server.set_block(anvil, block);
        let (mut first, mut there) = (None, 0);
        for pick in 0..100u64 {
            let mut at = trip();
            let spot = server.target(1, 0, mix(3, pick), &mut at, &live).expect("nowhere to work");
            if at.face.is_none_or(|f| f.y != 201.0) {
                continue;
            }
            there += 1;
            assert!(first.is_none_or(|f| f == spot), "about the anvil in a day");
            assert_eq!((spot - anvil).abs().element_sum(), 1, "the smith at {spot}, the anvil at {anvil}");
            assert!(at.pose == Pose::Working && at.face.is_some_and(|f| f.xz() == Vec2::new(8.5, 8.5)), "not turned to it: {:?}", at.face);
            first = Some(spot);
        }
        assert!((70..100).contains(&there), "at the anvil {there} times of 100");
        // Where one works, no other does.
        let person = &mut server.villagers.towns.get_mut(&1).unwrap().people[0];
        (person.creature, person.trip) = (Some(77), Some(Trip { path: vec![first.unwrap()], ..trip() }));
        for pick in 0..20u64 {
            assert_ne!(server.target(1, 1, mix(4, pick), &mut trip(), &live), first, "two at one side of the anvil");
        }
    }

    /// One frightened runs home and cowers there; in the rain they hurry in.
    #[test]
    fn the_frightened_cower_at_home_and_rain_hurries_them() {
        let mut server = fixture("base:villager", 1);
        let live = server.live();
        let home = |server: &Server| {
            let mut trip = Trip { place: Place::Home, slot: 0, day: 0, path: Vec::new(), step: 0, pose: Pose::Idle, face: None, next_spot: None, leg: 0, pace: 1.0, best: (f32::MAX, 0), retry: 0, pursuit: None };
            server.target(1, 0, 9, &mut trip, &live).expect("nowhere at home");
            (trip.pose, trip.pace)
        };
        assert_eq!(home(&server).1, 1.0);
        server.villagers.towns.get_mut(&1).unwrap().raining = true;
        assert_eq!(home(&server).1, HURRY);
        let tick = server.tick;
        server.villagers.towns.get_mut(&1).unwrap().people[0].afraid_until = tick + 100;
        assert_eq!(home(&server), (Pose::Cowering, FLIGHT));
    }

    /// On the square people gather in a round of talk, each at a place of their own, turned to
    /// its middle, and talk once there is someone to talk to.
    #[test]
    fn on_the_square_they_stand_together_and_talk() {
        let mut server = fixture("base:villager", 6);
        // The house is out of the way of the square.
        server.villagers.towns.get_mut(&1).unwrap().info.centre = IVec3::new(22, 200, 22);
        let live = server.live();
        let (mut spots, mut talking) = (Vec::new(), 0);
        for i in 0..6 {
            let mut trip = Trip { place: Place::Square, slot: 0, day: 0, path: Vec::new(), step: 0, pose: Pose::Idle, face: None, next_spot: None, leg: 0, pace: 1.0, best: (f32::MAX, 0), retry: 0, pursuit: None };
            let spot = server.target(1, i, mix(40 + i as u64, 3), &mut trip, &live).expect("nowhere on the square");
            assert!(!spots.contains(&spot), "two on one spot: {spot}");
            if trip.pose == Pose::Talking {
                talking += 1;
                let face = trip.face.expect("turned to no one").floor().as_ivec3();
                assert!(spots.iter().any(|s: &IVec3| (*s - spot).abs().max_element() <= 2) && (face - spot).with_y(0).abs().max_element() == 1, "{spot} faces {face}");
            }
            spots.push(spot);
            trip.path = vec![spot];
            let person = &mut server.villagers.towns.get_mut(&1).unwrap().people[i];
            (person.creature, person.trip) = (Some(900 + i as u32), Some(trip));
        }
        assert!(talking >= 2, "{talking} of six talked");
    }

    /// One at a meal greets a player from their seat; one at their work looks up from it, and
    /// goes back to it as it was.
    #[test]
    fn a_greeting_unseats_no_one_and_work_is_gone_back_to() {
        let mut server = fixture("base:villager", 1);
        out_in_the_open(&mut server);
        server.bring_out(1, 0);
        let id = server.villagers.towns[&1].people[0].creature.expect("out");
        let live = server.live();
        server.tick = 1_000;
        server.follow_day(id, 1, 0, &live);
        player(&mut server);
        let at = server.creatures.live[&id].body.position;
        server.players.get_mut(&1).unwrap().position = at + Vec3::new(2.0, 0.0, 0.0);
        let anvil = Some(at + Vec3::new(0.0, 1.0, 1.0));
        for pose in [Pose::Eating, Pose::Working, Pose::Idle] {
            let person = &mut server.villagers.towns.get_mut(&1).unwrap().people[0];
            person.greet_after.clear();
            let trip = person.trip.as_mut().unwrap();
            (trip.path, trip.step, trip.pose, trip.face, trip.next_spot) = (vec![at.floor().as_ivec3()], 0, pose, anvil, Some(90_000));
            notice(&mut server, id, 1);
            server.tick += 1;
            server.follow_day(id, 1, 0, &live);
            let person = &server.villagers.towns[&1].people[0];
            assert_eq!(person.greet_after.len(), 1, "{pose:?}: no greeting");
            assert_eq!(person.trip.as_ref().unwrap().pose, if pose == Pose::Eating { pose } else { Pose::Talking });
            if let Some((_, until)) = person.greeting {
                server.tick = until;
                server.follow_day(id, 1, 0, &live);
            }
            let trip = server.villagers.towns[&1].people[0].trip.as_ref().unwrap();
            assert_eq!((trip.pose, trip.face, trip.next_spot), (pose, anvil, Some(90_000)), "not back to it");
        }
    }

    /// `/creatures visit`: before one of a calling or at something, in the clear, not in them.
    #[test]
    fn an_admin_may_stand_before_one_of_a_calling() {
        let mut server = fixture("base:smith", 1);
        server.bring_out(1, 0);
        let id = server.villagers.towns[&1].people[0].creature.expect("out");
        let at = server.creatures.live[&id].body.position;
        let spot = server.beside_one(at, "smith").expect("no room by the smith");
        assert!((1.8..4.4).contains(&spot.distance(at)), "{spot} from {at}");
        assert_eq!(server.beside_one(at, "baker"), None);
    }

    /// The people of `cultures.ron` are known by number, and every calling's station is a
    /// block there is.
    #[test]
    fn the_callings_know_their_stations_and_peoples() {
        let content = crate::test_content();
        let callings = Callings::of(&content);
        assert!(callings.folk.len() >= 17 && callings.folk.values().all(|&n| n > 0), "{:?}", callings.folk);
        for name in ["smith", "baker", "farmer", "priest", "fisher", "woodcutter", "innkeeper", "tanner"] {
            let id = content.creatures.id(&format!("base:{name}")).unwrap();
            assert!(callings.stations.get(&id).is_some_and(|s| s.iter().all(|blocks| !blocks.is_empty())), "{name} has no station");
        }
    }

    /// A bark reaches the players within its own `barking` range who see the one barking
    /// (an alarm farther than a greeting), the same bark to the same player once in
    /// `barking.every` (another bark, or another player, waits on nothing), and an admin's
    /// `/creatures bark` heeds neither.
    #[test]
    fn a_bark_carries_its_range_and_waits_per_player() {
        use voxmar_protocol::ServerMessage;
        let mut server = fixture("base:villager", 1);
        server.bring_out(1, 0);
        let id = server.villagers.towns[&1].people[0].creature.expect("out");
        let at = server.creatures.live[&id].body.position;
        let barking = server.content.creatures.get(server.creatures.live[&id].species).def.barking;
        server.tick = 1_000;
        let mut ears = Vec::new();
        for (n, off) in [(1u32, 2.0), (2, barking.greet - 1.0), (3, barking.greet + 1.0), (4, barking.alarm + 1.0)] {
            let (client, connection) = voxmar_protocol::local_pair();
            let mut p = crate::player::Player::new(n, connection, at + Vec3::new(off, 0.0, 0.0), 2, server.tick, server.survival.max_health, &server.config.limits);
            p.joined = true;
            p.name = format!("P{n}");
            server.players.insert(n, p);
            server.creatures.show(n, id);
            ears.push(client);
        }
        let heard = |ears: &[voxmar_protocol::ClientConnection]| -> Vec<Vec<Bark>> {
            ears.iter().map(|c| std::iter::from_fn(|| c.try_recv().ok().flatten()).filter_map(|m| match m { ServerMessage::Bark { creature, bark } if creature == id => Some(bark), _ => None }).collect()).collect()
        };
        server.bark(id, Bark::Greet);
        server.bark(id, Bark::Greet);
        server.bark(id, Bark::Alarm);
        assert!(barking.alarm > barking.greet + 1.0, "an alarm carries no farther than a greeting");
        assert_eq!(heard(&ears), [vec![Bark::Greet, Bark::Alarm], vec![Bark::Greet, Bark::Alarm], vec![Bark::Alarm], vec![]], "within range once each, a greeting's range out only the alarm, past the alarm's nothing");
        assert!(barking.content > 2.0 && barking.content < barking.greet - 1.0, "a content hum carries as far as a greeting");
        server.bark(id, Bark::Content);
        assert_eq!(heard(&ears), [vec![Bark::Content], vec![], vec![], vec![]], "a content hum past its range");
        server.tick += ticks(barking.every) - 1;
        server.bark(id, Bark::Greet);
        assert_eq!(heard(&ears), [vec![], vec![], vec![], vec![]], "greeted again within `every`");
        server.bark_command(at, "greet");
        assert_eq!(heard(&ears), [vec![Bark::Greet], vec![Bark::Greet], vec![Bark::Greet], vec![Bark::Greet]], "the command waited, or kept to the range");
        server.tick += ticks(barking.every) + 1;
        server.bark(id, Bark::Greet);
        assert_eq!(heard(&ears)[1], [Bark::Greet], "never greeted again after `every`");
    }

    /// Someone abed with a monster near sleeps on: fright sends folk home, and they are home.
    #[test]
    fn a_monster_near_leaves_sleepers_abed() {
        let mut server = fixture("base:villager", 1);
        let seed = mix(server.villagers.towns[&1].info.people[0].seed, 0);
        let night = (0..40).map(|step| TICKS_PER_DAY as f64 * step as f64 / 40.0).find(|&day| {
            server.day = day;
            server.place_now(1, 0, seed).0 == Place::Sleep
        });
        server.day = night.expect("never abed in a day");
        server.bring_out(1, 0);
        let id = server.villagers.towns[&1].people[0].creature.expect("out");
        let live = server.live();
        server.tick = 1_000;
        server.follow_day(id, 1, 0, &live);
        assert_eq!(server.villagers.towns[&1].people[0].trip.as_ref().map(|t| t.place), Some(Place::Sleep), "not abed");
        let monster = server.content.creatures.id("base:shambler").expect("a monster");
        let at = server.creatures.live[&id].body.position;
        server.place_creature(monster, at + Vec3::new(2.0, 0.0, 0.0), 9, 0.0).expect("placed");
        server.tick += 1;
        server.follow_day(id, 1, 0, &live);
        assert!(server.villagers.towns[&1].people[0].afraid_until <= server.tick, "a sleeper frightened");
        assert_eq!(server.villagers.towns[&1].people[0].trip.as_ref().map(|t| t.place), Some(Place::Sleep), "got up for a monster");
        // And one frightened before bedtime goes to bed when the day says, not home to stand.
        server.villagers.towns.get_mut(&1).unwrap().people[0].afraid_until = server.tick + 100;
        assert_eq!(server.place_now(1, 0, seed).0, Place::Sleep, "kept from bed by a fright");
    }

    /// Reaching their bed they sigh content once a night, though the night's sleep runs
    /// past midnight and its trip is planned again on the new day.
    #[test]
    fn a_bedtime_sigh_comes_once_a_night() {
        let mut server = fixture("base:villager", 1);
        let seed = mix(server.villagers.towns[&1].info.people[0].seed, 0);
        let night = (0..40).map(|step| TICKS_PER_DAY as f64 * step as f64 / 40.0).find(|&day| {
            server.day = day;
            server.place_now(1, 0, seed).0 == Place::Sleep
        });
        server.day = night.expect("never abed in a day");
        server.bring_out(1, 0);
        let id = server.villagers.towns[&1].people[0].creature.expect("out");
        let live = server.live();
        server.tick = 1_000;
        for _ in 0..3 {
            server.tick += 1;
            server.follow_day(id, 1, 0, &live);
        }
        let first = server.villagers.towns[&1].people[0].sighed.expect("no sigh in bed");
        // A new day's trip to the same bed, a moment on.
        server.villagers.towns.get_mut(&1).unwrap().people[0].trip = None;
        server.day += 0.01 * TICKS_PER_DAY as f64;
        for _ in 0..3 {
            server.tick += 1;
            server.follow_day(id, 1, 0, &live);
        }
        assert_eq!(server.villagers.towns[&1].people[0].sighed, Some(first), "sighed again the same night");
    }

    /// One still on the way to bed who sees a monster takes fright (and cries out), and
    /// still goes to bed.
    #[test]
    fn a_monster_near_frightens_one_on_the_way_to_bed() {
        let mut server = fixture("base:villager", 1);
        let seed = mix(server.villagers.towns[&1].info.people[0].seed, 0);
        let night = (0..40).map(|step| TICKS_PER_DAY as f64 * step as f64 / 40.0).find(|&day| {
            server.day = day;
            server.place_now(1, 0, seed).0 == Place::Sleep
        });
        server.day = night.expect("never abed in a day");
        server.bring_out(1, 0);
        let id = server.villagers.towns[&1].people[0].creature.expect("out");
        let live = server.live();
        server.tick = 1_000;
        server.follow_day(id, 1, 0, &live);
        // Out of the house, on the way back to bed.
        let bed = server.villagers.towns[&1].people[0].trip.as_ref().and_then(|t| t.path.last().copied()).expect("a way to bed");
        let away = bed.as_vec3() + Vec3::new(0.5, 0.0, 6.5);
        server.creatures.live.get_mut(&id).unwrap().body.position = away;
        let monster = server.content.creatures.id("base:shambler").expect("a monster");
        server.place_creature(monster, away + Vec3::new(2.0, 0.0, 0.0), 9, 0.0).expect("placed");
        server.tick += 1;
        server.follow_day(id, 1, 0, &live);
        assert!(server.villagers.towns[&1].people[0].afraid_until > server.tick, "one on the way to bed was not frightened");
        assert_eq!(server.place_now(1, 0, seed).0, Place::Sleep, "frightened from going to bed");
    }

    /// Lines of `key` the player's client has been sent since last asked.
    fn told(client: &voxmar_protocol::ClientConnection, key: &str) -> usize {
        let mut n = 0;
        while let Ok(Some(message)) = client.try_recv() {
            // Said in the speech line (`wander.said`), its text the key.
            if let voxmar_protocol::ServerMessage::Chat { text, .. } = message
                && format!("{text:?}").contains(&format!("{key:?}"))
            {
                n += 1;
            }
        }
        n
    }

    /// A player found in a home at night by one of its people who sees them is told to
    /// leave, with a cry, once in `intruder_every`; by day, or outside the house, no one
    /// minds them.
    #[test]
    fn a_stranger_in_a_home_at_night_is_told_to_leave() {
        let mut server = fixture("base:villager", 1);
        let seed = mix(server.villagers.towns[&1].info.people[0].seed, 0);
        let night = (0..40).map(|step| TICKS_PER_DAY as f64 * step as f64 / 40.0).find(|&day| {
            server.day = day;
            server.night() && server.place_now(1, 0, seed).0 == Place::Sleep
        });
        server.day = night.expect("never abed at night");
        server.bring_out(1, 0);
        let id = server.villagers.towns[&1].people[0].creature.expect("out");
        let live = server.live();
        let react = server.overworld.settlement_people().react.clone();
        server.tick = 1_000;
        let (client, connection) = voxmar_protocol::local_pair();
        // At the door, outside the house (its room is 6..=10 each way).
        let mut player = crate::player::Player::new(1, connection, Vec3::new(8.5, 200.0, 14.5), 2, server.tick, server.survival.max_health, &server.config.limits);
        player.joined = true;
        player.name = "Tëster".into();
        server.players.insert(1, player);
        server.creatures.live.get_mut(&id).unwrap().body.position = Vec3::new(7.5, 200.0, 7.5);
        server.follow_day(id, 1, 0, &live);
        server.tick += 1;
        server.follow_day(id, 1, 0, &live);
        assert_eq!(told(&client, "villager.leave"), 0, "told to leave from outside the house");
        // Over the house (on its roof, or flying over), at night: not inside it.
        server.players.get_mut(&1).unwrap().position = Vec3::new(9.5, 205.0, 9.5);
        server.tick += 1;
        server.follow_day(id, 1, 0, &live);
        assert_eq!(told(&client, "villager.leave"), 0, "told to leave from above the house");
        // Inside, at night.
        server.players.get_mut(&1).unwrap().position = Vec3::new(9.5, 200.0, 9.5);
        server.tick += 1;
        server.follow_day(id, 1, 0, &live);
        assert_eq!(told(&client, "villager.leave"), 1, "not told to leave a home at night");
        server.tick += 1;
        server.follow_day(id, 1, 0, &live);
        assert_eq!(told(&client, "villager.leave"), 0, "told again straight away");
        server.tick += ticks(react.intruder_every);
        server.follow_day(id, 1, 0, &live);
        assert_eq!(told(&client, "villager.leave"), 1, "not told again after intruder_every");
        // Behind a partition, past the wait: not seen, not told.
        let stone = server.content.blocks.expect("base:stone");
        let wall: Vec<IVec3> = (6..=10).flat_map(|z| (200..203).map(move |y| IVec3::new(8, y, z))).collect();
        wall.iter().for_each(|&cell| server.set_block(cell, stone));
        server.tick += ticks(react.intruder_every);
        server.follow_day(id, 1, 0, &live);
        assert_eq!(told(&client, "villager.leave"), 0, "told by one who could not see them");
        wall.iter().for_each(|&cell| server.set_block(cell, BlockId::AIR));
        // In a far wing of the house, farther than they see: not told.
        let sight = server.content.creatures.get(server.creatures.live[&id].species).def.senses.sight;
        let far = server.creatures.live[&id].body.position + Vec3::new(0.0, 0.0, sight + 1.0);
        server.villagers.towns.get_mut(&1).unwrap().info.buildings[0].room.push(far.floor().as_ivec3().xz());
        server.players.get_mut(&1).unwrap().position = far;
        server.tick += ticks(react.intruder_every);
        server.follow_day(id, 1, 0, &live);
        assert_eq!(told(&client, "villager.leave"), 0, "told from farther than they see");
        server.players.get_mut(&1).unwrap().position = Vec3::new(9.5, 200.0, 9.5);
        // Abed still after sunrise (routines keep some in bed into the morning): day, and a
        // visitor is let be.
        let dawn = (0..400).map(|step| TICKS_PER_DAY as f64 * step as f64 / 400.0).find(|&day| {
            server.day = day;
            !server.night() && server.place_now(1, 0, seed).0 == Place::Sleep
        });
        server.day = dawn.expect("no one abed after sunrise: the dawn case tests nothing");
        server.villagers.towns.get_mut(&1).unwrap().people[0].trip = None;
        server.creatures.live.get_mut(&id).unwrap().body.position = Vec3::new(7.5, 200.0, 7.5);
        for _ in 0..2 {
            server.tick += ticks(react.intruder_every);
            server.follow_day(id, 1, 0, &live);
        }
        assert_eq!(server.villagers.towns[&1].people[0].trip.as_ref().map(|t| t.place), Some(Place::Sleep), "not abed at dawn");
        assert_eq!(told(&client, "villager.leave"), 0, "told to leave at dawn, by day");
        // By day a visitor in the house is let be.
        out_in_the_open(&mut server);
        server.villagers.towns.get_mut(&1).unwrap().people[0].trip = None;
        server.players.get_mut(&1).unwrap().position = Vec3::new(9.5, 200.0, 9.5);
        server.creatures.live.get_mut(&id).unwrap().body.position = Vec3::new(7.5, 200.0, 7.5);
        for _ in 0..2 {
            server.tick += ticks(react.intruder_every);
            server.follow_day(id, 1, 0, &live);
        }
        assert_eq!(told(&client, "villager.leave"), 0, "told to leave by day");
    }

    /// A monster near but out of sight (under the floor, as in a cave below the square)
    /// frightens no one: fear goes by the same look as everything a creature sees.
    #[test]
    fn a_monster_unseen_under_the_floor_frightens_no_one() {
        let mut server = fixture("base:villager", 1);
        out_in_the_open(&mut server);
        server.bring_out(1, 0);
        let id = server.villagers.towns[&1].people[0].creature.expect("out");
        let live = server.live();
        server.tick = 1_000;
        let monster = server.content.creatures.id("base:shambler").expect("a monster");
        let at = server.creatures.live[&id].body.position;
        server.place_creature(monster, at + Vec3::new(2.0, -4.0, 0.0), 9, 0.0).expect("placed");
        server.follow_day(id, 1, 0, &live);
        assert!(server.villagers.towns[&1].people[0].afraid_until <= server.tick, "frightened by a monster under the floor");
    }

    /// Rain sends folk in from the open (a yard, for someone with no work to go to), and
    /// leaves the guards at their watch.
    #[test]
    fn rain_sends_folk_in_from_the_open() {
        for (species, sheltering) in [("base:villager", true), ("base:guard", false)] {
            let mut server = fixture(species, 1);
            out_in_the_open(&mut server);
            let seed = mix(server.villagers.towns[&1].info.people[0].seed, 0);
            let (dry, slot, _) = server.place_now(1, 0, seed);
            let open = dry != Place::Home && dry != Place::Sleep;
            assert!(open, "{species} indoors: {dry:?}");
            server.villagers.towns.get_mut(&1).unwrap().raining = true;
            let (wet, wet_slot, _) = server.place_now(1, 0, seed);
            assert_eq!((wet == Place::Home, wet_slot), (sheltering, slot), "{species}: {dry:?} in the dry, {wet:?} in the rain");
        }
    }

    /// A town's sky is looked at as the weather is: rain over it past `react.rain` makes it
    /// raining, clear skies dry again.
    #[test]
    fn a_town_knows_when_it_rains() {
        let mut server = fixture("base:villager", 1);
        server.villagers.towns.get_mut(&1).unwrap().alive = true;
        let centre = server.villagers.towns[&1].info.centre;
        let at = Vec2::new(centre.x as f32 + 0.5, centre.z as f32 + 0.5);
        let tick = server.tick;
        for (name, raining) in [("rain", true), ("clear", false), ("rain", true)] {
            let preset = server.content.weather.preset(name).expect("a preset").clone();
            server.weather.force(preset.at(1.0), at, 60, tick);
            server.look_at_the_sky();
            assert_eq!(server.villagers.towns[&1].raining, raining, "under {name}");
        }
    }

    /// The spot a person sets out for is drawn by the day, the slot and the leg, never the
    /// tick they set out on.
    #[test]
    fn a_persons_spot_draws_by_the_day_not_the_tick() {
        let set_out = |tick: u64| {
            let mut server = fixture("base:farmer", 1);
            server.bring_out(1, 0);
            let id = server.villagers.towns[&1].people[0].creature.expect("out");
            server.tick = tick;
            let live = server.live();
            server.follow_day(id, 1, 0, &live);
            server.villagers.towns[&1].people[0].trip.as_ref().map(|t| (t.place, t.slot, t.day, t.leg, t.path.clone()))
        };
        let first = set_out(5_000);
        assert!(first.as_ref().is_some_and(|t| !t.4.is_empty()), "no trip set out on: {first:?}");
        assert_eq!(set_out(5_000 + 7_919), first, "the same day's trip set out later went elsewhere");
    }

    /// Each try in a row that finds no spot counts a miss, and draws the next pick by it;
    /// a try that finds one counts the misses back to none.
    #[test]
    fn a_person_who_finds_no_spot_counts_misses_and_picks_anew() {
        let floor = |server: &mut Server, block: BlockId| {
            for x in 0..32 {
                for z in 0..32 {
                    server.set_block(IVec3::new(x, 199, z), block);
                }
            }
        };
        let mut server = fixture("base:farmer", 1);
        server.bring_out(1, 0);
        let id = server.villagers.towns[&1].people[0].creature.expect("out");
        server.tick = 5_000;
        let live = server.live();
        // No ground to stand on anywhere: every try misses, and counts it.
        floor(&mut server, BlockId::AIR);
        server.villagers.towns.get_mut(&1).unwrap().people[0].trip = None;
        let mut misses = Vec::new();
        for _ in 0..3 {
            misses.push(server.villagers.towns[&1].people[0].misses);
            server.follow_day(id, 1, 0, &live);
            assert!(server.villagers.towns[&1].people[0].trip.is_none(), "set out with nowhere to stand");
        }
        assert_eq!(misses, [0, 1, 2]);
        assert_eq!(server.villagers.towns[&1].people[0].misses, 3);
        let stone = server.content.blocks.expect("base:stone");
        floor(&mut server, stone);
        server.follow_day(id, 1, 0, &live);
        let after = server.villagers.towns[&1].people[0].trip.as_ref().and_then(|t| t.path.last().copied());
        assert!(after.is_some(), "found nowhere with ground again");
        assert_eq!(server.villagers.towns[&1].people[0].misses, 0, "a find did not count the misses back");
        // The same try with no misses before it picks otherwise.
        let mut fresh = fixture("base:farmer", 1);
        fresh.bring_out(1, 0);
        let id = fresh.villagers.towns[&1].people[0].creature.expect("out");
        fresh.tick = 5_000;
        fresh.villagers.towns.get_mut(&1).unwrap().people[0].trip = None;
        fresh.follow_day(id, 1, 0, &live);
        let unmissed = fresh.villagers.towns[&1].people[0].trip.as_ref().and_then(|t| t.path.last().copied());
        assert!(unmissed.is_some());
        assert_ne!(after, unmissed, "three misses picked as none did");
    }

    /// A resident is the same individual on each visit, but thinks afresh: each coming out
    /// starts its count of rolls at the world's next cast, not at none again.
    #[test]
    fn a_resident_out_again_is_the_same_but_thinks_afresh() {
        let mut server = fixture("base:farmer", 1);
        let mut out = Vec::new();
        for _ in 0..3 {
            server.bring_out(1, 0);
            let id = server.villagers.towns[&1].people[0].creature.expect("out");
            out.push((server.creatures.live[&id].seed, server.creatures.live[&id].rolls));
            server.release_town(1);
        }
        assert!(out.iter().all(|o| o.0 == out[0].0), "not the same individual: {out:?}");
        let starts: std::collections::BTreeSet<u64> = out.iter().map(|o| o.1).collect();
        assert_eq!(starts.len(), 3, "a visit started its thoughts where another did: {out:?}");
    }

    #[test]
    fn dead_restore_skips_until_due_then_changes_seed() {
        let mut server = fixture("base:farmer", 1);
        server.bring_out(1, 0);
        let id = server.villagers.towns[&1].people[0].creature.unwrap();
        let original = server.creatures.live[&id].seed;
        server.creature_dies(id);
        let saved = server.villagers.saved();
        assert_eq!(saved.len(), 1);
        let due = saved[0].away_until;
        let info = server.villagers.towns[&1].info.clone();
        server.villagers = Villagers::restore(saved, Callings::default());
        server.villagers.remember_town(info, 12);
        server.day = (due - 0.001) * TICKS_PER_DAY as f64;
        server.bring_out(1, 0);
        assert!(server.villagers.towns[&1].people[0].creature.is_none());
        server.day = due * TICKS_PER_DAY as f64;
        server.bring_out(1, 0);
        let next = server.villagers.towns[&1].people[0].creature.unwrap();
        assert_ne!(server.creatures.live[&next].seed, original);
        assert_eq!(server.villagers.generation(1, 0), 1);
        let new_seed = server.creatures.live[&next].seed;
        server.release_town(1);
        server.bring_out(1, 0);
        let returned = server.villagers.towns[&1].people[0].creature.unwrap();
        assert_eq!(server.creatures.live[&returned].seed, new_seed);
    }

    #[test]
    fn vanished_resident_is_released_without_a_newcomer() {
        let mut server = fixture("base:farmer", 1);
        server.bring_out(1, 0);
        let id = server.villagers.towns[&1].people[0].creature.unwrap();
        let seed = server.creatures.live[&id].seed;
        server.creatures.take_away(id);
        server.note_all_deaths();
        assert!(server.villagers.saved().is_empty());
        server.bring_out(1, 0);
        let next = server.villagers.towns[&1].people[0].creature.unwrap();
        assert_eq!(server.creatures.live[&next].seed, seed);
    }

    #[test]
    fn dispersing_wild_creatures_preserves_a_residents_body_and_mapping() {
        let mut server = fixture("base:farmer", 1);
        player(&mut server);
        server.players.get_mut(&1).unwrap().admin = true;
        server.bring_out(1, 0);
        let resident = server.villagers.towns[&1].people[0].creature.unwrap();
        server.creatures.live.get_mut(&resident).unwrap().health = 1;
        let sheep = server.content.creatures.id("base:mouflon").unwrap();
        let wild = server.spawn_creature(sheep, Vec3::new(8.0, 200.0, 8.0), 7).unwrap();
        server.command(1, "creatures disperse");
        assert!(!server.creatures.live.contains_key(&wild), "the command must actually disperse wild creatures");
        assert_eq!(server.creatures.live[&resident].health, 1, "dispersal must leave the resident's living body intact");
        assert_eq!(server.villagers.by_creature.get(&resident), Some(&(1, 0)));
        server.note_all_deaths();
        server.bring_out(1, 0);
        assert_eq!(server.villagers.towns[&1].people[0].creature, Some(resident), "the lifecycle scan must not replace the resident");
        assert_eq!(server.creatures.live[&resident].health, 1);
        assert_eq!(server.villagers.by_creature.get(&resident), Some(&(1, 0)));
        assert!(server.villagers.saved().is_empty(), "dispersal must not mark a resident dead");
    }

    /// Settlement 1's person 0 keeps a market stall (at 14..=16, 4..=6) and stands at it,
    /// at work.
    fn at_their_stall(server: &mut Server) -> u32 {
        keeping_a_stall(server, 0, IVec3::new(15, 200, 5))
    }

    /// Settlement 1's person `i` keeps the market stall (at 14..=16, 4..=6, built the first
    /// time) and stands at `stand` by it, at work.
    fn keeping_a_stall(server: &mut Server, i: usize, stand: IVec3) -> u32 {
        use voxmar_worldgen::{SettlementBuilding, SettlementFacing};
        let town = server.villagers.towns.get_mut(&1).unwrap();
        let stall = match town.info.buildings.iter().position(|b| b.kind == BuildingKind::Stall) {
            Some(stall) => stall,
            None => {
                town.info.buildings.push(SettlementBuilding { kind: BuildingKind::Stall, min: IVec2::new(14, 4), max: IVec2::new(16, 6), floor: 199,
                    room: Vec::new(), byre: Vec::new(), door: None, facing: SettlementFacing::South, what: "stall".into(), work: None, beds: Vec::new(), seats: Vec::new() });
                town.info.buildings.len() - 1
            }
        };
        town.info.people[i].work = Some(stall);
        server.bring_out(1, i);
        let id = server.villagers.towns[&1].people[i].creature.expect("out");
        server.creatures.live.get_mut(&id).unwrap().body.position = stand.as_vec3() + Vec3::new(0.5, 0.0, 0.5);
        let day = days(server.day) as u64;
        server.villagers.towns.get_mut(&1).unwrap().people[i].trip = Some(Trip { place: Place::Work, slot: 0, day, path: vec![stand], step: 0, pose: Pose::Idle, face: None, next_spot: None, leg: 0, pace: 1.0, best: (f32::MAX, 0), retry: 0, pursuit: None });
        id
    }

    /// A stranger is fed by the first they talk to in a town, then told what each calling knows,
    /// each once: again only the greeting, and nothing more from another of the same calling,
    /// nor after coming back.
    #[test]
    fn a_stranger_is_fed_once_in_a_town_and_told_what_each_calling_knows() {
        let mut server = fixture("base:smith", 2);
        player(&mut server);
        let (bread, edge) = (server.content.blocks.expect("base:bread"), server.content.effects.find("base:keen_edge").unwrap());
        let ids = [0, 1].map(|i| {
            server.bring_out(1, i);
            server.villagers.towns[&1].people[i].creature.expect("out")
        });
        let carried = |server: &Server| server.players[&1].inventory.count(bread);
        let keen = |server: &Server| server.players[&1].timed_effects.iter().any(|&(effect, _)| effect == edge);
        assert!(server.talk_to(1, ids[0]));
        assert_eq!((carried(&server), keen(&server)), (2, false), "first a stranger's bread");
        assert!(server.talk_to(1, ids[0]));
        assert!(!keen(&server), "said the next thing before the first was heard");
        assert!(server.talk_to(1, ids[1]));
        assert_eq!((carried(&server), keen(&server)), (2, true), "then what a smith does for one");
        server.players.get_mut(&1).unwrap().timed_effects.clear();
        for id in ids.into_iter().cycle().take(6) {
            server.tick += 2 * u64::from(TICKS_PER_SECOND);
            assert!(server.talk_to(1, id), "they always answer");
        }
        assert_eq!((carried(&server), keen(&server)), (2, false), "given twice in a town");
        assert_eq!(server.players[&1].tallies.get("met:base:town_welcome"), Some(&1));
        // Not a creature of the wild, nor anyone's sheep.
        assert!(!server.talk_to(1, 9999));
    }

    /// One at their work sells for coins held out, as often as they are held out, and the
    /// barter at the stalls is still to be had that day.
    #[test]
    fn a_craftsman_at_work_sells_for_coins() {
        let mut server = fixture("base:baker", 1);
        player(&mut server);
        let id = at_their_stall(&mut server);
        let coin = server.content.blocks.expect("base:gold_coin");
        let trade = server.trade_today(id).cloned().expect("nothing for sale");
        assert_eq!(trade.wants.0, coin);
        let p = server.players.get_mut(&1).unwrap();
        p.inventory.add(coin, trade.wants.1 * 2);
        p.selected = (0..9).find(|&s| p.inventory.get(s).is_some_and(|s| s.item == coin)).unwrap();
        let (goods, count) = trade.gives[0];
        for times in 1..=2u32 {
            server.trade(1, id);
            assert_eq!(server.players[&1].inventory.count(goods), u32::from(count) * times);
        }
        assert_eq!(server.players[&1].inventory.count(coin), 0);
        server.trade(1, id);
        assert_eq!(server.players[&1].inventory.count(goods), u32::from(count) * 2, "sold for nothing");
        assert!(!server.traded_today(1), "a purchase spent the day's barter");
    }

    /// One keeping a market stall trades at it, one of their kind's trades a day (by the day
    /// and who they are): the player's held want for what they give, once a day each player.
    /// Away from their stall, or with the wrong thing in hand, there is no trade.
    #[test]
    fn a_stallholder_at_their_stall_trades_once_a_day() {
        let mut server = fixture("base:villager", 1);
        player(&mut server);
        let id = at_their_stall(&mut server);
        let trade = server.trade_today(id).cloned().expect("no trade at the stall");
        let (want, count) = trade.wants;
        let gave = |server: &Server| trade.gives.iter().map(|&(item, _)| server.players[&1].inventory.count(item)).sum::<u32>();
        // The wrong thing in hand: nothing changes hands.
        let other = server.content.blocks.expect("base:stick");
        assert_ne!(other, want);
        server.players.get_mut(&1).unwrap().inventory.add(other, 8);
        server.trade(1, id);
        assert_eq!(gave(&server), 0, "traded for the wrong thing");
        // One short of the want: none.
        let p = server.players.get_mut(&1).unwrap();
        p.inventory = Default::default();
        p.inventory.add(want, count - 1);
        server.trade(1, id);
        assert_eq!((server.players[&1].inventory.count(want), gave(&server)), (count as u32 - 1, 0), "traded for too few");
        // Enough: the want for what they give.
        server.players.get_mut(&1).unwrap().inventory.add(want, 1);
        server.trade(1, id);
        assert_eq!(server.players[&1].inventory.count(want), 0, "the want not taken");
        assert_eq!(gave(&server), trade.gives.iter().map(|g| g.1 as u32).sum::<u32>(), "not given what they give");
        // They hand it over, turned to the player, and then go back to their stall.
        let live = server.live();
        let before = server.villagers.towns[&1].people[0].trip.clone();
        server.follow_day(id, 1, 0, &live);
        let trip = |server: &Server| server.villagers.towns[&1].people[0].trip.as_ref().map(|t| (t.pose, t.face.is_some()));
        assert_eq!(trip(&server), Some((Pose::Trading, true)));
        server.tick += ticks(HANDS_OVER);
        server.follow_day(id, 1, 0, &live);
        assert!(server.villagers.towns[&1].people[0].trading.is_none() && trip(&server).is_none_or(|t| t.0 != Pose::Trading));
        server.villagers.towns.get_mut(&1).unwrap().people[0].trip = before;
        // Again the same day: no.
        let p = server.players.get_mut(&1).unwrap();
        p.inventory = Default::default();
        p.inventory.add(want, count);
        server.trade(1, id);
        assert_eq!(server.players[&1].inventory.count(want), count as u32, "traded twice in a day");
        // Off their stall: no trade, and none offered.
        server.creatures.live.get_mut(&id).unwrap().body.position = Vec3::new(8.5, 200.0, 8.5);
        assert!(server.trade_today(id).is_none(), "trading away from the stall");
        server.creatures.live.get_mut(&id).unwrap().body.position = Vec3::new(15.5, 200.0, 5.5);
        // Days on, a trade again (perhaps another of their trades).
        server.day += TICKS_PER_DAY as f64;
        let next = server.trade_today(id).cloned().expect("no trade the next day");
        let p = server.players.get_mut(&1).unwrap();
        p.inventory = Default::default();
        p.inventory.add(next.wants.0, next.wants.1);
        server.trade(1, id);
        assert_eq!(server.players[&1].inventory.count(next.wants.0), 0, "no trade the next day");
        // Over the days, more than one of their trades comes up.
        let kinds: std::collections::BTreeSet<_> = (0..20)
            .map(|d| {
                server.day += TICKS_PER_DAY as f64 * d as f64;
                server.trade_today(id).map(|t| format!("{:?}", t.wants))
            })
            .collect();
        let offered = server.content.creatures.get(server.creatures.live[&id].species).trades.len();
        assert!(kinds.len() > 1 || offered == 1, "the same trade every day: {kinds:?}");
    }

    /// A player trades once a day at all the stalls of the world together, and that holds
    /// through what the town forgets and the player's leaving and coming back: their trade
    /// day is saved with them. Once traded, a stallholder shows no want for today.
    #[test]
    fn one_trade_a_day_holds_across_stalls_forgotten_towns_and_rejoining() {
        let mut server = fixture("base:villager", 2);
        let dir = std::env::temp_dir().join(format!("voxmar-trade-day-{}", std::process::id()));
        let save = crate::save::WorldSave::new(&dir);
        save.create(&server.meta).unwrap();
        server.save = Some(save);
        let join = |server: &mut Server, id: voxmar_protocol::PlayerId| {
            let (client, connection) = voxmar_protocol::local_pair();
            let player = crate::player::Player::new(id, connection, Vec3::new(8.0, 200.0, 8.0), 2, server.tick, server.survival.max_health, &server.config.limits);
            server.players.insert(id, player);
            server.hello(id, "Ada".into(), voxmar_protocol::PROTOCOL_VERSION, server.content.fingerprint(), None);
            assert!(server.players[&id].joined);
            client
        };
        let client = join(&mut server, 1);
        let first = at_their_stall(&mut server);
        // Holding a stallholder's want for today, a trade goes through if they may trade.
        let tries = |server: &mut Server, player: voxmar_protocol::PlayerId, keeper: u32| {
            let trade = server.trade_today(keeper).cloned().expect("no trade at the stall");
            let p = server.players.get_mut(&player).unwrap();
            p.inventory = Default::default();
            p.inventory.add(trade.wants.0, trade.wants.1);
            p.selected = 0;
            server.trade(player, keeper);
            server.players[&player].inventory.count(trade.wants.0) == 0
        };
        // What the player is shown inspecting them, from now.
        let shown = |server: &mut Server| {
            while let Ok(Some(_)) = client.try_recv() {}
            server.villagers.talked.clear();
            server.inspect(1, first);
            std::iter::from_fn(|| client.try_recv().ok().flatten()).map(|m| format!("{m:?}")).collect::<String>()
        };
        let lines = shown(&mut server);
        assert!(lines.contains("\"inspect.trade\""), "today's want not shown: {lines}");
        assert!(tries(&mut server, 1, first), "no first trade");
        let lines = shown(&mut server);
        assert!(lines.contains("\"inspect.traded\"") && !lines.contains("\"inspect.trade\""), "today's want still shown once traded: {lines}");
        // Another keeper of a stall: not today either.
        let second = keeping_a_stall(&mut server, 1, IVec3::new(14, 200, 4));
        assert!(!tries(&mut server, 1, second), "traded again at another stall");
        // The town let go of altogether and remembered: not today.
        let info = server.villagers.towns[&1].info.clone();
        server.release_town(1);
        server.villagers.towns.remove(&1);
        server.villagers.remember_town(info, 12);
        let first = at_their_stall(&mut server);
        assert!(!tries(&mut server, 1, first), "forgetting the town let them trade again");
        // Gone and back (their file read again): not today.
        server.leave(1);
        let _client = join(&mut server, 2);
        assert_eq!(server.players[&2].traded_on, Some(days(server.day) as u64), "the trade day was not saved");
        assert!(!tries(&mut server, 2, first), "leaving and coming back let them trade again");
        // The next day, once again.
        server.day += TICKS_PER_DAY as f64;
        assert!(tries(&mut server, 2, first), "no trade the next day");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Every stall trade wants something the first two ages teach a player to make (a Craft,
    /// Cook or Pick goal of a nomad or farm quest names it), and gives nothing any quest asks
    /// a player to hold or hand over (a Have or Offered goal), so a trade skips no lesson. What
    /// is sold for coins may be what a side path asks for, never the main line or its fuel.
    #[test]
    fn stall_trades_and_treats_are_what_the_first_ages_teach_and_skip_no_lesson() {
        use voxmar_engine::quest::Goal;
        let server = crate::test_server();
        let content = &server.content;
        let blocks = &content.blocks;
        let named = |name: &str| -> Vec<BlockId> {
            match name.strip_prefix("tag:") {
                Some(tag) => blocks.tagged(tag).collect(),
                None => blocks.id(name).or_else(|| blocks.id(&format!("base:{name}"))).into_iter().collect(),
            }
        };
        let goals = |early: bool| content.quests.iter().filter(move |q| !early || q.age == "nomad" || q.age == "farm").flat_map(|q| q.tasks.iter().flatten());
        let taught: Vec<BlockId> = goals(true).filter(|g| matches!(g, Goal::Craft(..) | Goal::Cook(..) | Goal::CookAt(..) | Goal::Pick(..))).filter_map(Goal::item).flat_map(named).collect();
        let asked: Vec<BlockId> = goals(false).filter(|g| matches!(g, Goal::Have(..) | Goal::Offered(..))).filter_map(Goal::item).flat_map(named).collect();
        let line: Vec<BlockId> = content.quests.iter().filter(|q| q.branch == "main" || q.branch == "fuel").flat_map(|q| q.tasks.iter().flatten()).filter(|g| matches!(g, Goal::Have(..) | Goal::Offered(..))).filter_map(Goal::item).flat_map(named).collect();
        let mut trades = 0;
        for (_, species) in content.creatures.iter() {
            for trade in &species.trades {
                trades += 1;
                let want = &blocks.def(trade.wants.0).name;
                // For coins, anything; a barter teaches what the first ages do.
                let sale = blocks.def(trade.wants.0).has_tag("coin");
                assert!(sale || taught.contains(&trade.wants.0), "{} wants {want}, which no nomad or farm quest teaches a player to make", species.def.name);
                for &(item, _) in &trade.gives {
                    assert!(!if sale { &line } else { &asked }.contains(&item), "{} gives {} for {want}, which a quest asks a player to hold or hand over", species.def.name, blocks.def(item).name);
                }
            }
        }
        assert!(trades > 0, "no stall trades to check");
        // What draws a settlement's children (their treats) is food the first ages teach.
        let mut treats = 0;
        for (_, species) in content.creatures.iter().filter(|(_, s)| s.def.kind == Kind::Villager) {
            for &item in &species.favourite {
                treats += 1;
                assert!(taught.contains(&item), "{} likes {}, which no nomad or farm quest teaches a player to make", species.def.name, blocks.def(item).name);
            }
        }
        assert!(treats > 0, "no treats to check");
    }

    /// A villager a player kills in one blow calls the guards as one wounded does: they
    /// come for whoever killed them.
    #[test]
    fn a_villager_killed_in_one_blow_calls_the_guards() {
        use voxmar_engine::combat::Blow;
        let mut server = fixture("base:villager", 2);
        let guard = &mut server.villagers.towns.get_mut(&1).unwrap().info.people[1];
        guard.species = "base:guard".into();
        guard.guard = true;
        player(&mut server);
        server.bring_out(1, 0);
        server.bring_out(1, 1);
        let victim = server.villagers.towns[&1].people[0].creature.expect("out");
        let guard = server.villagers.towns[&1].people[1].creature.expect("out");
        let live = server.live();
        let health = server.creatures.live[&victim].health;
        server.hurt_creature(1, victim, health, None, Blow::Plain);
        assert!(!server.creatures.live.contains_key(&victim), "not killed in one blow");
        server.call_guards(&live);
        assert_eq!(server.creatures.live[&guard].mind.attacker(), Some(1), "no guard came for the killer");
    }

    #[test]
    fn a_guard_cooldown_stops_training_and_delays_recovery() {
        use voxmar_engine::combat::Blow;
        let mut server = fixture("base:guard", 1);
        player(&mut server);
        server.bring_out(1, 0);
        let mut id = server.villagers.towns[&1].people[0].creature.unwrap();
        let species = server.creatures.live[&id].species;
        let skill = server.content.skills.id("core:attack").unwrap();
        let defence = server.content.skills.id("core:defence").unwrap();
        server.players.get_mut(&1).unwrap().skills.grant(defence, server.content.skills.xp_for(20));
        server.hurt_creature(1, id, 1, Some(skill), Blow::Plain);
        let before = server.players[&1].skills.xp(skill);
        assert!(before > 0, "reachable guard teaches combat");
        let before_defence = server.players[&1].skills.xp(defence);
        server.defence_xp(1, id, species);
        assert!(server.players[&1].skills.xp(defence) > before_defence, "reachable guard teaches Defence");
        let live = server.live();
        // Above a short guard's striking height but inside the unscaled brain range,
        // it tries, makes no progress, and then breaks off.
        let creature = server.creatures.live.get_mut(&id).unwrap();
        creature.scale *= 0.5;
        creature.adult_scale *= 0.5;
        creature.body.size = (creature.body.size.0 * 0.5, creature.body.size.1 * 0.5);
        let at = server.creatures.live[&id].body.position;
        server.players.get_mut(&1).unwrap().position = at + Vec3::Y * 2.8;
        server.pursue(id, 1, 0, at, 1, &live);
        assert!(!server.villager_calm_for(id, 1), "gave up without trying");
        server.tick += ticks(live.give_up) + 1;
        server.pursue(id, 1, 0, at, 1, &live);
        let full = server.content.creatures.get(species).def.health;
        assert_eq!(server.creatures.live[&id].health, full - 1, "no instant heal");
        assert!(server.villager_calm_for(id, 1));
        assert!(!server.villager_calm_for(id, 2), "cooldown belongs to the quarry");
        let info = server.villagers.towns[&1].info.clone();
        server.release_town(1);
        server.villagers.towns.remove(&1);
        server.villagers.remember_town(info, 12);
        server.bring_out(1, 0);
        id = server.villagers.towns[&1].people[0].creature.unwrap();
        assert!(server.villager_calm_for(id, 1), "release lost the cooldown");
        assert_eq!(server.creatures.live[&id].health, full - 1, "forgetting healed it");
        let (_, connection) = voxmar_protocol::local_pair();
        let mut rejoined = crate::player::Player::new(2, connection, server.spawn, 2, server.tick, server.survival.max_health, &server.config.limits);
        rejoined.name = "tËSTER".into();
        server.players.insert(2, rejoined);
        assert!(server.villager_calm_for(id, 2), "rejoining reset the cooldown");
        server.tick += ticks(live.give_up) - 1;
        server.hurt_creature(1, id, 1, Some(skill), Blow::Plain);
        let defence_before = server.players[&1].skills.xp(defence);
        server.defence_xp(1, id, species);
        assert_eq!(server.players[&1].skills.xp(skill), before);
        assert_eq!(server.players[&1].skills.xp(defence), defence_before);
        assert!(server.creatures.live[&id].mind.attacker().is_none(), "hit restarted pursuit");
        server.tick += 2;
        server.follow_day(id, 1, 0, &live);
        assert_eq!(server.creatures.live[&id].health, full - 2, "latest hit delayed recovery");
        server.tick += ticks(live.give_up);
        server.follow_day(id, 1, 0, &live);
        assert_eq!(server.creatures.live[&id].health, full);
        server.tick = server.villagers.towns[&1].people[0].calm_until;
        server.hurt_creature(1, id, 1, Some(skill), Blow::Plain);
        assert!(server.players[&1].skills.xp(skill) > before, "cooldown ends");
        assert_eq!(server.creatures.live[&id].mind.attacker(), Some(1));
    }

    #[test]
    fn alternating_quarries_keep_their_own_guard_cooldowns() {
        use voxmar_engine::combat::Blow;
        let mut server = fixture("base:guard", 1);
        player(&mut server);
        let (_, connection) = voxmar_protocol::local_pair();
        let mut second = crate::player::Player::new(2, connection, server.spawn, 2, server.tick, server.survival.max_health, &server.config.limits);
        second.name = "Second".into();
        server.players.insert(2, second);
        server.bring_out(1, 0);
        let mut id = server.villagers.towns[&1].people[0].creature.unwrap();
        let species = server.creatures.live[&id].species;
        let attack = server.content.skills.id("core:attack").unwrap();
        let defence = server.content.skills.id("core:defence").unwrap();
        let live = server.live();
        for quarry in [1, 2] {
            server.players.get_mut(&quarry).unwrap().skills.grant(defence, server.content.skills.xp_for(20));
            server.hurt_creature(quarry, id, 1, Some(attack), Blow::Plain);
            let before = server.players[&quarry].skills.xp(defence);
            server.defence_xp(quarry, id, species);
            assert!(server.players[&quarry].skills.xp(attack) > 0);
            assert!(server.players[&quarry].skills.xp(defence) > before);
            server.tick += ticks(live.give_up) + 1;
            server.give_up(id, 1, 0, quarry, &live);
        }
        let expiries = server.villagers.towns[&1].people[0].calm_players.clone();
        assert_eq!(expiries.len(), 2);
        let first_due = expiries[&crate::player_key(&server.players[&1].name)];
        let second_due = expiries[&crate::player_key(&server.players[&2].name)];
        assert!(first_due < second_due);
        let info = server.villagers.towns[&1].info.clone();
        server.release_town(1);
        server.villagers.towns.remove(&1);
        server.villagers.remember_town(info, 12);
        server.bring_out(1, 0);
        id = server.villagers.towns[&1].people[0].creature.unwrap();
        assert_eq!(server.villagers.towns[&1].people[0].calm_players, expiries);
        for quarry in [1, 2] {
            assert!(server.villager_calm_for(id, quarry));
            let before = (server.players[&quarry].skills.xp(attack), server.players[&quarry].skills.xp(defence));
            server.hurt_creature(quarry, id, 1, Some(attack), Blow::Plain);
            server.defence_xp(quarry, id, species);
            assert_eq!((server.players[&quarry].skills.xp(attack), server.players[&quarry].skills.xp(defence)), before);
            assert!(server.creatures.live[&id].mind.attacker().is_none());
        }
        server.tick = first_due;
        assert!(!server.villager_calm_for(id, 1));
        assert!(server.villager_calm_for(id, 2));
        server.tick = second_due;
        assert!(!server.villager_calm_for(id, 2));
        server.scan_towns(&live);
        assert!(server.villagers.towns[&1].people[0].calm_players.is_empty());
    }

    #[test]
    fn people_have_a_reserve_and_settlements_have_an_active_cap() {
        let mut server = fixture("base:farmer", 80);
        player(&mut server);
        // Fill the animal cap; people still fit, and don't reduce animal capacity.
        let rabbit = server.content.creatures.id("base:rabbit").unwrap();
        for i in 0..server.content.creatures.limits().most {
            server.spawn_seeded(rabbit, Vec3::new(8.0, 200.0, 8.0), i as u64).unwrap();
        }
        assert_eq!(server.room_left(), 0);
        let live = server.live();
        server.scan_towns(&live);
        assert_eq!(server.villagers.by_creature.len(), 48);
        assert_eq!(server.room_left(), 0);
        server.players.get_mut(&1).unwrap().position.x += 100.0;
        server.scan_towns(&live);
        assert!(server.villagers.by_creature.len() < 48, "far people still live");
        assert!(server.villagers.saved().is_empty(), "releasing people marked them dead");
    }

    #[test]
    fn square_and_patrol_spots_reject_raised_features_and_the_centre_fallback() {
        let mut server = fixture("base:guard", 1);
        let stone = server.content.blocks.expect("base:stone");
        for x in 6..=10 {
            for z in 6..=10 {
                server.set_block(IVec3::new(x, 200, z), stone);
            }
        }
        let live = server.live();
        for kind in [BuildingKind::Well, BuildingKind::Centrepiece, BuildingKind::Shrine] {
            let b = &mut server.villagers.towns.get_mut(&1).unwrap().info.buildings[0];
            b.kind = kind;
            b.min = IVec2::splat(6);
            b.max = IVec2::splat(10);
            let town = &server.villagers.towns[&1];
            assert_eq!(server.standing_near(town.info.centre, 6).unwrap().y, 201, "raised feature must be standable to expose the bug");
            assert!(server.near_spot(town, town.info.centre, 0, 1).is_none(), "centre fallback stood on the feature");
            for place in [Place::Square, Place::Patrol] {
                for seed in 0..100 {
                    // Patrol's square leg, including both seed parities.
                    let mut trip = Trip { place, slot: 0, day: 0, path: Vec::new(), step: 0, pose: Pose::Idle, pace: 1.0, face: None,
                        next_spot: None, leg: 1 - (seed % 2) as usize, best: (f32::MAX, 0), retry: 0, pursuit: None };
                    let cell = server.target(1, 0, seed, &mut trip, &live).expect("usable outdoor ground");
                    assert!(town.outdoor_column(cell), "{place:?} selected raised {kind:?} at {cell}");
                    assert_eq!(cell.y, 200, "outdoor feet stay on the surrounding ground");
                }
            }
        }
    }

    #[test]
    fn yard_spots_are_never_up_on_a_building() {
        let mut server = fixture("base:farmer", 1);
        // A hut's log wall beside the door, three high: its top is somewhere to stand, but
        // up there no way down was ever found.
        let wall = server.content.blocks.expect("base:stone");
        for x in 6..=10 {
            for z in 10..=12 {
                for y in 200..=202 {
                    server.set_block(IVec3::new(x, y, z), wall);
                }
            }
        }
        let b = &mut server.villagers.towns.get_mut(&1).unwrap().info.buildings[0];
        b.kind = BuildingKind::Trader;
        b.min = IVec2::new(6, 10);
        b.max = IVec2::new(10, 12);
        let town = &server.villagers.towns[&1];
        let door = IVec3::new(8, 200, 13);
        assert_eq!(server.standing_near(IVec3::new(8, 200, 11), 4).unwrap().y, 203, "the wall's top must be standable to expose the bug");
        let spots: Vec<IVec3> = (0..200).filter_map(|seed| server.near_spot(town, door, 3, seed)).collect();
        assert!(spots.len() > 150, "few yard spots: {}", spots.len());
        assert!(spots.iter().all(|c| c.y == 200), "a yard spot up on the hut: {:?}", spots.iter().find(|c| c.y != 200));
        assert!(server.near_spot(town, IVec3::new(8, 200, 11), 0, 1).is_none(), "the fallback stood up on the hut");
    }

    #[test]
    fn well_spots_stay_outside_and_rooms_avoid_furnishings() {
        let mut server = fixture("base:farmer", 1);
        server.villagers.towns.get_mut(&1).unwrap().info.buildings[0].kind = BuildingKind::Well;
        for x in 4..=12 {
            for z in 4..=12 {
                server.set_block(IVec3::new(x, 200, z), server.content.blocks.expect("base:stone"));
            }
        }
        for seed in 0..100 {
            let town = &server.villagers.towns[&1];
            let cell = server.about(0, town, seed).unwrap();
            assert!(cell.x < 4 || cell.x > 12 || cell.z < 4 || cell.z > 12);
            assert!((199..=200).contains(&cell.y));
        }
        // A furnished room still has a usable floor. The old search could select the
        // block above the table; an empty-room check would not catch that.
        for x in 4..=12 {
            for z in 4..=12 {
                if (x, z) != (8, 8) { server.set_block(IVec3::new(x, 200, z), BlockId::AIR); }
            }
        }
        for seed in 0..100 {
            let cell = server.spot_inside(0, &server.villagers.towns[&1], seed).expect("room floor");
            assert_eq!(cell.y, 200, "stood on furniture");
            assert_ne!((cell.x, cell.z), (8, 8));
            assert!(server.villagers.towns[&1].info.buildings[0].room.contains(&IVec2::new(cell.x, cell.z)), "stood on graded exterior ground");
        }
        // The whole graded envelope and exterior door are standable, but neither is
        // a bedroom when all the actual room cells are blocked by furnishings.
        let room = server.villagers.towns[&1].info.buildings[0].room.clone();
        for p in room {
            server.set_block(IVec3::new(p.x, 200, p.y), server.content.blocks.expect("base:stone"));
        }
        let town = &server.villagers.towns[&1];
        assert!(server.stands(town.info.buildings[0].door.unwrap()));
        assert!(server.spot_inside(0, town, 1).is_none(), "fell back to an exterior doorstep");
        server.villagers.towns.get_mut(&1).unwrap().info.buildings[0].room.clear();
        assert!(server.spot_inside(0, &server.villagers.towns[&1], 1).is_none());
    }
}

impl Ord for Node {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        other.0.total_cmp(&self.0).then_with(|| (other.1.x, other.1.y, other.1.z).cmp(&(self.1.x, self.1.y, self.1.z)))
    }
}
