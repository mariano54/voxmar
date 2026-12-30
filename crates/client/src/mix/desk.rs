//! The mixing desk: every sound the game plays passes through it, on the audio thread, on
//! its way to the speakers. It knows nothing of Bevy or of the world; the game tells it
//! what to start, how loud and where each voice is heard, and what space the player is in
//! ([`Order`]), and it does the rest a block of samples at a time:
//!
//! - Each voice is played at its own speed, muffled by a low-pass (distance, walls, water),
//!   placed between the ears (the far ear quieter, duller by the same filter and a fraction
//!   of a millisecond later, which is how ears tell), and every change is eased over a
//!   block, so nothing moves with a click.
//! - Voices add up on a bus for each kind of sound. A bus can press another down
//!   ([`Press`]): the music and the ambience dip under a blow that lands, by how loud the
//!   blow really is and for as long as it rings, then come back.
//! - What voices send to the space comes back as its echo: a small room's, or a wide one's
//!   (two networks of delay lines, [`Echo`]), as long and as dark as the space says.
//! - A limiter that sees a block ahead holds the sum under full scale ([`Limiter`]): a
//!   crowded fight is dense, never clipped.

use crossbeam_channel::{Receiver, Sender};

use crate::sfx::RATE;

const SR: f32 = RATE as f32;
/// Frames made at a time (1.5 ms): how finely volumes move and the busses press.
pub const BLOCK: usize = 64;
/// The most the desk lets out: a hair under full scale.
pub const CEILING: f32 = 0.93;
/// Busses there may be: one for each kind of sound.
pub const BUSSES: usize = 8;
/// A low-pass set above this is left out: nobody hears it.
const OPEN: f32 = 16_000.0;
/// Frames the far ear hears a sound late when it is right beside the other (0.6 ms).
const EARS_APART: f32 = 26.0;
const EAR_LINE: usize = 32;
/// How much quieter the far ear hears a sound right beside the other.
const FAR_EAR: f32 = 0.7;
/// Seconds a voice stopped takes to fade out at the least, so that it never clicks.
const STOP: f32 = 0.006;

/// A recording as the desk plays it: its samples, channel by channel, at its own rate.
pub struct Tape {
    pub samples: Box<dyn Iterator<Item = f32> + Send>,
    pub channels: usize,
    pub rate: u32,
}

/// How a voice is heard.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Level {
    pub gain: f32,
    /// From the left ear (-1) to the right (1).
    pub pan: f32,
    /// How fast it is played (and how high).
    pub speed: f32,
    /// Pitches above this many Hz are muffled away.
    pub cutoff: f32,
    /// How much of it goes to the space round the player.
    pub send: f32,
}

impl Default for Level {
    fn default() -> Self {
        Self { gain: 1.0, pan: 0.0, speed: 1.0, cutoff: f32::INFINITY, send: 0.0 }
    }
}

/// The space the player is in, as an echo.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Space {
    /// How loud a small room's echo is, against what is sent to it, and a wide space's.
    pub room: f32,
    pub hall: f32,
    /// Seconds each takes to die away (60 dB).
    pub room_seconds: f32,
    pub hall_seconds: f32,
    /// Hz above which the echo dies away much sooner: low in a wood, high between rock.
    pub bright: f32,
}

/// Some busses pressing others down while they are loud.
#[derive(Clone, Debug, PartialEq)]
pub struct Press {
    /// Which busses press, and whether voices that say so do ([`Order::Start`]'s `key`).
    pub by: [bool; BUSSES],
    pub keyed: bool,
    /// Which busses are pressed.
    pub under: [bool; BUSSES],
    /// Their volume when fully pressed.
    pub to: f32,
    /// How loud (RMS) the pressing must be to press fully; it presses not at all four times
    /// quieter.
    pub over: f32,
    /// Seconds to press down, and to come back.
    pub fall: f32,
    pub rise: f32,
}

pub enum Order {
    Start { id: u64, tape: Tape, bus: usize, key: bool, level: Level },
    Set { id: u64, level: Level },
    /// Fades a voice out over some seconds, and ends it.
    Stop { id: u64, over: f32 },
    Space(Space),
    Presses(Vec<Press>),
}

/// A voice being played.
struct Strip {
    id: u64,
    bus: usize,
    key: bool,
    tape: Tape,
    /// The last four frames read, oldest first, and how far between the middle two it is.
    frames: [[f32; 2]; 4],
    at: f32,
    /// Frames still owed once the tape has run out (the last ones read, and the far ear's).
    left: Option<usize>,
    want: Level,
    now: Level,
    /// The volume of a voice being stopped, and how much it falls a block.
    fading: Option<(f32, f32)>,
    low: [LowPass; 2],
    ears: [[f32; EAR_LINE]; 2],
    ear: usize,
}

impl Strip {
    fn new(id: u64, bus: usize, key: bool, tape: Tape, level: Level) -> Self {
        let mut strip = Self {
            id, bus, key, tape,
            frames: [[0.0; 2]; 4],
            at: 0.0,
            left: None,
            want: level,
            now: level,
            fading: None,
            low: [LowPass::default(); 2],
            ears: [[0.0; EAR_LINE]; 2],
            ear: 0,
        };
        // Its first frame is the one it starts on.
        for _ in 0..3 {
            strip.read();
        }
        strip
    }

    /// Reads the next frame, silence past the end.
    fn read(&mut self) {
        let mut frame = [0.0; 2];
        match (&mut self.left, self.tape.samples.next()) {
            (left @ None, None) => *left = Some(2 + EAR_LINE),
            (None, Some(first)) => {
                frame = [first; 2];
                for channel in 1..self.tape.channels {
                    let sample = self.tape.samples.next().unwrap_or(0.0);
                    if channel == 1 {
                        frame[1] = sample;
                    }
                }
            }
            (Some(left), _) => *left = left.saturating_sub(1),
        }
        self.frames.rotate_left(1);
        self.frames[3] = frame;
    }

    /// The next frame at the voice's speed: between the two frames it is at, along a curve
    /// through their neighbours.
    fn next(&mut self, step: f32) -> [f32; 2] {
        let t = self.at;
        let [a, b, c, d] = self.frames;
        let frame = if t == 0.0 {
            b
        } else {
            std::array::from_fn(|i| {
                let slope = 0.5 * (c[i] - a[i]);
                let (k3, k2) = (0.5 * (d[i] - a[i]) + 1.5 * (b[i] - c[i]), a[i] - 2.5 * b[i] + 2.0 * c[i] - 0.5 * d[i]);
                ((k3 * t + k2) * t + slope) * t + b[i]
            })
        };
        self.at += step;
        while self.at >= 1.0 {
            self.at -= 1.0;
            self.read();
        }
        frame
    }

    /// Adds a block of the voice to its `bus`, its `key` and what the space hears; whether
    /// it has more to play.
    fn add(&mut self, bus: &mut [[f32; 2]; BLOCK], key: &mut [f32; BLOCK], sent: &mut [f32; BLOCK]) -> bool {
        // Loudness, place and speed reach what was asked within the block; muffling eases,
        // as a filter swept that fast would be heard.
        let from = self.now;
        let mut to = self.want;
        to.cutoff = if from.cutoff >= OPEN && to.cutoff >= OPEN { OPEN } else { glide(from.cutoff.min(OPEN), to.cutoff.min(OPEN), 0.08) };
        if let Some((level, step)) = &mut self.fading {
            *level = (*level - *step).max(0.0);
            to.gain *= *level;
            to.send *= *level;
        }
        let muffled = from.cutoff.min(to.cutoff) < OPEN * 0.99;
        if muffled {
            self.low.iter_mut().for_each(|low| low.tune(to.cutoff));
        }
        let step = to.speed * self.tape.rate as f32 / SR;
        let (left, right) = (ears(from.pan), ears(to.pan));
        for i in 0..BLOCK {
            let k = (i + 1) as f32 / BLOCK as f32;
            let mut frame = self.next(step);
            if muffled {
                frame = [self.low[0].run(frame[0]), self.low[1].run(frame[1])];
            }
            let mut heard = [0.0; 2];
            for ear in 0..2 {
                self.ears[ear][self.ear] = frame[ear];
                let (level, late) = (left[ear].0 + (right[ear].0 - left[ear].0) * k, left[ear].1 + (right[ear].1 - left[ear].1) * k);
                heard[ear] = level * if late < 1e-3 { frame[ear] } else { self.late(ear, late) };
            }
            self.ear = (self.ear + 1) % EAR_LINE;
            let gain = from.gain + (to.gain - from.gain) * k;
            bus[i][0] += heard[0] * gain;
            bus[i][1] += heard[1] * gain;
            let middle = 0.5 * (frame[0] + frame[1]);
            sent[i] += middle * (from.send + (to.send - from.send) * k);
            if self.key {
                key[i] += middle * gain;
            }
        }
        self.now = to;
        // The gains reached are the ones asked for, before the fade.
        if self.fading.is_some_and(|(level, _)| level <= 0.0) {
            return false;
        }
        self.left != Some(0)
    }

    /// What an ear was given `late` frames ago.
    fn late(&self, ear: usize, late: f32) -> f32 {
        let (whole, part) = (late as usize, late.fract());
        let line = &self.ears[ear];
        let [a, b] = [whole, whole + 1].map(|ago| line[(self.ear + EAR_LINE - ago.min(EAR_LINE - 1)) % EAR_LINE]);
        a + (b - a) * part
    }
}

/// How loud each ear hears a voice panned there, and how many frames late.
fn ears(pan: f32) -> [(f32, f32); 2] {
    [pan, -pan].map(|away| (1.0 - FAR_EAR * away.max(0.0), EARS_APART * away.max(0.0)))
}

/// From `from` a `share` of the way to `to` in pitch.
fn glide(from: f32, to: f32, share: f32) -> f32 {
    let next = from * (to / from).powf(share);
    if (next / to - 1.0).abs() < 0.01 { to } else { next }
}

/// A 12 dB an octave low-pass, stable however fast it is tuned (a state-variable filter by
/// trapezoidal integration).
#[derive(Clone, Copy, Default)]
struct LowPass {
    a: [f32; 3],
    s: [f32; 2],
}

impl LowPass {
    fn tune(&mut self, hz: f32) {
        let g = (std::f32::consts::PI * (hz / SR).min(0.45)).tan();
        let a1 = 1.0 / (1.0 + g * (g + std::f32::consts::SQRT_2));
        self.a = [a1, g * a1, g * g * a1];
    }

    fn run(&mut self, x: f32) -> f32 {
        let v3 = x - self.s[1];
        let v1 = self.a[0] * self.s[0] + self.a[1] * v3;
        let v2 = self.s[1] + self.a[1] * self.s[0] + self.a[2] * v3;
        self.s = [2.0 * v1 - self.s[0], 2.0 * v2 - self.s[1]];
        v2
    }
}

/// A space's echo: eight delay lines feeding one another, each losing as much a turn as
/// makes the whole die away in time, its highs sooner.
struct Echo {
    lines: [Vec<f32>; 8],
    at: [usize; 8],
    dark: [f32; 8],
    /// Two all-passes first, so that a click comes back as a wash and not as eight clicks.
    smear: [(Vec<f32>, usize); 2],
    /// What rumbles is kept out of the echo.
    low: f32,
    /// Frames since anything came or went, to rest once all it holds has come round quiet.
    quiet: usize,
}

impl Echo {
    fn new(lengths: [usize; 8]) -> Self {
        Self {
            lines: lengths.map(|n| vec![0.0; n]),
            at: [0; 8],
            dark: [0.0; 8],
            smear: [(vec![0.0; lengths[0] / 3], 0), (vec![0.0; lengths[1] / 7], 0)],
            low: 0.0,
            quiet: usize::MAX,
        }
    }

    /// Adds a block of the echo of `sent` to `out`.
    fn add(&mut self, sent: &[f32; BLOCK], out: &mut [[f32; 2]; BLOCK], wet: f32, seconds: f32, bright: f32) {
        let arriving = sent.iter().fold(0.0f32, |m, s| m.max(s.abs()));
        let longest = 2 * self.lines[7].len();
        if arriving < 1e-6 && self.quiet > longest || seconds <= 0.0 {
            return;
        }
        let keep: [f32; 8] = std::array::from_fn(|i| 10f32.powf(-3.0 * self.lines[i].len() as f32 / (seconds * SR)));
        let damp = 1.0 - (-std::f32::consts::TAU * bright / SR).exp();
        let rumble = 1.0 - (-std::f32::consts::TAU * 140.0 / SR).exp();
        let mut loudest = 0.0f32;
        for i in 0..BLOCK {
            self.low += rumble * (sent[i] - self.low);
            let mut x = sent[i] - self.low;
            for (line, at) in &mut self.smear {
                let held = line[*at];
                let y = held - 0.6 * x;
                line[*at] = x + 0.6 * y;
                *at = (*at + 1) % line.len();
                x = y;
            }
            let mut back = [0.0; 8];
            for j in 0..8 {
                let y = self.lines[j][self.at[j]];
                self.dark[j] += damp * (y - self.dark[j]);
                back[j] = self.dark[j] * keep[j];
            }
            let shared = back.iter().sum::<f32>() * 0.25;
            for j in 0..8 {
                self.lines[j][self.at[j]] = back[j] - shared + if j % 2 == 0 { x } else { -x };
                self.at[j] = (self.at[j] + 1) % self.lines[j].len();
            }
            let wide = [back[0] + back[2] + back[4] + back[6], back[1] + back[3] + back[5] + back[7]].map(|y| y * 0.7);
            loudest = loudest.max(wide[0].abs()).max(wide[1].abs());
            out[i][0] += wide[0] * wet;
            out[i][1] += wide[1] * wet;
        }
        self.quiet = if loudest.max(arriving) > 1e-5 { 0 } else { self.quiet.saturating_add(BLOCK) };
        if self.quiet > longest {
            // Not left to ring down among numbers too small to be worth adding.
            self.lines.iter_mut().for_each(|line| line.fill(0.0));
            self.dark = [0.0; 8];
        }
    }
}

/// Holds the sum under [`CEILING`], a block late: what is coming is turned down before it
/// arrives, never bent as it does.
struct Limiter {
    held: [[f32; 2]; BLOCK],
    /// How much the held block needs, and the gain it begins at.
    needs: f32,
    gain: f32,
}

impl Limiter {
    /// Seconds to come most of the way back up after a peak.
    const BACK: f32 = 0.12;

    fn new() -> Self {
        Self { held: [[0.0; 2]; BLOCK], needs: 1.0, gain: 1.0 }
    }

    /// Takes the next block in and gives the one before it back, safe.
    fn run(&mut self, block: &mut [[f32; 2]; BLOCK]) {
        let peak = block.iter().flatten().fold(0.0f32, |m, s| m.max(s.abs()));
        let next = (CEILING / peak.max(1e-9)).min(1.0);
        let back = 1.0 - (-(BLOCK as f32) / (Self::BACK * SR)).exp();
        // Where the held block ends the gain suits both it and the one after.
        let to = (self.gain + (1.0 - self.gain) * back).min(self.needs).min(next);
        for (i, (held, new)) in self.held.iter_mut().zip(block.iter_mut()).enumerate() {
            let gain = self.gain + (to - self.gain) * (i + 1) as f32 / BLOCK as f32;
            let out = held.map(|s| (s * gain).clamp(-1.0, 1.0));
            *held = *new;
            *new = out;
        }
        (self.gain, self.needs) = (to, next);
    }
}

pub struct Desk {
    orders: Receiver<Order>,
    /// The voices that have played to their end or been stopped.
    done: Sender<u64>,
    strips: Vec<Strip>,
    space: Space,
    room: Echo,
    hall: Echo,
    presses: Vec<(Press, f32)>,
    limiter: Limiter,
    block: [[f32; 2]; BLOCK],
    /// The next sample of the block to hand out.
    at: usize,
}

impl Desk {
    pub fn new(orders: Receiver<Order>, done: Sender<u64>) -> Self {
        Self {
            orders,
            done,
            strips: Vec::new(),
            space: Space::default(),
            // Lengths with no common factor, so their echoes never line up: a room's 6 to
            // 21 ms, a hall's 31 to 89 ms.
            room: Echo::new([271, 347, 431, 509, 601, 709, 823, 937]),
            hall: Echo::new([1361, 1621, 1933, 2243, 2591, 2969, 3413, 3929]),
            presses: Vec::new(),
            limiter: Limiter::new(),
            block: [[0.0; 2]; BLOCK],
            at: BLOCK * 2,
        }
    }

    fn obey(&mut self, order: Order) {
        match order {
            Order::Start { id, tape, bus, key, level } => self.strips.push(Strip::new(id, bus.min(BUSSES - 1), key, tape, level)),
            Order::Set { id, level } => {
                if let Some(strip) = self.strips.iter_mut().find(|s| s.id == id) {
                    strip.want = level;
                }
            }
            Order::Stop { id, over } => {
                if let Some(strip) = self.strips.iter_mut().find(|s| s.id == id && s.fading.is_none()) {
                    strip.fading = Some((1.0, BLOCK as f32 / (over.max(STOP) * SR)));
                }
            }
            Order::Space(space) => self.space = space,
            Order::Presses(presses) => self.presses = presses.into_iter().map(|press| (press, 1.0)).collect(),
        }
    }

    /// Makes the next block.
    fn make(&mut self) {
        while let Ok(order) = self.orders.try_recv() {
            self.obey(order);
        }
        let mut busses = [[[0.0f32; 2]; BLOCK]; BUSSES];
        let (mut key, mut sent) = ([0.0f32; BLOCK], [0.0f32; BLOCK]);
        self.strips.retain_mut(|strip| {
            let more = strip.add(&mut busses[strip.bus], &mut key, &mut sent);
            if !more {
                let _ = self.done.send(strip.id);
            }
            more
        });
        let loud: [f32; BUSSES] = std::array::from_fn(|b| busses[b].iter().map(|[l, r]| 0.5 * (l * l + r * r)).sum::<f32>() / BLOCK as f32);
        let keyed = key.iter().map(|s| s * s).sum::<f32>() / BLOCK as f32;
        let mut gains = [(1.0f32, 1.0f32); BUSSES];
        for (press, held) in &mut self.presses {
            let level = ((0..BUSSES).filter(|&b| press.by[b]).map(|b| loud[b]).sum::<f32>() + if press.keyed { keyed } else { 0.0 }).sqrt();
            // From nothing a quarter as loud to all of it, evenly in dB.
            let weight = (1.0 + (level.max(1e-9) / press.over).ln() / 4f32.ln()).clamp(0.0, 1.0);
            let to = 1.0 - (1.0 - press.to) * weight;
            let seconds = if to < *held { press.fall } else { press.rise };
            let was = *held;
            *held += (to - *held) * (1.0 - (-(BLOCK as f32) * 3.0 / (seconds.max(1e-3) * SR)).exp());
            for b in (0..BUSSES).filter(|&b| press.under[b]) {
                gains[b] = (gains[b].0 * was, gains[b].1 * *held);
            }
        }
        for (i, out) in self.block.iter_mut().enumerate() {
            let k = (i + 1) as f32 / BLOCK as f32;
            *out = [0.0; 2];
            for (bus, (from, to)) in busses.iter().zip(gains) {
                let gain = from + (to - from) * k;
                out[0] += bus[i][0] * gain;
                out[1] += bus[i][1] * gain;
            }
        }
        let space = self.space;
        self.room.add(&sent, &mut self.block, space.room, space.room_seconds, space.bright);
        self.hall.add(&sent, &mut self.block, space.hall, space.hall_seconds, space.bright);
        self.limiter.run(&mut self.block);
        self.at = 0;
    }
}

/// The desk's sound, the left ear's sample and then the right's, for ever.
impl Iterator for Desk {
    type Item = f32;

    fn next(&mut self) -> Option<f32> {
        if self.at >= BLOCK * 2 {
            self.make();
        }
        let sample = self.block[self.at / 2][self.at % 2];
        self.at += 1;
        Some(sample)
    }
}

#[cfg(test)]
mod tests;
