//! How the hands move from frame to frame: the clip under way (a blow, a stroke at a block)
//! run along its curve, over the stance the hand is in (at rest, running, guarding, eating),
//! with everything laid over both: the breath, the step, the lag behind a turning view, a
//! dodge, a flinch, a thing put away and another taken up. It knows nothing of drawing.

use bevy::prelude::*;
use voxmar_engine::block::BlockId;
use voxmar_engine::combat::Defended;

use super::book::{AllMoves, Body, Clip, Frame, Key, Nudge, Shield};

/// A swing that starts: when its blow is judged, seconds from now, and whether it spends the
/// pips.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Swung {
    pub connect: f32,
    pub flourish: bool,
}

/// What the player is doing that moves the hands, this frame.
#[derive(Clone, Copy, Debug, Default)]
pub struct Doing {
    /// Working at a block: the left button held with no creature in the way.
    pub digging: bool,
    /// Seconds to the next tap of the work at a block, while there is some.
    pub tap: Option<f32>,
    pub swung: Option<Swung>,
    /// Whether the swing meets a creature, and the server has yet to answer for it.
    pub meets: bool,
    /// The server's word on the blow came this frame.
    pub answered: bool,
    /// The swing under way was cancelled (the guard, a dodge).
    pub cancelled: bool,
    /// A dodge began this frame, to the right (1) or the left (-1).
    pub dodged: Option<f32>,
    /// A blow was taken unguarded this frame.
    pub flinched: bool,
    /// A right click: placing, using.
    pub using: bool,
    pub guarding: bool,
    /// The guard is a shield's: what is in the hand stays out of its way.
    pub shielded: bool,
    pub eating: bool,
    /// Blocks a second along the ground, and up.
    pub speed: f32,
    pub rising: f32,
    /// Where the player looks: yaw and pitch, radians.
    pub look: Vec2,
    /// A blow that landed holds the swing still a moment (`fight_fx::HitStop`).
    pub frozen: bool,
}

/// Which movement a clip is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Which {
    Attack(usize),
    Flourish,
    Dig,
}

impl Which {
    pub fn clip(self, moves: &AllMoves) -> &Clip {
        match self {
            Which::Attack(i) => &moves.attack[i % moves.attack.len()],
            Which::Flourish => &moves.flourish,
            Which::Dig => &moves.dig,
        }
    }
}

/// Where both hands are, and how far a string is drawn.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Both {
    pub main: Frame,
    pub off: Frame,
    pub draw: f32,
}

impl Both {
    fn lerp(self, to: Both, t: f32) -> Both {
        Both { main: self.main.lerp(to.main, t), off: self.off.lerp(to.off, t), draw: self.draw + (to.draw - self.draw) * t }
    }
}

/// A clip under way: seconds into it, the seconds in its blow lands, and where the hands
/// were as it began.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Playing {
    which: Which,
    t: f32,
    connect: f32,
    from: Both,
}

/// The hands' motion from frame to frame.
#[derive(Resource, Default, Debug, Clone, PartialEq)]
pub struct Motion {
    /// What is in the hand as drawn: what the player held till it has been put away, then
    /// what they hold.
    shown: Option<BlockId>,
    /// Seconds into putting it away, while the player holds something else.
    lowering: f32,
    /// Seconds since it was taken up.
    raised: f32,
    playing: Option<Playing>,
    /// The hands let go of a clip here, so many seconds ago.
    release: Option<(Both, f32)>,
    /// Seconds into each nudge under way (the dodge's with its side).
    place: Option<f32>,
    bite: Option<f32>,
    dodge: Option<(f32, f32)>,
    flinch: Option<f32>,
    /// How far each stance has come up, 0 to 1.
    guard: f32,
    eat: f32,
    sprint: f32,
    /// How far the shield is held clear of a swing, and the fist closed.
    clear: f32,
    clench: f32,
    /// Phases of the breath and the step, in turns.
    breath: f32,
    stride: f32,
    /// The speed, smoothed.
    speed: f32,
    /// Where the player looked last frame; the hand's lag behind it (radians, yaw and pitch)
    /// and how fast that changes; and its lift from falling, and how fast that changes.
    looked: Option<Vec2>,
    lag: Vec2,
    lagging: Vec2,
    lift: f32,
    lifting: f32,
    /// The hands as last posed, before what is laid over them.
    now: Both,
    /// The rhythm's swing last seen, and the swings at the air (`Fighting::whiffs`).
    swing_seen: Option<f64>,
    whiffs: u32,
    /// Whether a dodge was under way last frame, and how many blows at the player had been
    /// heard.
    dashing: bool,
    hurt_seen: Option<u32>,
    /// The way the last blow goes across the view as it lands (right and up), its length 1,
    /// or nothing for one that goes straight in.
    way: Vec2,
    /// What the blow under way is heard as (`Clip::heard`), and whether it is the flourish.
    stroke: (Option<String>, bool),
    /// The swing as last weighed: seconds into it, when it connects and how near its blow.
    swung: Option<(f32, f32, f32)>,
    /// The models the hands were drawn with last frame.
    pub(super) drawn: usize,
    /// The light the hand has, as it follows the light where the player stands.
    light: Option<[f32; 2]>,
    /// The light measured where the player's eye is, the block it was measured at and when.
    pub(super) lit: Option<(IVec3, [u8; 2], f32)>,
}

pub fn smoothstep(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// Out past its end a little and back to it: how a thing taken up comes to rest.
fn overshoot(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0) - 1.0;
    1.0 + 2.2 * x * x * x + 1.2 * x * x
}

/// A nudge's weight `progress` (0 to 1) of the way through: out fast, back slowly.
pub fn nudge_weight(progress: f32) -> f32 {
    (std::f32::consts::PI * progress.clamp(0.0, 1.0).powf(0.6)).sin()
}

/// The curve through `stops` (their seconds, going forward) at `t`: a cubic through every
/// one, starting and ending still, its speed at each between held to three times the slower
/// of its two sides so it never swings past one.
fn along<const N: usize>(stops: &[(f32, [f32; N])], t: f32) -> [f32; N] {
    let last = stops.len() - 1;
    if t <= stops[0].0 || last == 0 {
        return stops[0].1;
    }
    if t >= stops[last].0 {
        return stops[last].1;
    }
    let i = stops.windows(2).position(|w| t < w[1].0).unwrap_or(last - 1);
    let slope = |i: usize| -> [f32; N] { std::array::from_fn(|k| (stops[i + 1].1[k] - stops[i].1[k]) / (stops[i + 1].0 - stops[i].0).max(1e-4)) };
    let length = |v: &[f32; N]| v.iter().map(|x| x * x).sum::<f32>().sqrt();
    let speed = |i: usize| -> [f32; N] {
        if i == 0 || i == last {
            return [0.0; N];
        }
        let (before, after) = (slope(i - 1), slope(i));
        let (h0, h1) = (stops[i].0 - stops[i - 1].0, stops[i + 1].0 - stops[i].0);
        let mean: [f32; N] = std::array::from_fn(|k| (before[k] * h1 + after[k] * h0) / (h0 + h1).max(1e-4));
        let most = 3.0 * length(&before).min(length(&after));
        let held = (most / length(&mean).max(1e-6)).min(1.0);
        mean.map(|x| x * held)
    };
    let h = stops[i + 1].0 - stops[i].0;
    let x = (t - stops[i].0) / h.max(1e-4);
    let (m0, m1) = (speed(i), speed(i + 1));
    let (a, b, c, d) = (2.0 * x * x * x - 3.0 * x * x + 1.0, x * x * x - 2.0 * x * x + x, 3.0 * x * x - 2.0 * x * x * x, x * x * x - x * x);
    std::array::from_fn(|k| a * stops[i].1[k] + b * h * m0[k] + c * stops[i + 1].1[k] + d * h * m1[k])
}

/// Where a hand is `t` seconds into a clip whose blow lands at `connect`, from `from`.
fn path(keys: &[Key], from: Frame, draw_from: f32, connect: f32, t: f32) -> (Frame, f32) {
    // The turns as quaternions, each on the near side of the one before.
    let mut stops: Vec<(f32, [f32; 8])> = Vec::with_capacity(keys.len() + 1);
    let mut push = |time: f32, frame: Frame, draw: f32| {
        let mut q = frame.turn;
        if let Some((_, last)) = stops.last()
            && Quat::from_xyzw(last[3], last[4], last[5], last[6]).dot(q) < 0.0
        {
            q = -q;
        }
        stops.push((time, [frame.at.x, frame.at.y, frame.at.z, q.x, q.y, q.z, q.w, draw]));
    };
    push(0.0, from, draw_from);
    for key in keys {
        let time = if key.t < 0.0 { connect * (1.0 + key.t) } else { connect + key.t };
        push(time.max(1e-3), key.frame(), key.draw);
    }
    let p = along(&stops, t);
    (Frame { at: Vec3::new(p[0], p[1], p[2]), turn: Quat::from_xyzw(p[3], p[4], p[5], p[6]).normalize() }, p[7].clamp(0.0, 1.0))
}

impl Playing {
    /// Where the hands are `t` seconds into it, over the stance `base` it goes back to.
    fn at(&self, clip: &Clip, t: f32, base: Both) -> Both {
        let mut both = base;
        if !clip.keys.is_empty() {
            (both.main, both.draw) = path(&clip.keys, self.from.main, self.from.draw, self.connect, t);
        }
        if !clip.off.is_empty() {
            both.off = path(&clip.off, self.from.off, 0.0, self.connect, t).0;
        }
        both.lerp(base, smoothstep((t - self.connect - clip.hold) / clip.back))
    }
}

/// The seconds a clip takes to be let go of, for another stance.
const RELEASE: f32 = 0.14;
/// A stroke at a block begins this long before its tap, and at the soonest this long after
/// the last one's; and how long one takes with nothing to meet.
const DIG_LEAD: f32 = 0.21;
const DIG_AGAIN: f32 = 0.05;
const DIG_FREE: f32 = 0.18;

impl Motion {
    /// Moves on what is in the hand: given what the player holds, the item to draw, put away
    /// or taken up. A swing (`now`) brings up the new one at once.
    pub fn take(&mut self, held: Option<BlockId>, body: &Body, now: bool, dt: f32) -> Option<BlockId> {
        if held == self.shown {
            self.lowering = (self.lowering - dt).max(0.0);
            return self.shown;
        }
        self.lowering += dt;
        if self.lowering >= body.lower_seconds || now {
            *self = Motion {
                shown: held,
                light: self.light,
                lit: self.lit,
                looked: self.looked,
                lag: self.lag,
                lagging: self.lagging,
                breath: self.breath,
                stride: self.stride,
                speed: self.speed,
                sprint: self.sprint,
                dashing: self.dashing,
                hurt_seen: self.hurt_seen,
                whiffs: self.whiffs,
                swing_seen: self.swing_seen,
                ..Motion::default()
            };
        }
        self.shown
    }

    /// Whether the thing last taken up has just been.
    fn fresh(&self) -> bool {
        self.raised == 0.0
    }

    /// Advances the hands by `dt` seconds of what the player does, in stances from `rest`.
    pub fn step(&mut self, doing: Doing, dt: f32, body: &Body, moves: &AllMoves, rest: Both) -> Both {
        let fresh = self.fresh();
        self.raised += dt;
        let toward = |value: &mut f32, on: bool, seconds: f32| {
            let step = dt / seconds;
            *value = if on { (*value + step).min(1.0) } else { (*value - step).max(0.0) };
        };
        toward(&mut self.guard, doing.guarding, body.stance_seconds);
        toward(&mut self.eat, doing.eating, body.stance_seconds * 1.6);
        toward(&mut self.sprint, doing.speed > body.sprint_speed && !doing.digging && self.playing.is_none_or(|p| p.t > p.connect + 0.4), 0.28);
        let striking = matches!(self.playing, Some(Playing { which: Which::Attack(_) | Which::Flourish, .. }));
        toward(&mut self.clear, striking, 0.12);
        toward(&mut self.clench, self.playing.is_some() || doing.guarding || doing.swung.is_some(), 0.07);

        // The stance under everything.
        let mut base = rest;
        base.main = base.main.lerp(moves.sprint.frame(), smoothstep(self.sprint));
        base.main = base.main.lerp(moves.eat.frame(), smoothstep(self.eat));
        if !doing.shielded {
            base.main = base.main.lerp(moves.guard.frame(), smoothstep(self.guard));
        }
        if fresh {
            self.now = base;
        }

        // A clip let go of eases back into the stance.
        if let Some((from, t)) = &mut self.release {
            *t += dt;
            if *t >= RELEASE {
                self.release = None;
            } else {
                base = from.lerp(base, smoothstep(*t / RELEASE));
            }
        }
        // The guard, a bite or a dodge ends whatever the hand was at.
        if let Some(p) = self.playing
            && (doing.cancelled && p.t < p.connect || doing.guarding || doing.eating || p.which == Which::Dig && !doing.digging && p.t > p.connect + 0.08)
        {
            self.playing = None;
            self.release = Some((self.now, 0.0));
            base = self.now;
        }
        // A stroke that has just ended gets its last frame at rest: step first, weigh after.
        if let Some(swing) = doing.swung.filter(|_| !doing.guarding && !doing.eating) {
            let which = match self.playing_blow(moves) {
                _ if swing.flourish => Which::Flourish,
                Some(i) => Which::Attack((i + 1) % moves.attack.len()),
                None => Which::Attack(0),
            };
            let playing = Playing { which, t: 0.0, connect: swing.connect.max(0.02), from: self.now };
            let clip = which.clip(moves);
            let far = |t: f32| playing.at(clip, playing.connect + t, base).main.point(Vec3::Y * 0.5);
            let goes = far(0.012) - far(-0.012);
            self.way = if goes.truncate().length() > goes.z.abs() * 0.6 { goes.truncate().normalize_or_zero() } else { Vec2::ZERO };
            self.stroke = (clip.heard.clone(), swing.flourish);
            self.playing = Some(playing);
            self.release = None;
        } else if doing.digging && !doing.guarding && !doing.eating {
            let ready = match self.playing {
                None => true,
                Some(Playing { which: Which::Dig, t, connect, .. }) => match doing.tap {
                    Some(tap) => t >= connect + DIG_AGAIN && tap <= DIG_LEAD,
                    None => t >= connect + 0.17,
                },
                Some(p) => p.t >= p.connect + 0.3,
            };
            if ready {
                self.playing = Some(Playing { which: Which::Dig, t: 0.0, connect: doing.tap.map_or(DIG_FREE, |tap| tap.clamp(0.08, 0.36)), from: self.now });
            }
        }
        if let Some(p) = &mut self.playing {
            let clip = p.which.clip(moves);
            // Its blow told before it is shown (a slow frame here): shown now, not after.
            if doing.answered && p.which != Which::Dig {
                p.t = p.t.max(p.connect);
            }
            let into = p.t - p.connect;
            // A blow drags through what it meets until the server has answered for it.
            let slowed = if doing.meets && p.which != Which::Dig && (0.0..body.bite_seconds).contains(&into) { body.bite } else { 1.0 };
            p.t += if doing.frozen { 0.0 } else { dt * slowed };
            if p.t >= p.connect + clip.after() {
                self.playing = None;
            }
        }
        self.swung = self.playing.filter(|p| p.which != Which::Dig).map(|p| (p.t, p.connect, closeness(p.t, p.connect, p.which.clip(moves).after())));
        self.now = match &self.playing {
            Some(p) => p.at(p.which.clip(moves), p.t, base),
            None => base,
        };

        self.nudges(doing, dt, moves);
        self.sway(doing, dt, body);
        self.now
    }

    /// The blow the hand is at or still ready to follow with another, if it is at one.
    fn playing_blow(&self, moves: &AllMoves) -> Option<usize> {
        let p = self.playing?;
        match p.which {
            Which::Attack(i) => {
                let clip = p.which.clip(moves);
                (p.t < p.connect + clip.hold + clip.back * 0.4).then_some(i)
            }
            _ => None,
        }
    }

    fn nudges(&mut self, doing: Doing, dt: f32, moves: &AllMoves) {
        let run = |at: &mut Option<f32>, start: bool, nudge: &Nudge| {
            if start && at.is_none() {
                *at = Some(0.0);
            }
            if let Some(t) = at {
                *t += dt;
                if *t >= nudge.seconds {
                    *at = None;
                }
            }
        };
        run(&mut self.place, doing.using && !doing.guarding && !doing.eating, &moves.place);
        run(&mut self.bite, doing.eating && self.eat > 0.7, &moves.bite);
        run(&mut self.flinch, doing.flinched, &moves.flinch);
        if let Some(side) = doing.dodged {
            self.dodge = Some((0.0, side));
        }
        if let Some((t, _)) = &mut self.dodge {
            *t += dt;
            if *t >= moves.dodge.seconds {
                self.dodge = None;
            }
        }
    }

    fn sway(&mut self, doing: Doing, dt: f32, body: &Body) {
        let follow = 1.0 - (-8.0 * dt).exp();
        self.speed += (doing.speed - self.speed) * follow;
        self.breath = (self.breath + dt * body.breath_rate).fract();
        self.stride = (self.stride + dt * self.speed * body.steps_per_block * 0.5).fract();
        if dt <= 0.0 {
            return;
        }
        let turned = self.looked.map_or(Vec2::ZERO, |was| {
            let by = doing.look - was;
            Vec2::new((by.x + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI, by.y)
        });
        self.looked = Some(doing.look);
        let want = (-turned / dt * body.lag).clamp_length_max(body.lag_most.to_radians());
        let lift = (-doing.rising * body.fall).clamp(-body.fall_most, body.fall_most);
        // Springs, in steps short enough to stay steady however long the frame.
        let steps = (dt / 0.008).ceil().clamp(1.0, 64.0);
        let h = dt.min(0.5) / steps;
        let damping = 2.0 * body.lag_stiffness.sqrt() * body.lag_damping;
        for _ in 0..steps as u32 {
            self.lagging += ((want - self.lag) * body.lag_stiffness - self.lagging * damping) * h;
            self.lag += self.lagging * h;
            self.lifting += ((lift - self.lift) * body.lag_stiffness * 0.6 - self.lifting * damping * 0.7) * h;
            self.lift += self.lifting * h;
        }
    }

    /// `frame` with everything laid over it: the breath, the step, the lag, the nudges, and
    /// a thing coming up or going down. `kick` is a blow's knock (blocks, camera axes).
    pub fn laid(&self, frame: Frame, moves: &AllMoves, body: &Body, kick: Vec3, mirror: bool) -> Frame {
        use std::f32::consts::TAU;
        let mut frame = frame;
        let mut nudge = |n: &Nudge, weight: f32, side: f32| {
            let turn = Quat::from_euler(EulerRot::YXZ, (n.turn[1] * side * weight).to_radians(), (n.turn[0] * weight).to_radians(), (n.turn[2] * side * weight).to_radians());
            frame.turn = turn * frame.turn;
            frame.at += Vec3::new(n.at[0] * side, n.at[1], -n.at[2]) * weight;
        };
        let weight = |t: Option<f32>, n: &Nudge| t.map_or(0.0, |t| nudge_weight(t / n.seconds));
        nudge(&moves.place, weight(self.place, &moves.place), 1.0);
        nudge(&moves.bite, weight(self.bite, &moves.bite), 1.0);
        nudge(&moves.flinch, weight(self.flinch, &moves.flinch), 1.0);
        if let Some((t, side)) = self.dodge {
            nudge(&moves.dodge, nudge_weight(t / moves.dodge.seconds), side);
        }
        let up = overshoot(self.raised / body.raise_seconds) * (1.0 - smoothstep(self.lowering / body.lower_seconds.max(1e-3)));
        nudge(&body.lowered, 1.0 - up, if mirror { -1.0 } else { 1.0 });
        // At rest it is moved by the breath and the step; less so in the middle of a blow.
        let calm = if self.playing.is_some() { 0.35 } else { 1.0 };
        let pace = (self.speed / body.sway_speed).min(1.6) * calm;
        let step = self.stride * TAU;
        frame.at.y += (self.breath * TAU).sin() * body.breath * calm;
        frame.at.x += step.sin() * body.sway.0 * pace;
        frame.at.y -= (step * 2.0).cos() * 0.5 * body.sway.1 * pace;
        frame.turn = Quat::from_rotation_z(-(step.sin() * body.roll * pace).to_radians()) * Quat::from_rotation_x((step * 2.0).sin() * (body.roll * 0.4 * pace).to_radians()) * frame.turn;
        // Behind the view as it turns: swung round the eye, its far end more.
        let lag = Quat::from_euler(EulerRot::YXZ, self.lag.x, self.lag.y, -self.lag.x * 0.6);
        frame.at = lag * frame.at;
        frame.turn = lag * lag * frame.turn;
        frame.at.y += self.lift;
        frame.at += kick;
        frame
    }

    /// Where the shield is, over the same.
    pub fn shield(&self, shield: &Shield, moves: &AllMoves, body: &Body, kick: Vec3) -> Frame {
        let frame = shield.rest.frame().lerp(shield.swing.frame(), smoothstep(self.clear)).lerp(shield.guard.frame(), smoothstep(self.guard));
        self.laid(frame, moves, body, kick, true)
    }

    /// How far the fist is closed, 0 to 1.
    pub fn clenched(&self) -> f32 {
        smoothstep(self.clench)
    }

    /// The hands over the last `seconds`, newest first, `count` places evenly apart, while a
    /// blow's ribbon shows: with how far through the ribbon's time each is (0 as it begins,
    /// 1 as it ends).
    pub fn swept(&self, moves: &AllMoves, seconds: f32, count: usize) -> Vec<(Frame, f32)> {
        let Some(p) = &self.playing else { return Vec::new() };
        let clip = p.which.clip(moves);
        let Some((from, to)) = clip.trail else { return Vec::new() };
        let (from, to) = (p.connect + from, p.connect + to);
        if p.t <= from || p.t >= to + seconds {
            return Vec::new();
        }
        (0..count)
            .map(|i| (p.t - seconds * i as f32 / (count - 1).max(1) as f32).clamp(from, to))
            .map(|t| (p.at(clip, t, self.now).main, ((t - from) / (to - from)).clamp(0.0, 1.0)))
            .collect()
    }

    /// The swing under way as last weighed, if one is: seconds into it, the seconds in at
    /// which it connects (its blow is judged) and how near its blow the hand is (0 to 1).
    pub fn swing(&self) -> Option<(f32, f32, f32)> {
        self.swung
    }

    /// What the blow under way is heard as, and whether it is the flourish.
    pub fn stroke(&self) -> (Option<&str>, bool) {
        (self.stroke.0.as_deref(), self.stroke.1)
    }

    /// The way the last blow goes across the view as it lands (right and up).
    pub fn way(&self) -> Vec2 {
        self.way
    }

    /// The models the hands were drawn with last frame.
    pub fn drawn(&self) -> usize {
        self.drawn
    }

    /// Whether a swing at the air began (`Fighting::whiff`).
    pub fn whiff_began(&mut self, whiffs: u32) -> bool {
        let began = whiffs != self.whiffs;
        self.whiffs = whiffs;
        began
    }

    /// Whether a swing began, by when the rhythm's pending one starts: a click starts one,
    /// one held for the beat too, so the hand draws back while it waits.
    pub fn swing_began(&mut self, starts: Option<f64>) -> bool {
        let began = starts.is_some() && starts != self.swing_seen;
        self.swing_seen = starts.or(self.swing_seen);
        began
    }

    /// Which way a dodge began this frame, if one did: 1 to the player's right, -1 to the
    /// left (straight back counts as right).
    pub fn dodge_began(&mut self, dash: Option<Vec3>, right: Vec3) -> Option<f32> {
        let began = dash.filter(|_| !self.dashing).map(|dir| if dir.dot(right) < -0.1 { -1.0 } else { 1.0 });
        self.dashing = dash.is_some();
        began
    }

    /// Whether a blow was taken unguarded since last frame: `count` blows heard in all, the
    /// latest `hurt`.
    pub fn flinch_began(&mut self, count: u32, latest: impl Iterator<Item = (u16, Defended)>) -> bool {
        let new = self.hurt_seen.map_or(0, |seen| count.wrapping_sub(seen) as usize);
        self.hurt_seen = Some(count);
        latest.take(new).any(|(damage, defended)| defended == Defended::Hit && damage > 0)
    }

    /// The light the hand has now, following `measured` (sky, block) where the player is.
    pub fn light(&mut self, measured: [u8; 2], dt: f32, rate: f32) -> [u8; 2] {
        let measured = measured.map(f32::from);
        let follow = 1.0 - (-rate * dt).exp();
        let now = match self.light {
            Some(light) => [0, 1].map(|i| light[i] + (measured[i] - light[i]) * follow),
            None => measured,
        };
        self.light = Some(now);
        now.map(|l| l.round().clamp(0.0, 15.0) as u8)
    }
}

/// How near its blow a swing `t` seconds in is, 1 as it lands (`connect`), 0 as it starts and
/// once it is back at rest `after` seconds later.
fn closeness(t: f32, connect: f32, after: f32) -> f32 {
    if t <= connect { t / connect } else { 1.0 - (t - connect) / after }.clamp(0.0, 1.0)
}
