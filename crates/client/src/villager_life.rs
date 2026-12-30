//! What a villager is seen to do where they stand (docs/models.md "People"): asleep in their
//! bed or curled up beside the fire, sat at the table, at their work with the tool for it,
//! talking with a neighbour turn and turn about, waving to a player who has come. The server
//! says how they pass their time (`brain::Pose`) and where; what is about them says the rest.

use bevy::math::{IVec3, Vec3};
use voxmar_engine::creature::brain::Pose;
use voxmar_engine::creature::people::Work;
use voxmar_engine::creature::{mix, unit_from};
use voxmar_engine::creature::rig::Rig;

use crate::world::ClientWorld;

/// How often, in seconds, they look about them for what they work at or lie on.
const LOOKS: f32 = 1.5;
/// How far their bed may be from where the server has them stand.
const REACH: i32 = 2;
/// How long each of two who talk goes on before the other does.
const TURN: f32 = 3.4;

/// What someone does now, for `creature_anim` and for what is in their hand.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Doing {
    pub act: Option<usize>,
    pub over: Option<usize>,
    pub talks: bool,
    /// Where they are drawn in place of where the server has them, and which way they lie or
    /// look: in their bed, on their stool, at their anvil.
    pub at: Option<Vec3>,
    pub yaw: Option<f32>,
}

/// One villager's.
#[derive(Clone, Debug, Default)]
pub struct Life {
    /// The clips they work by, and what each is done at.
    works: Vec<(usize, Vec<String>)>,
    sleep: Option<usize>,
    sit: Option<usize>,
    ground: Option<usize>,
    talk: Option<usize>,
    listen: Option<usize>,
    wave: Option<usize>,
    nod: Option<usize>,
    seed: u32,
    waits: f32,
    was: Option<(Pose, IVec3)>,
    now: Doing,
    greeting: Option<f32>,
}

impl Life {
    pub fn new(rig: &Rig, works: &[Work], seed: u32) -> Self {
        let clip = |name: &str| rig.clip(name);
        Self {
            works: works.iter().filter_map(|w| Some((rig.clip(&w.clip)?, w.at.clone()))).collect(),
            sleep: clip("sleep"),
            sit: clip("sit"),
            ground: clip("sit_ground"),
            talk: clip("talk"),
            listen: clip("listen"),
            wave: clip("wave"),
            nod: clip("nod"),
            seed,
            ..Self::default()
        }
    }

    /// They have greeted someone: they wave, and say a word.
    pub fn greets(&mut self) {
        self.greeting = Some(0.0);
    }

    /// Moves on by `dt`: standing at `at` in `pose`, or going if they `go`.
    pub fn frame(&mut self, world: &ClientWorld, pose: Pose, at: Vec3, go: bool, now: f32, dt: f32) -> Doing {
        let mut doing = Doing::default();
        if let Some(t) = self.greeting.as_mut() {
            *t += dt;
            doing.over = if unit_from(mix(u64::from(self.seed), 71)) < 0.7 { self.wave } else { self.nod };
            doing.talks = *t > 0.3 && *t < 1.5;
            if *t > 2.0 {
                self.greeting = None;
            }
        }
        if go {
            self.was = None;
            return doing;
        }
        let cell = (at + Vec3::Y * 0.2).floor().as_ivec3();
        self.waits -= dt;
        if self.was != Some((pose, cell)) || self.waits <= 0.0 {
            self.was = Some((pose, cell));
            self.waits = LOOKS * (0.8 + 0.4 * unit_from(mix(u64::from(self.seed), 72)));
            self.now = match pose {
                Pose::Resting => self.rests(world, cell),
                Pose::Working => self.works(world, at, cell),
                _ => Doing::default(),
            };
        }
        if pose == Pose::Talking && self.greeting.is_none() {
            // Turn and turn about: the two of a pair by their own numbers.
            let speaks = ((now / TURN) as u64 + u64::from(self.seed)).is_multiple_of(2);
            return Doing { act: if speaks { self.talk } else { self.listen }, talks: speaks, ..doing };
        }
        Doing { over: doing.over, talks: doing.talks, ..self.now }
    }

    fn rests(&self, world: &ClientWorld, cell: IVec3) -> Doing {
        let tagged = |c: IVec3, tag: &str| world.block(c).is_some_and(|b| world.registry.def(b).has_tag(tag));
        // On a seat: the server has their feet where one sat there has them.
        for c in [cell, cell - IVec3::Y] {
            if tagged(c, "seat") {
                return Doing { act: self.sit, ..Doing::default() };
            }
        }
        let mut near: Vec<IVec3> = (-REACH..=REACH).flat_map(|x| (-1..=1).flat_map(move |y| (-REACH..=REACH).map(move |z| cell + IVec3::new(x, y, z)))).filter(|&c| tagged(c, "bed")).collect();
        near.sort_by_key(|c| (*c - cell).length_squared());
        if let Some(&bed) = near.first() {
            let facing = world.block(bed).and_then(|b| world.registry.def(b).faces).map_or(0, |f| f as u8);
            // A sleeper lies to their left: turned so that is along the bed, its foot the way
            // it faces and its board behind their head.
            let yaw = -f32::from(facing) * std::f32::consts::FRAC_PI_2 + std::f32::consts::FRAC_PI_2;
            return Doing { act: self.sleep, at: Some(bed.as_vec3() + Vec3::new(0.5, MATTRESS, 0.5)), yaw: Some(yaw), ..Doing::default() };
        }
        Doing { act: self.ground, ..Doing::default() }
    }

    fn works(&self, world: &ClientWorld, at: Vec3, cell: IVec3) -> Doing {
        for (clip, wants) in &self.works {
            if wants.is_empty() {
                return Doing { act: Some(*clip), ..Doing::default() };
            }
            let mut found: Option<(i32, IVec3)> = None;
            for (x, y, z) in (-2..=2).flat_map(|x| (-1..=1).flat_map(move |y| (-2..=2).map(move |z| (x, y, z)))) {
                let c = cell + IVec3::new(x, y, z);
                let far = x * x + z * z + y.abs();
                if (x, z) != (0, 0)
                    && found.is_none_or(|(least, _)| far < least)
                    && let Some(block) = world.block(c)
                {
                    let def = world.registry.def(block);
                    if wants.iter().any(|w| def.has_tag(w) || def.name.rsplit(':').next().is_some_and(|n| n == w)) {
                        found = Some((far, c));
                    }
                }
            }
            if let Some((_, c)) = found {
                let to = c.as_vec3() + Vec3::new(0.5, 0.0, 0.5) - at;
                return Doing { act: Some(*clip), yaw: Some((-to.x).atan2(-to.z)), ..Doing::default() };
            }
        }
        Doing::default()
    }
}

/// How high a bed is lain on.
const MATTRESS: f32 = 0.5;
