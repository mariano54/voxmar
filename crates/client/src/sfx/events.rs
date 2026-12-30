//! What happens to the player and round them that no block and no action sounds: a tool
//! taken in hand, a heart beating when badly hurt, a stroke through the water, something
//! heavy falling dead. Each has a name and is listed under it in `sounds.ron`'s `events`
//! (docs/sound.md says when each plays); any part of the game asks for one by writing an
//! [`Event`].
//!
//! A name may have parts after a dot, `equip.sword`: one not listed is heard as the name
//! without its last part (`equip`), so a package lists as much or as little as it likes.

use std::collections::BTreeMap;

use bevy::audio::AudioSource;
use bevy::prelude::*;
use serde::Deserialize;

use super::{Audible, Cue, Turns, master};
use crate::mix::{Category, Voice};
use crate::player::LocalPlayer;
use crate::session::Launch;
use crate::settings::Settings;
use voxmar_engine::block::BlockId;
use voxmar_engine::combat::FIST_CLASS;
use voxmar_engine::inventory::{WORN, WORN_SLOTS};

/// Every event the game itself asks for: each must be listed, or the game does not start.
/// (`equip` also by what is taken in hand, as [`resolve`] finds it.)
pub const EVENTS: [&str; 21] = [
    "equip", "stow", "armour.hide", "armour.metal", "swim", "water_out", "jump", "land_hard", "heartbeat", "died", "fall.small", "fall.medium", "fall.large", "tread.heavy", "tread.huge", "tree.creak.small", "tree.creak.medium",
    "tree.creak.large", "tree.crash.small", "tree.crash.medium", "tree.crash.large",
];

/// How one event sounds.
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct EventSound {
    /// Its takes, made at the loudness of every clip ([`super::ACTION_LOUDNESS`]).
    pub(crate) sounds: Vec<String>,
    /// How loud, against a block set down.
    #[serde(default = "super::full")]
    pub(crate) volume: f32,
    /// How far off its pitch each is heard, at most, either way.
    #[serde(default = "loose")]
    pub(crate) loose: f32,
    /// Blocks at which it has faded away, heard from a place.
    #[serde(default = "reach")]
    pub(crate) reach: f32,
}

fn loose() -> f32 {
    0.05
}

fn reach() -> f32 {
    24.0
}

/// Whether every event the game asks for is listed, with clips and numbers that make sense.
pub(super) fn covers(events: &BTreeMap<String, EventSound>) -> Result<(), String> {
    if let Some(missing) = EVENTS.iter().find(|name| resolve(events, name).is_none()) {
        return Err(format!("{}: no sound for the event `{missing}`", super::RECORDINGS));
    }
    for (name, event) in events {
        if event.sounds.is_empty() || !(event.volume > 0.0 && event.volume <= 2.0) || !(0.0..=0.3).contains(&event.loose) || event.reach <= 0.0 {
            return Err(format!("{}: the event `{name}` has clips, a volume above 0 and up to 2, is loose by 0 to 0.3 and reaches some blocks", super::RECORDINGS));
        }
    }
    Ok(())
}

/// What is listed for `name`: its own, or its family's (`equip.sword`, then `equip`).
pub(crate) fn resolve<'a, T>(listed: &'a BTreeMap<String, T>, name: &str) -> Option<&'a T> {
    let mut name = name;
    loop {
        if let Some(found) = listed.get(name) {
            return Some(found);
        }
        name = name.rsplit_once('.')?.0;
    }
}

/// Something that happened, to be heard.
#[derive(Message, Clone, Debug)]
pub struct Event {
    name: String,
    at: Option<Vec3>,
    gain: f32,
    pitch: f32,
}

impl Event {
    /// The event `name`, heard at the player's ears.
    pub fn new(name: impl Into<String>) -> Self {
        Self { name: name.into(), at: None, gain: 1.0, pitch: 1.0 }
    }

    /// Heard from `at` in the world.
    pub fn at(self, at: Vec3) -> Self {
        Self { at: Some(at), ..self }
    }

    pub fn scaled(self, gain: f32) -> Self {
        Self { gain: self.gain * gain, ..self }
    }

    /// At `pitch` times the usual pitch: a smaller body falls higher.
    pub fn pitched(self, pitch: f32) -> Self {
        Self { pitch: self.pitch * pitch, ..self }
    }
}

/// How many times each event was asked for since the game started, heard or not (a silent
/// run plays none).
#[derive(Resource, Default, Debug)]
pub struct EventsAsked(pub BTreeMap<String, u32>);

/// The events' clips.
#[derive(Resource, Default)]
pub(super) struct Bank {
    listed: BTreeMap<String, (Vec<Handle<AudioSource>>, EventSound)>,
    turns: Turns,
}

impl Bank {
    pub(super) fn load(events: &BTreeMap<String, EventSound>, load: impl Fn(&str) -> Handle<AudioSource>) -> Self {
        let listed = events.iter().map(|(name, event)| (name.clone(), (event.sounds.iter().map(|path| load(path)).collect(), event.clone()))).collect();
        Self { listed, turns: Turns::default() }
    }
}

pub(super) fn build(app: &mut App) {
    app.add_message::<Event>()
        .init_resource::<EventsAsked>()
        .add_systems(Update, ((take_in_hand, dress, heartbeat), ask, play.in_set(Audible)).chain());
}

pub(super) fn ask(mut events: MessageReader<Event>, mut asked: ResMut<EventsAsked>) {
    for event in events.read() {
        *asked.0.entry(event.name.clone()).or_default() += 1;
    }
}

fn play(mut commands: Commands, mut events: MessageReader<Event>, bank: Option<ResMut<Bank>>, settings: Res<Settings>) {
    let Some(mut bank) = bank else { return };
    let Bank { listed, turns } = &mut *bank;
    for event in events.read() {
        let Some((takes, sound)) = resolve(listed, &event.name) else { continue };
        let Some(clip) = turns.take(takes, |clip| clip) else { continue };
        let volume = sound.volume * Cue::Place.gain() * event.gain * master(&settings) * turns.between(0.9, 1.06);
        let voice = Voice::new(Category::Everyday, clip.clone(), volume).pitched(event.pitch * turns.between(1.0 - sound.loose, 1.0 + sound.loose));
        commands.spawn(match event.at {
            Some(at) => voice.at(at, sound.reach),
            None => voice,
        });
    }
}

/// A weapon or a tool taken in hand is heard as what it is (`equip.sword`, `equip.pickaxe`),
/// and put away for something plain, softly (`stow`). Going quickly along the bar only the
/// one stopped at is.
fn take_in_hand(time: Res<Time>, player: Res<LocalPlayer>, launch: Option<Res<Launch>>, mut events: MessageWriter<Event>, mut state: Local<(Option<BlockId>, Option<BlockId>, f32, bool)>) {
    /// Seconds an item stays in hand before it is heard.
    const SETTLES: f32 = 0.07;
    let Some(launch) = launch else { return };
    let held = player.inventory.get(player.selected).map(|stack| stack.item);
    let now = time.elapsed_secs();
    let (heard, seen, since, joined) = &mut *state;
    // What is in hand on joining, or coming back to life, was there all along.
    if !player.joined || player.dead || !*joined {
        (*heard, *seen, *joined) = (held, held, player.joined && !player.dead);
        return;
    }
    if held != *seen {
        (*seen, *since) = (held, now);
    }
    if held == *heard || now - *since < SETTLES {
        return;
    }
    let was = heard.take();
    *heard = held;
    match (held.and_then(|item| in_hand(&launch, item)), was.and_then(|item| in_hand(&launch, item))) {
        (Some(kind), _) => drop(events.write(Event::new(format!("equip.{kind}")))),
        (None, Some(_)) => drop(events.write(Event::new("stow"))),
        (None, None) => {}
    }
}

/// What kind of thing to wield an item is: its tool's kind, or its weapon's class.
fn in_hand(launch: &Launch, item: BlockId) -> Option<String> {
    let content = &launch.content;
    let weapon = content.combat.wielded(Some(item), |_| u8::MAX);
    if let Some(class) = content.combat.class_of(&weapon).filter(|class| class.name != FIST_CLASS) {
        return Some(class.name.clone());
    }
    let def = content.blocks.def(item);
    ["pickaxe", "axe", "shovel", "hoe", "sickle", "shears"].into_iter().find(|kind| def.has_tag(kind)).map(str::to_owned)
}

/// Armour put on or taken off is heard as what it is made of.
fn dress(player: Res<LocalPlayer>, launch: Option<Res<Launch>>, mut events: MessageWriter<Event>, mut worn: Local<Option<Vec<Option<BlockId>>>>) {
    let Some(launch) = launch.filter(|_| player.joined && player.is_changed()) else {
        if !player.joined {
            *worn = None;
        }
        return;
    };
    let now: Vec<Option<BlockId>> = (WORN..WORN + WORN_SLOTS).map(|slot| player.inventory.get(slot).map(|stack| stack.item)).collect();
    let before = worn.replace(now.clone());
    // Losing it all by dying is not undressing.
    let Some(before) = before.filter(|_| !player.dead) else { return };
    if let Some((new, old)) = now.iter().zip(&before).find(|(new, old)| new != old)
        && let Some(item) = new.or(*old)
    {
        let metal = launch.content.blocks.def(item).tags.iter().any(|tag| tag.starts_with("metal"));
        let kind = if metal { "metal" } else { "hide" };
        events.write(Event::new(format!("armour.{kind}")).scaled(if new.is_some() { 1.0 } else { 0.7 }));
    }
}

/// Below this share of their health the player hears their heart, quicker the nearer death.
const BADLY_HURT: f32 = 0.3;

fn heartbeat(time: Res<Time>, player: Res<LocalPlayer>, mut events: MessageWriter<Event>, mut state: Local<(f32, bool)>) {
    let (next, died) = &mut *state;
    if player.dead != *died {
        *died = player.dead;
        if player.dead && player.joined {
            events.write(Event::new("died"));
        }
    }
    let share = f32::from(player.health) / f32::from(player.max_health.max(1));
    if !player.joined || player.dead || share >= BADLY_HURT {
        *next = 0.0;
        return;
    }
    *next -= time.delta_secs();
    if *next <= 0.0 {
        let near = 1.0 - share / BADLY_HURT;
        *next = 1.15 - 0.45 * near;
        events.write(Event::new("heartbeat").scaled(0.55 + 0.45 * near));
    }
}
