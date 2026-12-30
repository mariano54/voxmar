//! How a modelled creature moves (`creature_rig`, docs/models.md "Clips"): which of its
//! clips play, mixed into one another, from what the server says it does and what a fight
//! shows on it.
//!
//! - Going about, the gait its pace calls for (walk, trot, gallop, or a stalk), its phase
//!   worked out from the ground covered over the clip's stride, so a foot that is down
//!   stays down; slower than the gait's own pace the steps shorten as well as slow.
//! - Standing, it breathes, and now and then looks round, sniffs or shakes; or it eats,
//!   sleeps, listens or warns, as the server has it.
//! - An attack's clip runs by its marks: up to `strike` over the wind-up, on to `recover`
//!   as the blow lands, and the rest over the recovery, whatever each lasts.
//! - Over any of it: a flinch, the head turned to what it watches, the back bent into a
//!   turn, and a tail that swings after it.

use bevy::math::{Quat, Vec3};
use voxmar_engine::combat::Style;
use voxmar_engine::creature::brain::Pose as Doing;
use voxmar_engine::creature::pose::{Local, Mix, Pose, step};
use voxmar_engine::creature::rig::Rig;
use voxmar_engine::creature::{mix, unit_from};

/// Which of a rig's clips does what.
#[derive(Clone, Debug, Default)]
pub struct Moves {
    idle: usize,
    /// Done now and then standing about, and by night or as it calls.
    fidgets: Vec<usize>,
    howl: Option<usize>,
    /// From the slowest: each gait and the pace it is natural at, at full size.
    gaits: Vec<(usize, f32)>,
    stalk: Option<usize>,
    turns: [Option<usize>; 2],
    eat: Option<usize>,
    sleep: Option<usize>,
    alert: Option<usize>,
    warn: Option<usize>,
    stagger: Option<usize>,
    flinches: [Option<usize>; 2],
    deaths: [Option<usize>; 2],
    /// In the air: beating its wings, gliding between beats, and braking to come down.
    fly: Option<usize>,
    glide: Option<usize>,
    land: Option<usize>,
    /// Rearing into a new phase of its fight, and waking, as a boss does (once each).
    rear: Option<usize>,
    wake: Option<usize>,
    /// Every clip with a `strike`, by its name.
    attacks: Vec<(String, usize)>,
    /// For a body that stands upright: every bone from the waist up, which may do something
    /// of its own while the legs walk.
    upper: Vec<usize>,
}

/// The clip a style of attack is done with, the first a model has: a bite, a swipe of the
/// claws, a charge.
fn clips_of(style: Style) -> [&'static str; 5] {
    match style {
        Style::Stab => ["bite", "gore", "claw", "ram", "thrust"],
        Style::Slash => ["claw", "bite", "ram", "gore", "slash"],
        Style::Crush => ["ram", "gore", "claw", "bite", "punch"],
        Style::Ranged | Style::Magic => ["cast", "claw", "bite", "ram", "sling"],
    }
}

impl Moves {
    pub fn of(rig: &Rig) -> Result<Self, String> {
        Self::with_manner(rig, "")
    }

    /// The moves of one that does what it can in a `manner` of its own (a clip named
    /// `manner.walk`), and the rest as others do.
    pub fn with_manner(rig: &Rig, manner: &str) -> Result<Self, String> {
        let find = |name: &str| (!manner.is_empty()).then(|| rig.clip(&format!("{manner}.{name}"))).flatten().or_else(|| rig.clip(name));
        let need = |name: &str| find(name).ok_or(format!("no clip `{name}`"));
        let pace = |clip: usize| rig.clips[clip].meta.stride.map(|s| s / rig.clips[clip].seconds);
        let mut gaits = Vec::new();
        for name in ["walk", "trot", "gallop", "run", "sprint"] {
            if let Some(clip) = find(name) {
                gaits.push((clip, pace(clip).ok_or(format!("the gait `{name}` gives no stride"))?));
            }
        }
        if rig.clip("fly").is_none() {
            need("walk")?;
        }
        gaits.sort_by(|a, b| a.1.total_cmp(&b.1));
        let stalk = find("stalk").or(find("sneak")).filter(|&c| pace(c).is_some());
        // A manner's own blows come first, so they are found first.
        let mut attacks: Vec<(String, usize)> = Vec::new();
        for (i, c) in rig.clips.iter().enumerate().filter(|(_, c)| c.meta.strike.is_some() && c.meta.recover.is_some()) {
            match c.name.split_once('.') {
                Some((whose, name)) if whose == manner => attacks.insert(0, (name.to_owned(), i)),
                Some(_) => {}
                None => attacks.push((c.name.clone(), i)),
            }
        }
        let mut fidgets: Vec<usize> = ["look", "sniff", "shake", "paw", "stretch"].iter().filter_map(|n| find(n)).collect();
        fidgets.extend((0..rig.clips.len()).filter(|&i| rig.clips[i].meta.fidget));
        if need("idle").is_ok_and(|idle| rig.clips[idle].meta.still) {
            fidgets.clear();
        }
        let mut upper = Vec::new();
        // Only what has arms.
        if rig.bone("arm_l").is_some() && let Some(waist) = rig.bone("spine1") {
            upper.push(waist);
            for (i, bone) in rig.bones.iter().enumerate() {
                if bone.parent.is_some_and(|p| upper.contains(&p)) {
                    upper.push(i);
                }
            }
        }
        Ok(Self {
            idle: need("idle")?,
            fidgets,
            howl: find("howl"),
            gaits,
            stalk,
            turns: [find("turn_l"), find("turn_r")],
            eat: find("eat"),
            sleep: find("sleep"),
            alert: find("alert"),
            warn: find("warn"),
            stagger: find("stagger"),
            flinches: [find("flinch_l"), find("flinch_r")],
            deaths: [find("death_l"), find("death_r")],
            fly: find("fly"),
            glide: find("glide"),
            land: find("land"),
            rear: find("rear"),
            wake: find("wake"),
            attacks,
            upper,
        })
    }

    pub fn flies(&self) -> bool {
        self.fly.is_some()
    }

    /// The clip for a blow: by its move's name, else by its style.
    pub fn attack(&self, name: Option<&str>, style: Style) -> Option<usize> {
        let find = |name: &str| self.attacks.iter().find(|(n, _)| n == name).map(|(_, c)| *c);
        name.and_then(find).or_else(|| clips_of(style).into_iter().find_map(find)).or(self.attacks.first().map(|(_, c)| *c))
    }
}

/// A blow under way: how far through its wind-up it is (0..1), or seconds since it landed
/// and how long it then gathers itself.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Blow {
    Winding(f32),
    Struck { since: f32, recovery: f32 },
}

/// What a creature does this frame.
#[derive(Clone, Copy, Debug)]
pub struct Frame {
    pub dt: f32,
    pub scale: f32,
    /// How fast it goes along the way it faces, blocks a second (backwards negative), and
    /// how far it went this frame.
    pub pace: f32,
    pub went: f32,
    /// How fast it rises (or falls, negative) through the air, blocks a second: 0 on the
    /// ground.
    pub rise: f32,
    /// One that gets about by hopping: how far through its hop it is, 0 as it leaves the
    /// ground to 1 as it lands.
    pub hop: Option<f32>,
    /// One that flies: how far it is spread for flight (0 on the ground .. 1), and whether
    /// it beats its wings just now.
    pub air: Option<(f32, bool)>,
    /// Rearing up into a new phase of its fight, or, first seen so, waking.
    pub rearing: bool,
    /// How fast it turns, radians a second, to its left positive.
    pub spin: f32,
    pub doing: Doing,
    /// Its blow, with the clip it is done with.
    pub blow: Option<(usize, Blow)>,
    /// How far into reeling it is, 0 to 1.
    pub reeling: f32,
    /// Seconds since it began to fall, and over how long it falls.
    pub dying: Option<(f32, f32)>,
    /// The way it falls: to its left?
    pub falls_left: bool,
    /// Where its head turns: to its left and up, radians, from the way its body faces.
    pub look: (f32, f32),
    /// Its keeper is near: it wags.
    pub glad: bool,
    /// What it does in place of standing or going, if anything: it sits, works, swims,
    /// falls. A clip, and how far in it is (by its own time if unsaid).
    pub act: Option<(usize, Option<f32>)>,
    /// What it does from the waist up over all that: a clip, and how far in it is (by its
    /// own time if unsaid).
    pub over: Option<(usize, Option<f32>)>,
    /// It is speaking.
    pub talks: bool,
}

impl Default for Frame {
    fn default() -> Self {
        Self { dt: 0.0, scale: 1.0, pace: 0.0, went: 0.0, rise: 0.0, hop: None, air: None, rearing: false, spin: 0.0, doing: Doing::Idle, blow: None, reeling: 0.0, dying: None, falls_left: true, look: (0.0, 0.0), glad: false, act: None, over: None, talks: false }
    }
}

/// A clip playing, and how much of it shows.
#[derive(Clone, Copy, Debug)]
struct Playing {
    clip: usize,
    time: f32,
    share: f32,
}

/// A value drawn to another as by a spring.
#[derive(Clone, Copy, Debug, Default)]
struct Spring {
    at: f32,
    speed: f32,
}

impl Spring {
    /// `rate` turns a second, `damped` 1 for no swing past.
    fn follow(&mut self, to: f32, rate: f32, damped: f32, dt: f32) {
        let w = rate * std::f32::consts::TAU;
        // In small steps: a long frame would throw it.
        let steps = (dt / 0.01).ceil().clamp(1.0, 12.0);
        let h = (dt / steps).min(0.02);
        for _ in 0..steps as u32 {
            self.speed += (w * w * (to - self.at) - 2.0 * damped * w * self.speed) * h;
            self.at += self.speed * h;
        }
    }
}

/// One creature's motion.
#[derive(Clone, Debug)]
pub struct Animator {
    playing: Vec<Playing>,
    /// Which gait it is in, if it goes, and how far through the stride: strides since the
    /// start, so a foot's fall is a whole number crossed.
    gait: Option<usize>,
    pub phase: f32,
    /// How much of a gait's full step it takes.
    reach: f32,
    seed: u32,
    /// Bones it goes without: antlers, on a hind or a fawn.
    lacks: Vec<usize>,
    /// Not grown up: its head is big for it.
    young: bool,
    /// Seconds until it does something of its own, standing about, and how many it has.
    fidget: f32,
    fidgets: u32,
    /// The howl it was asked for, until it has begun.
    calling: bool,
    /// Its flinch: the clip, seconds in, and how big it is.
    flinch: Option<(usize, f32, f32)>,
    looks: f32,
    look: (f32, f32),
    tail: (Spring, Spring),
    wag: f32,
    pace_before: f32,
    /// In the air, and whether it rose from sleep as it was first seen.
    flying: bool,
    woke: Option<bool>,
    pub pose: Pose,
    pub placed: Vec<Local>,
    rest: Pose,
    scratch: (Pose, Pose),
    mix: Mix,
    /// Where each foot that is down was put, in the world, and how far off it is drawn as
    /// it is let go.
    holds: Vec<(Option<Vec3>, Vec3)>,
    /// How far each foot is raised or let down to the ground it is over (`find_ground`).
    lifts: Vec<f32>,
    /// What it does from the waist up, and how much of that shows.
    over: Option<Playing>,
    face: Option<Face>,
}

/// The parts of a face that move by themselves, if a body has them.
#[derive(Clone, Copy, Debug)]
struct Face {
    eyes: usize,
    lids: usize,
    mouth: Option<usize>,
    /// Model space's axes at rest in the head's.
    frame: Quat,
    /// Seconds until it blinks, how far into a blink it is, and how long it has talked.
    waits: f32,
    blinks: u32,
    talked: f32,
    /// Where the eyes are turned, eased quicker than the head.
    eyes_at: (f32, f32),
}

/// How far the eyes slide to look aside, up and down, in blocks, and how much a lid and a
/// mouth grow to come out from behind the face.
const EYES: (f32, f32) = (0.021, 0.008);
const LIDS: f32 = 0.10;
const BLINK: f32 = 0.16;

impl Face {
    fn of(rig: &Rig, seed: u32) -> Option<Self> {
        let (eyes, lids) = (rig.bone("eyes")?, rig.bone("lids")?);
        let head = rig.bones[eyes].parent?;
        let turned = rig.rest().globals(rig)[head].to_scale_rotation_translation().1;
        Some(Self { eyes, lids, mouth: rig.bone("mouth"), frame: turned.inverse(), waits: 1.0 + unit_from(mix(u64::from(seed), 41)) * 3.0, blinks: 0, talked: 0.0, eyes_at: (0.0, 0.0) })
    }
}

/// Whether a charge has struck out and runs on: its clip has done its part, and its gait
/// carries it for as long as it goes.
fn running_on(rig: &Rig, clip: usize, blow: Blow, pace: f32) -> bool {
    let meta = &rig.clips[clip].meta;
    let burst = meta.recover.zip(meta.strike).map_or(0.0, |(recover, strike)| recover - strike);
    meta.runs && pace.abs() > 1.0 && matches!(blow, Blow::Struck { since, .. } if since >= burst)
}

/// How long each change takes to fade in, in seconds.
const INTO_BLOW: f32 = 0.07;
const INTO_GAIT: f32 = 0.16;
const INTO_REST: f32 = 0.55;
const INTO_STAND: f32 = 0.24;
const INTO_OVER: f32 = 0.12;
/// How far past the pace between two gaits it goes before it changes from one to the other.
const STAYS: f32 = 0.10;
/// How much bigger a young one's head is, for its size, than a grown one's.
const YOUNG_HEAD: f32 = 1.22;
/// Rising or falling faster than this it is in the air: up a step, or down one.
const LEAPS: f32 = 1.6;
/// Where in a hopping gait's cycle its hinds have pushed off, and where they come down
/// again past its fores.
const HOP: (f32, f32) = (0.14, 0.94);
/// Slower than this it stands.
const STANDS: f32 = 0.12;

impl Animator {
    pub fn new(rig: &Rig, moves: &Moves, seed: u32, young: bool) -> Self {
        let first = unit_from(mix(u64::from(seed), 5));
        // Clips are of the body as modelled, whatever this one's build.
        let mut pose = rig.rest();
        for (bone, (was, _, _)) in pose.0.iter_mut().zip(&rig.fit) {
            bone.place = *was;
        }
        Self {
            playing: vec![Playing { clip: moves.idle, time: first * rig.clips[moves.idle].seconds, share: 1.0 }],
            gait: None,
            phase: first,
            reach: 0.0,
            seed,
            lacks: rig.some.iter().filter(|&&(bone, share)| young || unit_from(mix(u64::from(seed), 60 + bone as u64)) >= share).map(|&(bone, _)| bone).collect(),
            young,
            fidget: 2.0 + first * 7.0,
            fidgets: 0,
            calling: false,
            flinch: None,
            looks: 0.0,
            look: (0.0, 0.0),
            tail: Default::default(),
            wag: 0.0,
            pace_before: 0.0,
            flying: false,
            woke: None,
            rest: pose.clone(),
            scratch: (pose.clone(), pose.clone()),
            placed: Vec::new(),
            pose,
            mix: Mix::default(),
            holds: vec![(None, Vec3::ZERO); rig.legs.len()],
            lifts: vec![0.0; rig.legs.len()],
            over: None,
            face: Face::of(rig, seed),
        }
    }

    /// Struck from its left or its right, by a blow `size` big: it flinches, from the moment
    /// the blow has bent it, so a freeze holds it bent.
    pub fn struck(&mut self, moves: &Moves, from_left: bool, size: f32) {
        // Struck on its left it bends to its right.
        if let Some(clip) = moves.flinches[usize::from(!from_left)].or(moves.flinches[usize::from(from_left)]) {
            self.flinch = Some((clip, 0.035, size.clamp(0.35, 1.5)));
        }
    }

    /// It calls to its kind: it howls, if it can and is standing.
    pub fn call(&mut self) {
        self.calling = true;
    }

    /// The gait for `pace` (blocks a second, at full size), staying in the one it is in near
    /// the pace between them.
    fn choose(&self, moves: &Moves, pace: f32) -> usize {
        let mut chosen = moves.gaits[0].0;
        for pair in moves.gaits.windows(2) {
            let between = (pair[0].1 * pair[1].1).sqrt();
            let faster = self.gait.is_some_and(|g| moves.gaits.iter().skip_while(|(c, _)| *c != pair[1].0).any(|(c, _)| *c == g));
            if pace > between * if faster { 1.0 - STAYS } else { 1.0 + STAYS } {
                chosen = pair[1].0;
            }
        }
        chosen
    }

    /// Moves on by a frame: its pose, and where each bone then is in model space
    /// ([`Animator::placed`]).
    pub fn frame(&mut self, rig: &Rig, moves: &Moves, now: &Frame) {
        let Frame { dt, scale, .. } = *now;
        let standing = now.pace.abs() < STANDS;
        // Bigger animals step slower: a gait's own pace goes with the root of their size.
        let sized = scale.max(0.05).sqrt();
        let mut fade = INTO_STAND;
        let mut time = None;
        let mut gait = None;
        let mut head_free = true;
        let done = |p: &Playing| p.time >= rig.clips[p.clip].seconds - 1e-3;
        // A blow while it goes is struck from the waist up, the legs going on.
        let going_blow = now.blow.filter(|_| !standing && !moves.upper.is_empty());
        let current = self.playing.first().copied();
        self.flying = now.air.is_some_and(|(spread, _)| spread > if self.flying { 0.5 } else { 0.85 });
        let woke = *self.woke.get_or_insert(now.rearing);
        if !now.rearing {
            self.woke = Some(false);
        }
        let want = if let Some((since, fall)) = now.dying
            && let Some(clip) = moves.deaths[usize::from(!now.falls_left)].or(moves.deaths[0]).or(moves.deaths[1])
        {
            let c = &rig.clips[clip];
            let landed = c.meta.landed.unwrap_or(c.seconds);
            time = Some(if since < fall { since / fall.max(0.01) * landed } else { landed + since - fall });
            (fade, head_free) = (0.05, false);
            clip
        } else if now.reeling > 0.05
            && let Some(clip) = moves.stagger
        {
            (fade, head_free) = (0.12, false);
            clip
        } else if let Some((clip, blow)) = now.blow.filter(|&(clip, blow)| going_blow.is_none() && !running_on(rig, clip, blow, now.pace)) {
            time = Some(blow_time(rig, clip, blow));
            (fade, head_free) = (INTO_BLOW, matches!(blow, Blow::Winding(s) if s < 0.8));
            clip
        } else if now.rearing
            && let Some(clip) = if woke { moves.wake.or(moves.rear) } else { moves.rear }
        {
            (fade, head_free) = (0.12, false);
            clip
        } else if self.flying
            && let Some(fly) = moves.fly
        {
            fade = 0.14;
            match now.air {
                _ if now.rise < -1.4 && moves.land.is_some() => moves.land.unwrap_or(fly),
                Some((_, false)) => moves.glide.unwrap_or(fly),
                _ => fly,
            }
        } else if now.rise.abs() > LEAPS
            && now.hop.is_none()
            && let Some(flutter) = moves.fly
        {
            // A ground bird up or down a step: a flutter.
            flutter
        } else if !standing
            && moves.gaits.is_empty()
            && let Some(fly) = moves.fly
        {
            fade = 0.3;
            fly
        } else if let Some((act, at)) = now.act {
            time = at;
            fade = if matches!(now.doing, Doing::Resting) { INTO_REST } else { INTO_GAIT };
            head_free = !matches!(now.doing, Doing::Resting) || moves.sleep != Some(act);
            act
        } else if now.rise.abs() > LEAPS
            && now.hop.is_none()
            && let Some(&(run, _)) = moves.gaits.last()
        {
            // A leap: its longest stretch going up, gathering its feet as it comes down.
            time = Some(rig.clips[run].seconds * if now.rise > 0.0 { 0.34 } else { 0.92 });
            (fade, self.reach) = (0.12, 1.0);
            run
        } else if !standing {
            let pace = now.pace.abs() / sized;
            let clip = match moves.stalk {
                Some(stalk) if matches!(now.doing, Doing::Crouched | Doing::Warning) && pace < moves.gaits.last().map_or(1.0, |g| g.1) * 0.5 => stalk,
                _ => self.choose(moves, pace),
            };
            (fade, gait) = (INTO_GAIT, Some(clip));
            clip
        } else if let Some(turn) = moves.turns[usize::from(now.spin < 0.0)].filter(|_| now.spin.abs() > 0.5 && !matches!(now.doing, Doing::Resting)) {
            fade = 0.12;
            turn
        } else {
            let at = match now.doing {
                Doing::Grazing => moves.eat,
                Doing::Resting => moves.sleep,
                Doing::Alert => moves.alert,
                Doing::Warning => moves.warn.or(moves.alert),
                Doing::Crouched => moves.stalk,
                Doing::Idle | Doing::Attacking | Doing::Working | Doing::Talking | Doing::Eating | Doing::Trading | Doing::Cowering => None,
            };
            if matches!(now.doing, Doing::Resting | Doing::Grazing) {
                (fade, head_free) = (INTO_REST, false);
            }
            match at {
                Some(clip) => clip,
                None => {
                    // Standing about: something of its own now and then, played out once.
                    let own = |clip: usize| moves.fidgets.contains(&clip) || moves.howl == Some(clip);
                    match current.filter(|p| own(p.clip) && !done(p)) {
                        Some(p) => {
                            head_free = false;
                            p.clip
                        }
                        None => {
                            self.fidget -= dt;
                            if self.calling && let Some(howl) = moves.howl {
                                (self.calling, head_free) = (false, false);
                                howl
                            } else if self.fidget <= 0.0 && !moves.fidgets.is_empty() {
                                self.fidgets += 1;
                                let roll = mix(u64::from(self.seed), 90 + u64::from(self.fidgets));
                                self.fidget = 4.0 + unit_from(mix(roll, 3)) * 9.0;
                                head_free = false;
                                moves.fidgets[(unit_from(roll) * moves.fidgets.len() as f32) as usize % moves.fidgets.len()]
                            } else {
                                moves.idle
                            }
                        }
                    }
                }
            }
        };
        if !standing || now.blow.is_some() {
            self.calling = false;
        }

        // The wanted clip first in the list and growing, the rest fading out behind it.
        let begun = match self.playing.iter().position(|p| p.clip == want) {
            Some(i) => {
                self.playing.swap(0, i);
                // One that had faded or run out begins again.
                let p = self.playing[0];
                p.share < 0.02 || (i != 0 && !rig.clips[want].meta.looped && time.is_none())
            }
            None => {
                self.playing.insert(0, Playing { clip: want, time: 0.0, share: 0.0 });
                true
            }
        };
        if begun && time.is_none() {
            // A loop picks up anywhere, so a herd does not breathe as one.
            let looped = rig.clips[want].meta.looped && gait.is_none();
            self.playing[0].time = if looped { unit_from(mix(u64::from(self.seed), want as u64)) * rig.clips[want].seconds } else { 0.0 };
        }
        let grow = dt / fade.max(1e-3);
        let before: f32 = self.playing.iter().skip(1).map(|p| p.share).sum();
        self.playing[0].share = (self.playing[0].share + grow).min(1.0);
        let left = 1.0 - self.playing[0].share;
        for p in self.playing.iter_mut().skip(1) {
            p.share *= if before > 1e-4 { (left / before).min(1.0) } else { 0.0 };
        }
        let mut i = 0;
        self.playing.retain(|p| {
            i += 1;
            i == 1 || p.share > 0.004
        });

        // The gait's phase by the ground covered.
        let is_gait = |clip: usize| rig.clips[clip].meta.stride.is_some();
        self.gait = gait;
        if let Some(clip) = gait {
            let c = &rig.clips[clip];
            let stride = c.meta.stride.unwrap_or(1.0) * scale;
            let natural = stride / (c.seconds * sized);
            let reach = (now.pace.abs() / natural.max(0.05)).min(1.0).sqrt().max(0.25);
            self.reach += (reach - self.reach) * (12.0 * dt).min(1.0);
            // Mixed with the gait it comes out of, by how much of each shows.
            let (mut sum, mut total) = (0.0, 0.0);
            for p in self.playing.iter().filter(|p| is_gait(p.clip)) {
                sum += rig.clips[p.clip].meta.stride.unwrap_or(1.0) * p.share;
                total += p.share;
            }
            let covered = if total > 1e-3 { sum / total * scale } else { stride };
            if let Some(hop) = now.hop {
                // A hop's push, flight and landing are the server's: its clip keeps up with
                // them, never going back.
                self.reach = 1.0;
                let behind = (HOP.0 + (HOP.1 - HOP.0) * hop - self.phase).rem_euclid(1.0);
                self.phase += if behind < 0.5 { behind * (22.0 * dt).min(1.0) } else { 0.0 };
            } else {
                self.phase += now.went / (covered * self.reach).max(1e-3);
            }
        } else if now.rise.abs() <= LEAPS {
            self.reach += (0.0 - self.reach) * (9.0 * dt).min(1.0);
        }
        let turning = rig.clips[want].meta.turn;
        for (i, p) in self.playing.iter_mut().enumerate() {
            let c = &rig.clips[p.clip];
            if i == 0 && let Some(time) = time {
                // Eased, so a leap's gathering is a movement; a blow's and a death's own
                // times run on by themselves.
                p.time = if is_gait(p.clip) { p.time.rem_euclid(c.seconds) + (time - p.time.rem_euclid(c.seconds)) * (9.0 * dt).min(1.0) } else { time };
            } else if is_gait(p.clip) {
                p.time = self.phase * c.seconds;
            } else if i == 0 && let Some(turn) = turning {
                p.time += now.spin.abs() * dt / turn.max(0.05) * c.seconds;
            } else {
                p.time += dt;
            }
        }

        // Mixed. A gait at less than its full step is part standing.
        self.mix.clear(rig.bones.len());
        let mut stood = 0.0;
        for p in &self.playing {
            let share = if is_gait(p.clip) {
                stood += p.share * (1.0 - self.reach);
                p.share * self.reach
            } else {
                p.share
            };
            if share > 1e-3 {
                // From its rest: a clip says nothing of a bone it never moves from it.
                self.scratch.0.0.clone_from(&self.rest.0);
                rig.clips[p.clip].sample(p.time, &mut self.scratch.0);
                self.mix.add(&self.scratch.0, share);
            }
        }
        if stood > 1e-3 {
            self.scratch.0.0.clone_from(&self.rest.0);
            rig.clips[moves.idle].sample(self.phase * 0.3, &mut self.scratch.0);
            self.mix.add(&self.scratch.0, stood);
        }
        self.mix.write(&mut self.pose);
        self.lay_over(rig, moves, now, going_blow);
        for (bone, (was, at, moves)) in self.pose.0.iter_mut().zip(&rig.fit) {
            bone.place = *at + (bone.place - *was) * *moves;
        }

        for &bone in &self.lacks {
            self.pose.0[bone].size = 1e-3;
        }

        if self.young && let Some(&head) = rig.neck.last() {
            self.pose.0[head].size *= YOUNG_HEAD;
        }

        // A flinch over it all.
        if let Some((clip, at, size)) = self.flinch.as_mut() {
            *at += dt;
            let (clip, at, size) = (*clip, *at, *size);
            if at >= rig.clips[clip].seconds || now.dying.is_some() {
                self.flinch = None;
            } else {
                self.pose.add(rig, clip, at, size, &mut self.scratch);
            }
        }
        self.pose.placed_in(rig, &mut self.placed);
        self.show_face(now);
        self.turn_parts(rig, now, head_free);
        self.pose.placed_in(rig, &mut self.placed);
    }

    /// What it does from the waist up, over what the rest of it does.
    fn lay_over(&mut self, rig: &Rig, moves: &Moves, now: &Frame, going_blow: Option<(usize, Blow)>) {
        let alive = now.dying.is_none() && now.reeling <= 0.05;
        let want = going_blow.map(|(clip, blow)| (clip, Some(blow_time(rig, clip, blow)), INTO_BLOW)).or(now.over.map(|(clip, time)| (clip, time, INTO_OVER))).filter(|_| alive);
        let step = |share: f32, to: f32, fade: f32| if to > share { (share + now.dt / fade).min(to) } else { (share - now.dt / fade).max(to) };
        match want {
            Some((clip, time, fade)) => {
                let over = self.over.get_or_insert(Playing { clip, time: 0.0, share: 0.0 });
                if over.clip != clip {
                    // Straight from one to the other: the next begins where this has got to.
                    *over = Playing { clip, time: 0.0, share: over.share * 0.5 };
                }
                over.time = time.unwrap_or(over.time + now.dt);
                let ended = time.is_none() && !rig.clips[clip].meta.looped && over.time >= rig.clips[clip].seconds;
                over.share = step(over.share, if ended { 0.0 } else { 1.0 }, fade);
            }
            None => {
                if let Some(over) = self.over.as_mut() {
                    over.time += now.dt;
                    over.share = step(over.share, 0.0, INTO_OVER * 1.6);
                    if over.share <= 0.0 {
                        self.over = None;
                    }
                }
            }
        }
        let Some(over) = self.over.filter(|o| o.share > 1e-3) else { return };
        self.scratch.0.0.clone_from(&self.pose.0);
        rig.clips[over.clip].sample(over.time, &mut self.scratch.0);
        let share = over.share * over.share * (3.0 - 2.0 * over.share);
        // From the waist it faces as the clip has it, however the hips under it are turned: an
        // archer still aims ahead.
        if let Some(&waist) = moves.upper.first() {
            let facing = |pose: &Pose| {
                let (mut turn, mut up) = (Quat::IDENTITY, rig.bones[waist].parent);
                while let Some(bone) = up {
                    (turn, up) = (pose.0[bone].turn * turn, rig.bones[bone].parent);
                }
                turn
            };
            let (hips, meant) = (facing(&self.pose), facing(&self.scratch.0));
            let local = &mut self.scratch.0.0[waist];
            local.turn = (hips.inverse() * meant * local.turn).normalize();
        }
        for &bone in &moves.upper {
            let (to, from) = (self.scratch.0.0[bone], &mut self.pose.0[bone]);
            let turn = if from.turn.dot(to.turn) < 0.0 { -to.turn } else { to.turn };
            *from = Local { turn: from.turn.lerp(turn, share), place: from.place.lerp(to.place, share), size: from.size + (to.size - from.size) * share };
        }
    }

    /// Eyes that go where it looks before the head does, blinks, and a mouth that moves as it
    /// speaks.
    fn show_face(&mut self, now: &Frame) {
        let Some(face) = self.face.as_mut() else { return };
        let ease = |rate: f32| (rate * now.dt).min(1.0);
        let alive = now.dying.is_none();
        // The eyes go all the way at once and come back as the head catches up.
        let aside = |to: f32, at: f32, most: f32| (((to - at) * 1.4 + to * 0.35) / 0.6).clamp(-1.0, 1.0) * most;
        let to = if alive { (aside(now.look.0, self.look.0, EYES.0), aside(now.look.1, self.look.1, EYES.1)) } else { (0.0, 0.0) };
        face.eyes_at.0 += (to.0 - face.eyes_at.0) * ease(18.0);
        face.eyes_at.1 += (to.1 - face.eyes_at.1) * ease(18.0);
        // To its left is −x.
        self.pose.0[face.eyes].place += face.frame * Vec3::new(-face.eyes_at.0, face.eyes_at.1, 0.0);
        face.waits -= now.dt;
        if face.waits < -BLINK {
            face.blinks += 1;
            let roll = unit_from(mix(u64::from(self.seed), 400 + u64::from(face.blinks)));
            // Now and then twice together.
            face.waits = if roll < 0.18 { 0.12 } else { 1.6 + roll * 4.2 };
        }
        if face.waits < 0.0 && alive {
            let shut = (1.0 - (-face.waits / BLINK * 2.0 - 1.0).abs()) * 1.6;
            let lids = &mut self.pose.0[face.lids];
            lids.size = lids.size.max(1.0 + LIDS * shut.min(1.0));
        }
        face.talked = if now.talks && alive { face.talked + now.dt } else { 0.0 };
        if face.talked > 0.0 && let Some(mouth) = face.mouth {
            // Syllables, a few to a word, a breath between.
            let t = face.talked;
            let says = ((t * 21.0).sin() * 0.6 + (t * 33.0 + 1.0).sin() * 0.4).max(0.0) * if (t * 0.9).fract() < 0.78 { 1.0 } else { 0.0 };
            self.pose.0[mouth].size += LIDS * says.min(1.0);
        }
    }

    /// The head to what it watches, the back into its turn, the tail after it all.
    fn turn_parts(&mut self, rig: &Rig, now: &Frame, head_free: bool) {
        let dt = now.dt;
        let alive = now.dying.is_none();
        let ease = |rate: f32| (rate * dt).min(1.0);
        self.looks += (f32::from(u8::from(head_free && alive)) - self.looks) * ease(7.0);
        self.look.0 += (now.look.0 - self.look.0) * ease(9.0);
        self.look.1 += (now.look.1 - self.look.1) * ease(9.0);
        let n = rig.neck.len();
        if n > 0 && self.looks > 1e-3 && (self.look.0.abs() > 1e-3 || self.look.1.abs() > 1e-3) {
            // The head takes half of it, the neck the rest between its bones.
            for (i, &bone) in rig.neck.iter().enumerate() {
                let part = if i + 1 == n { 0.5 } else { 0.5 / (n - 1).max(1) as f32 } * self.looks;
                let turn = Quat::from_rotation_y(self.look.0 * part) * Quat::from_rotation_x(self.look.1 * part);
                self.pose.turn(rig, &self.placed, bone, turn);
            }
        }
        let bend = (now.spin * 0.07 * (now.pace.abs() / 2.0).min(1.0)).clamp(-0.2, 0.2) * f32::from(u8::from(alive));
        if bend.abs() > 1e-3 {
            for &bone in &rig.spine {
                self.pose.turn(rig, &self.placed, bone, Quat::from_rotation_y(bend / rig.spine.len() as f32));
            }
        }
        if rig.tail.is_empty() {
            return;
        }
        let gathers = ((now.pace - self.pace_before) / dt.max(1e-3)).clamp(-30.0, 30.0);
        self.pace_before = now.pace;
        let (swings, lifts) = &mut self.tail;
        swings.follow((-now.spin * 0.22).clamp(-0.8, 0.8), 1.9, 0.32, dt);
        lifts.follow((-gathers * 0.03).clamp(-0.5, 0.5), 2.2, 0.35, dt);
        self.wag += dt * 13.0;
        let wag = if now.glad && alive { self.wag.sin() * 0.55 } else { 0.0 };
        let tails = rig.tail.len() as f32;
        for (i, &bone) in rig.tail.iter().enumerate() {
            // Each further on swings a little later than the last.
            let late = (i as f32 + 1.0) / tails;
            let yaw = (self.tail.0.at - self.tail.0.speed * 0.02 * late) / tails * 1.4 + wag * if i == 0 { 0.7 } else { 0.3 };
            let pitch = self.tail.1.at / tails;
            if yaw.abs() > 1e-4 || pitch.abs() > 1e-4 {
                self.pose.turn(rig, &self.placed, bone, Quat::from_rotation_y(yaw) * Quat::from_rotation_x(-pitch));
            }
        }
    }

    /// How much of what shows is a gait: whether its feet are to be held where they fall.
    fn striding(&self, rig: &Rig) -> f32 {
        self.playing.iter().filter(|p| rig.clips[p.clip].meta.stride.is_some()).map(|p| p.share).sum()
    }

    /// Which stride a leg is down in, if it is down: by the gait that shows most.
    pub fn down(&self, rig: &Rig, leg: usize) -> Option<i64> {
        let clip = self.gait.filter(|_| self.playing.first().is_some_and(|p| p.share > 0.5))?;
        let &(falls, duty) = rig.clips[clip].falls.get(leg)?;
        let at = self.phase - falls;
        (at.rem_euclid(1.0) < duty).then_some(at.floor() as i64)
    }

    /// Raises or lets down each foot to the ground under it, as far as its leg goes: on a
    /// step, a slope. `feet` is the level the body stands at, `ground` how high the ground at
    /// a place is over that (none: as if level).
    pub fn find_ground(&mut self, rig: &Rig, root: &bevy::prelude::Transform, feet: f32, dt: f32, ground: impl Fn(Vec3) -> Option<f32>) {
        for (i, leg) in rig.legs.iter().enumerate() {
            let toe = root.transform_point(self.placed[leg.toe].place);
            // As high over the ground there as its clip has it over the level.
            let own = self.placed[leg.toe].place.y * root.scale.y;
            let by = feet + ground(toe).unwrap_or(0.0) + own - toe.y;
            let long = self.placed[leg.upper].place.distance(self.placed[leg.lower].place) * root.scale.y;
            let by = if by.abs() < 0.02 { 0.0 } else { by.clamp(-long * 0.8, long * 0.9) };
            self.lifts[i] += (by - self.lifts[i]) * (14.0 * dt).min(1.0);
            if self.lifts[i].abs() > 4e-3 {
                let by: Vec3 = root.rotation.inverse() * Vec3::Y * self.lifts[i] / root.scale.y.max(1e-3);
                step(rig, &mut self.pose, &mut self.placed, leg, by);
            }
        }
    }

    /// Holds each foot that is down where it came down, bending its leg to reach: what the
    /// mixing of gaits, a turn or a change of pace would have it slide. `root` is where the
    /// body stands in the world.
    pub fn plant(&mut self, rig: &Rig, root: &bevy::prelude::Transform, dt: f32) {
        let striding = self.striding(rig);
        for (i, leg) in rig.legs.iter().enumerate() {
            let toe = root.transform_point(self.placed[leg.toe].place);
            let long = self.placed[leg.upper].place.distance(self.placed[leg.lower].place) + self.placed[leg.lower].place.distance(self.placed[leg.foot].place);
            let most = long * root.scale.x * 0.35;
            let down = striding > 0.6 && self.down(rig, i).is_some();
            let (hold, off) = &mut self.holds[i];
            if down {
                let at = *hold.get_or_insert(toe + *off);
                let by = (at - toe).with_y(0.0);
                if by.length() > most {
                    // Too far to hold: it steps.
                    *hold = Some(toe);
                    *off *= 1.0 - (16.0 * dt).min(1.0);
                } else {
                    *off = by;
                }
            } else {
                *hold = None;
                *off *= 1.0 - (16.0 * dt).min(1.0);
            }
            if off.length_squared() > 1e-7 {
                let by: Vec3 = root.rotation.inverse() * *off / root.scale.x.max(1e-3);
                step(rig, &mut self.pose, &mut self.placed, leg, by);
            }
        }
    }
}

/// Where in its clip a blow is.
fn blow_time(rig: &Rig, clip: usize, blow: Blow) -> f32 {
    let c = &rig.clips[clip];
    let (strike, recover) = (c.meta.strike.unwrap_or(0.0), c.meta.recover.unwrap_or(c.seconds));
    match blow {
        Blow::Winding(share) => share.clamp(0.0, 1.0) * strike,
        Blow::Struck { since, recovery } => {
            let snap = recover - strike;
            if since < snap { strike + since } else { recover + (since - snap) / (recovery - snap).max(0.05) * (c.seconds - recover) }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::prelude::Transform;

    fn wolf() -> (Rig, Moves) {
        let file = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/models/creatures/wolf.glb");
        let rig = Rig::read(&std::fs::read(file).unwrap()).unwrap();
        let moves = Moves::of(&rig).unwrap();
        (rig, moves)
    }

    fn standing() -> Frame {
        Frame { dt: 1.0 / 60.0, ..Default::default() }
    }

    fn toes(rig: &Rig, animator: &Animator) -> Vec<Vec3> {
        rig.legs.iter().map(|leg| animator.placed[leg.toe].place).collect()
    }

    /// The point of it all: whatever its pace, speeding up through every gait and slowing
    /// again, a foot that is down stays where it was put.
    #[test]
    fn feet_that_are_down_stay_where_they_fall_at_any_pace() {
        let (rig, moves) = wolf();
        let mut animator = Animator::new(&rig, &moves, 3, false);
        let (mut z, mut slid, mut down) = (0.0f32, 0.0f32, 0);
        let mut before: Vec<(Option<i64>, Vec3)> = vec![(None, Vec3::ZERO); 4];
        let mut gaits = std::collections::BTreeSet::new();
        for i in 0..1200 {
            let t = i as f32 / 60.0;
            let pace = 4.0 - 3.9 * (t * std::f32::consts::TAU / 20.0).cos();
            let went = pace / 60.0;
            z -= went;
            animator.frame(&rig, &moves, &Frame { pace, went, ..standing() });
            animator.plant(&rig, &Transform::from_xyz(0.0, 0.0, z), 1.0 / 60.0);
            gaits.extend(animator.gait.map(|g| rig.clips[g].name.clone()));
            for (leg, toe) in toes(&rig, &animator).into_iter().enumerate() {
                let at = toe + Vec3::Z * z;
                let stride = animator.down(&rig, leg);
                if stride.is_some() && stride == before[leg].0 {
                    slid += (at - before[leg].1).with_y(0.0).length();
                    down += 1;
                }
                before[leg] = (stride, at);
            }
        }
        assert_eq!(gaits.into_iter().collect::<Vec<_>>(), ["gallop", "trot", "walk"]);
        let each = slid / down as f32;
        assert!(down > 1200 && each < 0.006, "slid {each:.4} blocks a frame over {down} foot frames, the body going up to 0.13");
    }

    /// The jaws open through the wind-up, however long it is, and are shut by the time the
    /// blow has done; and it is standing again as its recovery ends.
    #[test]
    fn a_bite_keeps_the_fights_times() {
        let (rig, moves) = wolf();
        let bite = moves.attack(None, Style::Stab).unwrap();
        assert_eq!(rig.clips[bite].name, "bite");
        let jaw = rig.bone("jaw").unwrap();
        let shut = rig.bones[jaw].rest.turn;
        for (windup, recovery) in [(0.35, 0.4), (0.5, 0.6), (0.9, 1.2)] {
            let mut animator = Animator::new(&rig, &moves, 1, false);
            let open = |a: &Animator| a.pose.0[jaw].turn.angle_between(shut).to_degrees();
            let mut t = 0.0;
            while t < windup {
                animator.frame(&rig, &moves, &Frame { blow: Some((bite, Blow::Winding(t / windup))), ..standing() });
                t += 1.0 / 60.0;
            }
            assert!(open(&animator) > 24.0, "{windup} s: its jaws are {:.0} degrees open as it lets go", open(&animator));
            let mut since = 0.0;
            let mut snapped = None;
            while since < recovery {
                animator.frame(&rig, &moves, &Frame { blow: Some((bite, Blow::Struck { since, recovery })), ..standing() });
                if open(&animator) < 8.0 && snapped.is_none() {
                    snapped = Some(since);
                }
                since += 1.0 / 60.0;
            }
            assert!(snapped.is_some_and(|s| s < 0.16), "its jaws shut {snapped:?} s after the blow");
        }
    }

    /// Killed, it is down on its side as its fall ends, and still after.
    #[test]
    fn a_killed_wolf_lies_on_its_side() {
        let (rig, moves) = wolf();
        for falls_left in [true, false] {
            let mut animator = Animator::new(&rig, &moves, 1, false);
            let chest = rig.bone("chest").unwrap();
            let fall = 0.4;
            let mut heights = Vec::new();
            for i in 0..90 {
                let t = i as f32 / 60.0;
                animator.frame(&rig, &moves, &Frame { dying: Some((t, fall)), falls_left, ..standing() });
                heights.push(animator.placed[chest].place.y);
            }
            let down = heights[(fall * 60.0) as usize + 2];
            assert!(heights[0] > 0.6 && down < 0.32, "its chest goes from {} to {down}", heights[0]);
            assert!((heights[89] - heights[80]).abs() < 1e-3, "it lies still");
            let up = animator.placed[chest].turn * rig.bones[chest].inverse_bind.to_scale_rotation_translation().1 * Vec3::Y;
            assert!(up.y.abs() < 0.3 && (up.x < 0.0) == falls_left, "on its side: its back points {up}");
        }
    }

    /// Standing about it does something of its own now and then, and comes back to standing.
    #[test]
    fn a_standing_wolf_fidgets_and_settles() {
        let (rig, moves) = wolf();
        let mut animator = Animator::new(&rig, &moves, 9, false);
        let mut seen = std::collections::BTreeSet::new();
        let mut idle = 0;
        for _ in 0..60 * 90 {
            animator.frame(&rig, &moves, &standing());
            let name = rig.clips[animator.playing[0].clip].name.clone();
            idle += u32::from(name == "idle");
            seen.insert(name);
        }
        assert!(seen.len() >= 3, "only {seen:?} in a minute and a half");
        assert!((60 * 40..60 * 80).contains(&idle), "it stood {idle} frames of 5400");
        animator.call();
        animator.frame(&rig, &moves, &standing());
        assert!(moves.howl.is_some());
    }

    /// The change from any one thing to another is a movement, never a jump: no bone turns
    /// further in a frame than a fast blow does.
    #[test]
    fn nothing_jumps_as_it_changes_what_it_does() {
        let (rig, moves) = wolf();
        let mut animator = Animator::new(&rig, &moves, 2, false);
        let doings = [Doing::Idle, Doing::Grazing, Doing::Alert, Doing::Warning, Doing::Resting, Doing::Idle];
        let mut before: Option<Vec<Local>> = None;
        for i in 0..60 * 12 {
            let doing = doings[i / 60 % doings.len()];
            let pace = if (60 * 7..60 * 9).contains(&i) { 5.0 } else { 0.0 };
            animator.frame(&rig, &moves, &Frame { doing, pace, went: pace / 60.0, ..standing() });
            if let Some(before) = &before {
                let (bone, most) = before.iter().zip(&animator.placed).map(|(a, b)| a.place.distance(b.place)).enumerate().max_by(|a, b| a.1.total_cmp(&b.1)).unwrap();
                let playing: Vec<_> = animator.playing.iter().map(|p| (&rig.clips[p.clip].name, p.share, p.time)).collect();
                assert!(most < 0.14, "{} went {most:.2} blocks in a frame at {:.2} s: {playing:?}", rig.bones[bone].name, i as f32 / 60.0);
            }
            before = Some(animator.placed.clone());
        }
    }

    /// An archer on the move aims where they face: laid over a stride from the waist up, the
    /// bow arm points as the clip has it, though the hips are the walk's.
    #[test]
    fn what_is_laid_over_a_stride_faces_as_it_is_meant_to() {
        let file = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/models/people/person.glb");
        let rig = Rig::read(&std::fs::read(file).unwrap()).unwrap();
        let moves = Moves::of(&rig).unwrap();
        let (draw, arm, hand) = (rig.clip("draw").unwrap(), rig.bone("arm_l").unwrap(), rig.bone("hand_l").unwrap());
        let aims = |frame: Frame| {
            let mut animator = Animator::new(&rig, &moves, 1, false);
            for _ in 0..60 {
                animator.frame(&rig, &moves, &frame);
            }
            (animator.placed[hand].place - animator.placed[arm].place).normalize()
        };
        let still = aims(Frame { act: Some((draw, Some(0.9))), ..standing() });
        let going = aims(Frame { over: Some((draw, Some(0.9))), pace: 2.0, went: 2.0 / 60.0, ..standing() });
        assert!(still.z < -0.9, "standing, the bow arm points {still}");
        assert!(going.dot(still) > 0.97, "on the move the bow arm points {going}, {still} standing");
    }
}
