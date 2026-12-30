//! What a pack's `held.ron` says of the hand: how each kind of thing is held and moved, the
//! model and colours each item is drawn with. [`Book`] is a file; [`Handling`] is the whole
//! of the packs' books, checked.
//!
//! Places are blocks from the eye: right, up and forward. A thing held is placed by its
//! grip, and turned by where its `tip` points and its `edge` (and so the knuckles) faces.

use std::collections::{BTreeMap, BTreeSet};

use bevy::prelude::*;
use serde::Deserialize;
use voxmar_engine::block::BlockRegistry;

use crate::render::models::{Palette, RAMPS, SHADES};

/// How the hand's book is named in a pack.
pub const FILE: &str = "held.ron";

/// The ramps a skin may name, by number, as `tools/models/held/kit.py` numbers them.
pub const RAMP_NAMES: [&str; 12] = ["metal", "trim", "wood", "wrap", "skin", "sleeve", "cuff", "accent", "cord", "nail", "glow", "dark"];

/// The hand's poses, as `tools/models/held/hand.py` orders them.
#[derive(Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Fingers {
    /// Round a haft.
    #[default]
    Grip,
    Fist,
    /// Half open, at ease.
    Loose,
    /// Open under something it carries.
    Hold,
    /// Something small between finger and thumb.
    Pinch,
}

/// A place and turn in the view as a pack writes it.
#[derive(Deserialize, Clone, Copy, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Grip {
    pub at: [f32; 3],
    pub tip: [f32; 3],
    pub edge: [f32; 3],
}

/// A place and turn in the camera's own axes (x right, y up, z back toward the eye).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    pub at: Vec3,
    pub turn: Quat,
}

impl Default for Frame {
    fn default() -> Self {
        Self { at: Vec3::ZERO, turn: Quat::IDENTITY }
    }
}

impl Frame {
    pub fn lerp(self, to: Frame, t: f32) -> Frame {
        Frame { at: self.at.lerp(to.at, t), turn: self.turn.slerp(to.turn, t) }
    }

    /// A place of its own, in the camera's axes.
    pub fn point(&self, local: Vec3) -> Vec3 {
        self.at + self.turn * local
    }
}

/// A direction or place as a pack writes it (right, up, forward) in the camera's axes.
pub fn seen([right, up, forward]: [f32; 3]) -> Vec3 {
    Vec3::new(right, up, -forward)
}

impl Grip {
    pub fn frame(&self) -> Frame {
        let y = seen(self.tip).normalize_or(Vec3::Y);
        let edge = seen(self.edge);
        let z = -(edge - y * edge.dot(y)).normalize_or(y.any_orthonormal_vector());
        Frame { at: seen(self.at), turn: Quat::from_mat3(&Mat3::from_cols(y.cross(z), y, z)) }
    }

    fn sound(&self) -> bool {
        let (tip, edge) = (Vec3::from(self.tip), Vec3::from(self.edge));
        let near = Vec3::from(self.at);
        near.is_finite() && near.length() < 2.0 && tip.is_finite() && edge.is_finite() && tip.length() > 0.1 && tip.cross(edge).length() > 0.05 * tip.length() * edge.length()
    }
}

/// A moment of a clip.
#[derive(Deserialize, Clone, Copy, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Key {
    /// When: 0 as the blow lands; before it, the share of the wind-up still to go (-1 as it
    /// starts); after it, seconds.
    pub t: f32,
    pub at: [f32; 3],
    pub tip: [f32; 3],
    pub edge: [f32; 3],
    /// How far a string is drawn, 0 to 1.
    #[serde(default)]
    pub draw: f32,
}

impl Key {
    pub fn frame(&self) -> Frame {
        Grip { at: self.at, tip: self.tip, edge: self.edge }.frame()
    }
}

/// A movement: from wherever the hand is through its keys, along a smooth curve; it stays at
/// its last key until `hold` seconds after the blow, ready for the next, then goes back to
/// rest over `back` seconds.
#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Clip {
    pub keys: Vec<Key>,
    /// The other hand's, when it moves by itself.
    #[serde(default)]
    pub off: Vec<Key>,
    pub hold: f32,
    pub back: f32,
    /// The seconds round the blow its ribbon is drawn for: from (before it, negative), to.
    #[serde(default)]
    pub trail: Option<(f32, f32)>,
    /// Which way it goes, for its sound: its class's swing with this after it
    /// (`swing.sword.left`).
    #[serde(default)]
    pub heard: Option<String>,
}

impl Clip {
    /// Seconds from the blow to being back at rest.
    pub fn after(&self) -> f32 {
        self.hold + self.back
    }

    fn problems(&self, what: &str, note: &mut impl FnMut(String)) {
        if self.keys.is_empty() && self.off.is_empty() {
            note(format!("{what} has no keys"));
        }
        for keys in [&self.keys, &self.off] {
            if keys.windows(2).any(|k| k[1].t <= k[0].t) || keys.iter().any(|k| !(-1.0..=3.0).contains(&k.t)) {
                note(format!("{what}'s keys must go forward in time, from -1 to 3"));
            }
            if keys.iter().any(|k| !Grip { at: k.at, tip: k.tip, edge: k.edge }.sound() || !(0.0..=1.0).contains(&k.draw)) {
                note(format!("{what} has a key out of reach, or whose tip and edge are one way, or a draw outside 0 to 1"));
            }
            if keys.last().is_some_and(|k| k.t > self.hold) {
                note(format!("{what} holds for less than its last key"));
            }
        }
        if !(0.0..=3.0).contains(&self.hold) || !(0.02..=3.0).contains(&self.back) {
            note(format!("{what} must hold 0 to 3 seconds and go back in 0.02 to 3"));
        }
    }
}

/// A nudge laid over whatever else the hand does: what it gains at its fullest (a turn is
/// pitch, yaw and roll in degrees, about the grip), over `seconds` out and back.
#[derive(Deserialize, Clone, Copy, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Nudge {
    pub at: [f32; 3],
    pub turn: [f32; 3],
    pub seconds: f32,
}

/// What the hands do. A kind that leaves one out takes the book's; a pack gives any of them.
#[derive(Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(deny_unknown_fields, default)]
pub struct Moves {
    /// The blows, one after another while they keep coming.
    pub attack: Option<Vec<Clip>>,
    /// The blow that spends the pips.
    pub flourish: Option<Clip>,
    /// Working at a block: its blow meets each tap.
    pub dig: Option<Clip>,
    /// A click that places or uses.
    pub place: Option<Nudge>,
    /// The guard held up.
    pub guard: Option<Grip>,
    /// Running.
    pub sprint: Option<Grip>,
    /// Food at the mouth, and how it bobs there with a bite.
    pub eat: Option<Grip>,
    pub bite: Option<Nudge>,
    /// Left behind by a dodge to the right (mirrored for one to the left).
    pub dodge: Option<Nudge>,
    /// Knocked by a blow taken.
    pub flinch: Option<Nudge>,
}

/// Every move, whole.
#[derive(Clone, Debug, PartialEq)]
pub struct AllMoves {
    pub attack: Vec<Clip>,
    pub flourish: Clip,
    pub dig: Clip,
    pub place: Nudge,
    pub guard: Grip,
    pub sprint: Grip,
    pub eat: Grip,
    pub bite: Nudge,
    pub dodge: Nudge,
    pub flinch: Nudge,
}

/// What the other hand does with a thing held.
#[derive(Deserialize, Clone, Copy, Debug, Default, PartialEq)]
pub enum Off {
    /// Nothing: it is out of sight, or bears a shield.
    #[default]
    None,
    /// Grips the haft too, so far up from the main hand, turned so many degrees about it.
    Haft { along: f32, turn: f32 },
    /// Rests at a place of its own, and moves by a clip's `off` keys.
    Free(Grip),
    /// Draws the string, from a place of its own.
    String(Grip),
}

/// How something with no model of its own sits in the hand: where its middle is in the
/// grip's axes, how it is turned there (pitch, yaw, roll in degrees), and how wide it is.
#[derive(Deserialize, Clone, Copy, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Sits {
    pub at: [f32; 3],
    pub turn: [f32; 3],
    pub size: f32,
}

/// How one kind of thing is held, matched by its `tag`.
#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Kind {
    pub tag: String,
    pub rest: Grip,
    #[serde(default)]
    pub fingers: Fingers,
    /// How the hand closes while it strikes, works or guards, if it does.
    #[serde(default)]
    pub clench: Option<Fingers>,
    /// Held in the left hand (a bow), the right being the other.
    #[serde(default)]
    pub left: bool,
    #[serde(default)]
    pub off: Off,
    /// For what has no model.
    #[serde(default)]
    pub sits: Option<Sits>,
    #[serde(default)]
    pub moves: Moves,
}

/// The model an item is drawn with: the first whose every word is a tag of the item or its
/// name.
#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Drawn {
    pub of: Vec<String>,
    pub model: String,
    pub palette: String,
}

/// What armour worn on the hands or the body does to them: the first whose every word is a
/// tag of the piece or its name. A glove's ramps are the skin's, a coat's the sleeve's.
#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Clad {
    pub of: Vec<String>,
    pub ramp: String,
    pub trim: String,
}

/// What a class of weapon looses, as it flies: its model and colours, and how far it tumbles
/// for each block of its way (radians).
#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Missile {
    pub model: String,
    pub palette: String,
    #[serde(default)]
    pub tumbles: f32,
}

/// A run of colours from dark to light, and how much it shines (0 to 1), or whether it
/// glows by itself.
#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Ramp {
    pub colours: Vec<(u8, u8, u8)>,
    #[serde(default)]
    pub shine: f32,
    #[serde(default)]
    pub glows: bool,
}

impl Ramp {
    /// Its colour at a shade, spread over the ramp's own stops.
    fn shade(&self, shade: usize) -> [u8; 4] {
        let at = shade as f32 / (SHADES - 1) as f32 * (self.colours.len() - 1) as f32;
        let (low, part) = (at.floor() as usize, at.fract());
        let (a, b) = (self.colours[low], self.colours[(low + 1).min(self.colours.len() - 1)]);
        let mix = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * part).round() as u8;
        [mix(a.0, b.0), mix(a.1, b.1), mix(a.2, b.2), if self.glows { 255 } else { (self.shine.clamp(0.0, 1.0) * 127.0) as u8 }]
    }

    /// The ramp of a thing of one colour (a shirt, a skin): its shadows a little cooler and
    /// richer, its lights warmer and paler.
    pub fn of([r, g, b]: [u8; 3]) -> Ramp {
        let c = Vec3::new(r as f32, g as f32, b as f32) / 255.0;
        let grey = Vec3::splat(c.element_sum() / 3.0);
        let step = |light: f32| {
            let c = if light < 1.0 {
                let rich = grey.lerp(c, 1.0 + 0.35 * (1.0 - light));
                rich * light * Vec3::new(0.98, 0.94 + 0.06 * light, 1.0 + 0.12 * (1.0 - light))
            } else {
                c.lerp(Vec3::new(1.0, 0.97, 0.9), (light - 1.0) * 0.9)
            };
            let [r, g, b] = (c.clamp(Vec3::ZERO, Vec3::ONE) * 255.0).to_array();
            (r as u8, g as u8, b as u8)
        };
        Ramp { colours: [0.46, 0.58, 0.71, 0.85, 0.97, 1.08, 1.20, 1.38].map(step).to_vec(), shine: 0.0, glows: false }
    }
}

/// The hand's own motion, in blocks, degrees and seconds.
#[derive(Deserialize, Clone, Copy, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Body {
    /// How far it rises and falls with a breath, and breaths a second.
    pub breath: f32,
    pub breath_rate: f32,
    /// How far it sways across and up with a step at a full walk, how far it rolls
    /// (degrees), and steps a block.
    pub sway: (f32, f32),
    pub roll: f32,
    pub steps_per_block: f32,
    /// The speed, in blocks a second, that sways it fully, and the one it is held as running.
    pub sway_speed: f32,
    pub sprint_speed: f32,
    /// How long a thing put away takes to go, and one taken up to come.
    pub lower_seconds: f32,
    pub raise_seconds: f32,
    /// What is added before it comes up.
    pub lowered: Nudge,
    /// How long a stance takes to come up or go down.
    pub stance_seconds: f32,
    /// What it carries lags the view as it turns: degrees behind for each degree a second,
    /// at most so many, on a spring this stiff (a second squared) and damped (of critical).
    pub lag: f32,
    pub lag_most: f32,
    pub lag_stiffness: f32,
    pub lag_damping: f32,
    /// How far it lifts for each block a second the player falls, and at most.
    pub fall: f32,
    pub fall_most: f32,
    /// How much slower a blow goes through what it meets, until the server's word, for at
    /// most so many seconds.
    pub bite: f32,
    pub bite_seconds: f32,
    /// How quickly the light on it follows the light where the player stands, a second, and
    /// how often that light is measured again where they stand.
    pub light_rate: f32,
    pub measure_seconds: f32,
    /// Where the elbows are, for the right (the left mirrors it), and how much an arm keeps
    /// to its own hand's line rather than its elbow's.
    pub elbow: [f32; 3],
    pub wrist: f32,
    pub ribbon: Ribbon,
}

/// The ribbon an edge leaves through a blow: for how many seconds back it shows, and its
/// colour, a flourish's its own.
#[derive(Deserialize, Clone, Copy, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Ribbon {
    pub seconds: f32,
    pub colour: (f32, f32, f32),
    pub flourish: (f32, f32, f32),
}

/// A shield on the left arm: at rest and guarding, and as a blow is swung past it.
#[derive(Deserialize, Clone, Copy, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Shield {
    pub rest: Grip,
    pub guard: Grip,
    pub swing: Grip,
}

/// What a pack's `held.ron` says: any part of it, which replaces the same part of the packs
/// below.
#[derive(Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(deny_unknown_fields, default)]
pub struct Book {
    pub body: Option<Body>,
    pub moves: Moves,
    /// By tag, the first whose tag the item has taking it.
    pub kinds: Vec<Kind>,
    pub cube: Option<Kind>,
    pub sprite: Option<Kind>,
    /// The empty hand; none, and it draws nothing.
    pub bare: Option<Kind>,
    pub shield: Option<Shield>,
    pub drawn: Vec<Drawn>,
    pub clad: Vec<Clad>,
    /// By the class of weapon that looses it.
    pub missiles: BTreeMap<String, Missile>,
    pub ramps: BTreeMap<String, Ramp>,
    /// Which ramp each of a skin's own is coloured by, for each palette; what one leaves
    /// out is `plain`'s.
    pub palettes: BTreeMap<String, BTreeMap<String, String>>,
}

impl Book {
    pub fn parse(source: &str) -> Result<Self, String> {
        ron::Options::default().with_default_extension(ron::extensions::Extensions::IMPLICIT_SOME).from_str(source).map_err(|e| format!("{FILE}: {e}"))
    }

    /// `later` over this book: what it gives replaces what this has, a kind by its tag and a
    /// model by what it is of (new ones go first, so they win over the older), and `note` is
    /// told what it replaced.
    pub fn overlay(&mut self, later: Book, note: &mut impl FnMut(String)) {
        fn put<T>(slot: &mut Option<T>, new: Option<T>, what: &str, note: &mut impl FnMut(String)) {
            if let Some(new) = new
                && slot.replace(new).is_some()
            {
                note(what.to_owned());
            }
        }
        put(&mut self.body, later.body, "the hand's motion", note);
        let (mine, theirs) = (&mut self.moves, later.moves);
        put(&mut mine.attack, theirs.attack, "the attack", note);
        put(&mut mine.flourish, theirs.flourish, "the flourish", note);
        put(&mut mine.dig, theirs.dig, "the dig", note);
        put(&mut mine.place, theirs.place, "the place nudge", note);
        put(&mut mine.guard, theirs.guard, "the guard", note);
        put(&mut mine.sprint, theirs.sprint, "the sprint", note);
        put(&mut mine.eat, theirs.eat, "the eat stance", note);
        put(&mut mine.bite, theirs.bite, "the bite", note);
        put(&mut mine.dodge, theirs.dodge, "the dodge", note);
        put(&mut mine.flinch, theirs.flinch, "the flinch", note);
        put(&mut self.cube, later.cube, "how a block is held", note);
        put(&mut self.sprite, later.sprite, "how any other item is held", note);
        put(&mut self.bare, later.bare, "the empty hand", note);
        put(&mut self.shield, later.shield, "the shield", note);
        for kind in later.kinds {
            match self.kinds.iter().position(|k| k.tag == kind.tag) {
                Some(at) => {
                    note(format!("how a {} is held", kind.tag));
                    self.kinds[at] = kind;
                }
                None => self.kinds.insert(0, kind),
            }
        }
        for drawn in later.drawn.into_iter().rev() {
            self.drawn.retain(|d| d.of != drawn.of);
            self.drawn.insert(0, drawn);
        }
        for clad in later.clad.into_iter().rev() {
            self.clad.retain(|c| c.of != clad.of);
            self.clad.insert(0, clad);
        }
        self.missiles.extend(later.missiles);
        self.ramps.extend(later.ramps);
        self.palettes.extend(later.palettes);
    }

    /// The book as the game uses it, if it is whole and sensible.
    pub fn finish(self) -> Result<Handling, Vec<String>> {
        let mut problems = Vec::new();
        macro_rules! need {
            ($value:expr, $what:expr) => {
                match $value {
                    Some(value) => value,
                    None => {
                        return Err(vec![format!("{FILE} gives no {}", $what)]);
                    }
                }
            };
        }
        let m = self.moves;
        let handling = Handling {
            body: need!(self.body, "body"),
            moves: AllMoves {
                attack: need!(m.attack, "attack"),
                flourish: need!(m.flourish, "flourish"),
                dig: need!(m.dig, "dig"),
                place: need!(m.place, "place"),
                guard: need!(m.guard, "guard"),
                sprint: need!(m.sprint, "sprint"),
                eat: need!(m.eat, "eat"),
                bite: need!(m.bite, "bite"),
                dodge: need!(m.dodge, "dodge"),
                flinch: need!(m.flinch, "flinch"),
            },
            kinds: self.kinds,
            cube: need!(self.cube, "cube"),
            sprite: need!(self.sprite, "sprite"),
            bare: self.bare,
            shield: need!(self.shield, "shield"),
            drawn: self.drawn,
            clad: self.clad,
            missiles: self.missiles,
            ramps: self.ramps,
            palettes: self.palettes,
        };
        handling.problems(&mut |p| problems.push(format!("{FILE}: {p}")));
        if problems.is_empty() { Ok(handling) } else { Err(problems) }
    }
}

/// How things are held, whole and checked.
#[derive(Clone, Debug, PartialEq)]
pub struct Handling {
    pub body: Body,
    pub moves: AllMoves,
    pub kinds: Vec<Kind>,
    pub cube: Kind,
    pub sprite: Kind,
    pub bare: Option<Kind>,
    pub shield: Shield,
    pub drawn: Vec<Drawn>,
    pub clad: Vec<Clad>,
    pub missiles: BTreeMap<String, Missile>,
    pub ramps: BTreeMap<String, Ramp>,
    pub palettes: BTreeMap<String, BTreeMap<String, String>>,
}

impl Handling {
    /// The kind a thing is held as: the first whose tag it has, else a block's or any other
    /// item's. One not `modelled` is held only as a kind that says how it sits.
    pub fn kind_of(&self, has_tag: impl Fn(&str) -> bool, cube: bool, modelled: bool) -> &Kind {
        self.kinds.iter().find(|k| (modelled || k.sits.is_some()) && has_tag(&k.tag)).unwrap_or(if cube { &self.cube } else { &self.sprite })
    }

    /// The model and palette a thing is drawn with, if it has one: `is` says whether a word
    /// is its name or a tag of its.
    pub fn drawn_as(&self, is: impl Fn(&str) -> bool) -> Option<&Drawn> {
        self.drawn.iter().find(|d| d.of.iter().all(|word| is(word)))
    }

    /// The ramps a piece of armour clads a hand or a sleeve in, and its trim: `is` says
    /// whether a word is its name or a tag of its.
    pub fn clad_in(&self, is: impl Fn(&str) -> bool) -> Option<(&Ramp, &Ramp)> {
        let clad = self.clad.iter().find(|c| c.of.iter().all(|word| is(word)))?;
        self.ramps.get(&clad.ramp).zip(self.ramps.get(&clad.trim))
    }

    /// `kind`'s moves, its own over the book's.
    pub fn moves_of(&self, kind: &Kind) -> AllMoves {
        let (own, all) = (&kind.moves, &self.moves);
        AllMoves {
            attack: own.attack.clone().unwrap_or_else(|| all.attack.clone()),
            flourish: own.flourish.clone().unwrap_or_else(|| own.attack.as_ref().map_or_else(|| all.flourish.clone(), |a| a[a.len() - 1].clone())),
            dig: own.dig.clone().unwrap_or_else(|| all.dig.clone()),
            place: own.place.unwrap_or(all.place),
            guard: own.guard.unwrap_or(all.guard),
            sprint: own.sprint.unwrap_or(all.sprint),
            eat: own.eat.unwrap_or(all.eat),
            bite: own.bite.unwrap_or(all.bite),
            dodge: own.dodge.unwrap_or(all.dodge),
            flinch: own.flinch.unwrap_or(all.flinch),
        }
    }

    /// The colours of a palette, `own` ramps (a player's skin and sleeve) over the book's.
    pub fn palette(&self, name: &str, own: &BTreeMap<&str, Ramp>) -> Palette {
        let mut palette = [[255, 0, 255, 0]; RAMPS * SHADES];
        let (plain, named) = (self.palettes.get("plain"), self.palettes.get(name));
        for (i, ramp) in RAMP_NAMES.iter().enumerate() {
            let colours = own.get(ramp).or_else(|| {
                let name = named.and_then(|p| p.get(*ramp)).or_else(|| plain.and_then(|p| p.get(*ramp)))?;
                self.ramps.get(name)
            });
            if let Some(colours) = colours {
                for shade in 0..SHADES {
                    palette[i * SHADES + shade] = colours.shade(shade);
                }
            }
        }
        palette
    }

    /// Every kind held, each with what it is called.
    pub fn all_kinds(&self) -> impl Iterator<Item = &Kind> {
        self.kinds.iter().chain([&self.cube, &self.sprite]).chain(&self.bare)
    }

    fn problems(&self, note: &mut impl FnMut(String)) {
        let b = &self.body;
        let numbers = [
            ("breath", b.breath, 0.0, 0.2),
            ("breath_rate", b.breath_rate, 0.0, 5.0),
            ("sway across", b.sway.0, 0.0, 0.3),
            ("sway up", b.sway.1, 0.0, 0.3),
            ("roll", b.roll, 0.0, 30.0),
            ("steps_per_block", b.steps_per_block, 0.0, 10.0),
            ("sway_speed", b.sway_speed, 0.1, 50.0),
            ("sprint_speed", b.sprint_speed, 0.1, 50.0),
            ("lower_seconds", b.lower_seconds, 0.0, 1.0),
            ("raise_seconds", b.raise_seconds, 0.02, 2.0),
            ("stance_seconds", b.stance_seconds, 0.02, 2.0),
            ("lag", b.lag, 0.0, 1.0),
            ("lag_most", b.lag_most, 0.0, 45.0),
            ("lag_stiffness", b.lag_stiffness, 1.0, 2000.0),
            ("lag_damping", b.lag_damping, 0.1, 3.0),
            ("fall", b.fall, 0.0, 0.1),
            ("fall_most", b.fall_most, 0.0, 0.3),
            ("bite", b.bite, 0.0, 1.0),
            ("bite_seconds", b.bite_seconds, 0.0, 0.3),
            ("light_rate", b.light_rate, 0.1, 100.0),
            ("measure_seconds", b.measure_seconds, 0.01, 10.0),
            ("wrist", b.wrist, 0.0, 1.0),
            ("ribbon", b.ribbon.seconds, 0.01, 0.5),
        ];
        for (name, value, least, most) in numbers {
            if !(least..=most).contains(&value) {
                note(format!("the body's {name} must be {least} to {most}, not {value}"));
            }
        }
        if !Vec3::from(b.elbow).is_finite() {
            note("the elbow must be somewhere".into());
        }
        let nudge = |what: &str, n: &Nudge, note: &mut dyn FnMut(String)| {
            if !(0.02..=3.0).contains(&n.seconds) || !Vec3::from(n.at).is_finite() || !Vec3::from(n.turn).is_finite() || Vec3::from(n.at).length() > 1.5 {
                note(format!("{what} must take 0.02 to 3 seconds and go somewhere near"));
            }
        };
        nudge("the lowered hand", &b.lowered, note);
        let mut tags = BTreeSet::new();
        for kind in self.all_kinds() {
            let tag = &kind.tag;
            if tag.is_empty() || !tags.insert(tag) {
                note(format!("`{tag}` is listed twice, or is no tag"));
            }
            let moves = self.moves_of(kind);
            if moves.attack.is_empty() {
                note(format!("`{tag}` has no attack"));
            }
            for (i, clip) in moves.attack.iter().enumerate() {
                clip.problems(&format!("`{tag}`'s attack {}", i + 1), note);
            }
            clip_and(&moves.flourish, &format!("`{tag}`'s flourish"), note);
            clip_and(&moves.dig, &format!("`{tag}`'s dig"), note);
            for (what, grip) in [("rest", &kind.rest), ("guard", &moves.guard), ("sprint", &moves.sprint), ("eat stance", &moves.eat)] {
                if !grip.sound() {
                    note(format!("`{tag}`'s {what} is out of reach, or its tip and edge are one way"));
                }
            }
            for (what, n) in [("place", &moves.place), ("bite", &moves.bite), ("dodge", &moves.dodge), ("flinch", &moves.flinch)] {
                nudge(&format!("`{tag}`'s {what}"), n, note);
            }
            if let Some(sits) = &kind.sits
                && (!(0.03..=1.5).contains(&sits.size) || !Vec3::from(sits.at).is_finite() || !Vec3::from(sits.turn).is_finite())
            {
                note(format!("`{tag}` must sit in the hand 0.03 to 1.5 blocks wide"));
            }
        }
        if self.cube.sits.is_none() || self.sprite.sits.is_none() {
            note("a block and any other item must say how they sit in the hand".into());
        }
        if ![self.shield.rest, self.shield.guard, self.shield.swing].iter().all(Grip::sound) {
            note("the shield is out of reach, or its tip and edge are one way".into());
        }
        for (name, ramp) in &self.ramps {
            if ramp.colours.len() < 2 || !(0.0..=1.0).contains(&ramp.shine) {
                note(format!("the ramp `{name}` must have two colours or more and shine 0 to 1"));
            }
        }
        if !self.palettes.contains_key("plain") {
            note("no palette is called `plain`".into());
        }
        for (name, palette) in &self.palettes {
            for (ramp, colours) in palette {
                if !RAMP_NAMES.contains(&ramp.as_str()) || !self.ramps.contains_key(colours) {
                    note(format!("the palette `{name}` colours `{ramp}` by `{colours}`: one of them is not known"));
                }
            }
        }
        for clad in &self.clad {
            if clad.of.is_empty() || [&clad.ramp, &clad.trim].iter().any(|r| !self.ramps.contains_key(*r)) {
                note(format!("armour clad in `{}` and `{}` is of nothing, or one of them is not known", clad.ramp, clad.trim));
            }
        }
        for (class, missile) in &self.missiles {
            if !self.palettes.contains_key(&missile.palette) || !missile.tumbles.is_finite() {
                note(format!("the {class}'s missile takes a palette `{}` that is not known, or tumbles for ever", missile.palette));
            }
        }
        for drawn in &self.drawn {
            if drawn.of.is_empty() || !self.palettes.contains_key(&drawn.palette) {
                note(format!("the model `{}` is of nothing, or its palette `{}` is not known", drawn.model, drawn.palette));
            }
        }
    }

    /// Kinds whose tag no item in `registry` has, which can never be held.
    pub fn unused(&self, registry: &BlockRegistry) -> Vec<String> {
        self.kinds.iter().filter(|k| !registry.ids().any(|id| registry.def(id).has_tag(&k.tag))).map(|k| format!("{FILE}: no item is tagged `{}`", k.tag)).collect()
    }
}

fn clip_and(clip: &Clip, what: &str, note: &mut impl FnMut(String)) {
    clip.problems(what, note);
}

/// The pack's handling of things, or none if no pack gave a whole one (then nothing is
/// drawn in the hand, and the game said why at launch).
#[derive(Resource, Default)]
pub struct Handled(pub Option<Handling>);

/// Merges the books of the packs (highest priority first), finishes and checks the result.
/// Anything wrong is logged and nothing is held in the hand; `registry` lets it say which
/// kinds no item can use.
pub fn load(books: Vec<(String, Book)>, registry: &BlockRegistry) -> Handled {
    let mut merged = Book::default();
    let mut from = String::new();
    for (pack, book) in books.into_iter().rev() {
        merged.overlay(book, &mut |what| info!("texture pack {pack}: {FILE} replaces {what} of {}", if from.is_empty() { "an earlier pack" } else { &from }));
        from = pack;
    }
    match merged.finish() {
        Ok(handling) => {
            for note in handling.unused(registry) {
                warn!("{note}; leaving it out");
            }
            Handled(Some(handling))
        }
        Err(problems) => {
            for problem in problems {
                warn!("{problem}; no item is drawn in the hand");
            }
            Handled(None)
        }
    }
}
