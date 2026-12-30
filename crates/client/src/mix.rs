//! The mix: how loud each kind of sound is made to be, which sounds the others make room
//! for, how many of a kind may play at once, how the space round the player echoes, and how
//! a sound placed in the world fades with distance. The numbers are each package's
//! `sounds.ron` `mix`; the sound itself is made by the [`desk`], on the audio thread.
//!
//! - A [`Voice`] is a sound playing: an entity with its clip, its kind, how loud and how
//!   fast it plays and where from. Spawning one starts it, changing it is heard at once,
//!   despawning it fades it out in a few hundredths of a second, and it despawns itself
//!   when it has played. Nothing in the game plays a sound any other way.
//! - Loudness bands. Every clip we ship is heard at a loudness inside its category's band
//!   (a test measures them all, as the game plays them). A clip far quieter than the rest
//!   of its kind is lost; one far louder startles.
//! - Presses. While a jingle plays, a boss calls or a blow lands, the music dips under it
//!   (and the ambience under a blow), as much as it is loud, and comes back after.
//! - Voices. Past its category's cap the voice heard least, then the oldest, makes room.
//!   Music and the ambience's beds are `steady`: they crossfade on their own, and are never
//!   cut off.
//! - Distance. Things the player can walk up to (a block broken, a creature's call or step)
//!   fade along one curve, [`falloff`], to silence at their reach, as the player moves.
//!   The ambience's birds and thunder are far off by design and say themselves how loud
//!   they are there. Either way the air dulls what is far, walls between dull it more
//!   ([`Walls`]), and it is heard from its side, a little duller behind.
//! - Spaces. What happens in the world echoes as the place does: a cavern long, a tunnel
//!   short and hard, a room at home barely, a wood darkly, open land not at all.

use std::collections::BTreeMap;
use std::io::Cursor;
use std::sync::Mutex;

use bevy::audio::{AddAudioSource, AudioPlayer, AudioSource, Decodable, PlaybackSettings, Source};
use bevy::prelude::*;
use crossbeam_channel::{Receiver, Sender, unbounded};
use serde::Deserialize;
use voxmar_engine::block::RenderKind;

use self::desk::{Desk, Level, Order, Press, Space, Tape};
use crate::ambience::Surroundings;
use crate::session::Launch;
use crate::sfx::{RATE, Recordings};
use crate::world::ClientWorld;

pub mod desk;

/// The most voices a category may play at once (`voices`), so that no package's mix, nor a
/// crowded town, costs frames.
pub(crate) const VOICES_MOST: usize = 32;
/// Seconds a voice despawned while it plays takes to fade out, so it stops without a click.
const LETS_GO: f32 = 0.06;
/// Hz a sound is dulled to underwater, and how loud it is there against in the air.
const UNDERWATER: (f32, f32) = (750.0, 0.7);
/// Seconds between looks for walls between the player and a sound that goes on.
const LOOK_FOR_WALLS: f32 = 0.2;

pub struct MixPlugin;

impl Plugin for MixPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, (load, open).chain())
            .add_systems(PostUpdate, (number, make_room, end, play, steer, echo).chain().after(bevy::transform::TransformSystems::Propagate));
        // A silent run has no audio plugin, so no device and no desk (see `silence` in main.rs).
        if app.is_plugin_added::<bevy::audio::AudioPlugin>() {
            app.add_audio_source::<DeskSound>();
        }
    }
}

/// What kind of sound something is, for its loudness band, its cap and ducking.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Deserialize)]
pub enum Category {
    /// Tracks of `music.ron`.
    Music,
    /// The ambience's beds and one-shots (`ambience.ron`).
    Ambience,
    /// The interface's clicks and taps.
    Ui,
    /// What the player does and touches: steps, blocks placed and broken, eating,
    /// crafting, doors, a splash.
    Everyday,
    /// Blows, blocks and dodges in a fight.
    Combat,
    /// The jingles of events: a quest finished, its rewards, a level reached.
    Jingles,
    /// Creatures' voices.
    Creatures,
    /// Thunder.
    Weather,
}

impl Category {
    pub const ALL: [Category; 8] =
        [Category::Music, Category::Ambience, Category::Ui, Category::Everyday, Category::Combat, Category::Jingles, Category::Creatures, Category::Weather];
}

/// One package's `mix`; a later package's bands, caps and spaces replace those it names, and
/// its presses replace the whole.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct MixDef {
    /// Loudness each category is heard at, low to high, in dB below full scale: the RMS of a
    /// clip's loudest 50 ms (all of it for music and ambience beds,
    /// which go on) times the volume the game plays it at
    /// with every volume setting at 100%.
    pub(crate) bands: BTreeMap<Category, (f32, f32)>,
    /// Sounds of a category playing at once, at most.
    pub(crate) voices: BTreeMap<Category, usize>,
    pub(crate) presses: Vec<PressDef>,
    pub(crate) spaces: BTreeMap<Place, SpaceDef>,
}

/// Some kinds of sound dipping under others while those are loud.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct PressDef {
    /// The kinds that press.
    #[serde(default)]
    pub(crate) by: Vec<Category>,
    /// Whether a boss's own voice does too ([`Voice::ducking`]).
    #[serde(default)]
    pub(crate) bosses: bool,
    /// The kinds that dip.
    pub(crate) under: Vec<Category>,
    /// Their volume while fully dipped, against their usual.
    pub(crate) to: f32,
    /// How loud (dB below full scale) the pressing must be for that; a quarter as loud
    /// (12 dB less) presses not at all.
    pub(crate) over: f32,
    /// Seconds to dip, and to come back.
    pub(crate) fall: f32,
    pub(crate) rise: f32,
}

impl PressDef {
    fn press(&self) -> Press {
        let these = |list: &[Category]| std::array::from_fn(|b| list.iter().any(|&c| c as usize == b));
        Press { by: these(&self.by), keyed: self.bosses, under: these(&self.under), to: self.to, over: 10f32.powf(self.over / 20.0), fall: self.fall, rise: self.rise }
    }
}

/// The kinds of place that echo each in their own way; anywhere is something of each.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Deserialize)]
pub(crate) enum Place {
    /// Under the leaves.
    Wood,
    /// Under a roof, between walls, above ground.
    Indoors,
    /// The same below ground: a tunnel, a mine.
    Tunnel,
    /// A great closed space: a cavern, a hall.
    Cavern,
}

impl Place {
    const ALL: [Place; 4] = [Place::Wood, Place::Indoors, Place::Tunnel, Place::Cavern];
}

/// How a place echoes.
#[derive(Clone, Copy, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct SpaceDef {
    /// How loud the echo of a sound is, against the sound.
    pub(crate) wet: f32,
    /// Seconds it takes to die away.
    pub(crate) seconds: f32,
    /// Hz above which it dies away much sooner.
    pub(crate) bright: f32,
    /// Whether it comes back from far walls rather than close ones.
    #[serde(default)]
    pub(crate) wide: bool,
}

/// The echo of a place that is `parts` of each kind (0 to 1).
fn space(spaces: &BTreeMap<Place, SpaceDef>, parts: [(Place, f32); 4]) -> Space {
    let (mut echo, mut bright, mut wet) = (Space::default(), 0.0, 0.0);
    for (place, part) in parts {
        let Some(def) = spaces.get(&place) else { continue };
        let share = def.wet * part.clamp(0.0, 1.0);
        let (level, seconds) = if def.wide { (&mut echo.hall, &mut echo.hall_seconds) } else { (&mut echo.room, &mut echo.room_seconds) };
        (*level, *seconds, bright, wet) = (*level + share, *seconds + share * def.seconds, bright + share * def.bright, wet + share);
    }
    echo.room_seconds /= echo.room.max(1e-6);
    echo.hall_seconds /= echo.hall.max(1e-6);
    echo.bright = bright / f32::max(wet, 1e-6);
    echo
}

impl MixDef {
    pub(crate) fn merge(&mut self, later: MixDef) {
        self.bands.extend(later.bands);
        self.voices.extend(later.voices);
        self.spaces.extend(later.spaces);
        if !later.presses.is_empty() {
            self.presses = later.presses;
        }
    }

    /// Whether every category has a band and a cap that make sense, and the presses and the
    /// spaces too.
    pub(crate) fn check(&self) -> Result<(), String> {
        for category in Category::ALL {
            let Some(&(low, high)) = self.bands.get(&category) else { return Err(format!("mix: no loudness band for {category:?}")) };
            if !(low < high && high <= 0.0) {
                return Err(format!("mix: {category:?}'s band ({low}, {high}) is not low to high, at most 0 dB"));
            }
            if category != Category::Music && self.voices.get(&category).is_none_or(|&n| n == 0) {
                return Err(format!("mix: {category:?} may play no voices"));
            }
            if let Some(&n) = self.voices.get(&category).filter(|&&n| n > VOICES_MOST) {
                return Err(format!("mix: {category:?} may play {n} voices at once, past {VOICES_MOST}"));
            }
        }
        for press in &self.presses {
            if press.by.is_empty() && !press.bosses || press.under.is_empty() || press.under.iter().any(|c| press.by.contains(c)) {
                return Err("mix: a press names the kinds that press and other kinds that dip".into());
            }
            if !(0.0..1.0).contains(&press.to) || press.fall <= 0.0 || press.rise <= 0.0 || press.over > 0.0 {
                return Err("mix: a press dips to a volume from 0 up to (not) 1, over seconds above 0, at a loudness of at most 0 dB".into());
            }
        }
        for place in Place::ALL {
            let Some(def) = self.spaces.get(&place) else { return Err(format!("mix: no space for {place:?}")) };
            if !(0.0..=1.0).contains(&def.wet) || !(0.05..=10.0).contains(&def.seconds) || !(200.0..=20_000.0).contains(&def.bright) {
                return Err(format!("mix: {place:?} echoes 0 to 1 as loud, for 0.05 to 10 s, as bright as 200 to 20000 Hz"));
            }
        }
        Ok(())
    }

    /// Sounds of `category` playing at once, at most.
    pub(crate) fn cap(&self, category: Category) -> usize {
        self.voices.get(&category).copied().unwrap_or(usize::MAX)
    }
}

/// The mix in play.
#[derive(Resource, Default)]
pub(crate) struct Mix(pub(crate) MixDef);

/// A sound playing (see the module's own words): what is spawned to play one.
#[derive(Component, Clone, Debug)]
pub struct Voice {
    clip: Handle<AudioSource>,
    category: Category,
    volume: f32,
    speed: f32,
    /// Where it sounds from in the world, if anywhere.
    at: Option<Vec3>,
    /// Blocks at which it has faded to nothing; none, its volume already says how far it is.
    reach: Option<f32>,
    /// How muffled it is besides, 0 to 1 (a storm heard through a home's walls), and the Hz
    /// it is muffled to at 1.
    muffled: (f32, f32),
    /// The music dips under it (a boss's voice).
    ducks: bool,
    /// Never cut off to make room: music, and the ambience's beds.
    steady: bool,
}

impl Voice {
    pub fn new(category: Category, clip: Handle<AudioSource>, volume: f32) -> Self {
        Self { clip, category, volume, speed: 1.0, at: None, reach: None, muffled: (0.0, RATE as f32), ducks: false, steady: false }
    }

    /// Sounding from `at`, fading to nothing `reach` blocks off.
    pub fn at(self, at: Vec3, reach: f32) -> Self {
        Self { at: Some(at), reach: Some(reach), ..self }
    }

    /// Sounding from `at`, as loud as its volume says whatever the distance.
    pub fn from(self, at: Vec3) -> Self {
        Self { at: Some(at), ..self }
    }

    /// Played `speed` times as fast, and as high.
    pub fn pitched(self, speed: f32) -> Self {
        Self { speed, ..self }
    }

    /// `by` times as fast as it was, and as high.
    pub fn faster(self, by: f32) -> Self {
        Self { speed: self.speed * by, ..self }
    }

    pub fn muffled(self, share: f32, hz: f32) -> Self {
        Self { muffled: (share, hz), ..self }
    }

    pub fn ducking(self, ducks: bool) -> Self {
        Self { ducks, ..self }
    }

    pub fn steady(self) -> Self {
        Self { steady: true, ..self }
    }

    /// Louder or softer from now on, and as muffled as this.
    pub fn set(&mut self, volume: f32, muffled: f32) {
        if self.volume != volume || self.muffled.0 != muffled {
            (self.volume, self.muffled.0) = (volume, muffled);
        }
    }

    /// How loud it is heard by an ear at `ear`, before walls.
    fn heard(&self, ear: Option<Vec3>) -> f32 {
        let distance = self.at.zip(ear).map_or(0.0, |(at, ear)| at.distance(ear));
        self.volume * self.reach.map_or(1.0, |reach| falloff(distance, reach))
    }

    #[cfg(test)]
    pub(crate) fn category(&self) -> Category {
        self.category
    }
}

/// When a voice started, against the others.
#[derive(Component)]
struct Started(u64);

/// A voice the desk is playing. Dropped with its entity, it fades out there.
#[derive(Component)]
struct Playing {
    id: u64,
    level: Level,
    walls: Walls,
    orders: Sender<Order>,
}

impl Drop for Playing {
    fn drop(&mut self) {
        let _ = self.orders.send(Order::Stop { id: self.id, over: LETS_GO });
    }
}

/// How much the walls between a voice and the player keep from them.
#[derive(Clone, Copy, Debug, Default)]
struct Walls {
    /// Walls between, as last looked for (more than [`Walls::MOST`] are as good as that
    /// many), and as heard, easing to it.
    found: f32,
    heard: f32,
    /// Seconds to the next look.
    next: f32,
}

impl Walls {
    const MOST: u32 = 3;
    /// What one wall leaves: of the loudness, and of the pitches (Hz it is dulled to, and
    /// how much further each more wall dulls it).
    const LEAVES: f32 = 0.72;
    const DULLS: (f32, f32) = (2400.0, 0.5);

    /// Looks for walls between `ear` and `at`: solid cells along the straight way there,
    /// and along a way bowed upward, as sound finds the way over a low one, the clearer of
    /// the two. The cells at either end are not between.
    fn between(ear: Vec3, at: Vec3, solid: impl Fn(IVec3) -> bool) -> u32 {
        let way = |points: &[Vec3]| {
            let (first, last) = (ear.floor().as_ivec3(), at.floor().as_ivec3());
            let mut walls = 0;
            let mut before = first;
            for pair in points.windows(2) {
                let steps = (pair[0].distance(pair[1]) * 2.0).ceil().max(1.0) as u32;
                for step in 1..=steps {
                    let cell = pair[0].lerp(pair[1], step as f32 / steps as f32).floor().as_ivec3();
                    // A sound from inside a block (its own) comes out of whichever face.
                    if cell != before && cell != first && (cell - last).abs().max_element() > 0 {
                        walls += solid(cell) as u32;
                    }
                    before = cell;
                    if walls >= Self::MOST {
                        return walls;
                    }
                }
            }
            walls
        };
        let straight = way(&[ear, at]);
        if straight == 0 { 0 } else { straight.min(way(&[ear, ear.midpoint(at) + Vec3::Y * 2.0, at])) }
    }

    /// The share of the loudness left, and the Hz it is dulled to.
    fn keep(self) -> (f32, f32) {
        if self.heard < 0.01 {
            return (1.0, f32::INFINITY);
        }
        let one = Self::DULLS.0 * Self::DULLS.1.powf(self.heard - 1.0);
        // The first part of a wall comes in from fully open.
        (Self::LEAVES.powf(self.heard), if self.heard < 1.0 { 16_000.0 * (Self::DULLS.0 / 16_000.0).powf(self.heard) } else { one })
    }
}

/// Hz the air dulls a sound to over `distance` blocks: birds across a valley are soft, and
/// so is a fight.
fn through_air(distance: f32) -> f32 {
    20_000.0 / (1.0 + (distance / 16.0).powf(1.3))
}

/// The desk as Bevy plays it: one sound without end. Taken apart as it starts.
#[derive(Asset, TypePath)]
struct DeskSound(Mutex<Option<Desk>>);

struct DeskPlaying(Option<Desk>);

impl Decodable for DeskSound {
    type Decoder = DeskPlaying;

    fn decoder(&self) -> DeskPlaying {
        DeskPlaying(self.0.lock().ok().and_then(|mut desk| desk.take()))
    }
}

impl Iterator for DeskPlaying {
    type Item = f32;

    fn next(&mut self) -> Option<f32> {
        self.0.as_mut()?.next()
    }
}

impl Source for DeskPlaying {
    fn current_span_len(&self) -> Option<usize> {
        None
    }

    fn channels(&self) -> std::num::NonZero<u16> {
        const { std::num::NonZero::new(2).unwrap() }
    }

    fn sample_rate(&self) -> std::num::NonZero<u32> {
        const { std::num::NonZero::new(RATE).unwrap() }
    }

    fn total_duration(&self) -> Option<std::time::Duration> {
        None
    }
}

/// The way to the desk, while there is one: a silent run has none, and drops its voices as
/// they are spawned.
#[derive(Resource)]
struct Link {
    orders: Sender<Order>,
    done: Receiver<u64>,
    space: Space,
}

/// How loud a sound placed `distance` blocks off is, against up close, for a sound heard
/// within `reach`: falling ever more gently to nothing there.
pub(crate) fn falloff(distance: f32, reach: f32) -> f32 {
    let near = (1.0 - distance / reach.max(1e-3)).clamp(0.0, 1.0);
    near * near
}

fn load(mut commands: Commands, launch: Res<Launch>) {
    let mix = Recordings::load(&launch.content.files).map(|recorded| recorded.mix).unwrap_or_else(|e| {
        error!("no mix: {e}");
        MixDef::default()
    });
    commands.insert_resource(Mix(mix));
}

/// Sets the desk up and playing, unless the run is silent.
fn open(mut commands: Commands, mix: Res<Mix>, desks: Option<ResMut<Assets<DeskSound>>>) {
    let Some(mut desks) = desks else { return };
    let (orders, taken) = unbounded();
    let (finished, done) = unbounded();
    let _ = orders.send(Order::Presses(mix.0.presses.iter().map(PressDef::press).collect()));
    let desk = desks.add(DeskSound(Mutex::new(Some(Desk::new(taken, finished)))));
    commands.spawn((AudioPlayer(desk), PlaybackSettings::ONCE));
    commands.insert_resource(Link { orders, done, space: Space::default() });
}

fn number(mut commands: Commands, voices: Query<Entity, Added<Voice>>, mut count: Local<u64>) {
    for entity in &voices {
        *count += 1;
        commands.entity(entity).insert(Started(*count));
    }
}

/// Past a category's cap, the voices heard least, then the oldest, make room.
fn make_room(mut commands: Commands, mix: Option<Res<Mix>>, voices: Query<(Entity, &Voice, &Started)>, listener: Query<&GlobalTransform, With<Camera3d>>) {
    let Some(mix) = mix else { return };
    let ear = listener.iter().next().map(|t| t.translation());
    let mut by: BTreeMap<Category, Vec<(f32, u64, Entity)>> = BTreeMap::new();
    for (entity, voice, started) in voices.iter().filter(|(_, voice, _)| !voice.steady) {
        by.entry(voice.category).or_default().push((voice.heard(ear), started.0, entity));
    }
    for (category, mut playing) in by {
        let cap = mix.0.cap(category);
        if playing.len() <= cap {
            continue;
        }
        playing.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        for &(_, _, entity) in &playing[..playing.len() - cap] {
            commands.entity(entity).despawn();
        }
    }
}

/// Voices played to their end are gone.
fn end(mut commands: Commands, link: Option<Res<Link>>, playing: Query<(Entity, &Playing)>) {
    let Some(link) = link else { return };
    for done in link.done.try_iter() {
        if let Some((entity, _)) = playing.iter().find(|(_, playing)| playing.id == done) {
            commands.entity(entity).despawn();
        }
    }
}

/// What the player hears with: where their ears are and which way they face, and what is
/// solid between.
#[derive(bevy::ecs::system::SystemParam)]
struct Ears<'w, 's> {
    camera: Query<'w, 's, &'static GlobalTransform, With<Camera3d>>,
    world: Option<Res<'w, ClientWorld>>,
    around: Option<Res<'w, Surroundings>>,
}

impl Ears<'_, '_> {
    fn walls(&self, at: Vec3) -> f32 {
        let (Some(camera), Some(world)) = (self.camera.iter().next(), &self.world) else { return 0.0 };
        let solid = |cell: IVec3| world.block(cell).is_some_and(|b| world.registry.info(b).solid && world.registry.info(b).render != RenderKind::Leaves);
        Walls::between(camera.translation(), at, solid) as f32
    }

    /// How `voice` is heard, with `walls` between.
    fn level(&self, voice: &Voice, walls: Walls) -> Level {
        let camera = self.camera.iter().next();
        let ear = camera.map(|t| t.translation());
        let mut level = Level { gain: voice.heard(ear), speed: voice.speed, ..Level::default() };
        // Muffling comes on evenly in pitch, as it is heard.
        if voice.muffled.0 > 0.0 {
            level.cutoff = 16_000.0 * (voice.muffled.1 / 16_000.0).powf(voice.muffled.0.min(1.0));
        }
        let in_world = matches!(voice.category, Category::Ambience | Category::Everyday | Category::Combat | Category::Creatures | Category::Weather);
        // The echo of what is far fades more slowly than itself.
        if in_world && !voice.steady {
            level.send = (level.gain * voice.volume).sqrt() * if voice.category == Category::Weather { 0.4 } else { 1.0 };
        }
        if let (Some(at), Some(camera)) = (voice.at, camera) {
            let to = at - camera.translation();
            let distance = to.length();
            let (keep, dull) = walls.keep();
            // Right by the ears a sound has no side.
            let beside = (distance / 1.5).min(1.0);
            let way = to / distance.max(1e-3);
            level.pan = way.dot(*camera.right()) * beside * 0.9;
            let behind = (-way.dot(*camera.forward())).max(0.0) * beside;
            level.gain *= keep * (1.0 - 0.15 * behind);
            level.cutoff = level.cutoff.min(through_air(distance) * (1.0 - 0.45 * behind)).min(dull);
        }
        if in_world && self.around.as_ref().is_some_and(|around| around.underwater) {
            level.cutoff = level.cutoff.min(UNDERWATER.0);
            level.gain *= UNDERWATER.1;
        }
        level
    }
}

/// Starts the voices newly spawned, once their clips have loaded; in a silent run, drops
/// them.
fn play(mut commands: Commands, link: Option<Res<Link>>, voices: Query<(Entity, &Voice, &Started), Without<Playing>>, clips: Option<Res<Assets<AudioSource>>>, assets: Option<Res<AssetServer>>, ears: Ears) {
    let (Some(link), Some(clips)) = (link, clips) else {
        voices.iter().for_each(|(entity, ..)| commands.entity(entity).despawn());
        return;
    };
    for (entity, voice, started) in &voices {
        let Some(clip) = clips.get(&voice.clip) else {
            // Still loading; or never to be.
            if assets.as_ref().is_some_and(|assets| assets.load_state(&voice.clip).is_failed()) {
                commands.entity(entity).despawn();
            }
            continue;
        };
        let Some(tape) = tape(clip) else {
            warn!("mix: a clip does not decode: {:?}", voice.clip);
            commands.entity(entity).despawn();
            continue;
        };
        let walls = voice.at.map_or(0.0, |at| ears.walls(at));
        let walls = Walls { found: walls, heard: walls, next: LOOK_FOR_WALLS };
        let level = ears.level(voice, walls);
        let _ = link.orders.send(Order::Start { id: started.0, tape, bus: voice.category as usize, key: voice.ducks, level });
        commands.entity(entity).insert(Playing { id: started.0, level, walls, orders: link.orders.clone() });
    }
}

/// A clip as the desk plays it, read as it goes.
fn tape(clip: &AudioSource) -> Option<Tape> {
    let samples = rodio::Decoder::builder().with_byte_len(clip.bytes.len() as u64).with_data(Cursor::new(clip.clone())).build().ok()?;
    let (channels, rate) = (samples.channels().get() as usize, samples.sample_rate().get());
    Some(Tape { samples: Box::new(samples), channels, rate })
}

/// Keeps the voices playing as loud, and where, they are now.
fn steer(time: Res<Time>, mut voices: Query<(&Voice, &mut Playing)>, ears: Ears) {
    let dt = time.delta_secs();
    for (voice, mut playing) in &mut voices {
        let playing = playing.bypass_change_detection();
        if let Some(at) = voice.at {
            playing.walls.next -= dt;
            if playing.walls.next <= 0.0 {
                playing.walls.next = LOOK_FOR_WALLS;
                playing.walls.found = ears.walls(at);
            }
            playing.walls.heard += (playing.walls.found - playing.walls.heard) * (dt / 0.15).min(1.0);
        }
        let level = ears.level(voice, playing.walls);
        if level != playing.level {
            playing.level = level;
            let _ = playing.orders.send(Order::Set { id: playing.id, level });
        }
    }
}

/// Keeps the desk's echo that of the place the player is in.
fn echo(link: Option<ResMut<Link>>, mix: Option<Res<Mix>>, around: Option<Res<Surroundings>>) {
    let (Some(mut link), Some(mix), Some(around)) = (link, mix, around) else { return };
    let space = space(&mix.0.spaces, around.places());
    if space != link.space {
        link.space = space;
        let _ = link.orders.send(Order::Space(space));
    }
}

/// Loudness `linear` in dB below full scale (the tests' measure).
#[cfg(test)]
pub(crate) fn db(linear: f32) -> f32 {
    20.0 * linear.max(1e-6).log10()
}

#[cfg(test)]
pub(crate) mod tests;
