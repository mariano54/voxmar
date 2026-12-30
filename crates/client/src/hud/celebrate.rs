//! The HUD's moments: a quest finished, its reward claimed, a level reached, something new
//! for the journal and something found in ordinary work (`finds.ron`) each get a banner at the top of
//! the screen, a burst of motes around the player and their jingle (`ui::sound`), and a
//! milestone level (every tenth, as data says) a grander one of each. How each looks is
//! every package's `celebrations.ron`, read and checked at launch.
//!
//! Moments take turns: one arriving while another shows waits until that one has held the
//! stage for its `hold`, then cuts in. A quest goes ahead of levels still waiting (a quest
//! finished by reaching a level is the bigger news; its level often arrives first, the
//! server checking quests once a second), and what is discovered comes behind both. Levels reached together in one skill show once,
//! as the highest. Nothing here takes the pointer or the keys: play goes on underneath.

use std::collections::VecDeque;

use bevy::math::Rot2;
use bevy::prelude::*;
use serde::Deserialize;
use voxmar_engine::content::ContentFile;
use voxmar_engine::creature::CreatureId;
use voxmar_engine::journal::Page;
use voxmar_engine::quest::QuestState;
use voxmar_engine::lang::{Words, title_from_id};
use voxmar_engine::skill::SkillId;

use super::skills::SkillToasts;
use crate::lang::Locale;
use crate::menu::Screen;
use crate::player::{LocalPlayer, UiState};
use crate::render::particles::{Motion, Particle, Particles};
use crate::session::Launch;
use crate::portraits::Portrait;
use crate::ui::motion::Arrive;
use crate::ui::skin::{PX, Piece};
use crate::ui::sound::UiSound;
use crate::ui::widgets::{ACCENT, BODY, GOLD, LARGE, SHADOW, TEXT, UiFont, shadowed};
use voxmar_engine::block::ParticleBlend;

pub const FILE: &str = "celebrations.ron";
/// Moments waiting at most; past it the last in line is let go.
const WAITING: usize = 4;
/// Seconds the banner takes to grow and settle.
const POP_SECONDS: f32 = 0.35;
/// Most motes in one burst, and in one moment.
const MOST_MOTES: u32 = 256;

pub struct CelebratePlugin;

impl Plugin for CelebratePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Stage>()
            .add_systems(PostStartup, spawn)
            .add_systems(Update, ((take_levels, take_quests, take_found), advance, burst, make_way, draw).chain().run_if(in_state(Screen::InGame)))
            .add_systems(OnExit(Screen::InGame), leave);
    }
}

/// How the moments look, from every package's `celebrations.ron`.
#[derive(Resource, Clone, Debug, PartialEq)]
pub struct Celebrations {
    /// Levels this many apart are milestones.
    pub milestone_every: u8,
    pub quest: Look,
    pub level: Look,
    pub milestone: Look,
    /// A finished quest's rewards taken.
    pub reward: Look,
    /// Something new for the journal, and the pages whose new entries are marked.
    pub discovery: Look,
    pub discoveries: Vec<Page>,
    /// Seconds after one before a land or a creature has a banner again.
    pub discoveries_apart: f32,
    /// Something that turned up in ordinary work.
    pub find: Look,
}

/// One moment's look.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Look {
    /// Seconds it holds the stage before a waiting moment may cut in.
    pub hold: f32,
    pub banner: Banner,
    #[serde(default)]
    pub bursts: Vec<Burst>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Banner {
    pub seconds: f32,
    pub fade: f32,
    /// The size it grows to as it pops in, as a multiple of its own (1 to 2).
    pub pop: f32,
    /// Its title glimmers.
    #[serde(default)]
    pub shine: bool,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Burst {
    pub count: u32,
    pub colors: Vec<(u8, u8, u8)>,
    pub ring: f32,
    pub height: f32,
    #[serde(default)]
    pub delay: f32,
    pub out: f32,
    pub up: f32,
    #[serde(default)]
    pub gravity: f32,
    pub drag: f32,
    pub size: f32,
    pub life: f32,
    #[serde(default)]
    pub wander: f32,
}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct CelebrationsFile {
    milestone_every: Option<u8>,
    quest: Option<Look>,
    level: Option<Look>,
    milestone: Option<Look>,
    reward: Option<Look>,
    discovery: Option<Look>,
    discoveries: Option<Vec<Page>>,
    discoveries_apart: Option<f32>,
    find: Option<Look>,
}

impl Celebrations {
    /// Reads every package's file in order, a later one changing what it gives, and refuses
    /// a moment missing or with a number that cannot be.
    pub fn load(files: &[ContentFile]) -> Result<Self, String> {
        let options = ron::Options::default().with_default_extension(ron::extensions::Extensions::IMPLICIT_SOME);
        let mut all = CelebrationsFile::default();
        for file in files.iter().filter(|f| f.name == FILE) {
            let given: CelebrationsFile = options.from_str(&file.source).map_err(|e| format!("{}/{FILE}: {e}", file.package))?;
            all.milestone_every = given.milestone_every.or(all.milestone_every);
            all.quest = given.quest.or(all.quest);
            all.level = given.level.or(all.level);
            all.milestone = given.milestone.or(all.milestone);
            all.reward = given.reward.or(all.reward);
            all.discovery = given.discovery.or(all.discovery);
            all.discoveries = given.discoveries.or(all.discoveries);
            all.discoveries_apart = given.discoveries_apart.or(all.discoveries_apart);
            all.find = given.find.or(all.find);
        }
        let missing = |what: &str| format!("no package's {FILE} gives {what}");
        let celebrations = Celebrations {
            milestone_every: all.milestone_every.ok_or_else(|| missing("milestone_every"))?,
            quest: all.quest.ok_or_else(|| missing("quest"))?,
            level: all.level.ok_or_else(|| missing("level"))?,
            milestone: all.milestone.ok_or_else(|| missing("milestone"))?,
            reward: all.reward.ok_or_else(|| missing("reward"))?,
            discovery: all.discovery.ok_or_else(|| missing("discovery"))?,
            discoveries: all.discoveries.unwrap_or_default(),
            discoveries_apart: all.discoveries_apart.unwrap_or(0.0).max(0.0),
            find: all.find.ok_or_else(|| missing("find"))?,
        };
        for (name, look) in [("quest", &celebrations.quest), ("level", &celebrations.level), ("milestone", &celebrations.milestone), ("reward", &celebrations.reward), ("discovery", &celebrations.discovery), ("find", &celebrations.find)] {
            look.check().map_err(|why| format!("{FILE}: {name}: {why}"))?;
        }
        Ok(celebrations)
    }

    /// Whether `level` is a milestone (0 apart: none is).
    pub fn milestone_at(&self, level: u8) -> bool {
        self.milestone_every > 0 && level.is_multiple_of(self.milestone_every)
    }

    fn look(&self, moment: &Moment) -> &Look {
        match moment {
            Moment::Quest(_) => &self.quest,
            Moment::Reward(_) => &self.reward,
            Moment::Level(_, level) if self.milestone_at(*level) => &self.milestone,
            Moment::Level(..) => &self.level,
            Moment::Found { page: Page::Discoveries, .. } => &self.find,
            Moment::Found { .. } => &self.discovery,
        }
    }
}

impl Look {
    fn check(&self) -> Result<(), String> {
        let banner = &self.banner;
        let fine = |x: f32| x.is_finite() && x >= 0.0;
        if !(fine(self.hold) && self.hold <= banner.seconds) {
            return Err(format!("hold {} is not from 0 to the banner's seconds", self.hold));
        }
        if !(fine(banner.seconds) && banner.seconds > 0.0 && fine(banner.fade) && banner.fade <= banner.seconds) {
            return Err("the banner needs seconds over 0 and a fade no longer than them".into());
        }
        if !(1.0..=2.0).contains(&banner.pop) {
            return Err(format!("the banner's pop {} is not from 1 to 2", banner.pop));
        }
        let mut motes = 0;
        for burst in &self.bursts {
            if burst.colors.is_empty() {
                return Err("a burst has no colours".into());
            }
            if ![burst.ring, burst.delay, burst.out, burst.drag, burst.gravity, burst.wander].into_iter().all(fine) || !(burst.height.is_finite() && burst.up.is_finite()) {
                return Err("a burst's distances, speeds and times must be numbers, and all but height and up 0 or more".into());
            }
            if !(burst.size > 0.0 && burst.size <= 1.0 && burst.life > 0.0 && burst.life <= 10.0 && burst.wander <= 0.63) {
                return Err("a burst's motes need a size over 0 to 1, a life over 0 to 10 and a wander up to 0.63".into());
            }
            motes += burst.count;
        }
        if motes > MOST_MOTES {
            return Err(format!("{motes} motes is more than {MOST_MOTES}"));
        }
        Ok(())
    }
}

/// Something worth marking.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Moment {
    /// A quest, by name, finished.
    Quest(String),
    /// A finished quest's rewards, by its name, taken.
    Reward(String),
    /// A skill reached a level.
    Level(SkillId, u8),
    /// Something new for the journal, or found in ordinary work: its page, what the content
    /// calls it, and its name as shown.
    Found { page: Page, name: String, title: String },
}

/// The moment showing, since when (seconds), and those waiting their turn.
#[derive(Resource, Default)]
pub struct Stage {
    showing: Option<(Moment, f32)>,
    waiting: VecDeque<Moment>,
    /// Bursts still to come: when, around where, and how.
    bursts: Vec<(f32, Burst)>,
    /// Motes thrown so far (the gate's count).
    pub thrown: u32,
    /// The quest states last seen and their revision, to tell which just turned done;
    /// forgotten on leaving, so another world's states are never compared with this one's.
    quests_seen: (u32, Vec<QuestState>),
    /// When something last found asked for its banner.
    found_at: Option<f32>,
}

impl Stage {
    /// A quest, by name, finished (the gate's way in; the server's states are the game's).
    pub fn ask_quest(&mut self, name: String) {
        self.ask(Moment::Quest(name));
    }

    /// The level showing, if a level is what shows.
    pub fn showing_level(&self) -> Option<u8> {
        match self.showing {
            Some((Moment::Level(_, level), _)) => Some(level),
            _ => None,
        }
    }

    /// `moment` asks for its turn: a quest ahead of any level waiting, a level behind all.
    /// A level in a skill already waiting raises that one instead; a quest already waiting,
    /// or what is showing now (a level no higher in that skill, the same quest), is not
    /// asked twice.
    fn ask(&mut self, moment: Moment) {
        let shown = match (&self.showing, &moment) {
            (Some((Moment::Level(a, was), _)), Moment::Level(b, level)) => a == b && level <= was,
            (Some((showing, _)), moment) => showing == moment,
            (None, _) => false,
        };
        if shown {
            return;
        }
        let same = |w: &Moment| match (w, &moment) {
            (Moment::Level(a, _), Moment::Level(b, _)) => a == b,
            (a, b) => a == b,
        };
        match self.waiting.iter_mut().find(|w| same(w)) {
            Some(Moment::Level(_, was)) => {
                if let Moment::Level(_, level) = moment {
                    *was = (*was).max(level);
                }
            }
            Some(_) => {}
            None => {
                // What the player just asked for, a quest, then levels, then what was found.
                let rank = |m: &Moment| match m {
                    Moment::Reward(_) => 0,
                    Moment::Quest(_) => 1,
                    Moment::Level(..) => 2,
                    Moment::Found { .. } => 3,
                };
                let at = self.waiting.iter().position(|w| rank(w) > rank(&moment)).unwrap_or(self.waiting.len());
                self.waiting.insert(at, moment);
                if self.waiting.len() > WAITING {
                    self.waiting.pop_back();
                }
            }
        }
    }

    /// The moment to start `now`, if one waits and the stage is free: nothing showing, or
    /// what shows has held for its turn. What was come upon waits for `calm`: a card with a
    /// creature's name has no place over a fight with it.
    fn next(&mut self, now: f32, calm: bool, celebrations: &Celebrations) -> Option<&Moment> {
        let free = self.showing.as_ref().is_none_or(|(moment, at)| now - at >= celebrations.look(moment).hold);
        if !free {
            return None;
        }
        let turn = self.waiting.iter().position(|moment| calm || !matches!(moment, Moment::Found { .. }))?;
        let moment = self.waiting.remove(turn)?;
        self.showing = Some((moment, now));
        self.showing.as_ref().map(|(moment, _)| moment)
    }

    /// A fight breaks out under a card of something come upon: it goes, from now.
    fn give_way(&mut self, now: f32, celebrations: &Celebrations) {
        if let Some((moment @ Moment::Found { .. }, at)) = &mut self.showing {
            let banner = &celebrations.look(moment).banner;
            *at = at.min(now - (banner.seconds - banner.fade));
        }
    }
}

/// Leaving the game clears the stage and takes the banner down with it (`draw` runs only in
/// the game).
fn leave(mut stage: ResMut<Stage>, mut row: Query<&mut Visibility, With<BannerRow>>) {
    *stage = Stage::default();
    for mut visibility in &mut row {
        *visibility = Visibility::Hidden;
    }
}

/// Levels the server said were reached: a moment for one that opens something, sparks and a
/// line at the side for the rest.
fn take_levels(time: Res<Time>, celebrations: Res<Celebrations>, launch: Res<Launch>, locale: Res<Locale>, mut toasts: ResMut<SkillToasts>, mut stage: ResMut<Stage>, mut sounds: MessageWriter<UiSound>) {
    for (skill, level) in toasts.take_reached() {
        if celebrations.milestone_at(level) || !opened_at(&locale, &launch, skill, level).is_empty() {
            stage.ask(Moment::Level(skill, level));
            continue;
        }
        let now = time.elapsed_secs();
        toasts.noted(format!("{} {level}", locale.skill(launch.content.skills.get(skill))), now);
        stage.bursts.extend(celebrations.level.bursts.first().map(|burst| (now, burst.clone())));
        sounds.write(UiSound::LevelUp);
    }
}

/// What `level` in `skill` opens, in words (`guide`).
pub fn opened_at(locale: &Locale, launch: &Launch, skill: SkillId, level: u8) -> Vec<String> {
    super::guide::entries(locale, launch, skill).into_iter().filter(|e| e.level == level).map(|e| e.words).collect()
}

/// Quests the server's states say were just finished (not on joining, when the first
/// states arrive).
fn take_quests(player: Res<LocalPlayer>, mut stage: ResMut<Stage>) {
    if player.quests.is_empty() {
        stage.quests_seen = (player.quests_rev, Vec::new());
        return;
    }
    if stage.quests_seen.0 == player.quests_rev {
        return;
    }
    let done: Vec<String> = finished(&stage.quests_seen.1, &player.quests).into_iter().map(str::to_owned).collect();
    let paid: Vec<String> = claimed(&stage.quests_seen.1, &player.quests).into_iter().map(str::to_owned).collect();
    for name in done {
        stage.ask(Moment::Quest(name));
    }
    for name in paid {
        // Its rewards taken while it still says so: the one gives way to the other.
        if matches!(&stage.showing, Some((Moment::Quest(quest), _)) if *quest == name) {
            stage.showing = None;
        }
        stage.waiting.retain(|m| !matches!(m, Moment::Quest(quest) if *quest == name));
        stage.ask(Moment::Reward(name));
    }
    stage.quests_seen = (player.quests_rev, player.quests.clone());
}

/// What the journal just took in for the first time, on the pages that are marked, and what
/// turned up in ordinary work.
fn take_found(time: Res<Time>, mut player: ResMut<LocalPlayer>, launch: Res<Launch>, locale: Res<Locale>, generator: Res<crate::render::lod::WorldGenerator>, celebrations: Res<Celebrations>, mut stage: ResMut<Stage>) {
    if player.found.is_empty() {
        return;
    }
    let at = player.position.floor().as_ivec3();
    let now = time.elapsed_secs();
    for (page, name) in std::mem::take(&mut player.found) {
        if page != Page::Discoveries && !celebrations.discoveries.contains(&page) {
            continue;
        }
        // A walk through new land is not a string of banners.
        if matches!(page, Page::Biomes | Page::Animals | Page::Monsters) {
            if stage.found_at.is_some_and(|last| now - last < celebrations.discoveries_apart) {
                continue;
            }
            stage.found_at = Some(now);
        }
        let title = found_title(&locale, &launch, &generator, page, &name, IVec2::new(at.x, at.z));
        stage.ask(Moment::Found { page, name, title });
    }
}

/// What a journal entry is called, in the player's language; a settlement's by the world's
/// own map, where the player stands (`at`).
fn found_title(locale: &Locale, launch: &Launch, generator: &crate::render::lod::WorldGenerator, page: Page, name: &str, at: IVec2) -> String {
    let content = &launch.content;
    match page {
        Page::Biomes => super::journal::biome_words(locale, name),
        Page::Animals | Page::Monsters | Page::Bosses => content.creatures.id(name).map_or_else(|| title_from_id(name), |id| locale.creature(&content.creatures.get(id).def)),
        Page::Places => {
            let town = generator.get().and_then(|world| world.settlement_holding(at));
            town.map_or_else(|| title_from_id(name), |town| locale.render(&Words::Name(vec![("en".into(), town.name.0), ("ja".into(), town.name.1)]), &content.blocks))
        }
        Page::Discoveries => {
            let (package, own) = name.split_once(':').unwrap_or(("base", name));
            locale.get_or(&format!("find.{package}.{own}"), &title_from_id(name)).to_owned()
        }
        _ => content.blocks.id(name).map_or_else(|| title_from_id(name), |id| locale.block(content.blocks.def(id))),
    }
}

/// The quests done in `now` that were not in `before`; none for the first states of a
/// session (nothing `before`), which are what the player already had.
fn finished<'a>(before: &[QuestState], now: &'a [QuestState]) -> Vec<&'a str> {
    if before.is_empty() {
        return Vec::new();
    }
    now.iter().filter(|s| s.done && before.iter().find(|w| w.name == s.name).is_some_and(|w| !w.done)).map(|s| s.name.as_str()).collect()
}

/// The quests whose rewards were taken between `before` and `now`: not those that pay
/// nothing, claimed as they are done, nor the first states of a session.
fn claimed<'a>(before: &[QuestState], now: &'a [QuestState]) -> Vec<&'a str> {
    now.iter().filter(|s| s.claimed && before.iter().find(|w| w.name == s.name).is_some_and(|w| w.done && !w.claimed)).map(|s| s.name.as_str()).collect()
}

/// Seconds after the last blow either way that a fight is over, for what waits on it.
const CALM: f32 = 5.0;

/// Starts the next moment when its turn comes: its jingle, and its bursts around the
/// player.
#[allow(clippy::too_many_arguments)]
fn advance(
    time: Res<Time>,
    celebrations: Res<Celebrations>,
    launch: Res<Launch>,
    (creatures, fighting, boss): (Res<crate::creatures::Creatures>, Res<crate::fight::Fighting>, Res<super::boss::BossFight>),
    mut stage: ResMut<Stage>,
    mut sounds: MessageWriter<UiSound>,
) {
    let now = time.elapsed_secs();
    let calm = !boss.on() && creatures.fighting(now, CALM).is_none() && fighting.hurt.last().is_none_or(|&(.., at)| time.elapsed_secs_f64() - at > f64::from(CALM));
    if !calm {
        stage.give_way(now, &celebrations);
    }
    let Some(moment) = stage.next(now, calm, &celebrations).cloned() else { return };
    if let Some(tune) = jingle(&moment, &celebrations, |name| launch.content.quests.get(name).is_some_and(|q| q.capstone)) {
        sounds.write(tune);
    }
    let bursts: Vec<_> = celebrations.look(&moment).bursts.iter().map(|burst| (now + burst.delay, burst.clone())).collect();
    stage.bursts.extend(bursts);
}

/// A moment's jingle: a path's capstone (`capstone`, by the quest's name) its own, a
/// milestone level its own.
fn jingle(moment: &Moment, celebrations: &Celebrations, capstone: impl Fn(&str) -> bool) -> Option<UiSound> {
    Some(match moment {
        // Its coins are heard the moment the server pays, a screen open or not (`quests`).
        Moment::Reward(_) => return None,
        Moment::Quest(name) if capstone(name) => UiSound::CapstoneDone,
        Moment::Quest(_) => UiSound::QuestDone,
        Moment::Level(_, level) if celebrations.milestone_at(*level) => UiSound::Milestone,
        Moment::Level(..) => UiSound::LevelUp,
        Moment::Found { page: Page::Discoveries, .. } => UiSound::Find,
        Moment::Found { .. } => UiSound::Discovery,
    })
}

/// Bursts whose time has come throw their motes, around where the player is then (a later
/// wave rings them where they have walked to, not where the moment began).
fn burst(time: Res<Time>, player: Res<LocalPlayer>, mut stage: ResMut<Stage>, mut particles: ResMut<Particles>, mut seed: Local<u32>) {
    let now = time.elapsed_secs();
    let around = player.position;
    let share = particles.amount;
    let mut thrown = 0;
    stage.bursts.retain(|(at, burst)| {
        if *at > now {
            return true;
        }
        let count = (burst.count as f32 * share).round() as u32;
        for i in 0..count {
            *seed = seed.wrapping_add(1);
            let random = |k: u32| hash(*seed, k);
            // Spread evenly round the ring, a little at random so no two look alike.
            let turn = (i as f32 + random(0) * 0.6) / count.max(1) as f32 * std::f32::consts::TAU;
            let across = Vec3::new(turn.cos(), 0.0, turn.sin());
            particles.spawn(&mote(burst, around, across, [random(1), random(2), random(3)]));
        }
        thrown += count;
        false
    });
    stage.thrown += thrown;
}

/// One mote of `burst`, thrown along `across` from around `feet`, varied by `random`
/// (three numbers 0..1).
fn mote(burst: &Burst, feet: Vec3, across: Vec3, random: [f32; 3]) -> Particle {
    let (r, g, b) = burst.colors[(random[0] * burst.colors.len() as f32) as usize % burst.colors.len()];
    let falls = burst.gravity > 0.0;
    let lift = 0.75 + 0.5 * random[1];
    Particle {
        position: feet + across * burst.ring + Vec3::Y * (burst.height + 0.3 * (random[2] - 0.5)),
        velocity: across * burst.out * lift + Vec3::Y * burst.up * lift,
        motion: if falls { Motion::Ballistic } else { Motion::Rise },
        gravity: burst.gravity,
        drag: burst.drag,
        floor: if falls { feet.y + burst.size * 0.5 } else { f32::MIN },
        size: burst.size * (0.8 + 0.4 * random[2]),
        grow: 0.5,
        wander: burst.wander,
        life: burst.life * (1.0 + 0.5 * random[1]),
        color: [r, g, b, 255],
        glow: true,
        blend: ParticleBlend::Add,
        ..default()
    }
}

/// A number 0..1 from `seed` and `k`, the same each time.
fn hash(seed: u32, k: u32) -> f32 {
    let mut x = seed.wrapping_mul(0x9e37_79b9) ^ k.wrapping_mul(0x85eb_ca6b);
    x ^= x >> 15;
    x = x.wrapping_mul(0x2c1b_3c6d);
    x ^= x >> 12;
    (x & 0xFF_FFFF) as f32 / 0x100_0000 as f32
}

/// The banner and its parts.
#[derive(Component)]
struct BannerRow;
#[derive(Component)]
struct BannerPlate;
#[derive(Component)]
struct BannerIcon;
/// The rays turning behind the icon.
#[derive(Component)]
struct BannerRays;
/// The nameplate the title stands on, or on a title card (a new land, a creature met) the
/// line running off either side of it.
#[derive(Component)]
struct BannerName;
#[derive(Component)]
struct BannerLine {
    left: bool,
}
/// The portrait of a creature met, in the icon's place.
#[derive(Component)]
struct BannerPortrait;
/// What a quest paid, each thing in a slot.
#[derive(Component)]
struct BannerGifts;
/// A picture in the banner that fades with it.
#[derive(Component)]
struct BannerArt;

/// How a moment is dressed.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Dress {
    /// Something the player did: its icon before turning rays, its title on a nameplate.
    Plate,
    /// Something come upon, quieter: its title between two lines, as a place is named on
    /// walking into it.
    Card,
}

fn dress(moment: &Moment) -> Dress {
    match moment {
        Moment::Found { page, .. } if *page != Page::Discoveries => Dress::Card,
        _ => Dress::Plate,
    }
}
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub enum BannerText {
    /// "Quest Complete", "Milestone Reached": over the title, small.
    Heading,
    /// The quest or the skill.
    Title,
    /// The level, or where to claim the reward.
    Detail,
    /// What the level opens.
    Opens,
}

/// How far down the banner stands.
const TOP: Val = Val::Percent(8.0);

/// The banner stands under the bar of a boss being fought.
fn make_way(boss: Query<&Visibility, (With<super::boss::BossBar>, Changed<Visibility>)>, mut row: Query<&mut Node, With<BannerRow>>) {
    let (Ok(boss), Ok(mut row)) = (boss.single(), row.single_mut()) else { return };
    row.top = if *boss == Visibility::Hidden { TOP } else { Val::Px(super::boss::FOOT) };
}

fn spawn(mut commands: Commands, font: Res<UiFont>) {
    let font = &font.0;
    // Centred, under the way home at the top of the screen: the icon before its turning rays,
    // the title on a nameplate, and the rest under it. No box: play goes on behind it.
    let row = Node { position_type: PositionType::Absolute, top: TOP, width: Val::Percent(100.0), justify_content: JustifyContent::Center, ..default() };
    let plate = Node { flex_direction: FlexDirection::Column, align_items: AlignItems::Center, row_gap: Val::Px(PX), padding: UiRect::horizontal(Val::Px(30.0 * PX)), ..default() };
    commands.spawn((row, GlobalZIndex(1), BannerRow, Visibility::Hidden)).with_children(|row| {
        row.spawn((plate, BannerPlate, BackgroundGradient::default())).with_children(|plate| {
            let line = |lines: &mut ChildSpawnerCommands, line: BannerText, size: f32, color: Color| {
                // What a level opens may run long: it lies on a band of its own (`draw`).
                let room = UiRect::axes(Val::Px(if line == BannerText::Opens { 26.0 * PX } else { 0.0 }), Val::Px(PX));
                lines.spawn((Node { max_width: Val::Px(240.0 * PX), padding: room, ..default() }, BackgroundGradient::default(), shadowed(font, "", size, color), TextLayout::default().with_justify(Justify::Center), line));
            };
            let rays = Piece::Rays.size();
            let mark = Node { width: Val::Px(rays.x), height: Val::Px(rays.y * 0.62), justify_content: JustifyContent::Center, align_items: AlignItems::Center, ..default() };
            plate.spawn(mark).with_children(|mark| {
                mark.spawn((Node { position_type: PositionType::Absolute, width: Val::Px(rays.x), height: Val::Px(rays.y), ..default() }, Piece::Rays.image(), BannerRays));
                mark.spawn((Node { width: Val::Px(32.0 * PX), height: Val::Px(32.0 * PX), ..default() }, ImageNode::default(), BannerIcon));
            });
            let (portrait, mut frame, image) = Portrait { creature: CreatureId(0), known: true, large: false }.framed();
            frame.display = Display::None;
            plate.spawn((portrait, frame, image, BannerPortrait));
            line(plate, BannerText::Heading, BODY, ACCENT);
            let name = Node { min_height: Val::Px(19.0 * PX), min_width: Val::Px(90.0 * PX), justify_content: JustifyContent::Center, align_items: AlignItems::Center, padding: UiRect::axes(Val::Px(18.0 * PX), Val::Px(3.0 * PX)), ..default() };
            plate.spawn(Node { align_items: AlignItems::Center, ..default() }).with_children(|row| {
                let side = |row: &mut ChildSpawnerCommands, left: bool| {
                    row.spawn((Node { width: Val::Px(64.0 * PX), height: Val::Px(PX), ..default() }, BackgroundGradient::default(), BannerLine { left }));
                };
                side(row, true);
                row.spawn((name, Piece::Plate.image(), BannerName)).with_children(|name| line(name, BannerText::Title, LARGE, GOLD));
                side(row, false);
            });
            plate.spawn((Node { column_gap: Val::Px(PX), display: Display::None, margin: UiRect::vertical(Val::Px(PX)), ..default() }, BannerGifts));
            line(plate, BannerText::Detail, BODY, TEXT);
            line(plate, BannerText::Opens, BODY, TEXT);
        });
    });
}

/// The words of a moment's banner, by line, and the icon beside them.
fn words(moment: &Moment, celebrations: &Celebrations, locale: &Locale, launch: &Launch, images: Option<&super::HudImages>, claim_key: &str) -> ([String; 4], Handle<Image>) {
    let content = &launch.content;
    match moment {
        Moment::Quest(name) => {
            let Some(quest) = content.quests.get(name) else { return Default::default() };
            let claim = if quest.pays() { locale.format("celebrate.quest.claim", &[("key", &claim_key)]) } else { String::new() };
            let icon = images.map(|images| super::quests::quest_icon(content, images, quest)).unwrap_or_default();
            ([locale.get("celebrate.quest").to_owned(), super::quests::title(locale, quest), claim, String::new()], icon)
        }
        Moment::Reward(name) => {
            let Some(quest) = content.quests.get(name) else { return Default::default() };
            let gives = super::quests::reward_words(locale, content, quest).join(locale.get("language.comma"));
            let icon = images.map(|images| super::quests::quest_icon(content, images, quest)).unwrap_or_default();
            ([super::quests::title(locale, quest), locale.get("celebrate.reward").to_owned(), gives, String::new()], icon)
        }
        Moment::Level(skill, level) => {
            let heading = if celebrations.milestone_at(*level) { locale.get("celebrate.milestone").to_owned() } else { String::new() };
            let opened = opened_at(locale, launch, *skill, *level);
            let opens = match opened.as_slice() {
                [] => String::new(),
                [one] => locale.format("skills.opens", &[("what", one)]),
                [first, rest @ ..] => locale.format("skills.opens_more", &[("what", first), ("count", &rest.len())]),
            };
            let icon = images.and_then(|images| images.skills.get(skill.0 as usize)).cloned().unwrap_or_default();
            ([heading, locale.skill(content.skills.get(*skill)), locale.format("skills.level_up", &[("level", level)]), opens], icon)
        }
        Moment::Found { page, title, .. } => {
            let heading = locale.get(match page {
                Page::Biomes => "celebrate.found.biome",
                Page::Places => "celebrate.found.place",
                Page::Animals => "celebrate.found.animal",
                Page::Monsters | Page::Bosses => "celebrate.found.monster",
                Page::Discoveries => "celebrate.found.find",
                _ => "celebrate.found.other",
            });
            let icon = if *page == Page::Discoveries { Piece::Find.handle() } else { Handle::default() };
            ([heading.to_owned(), title.clone(), String::new(), String::new()], icon)
        }
    }
}

/// Whether something is up that the banner must not sit over: a screen (the chat line
/// excepted, at the bottom), death's, or the debug overlay.
pub(super) fn covered(ui: &UiState, dead: bool, debug: bool) -> bool {
    ui.inventory_open || ui.character_open || ui.journal_open || ui.quests_open || ui.menu_open || ui.recipes_open || dead || debug
}

/// How the banner shows `since` seconds into its moment: its opacity and size.
fn banner_at(banner: &Banner, since: f32) -> (f32, f32) {
    let alpha = (since / 0.12).clamp(0.0, 1.0) * ((banner.seconds - since) / banner.fade.max(1e-3)).clamp(0.0, 1.0);
    // Grows past its size and settles back: up to `pop` by a third of the way, home by the end.
    let t = (since / POP_SECONDS).clamp(0.0, 1.0);
    let scale = if t < 1.0 / 3.0 { 0.7 + (banner.pop - 0.7) * (t * 3.0) } else { banner.pop + (1.0 - banner.pop) * ((t - 1.0 / 3.0) * 1.5) };
    (alpha, scale)
}

#[allow(clippy::type_complexity, clippy::too_many_arguments)]
fn draw(
    time: Res<Time>,
    ui: Res<UiState>,
    player: Res<LocalPlayer>,
    settings: Res<crate::settings::Settings>,
    celebrations: Res<Celebrations>,
    launch: Res<Launch>,
    locale: Res<Locale>,
    images: Option<Res<super::HudImages>>,
    stage: Res<Stage>,
    mut row: Query<&mut Visibility, With<BannerRow>>,
    mut plate: Query<(&mut UiTransform, &mut BackgroundGradient), (With<BannerPlate>, Without<BannerRays>)>,
    (mut rays, mut name, mut lines_beside, mut portrait, mut gifts, mut art, mut commands): (
        Query<(&mut ImageNode, &mut UiTransform, &ChildOf), (With<BannerRays>, Without<BannerIcon>, Without<BannerPlate>)>,
        Query<&mut ImageNode, (With<BannerName>, Without<BannerIcon>, Without<BannerRays>)>,
        Query<(&BannerLine, &mut BackgroundGradient), (Without<BannerPlate>, Without<BannerText>)>,
        Query<(&mut Portrait, &mut ImageNode, &mut Node), (With<BannerPortrait>, Without<BannerIcon>, Without<BannerRays>, Without<BannerName>, Without<BannerText>)>,
        Query<(Entity, &mut Node), (With<BannerGifts>, Without<BannerIcon>, Without<BannerPortrait>, Without<BannerText>)>,
        Query<&mut ImageNode, (With<BannerArt>, Without<BannerIcon>, Without<BannerRays>, Without<BannerName>, Without<BannerPortrait>)>,
        Commands,
    ),
    mut marks: Query<&mut Node, (Without<BannerIcon>, Without<BannerText>, Without<BannerPortrait>, Without<BannerGifts>)>,
    mut icon: Query<(&mut ImageNode, &mut Node), (With<BannerIcon>, Without<BannerPlate>)>,
    mut lines: Query<(&BannerText, &mut Text, &mut TextColor, &mut TextShadow, &mut Node, &mut BackgroundGradient), (Without<BannerIcon>, Without<BannerPlate>)>,
    mut drawn: Local<Option<Moment>>,
) {
    let Ok(mut visibility) = row.single_mut() else { return };
    let now = time.elapsed_secs();
    let showing = stage.showing.as_ref().filter(|(moment, at)| now - at < celebrations.look(moment).banner.seconds);
    // Never over an open screen or the debug overlay: it waits under them, and shows what is
    // left of its time when they close.
    let Some((moment, at)) = showing.filter(|_| !covered(&ui, player.dead, settings.debug_overlay)) else {
        visibility.set_if_neq(Visibility::Hidden);
        return;
    };
    let banner = &celebrations.look(moment).banner;
    let since = now - at;
    let (alpha, scale) = banner_at(banner, since);
    let new = drawn.as_ref() != Some(moment);
    if new {
        *drawn = Some(moment.clone());
    }
    let (texts, image) = if new || locale.is_changed() { words(moment, &celebrations, &locale, &launch, images.as_deref(), &settings.claim_key.name(&locale)) } else { Default::default() };
    if let Ok((mut transform, mut shade)) = plate.single_mut() {
        // A dusk behind it, so its words read over a bright sky.
        let dusk = Color::srgb(0.02, 0.03, 0.08);
        *shade = BackgroundGradient::from(RadialGradient::new(
            UiPosition::CENTER,
            RadialGradientShape::ClosestSide,
            vec![ColorStop::percent(dusk.with_alpha(0.80 * alpha), 0.0), ColorStop::percent(dusk.with_alpha(0.62 * alpha), 60.0), ColorStop::percent(dusk.with_alpha(0.0), 100.0)],
        ));
        transform.scale = Vec2::splat(if settings.reduce_motion { 1.0 } else { scale });
    }
    let dressed = dress(moment);
    let plated = dressed == Dress::Plate;
    if let Ok(mut name) = name.single_mut() {
        name.color = Color::WHITE.with_alpha(if plated { alpha } else { 0.0 });
    }
    for (line, mut gradient) in &mut lines_beside {
        let (brass, clear) = (GOLD.with_alpha(if plated { 0.0 } else { alpha * 0.9 }), GOLD.with_alpha(0.0));
        let (from, to) = if line.left { (clear, brass) } else { (brass, clear) };
        let next = BackgroundGradient::from(LinearGradient::to_right(vec![ColorStop::percent(from, 0.0), ColorStop::percent(to, 100.0)]));
        if *gradient != next {
            *gradient = next;
        }
    }
    if new {
        // A creature met shows itself; anything else its icon.
        let met = match moment {
            Moment::Found { page: Page::Animals | Page::Monsters | Page::Bosses, name, .. } => launch.content.creatures.id(name),
            _ => None,
        };
        if let Ok((mut portrait, _, mut node)) = portrait.single_mut() {
            node.display = if met.is_some() { Display::Flex } else { Display::None };
            if let Some(creature) = met {
                *portrait = Portrait { creature, ..*portrait };
            }
        }
        if let Ok((_, _, mark)) = rays.single()
            && let Ok(mut mark) = marks.get_mut(mark.parent())
        {
            mark.display = if plated { Display::Flex } else { Display::None };
        }
        if let (Ok((row, mut node)), Some(images)) = (gifts.single_mut(), images.as_deref()) {
            let paid = match moment {
                Moment::Reward(name) => launch.content.quests.get(name).map(|quest| super::quests::reward_icons(&launch.content, images, quest)).unwrap_or_default(),
                _ => Vec::new(),
            };
            node.display = if paid.is_empty() { Display::None } else { Display::Flex };
            commands.entity(row).despawn_children().with_children(|row| {
                for (i, icon) in paid.into_iter().enumerate() {
                    let slot = Node { width: Val::Px(super::SLOT), height: Val::Px(super::SLOT), justify_content: JustifyContent::Center, align_items: AlignItems::Center, ..default() };
                    // One after another, as they are counted out.
                    row.spawn((slot, Piece::Slot.image(), BannerArt, Arrive::pop().after(0.15 + 0.09 * i as f32)))
                        .with_child((Node { width: Val::Px(16.0 * PX), height: Val::Px(16.0 * PX), ..default() }, ImageNode::new(icon), BannerArt));
                }
            });
        }
    }
    if let Ok((_, mut picture, _)) = portrait.single_mut()
        && picture.image != Handle::default()
    {
        picture.color = Color::WHITE.with_alpha(alpha);
    }
    for mut picture in &mut art {
        picture.color = Color::WHITE.with_alpha(alpha);
    }
    if let Ok((mut image, mut transform, _)) = rays.single_mut() {
        // Bright as it opens, then a quiet glow.
        image.color = GOLD.with_alpha(alpha * (0.45 + 0.4 * (1.0 - since / 0.9).max(0.0)));
        transform.rotation = Rot2::radians(if settings.reduce_motion { 0.0 } else { since * 0.35 });
    }
    if let Ok((mut icon, mut node)) = icon.single_mut() {
        if new {
            let display = if image == Handle::default() { Display::None } else { Display::Flex };
            node.display = display;
            icon.image = image;
        }
        icon.color = Color::WHITE.with_alpha(alpha);
    }
    for (line, mut text, mut color, mut shadow, mut node, mut band) in &mut lines {
        if *line == BannerText::Opens {
            // Dusk along the words, gone at either end.
            let dusk = |share: f32| Color::srgb(0.02, 0.03, 0.08).with_alpha(share * alpha);
            *band = BackgroundGradient::from(LinearGradient::to_right(vec![ColorStop::percent(dusk(0.0), 0.0), ColorStop::percent(dusk(0.66), 18.0), ColorStop::percent(dusk(0.66), 82.0), ColorStop::percent(dusk(0.0), 100.0)]));
        }
        if new || locale.is_changed() {
            let words = &texts[*line as usize];
            node.display = if words.is_empty() { Display::None } else { Display::Flex };
            text.0.clone_from(words);
        }
        let base = match line {
            BannerText::Heading => ACCENT,
            // A milestone's title glimmers: gold brightening toward white and back.
            BannerText::Title if banner.shine => Color::from(Srgba::from(GOLD).mix(&Srgba::from(TEXT), 0.5 + 0.5 * (since * 5.0).sin())),
            BannerText::Title => GOLD,
            BannerText::Detail | BannerText::Opens => TEXT,
        };
        color.set_if_neq(TextColor(base.with_alpha(alpha)));
        shadow.color = SHADOW.with_alpha(SHADOW.alpha() * alpha);
    }
    visibility.set_if_neq(Visibility::Inherited);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base() -> Celebrations {
        let content = voxmar_server::load_content(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets")).unwrap();
        Celebrations::load(&content.files).unwrap()
    }

    fn file(package: &str, source: &str) -> ContentFile {
        ContentFile { package: package.into(), name: FILE.into(), source: source.into() }
    }

    /// The shipped moments load, every tenth level is a milestone, and a milestone is the
    /// grander: longer, holding longer, with more motes.
    #[test]
    fn the_moments_load_and_milestones_are_grander() {
        let looks = base();
        assert!(looks.milestone_at(10) && looks.milestone_at(90) && !looks.milestone_at(9) && !looks.milestone_at(11));
        let motes = |look: &Look| look.bursts.iter().map(|b| b.count).sum::<u32>();
        let (level, milestone) = (&looks.level, &looks.milestone);
        assert!(milestone.banner.seconds > level.banner.seconds && milestone.hold > level.hold && motes(milestone) > motes(level));
        assert!(motes(&looks.quest) > 0 && motes(level) > 0);
    }

    /// A later package changes a moment whole and leaves the rest; a bad number, or a
    /// moment no package gives, fails the launch.
    #[test]
    fn a_later_package_changes_a_moment_and_bad_ones_fail() {
        let content = voxmar_server::load_content(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets")).unwrap();
        let mut files: Vec<_> = content.files.iter().filter(|f| f.name == FILE).cloned().collect();
        files.push(file("mod", "(milestone_every: 5, quest: (hold: 0.5, banner: (seconds: 1.0, fade: 0.5, pop: 1.0)))"));
        let looks = Celebrations::load(&files).unwrap();
        assert!(looks.milestone_at(15) && looks.quest.bursts.is_empty() && looks.level == base().level);
        for bad in [
            "(quest: (hold: 2.0, banner: (seconds: 1.0, fade: 0.5, pop: 1.0)))",
            "(quest: (hold: 0.5, banner: (seconds: 1.0, fade: 0.5, pop: 3.0)))",
            "(quest: (hold: 0.5, banner: (seconds: 1.0, fade: 0.5, pop: 1.0), bursts: [(count: 9, colors: [], ring: 0, height: 0, out: 0, up: 1, drag: 0, size: 0.1, life: 1)]))",
            "(quest: (hold: 0.5, banner: (seconds: 1.0, fade: 0.5, pop: 1.0), bursts: [(count: 999, colors: [(1, 2, 3)], ring: 0, height: 0, out: 0, up: 1, drag: 0, size: 0.1, life: 1)]))",
        ] {
            let mut files = files.clone();
            files.push(file("bad", bad));
            assert!(Celebrations::load(&files).is_err(), "{bad}");
        }
        assert!(Celebrations::load(&[file("mod", "(milestone_every: 10)")]).is_err());
    }

    /// A path's last quest (a base game capstone) rings its own jingle; any other quest a
    /// quest's, and levels theirs.
    #[test]
    fn a_capstone_rings_its_own_jingle() {
        let content = voxmar_server::load_content(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets")).unwrap();
        let capstone = |name: &str| content.quests.get(name).is_some_and(|q| q.capstone);
        let looks = base();
        let rite = content.quests.iter().find(|q| q.capstone).expect("a capstone");
        let plain = content.quests.iter().find(|q| !q.capstone).expect("a quest");
        assert_eq!(jingle(&Moment::Quest(rite.name.clone()), &looks, capstone), Some(UiSound::CapstoneDone), "{}", rite.name);
        assert_eq!(jingle(&Moment::Quest(plain.name.clone()), &looks, capstone), Some(UiSound::QuestDone), "{}", plain.name);
        assert_eq!(jingle(&Moment::Level(SkillId(2), looks.milestone_every), &looks, capstone), Some(UiSound::Milestone));
        assert_eq!(jingle(&Moment::Level(SkillId(2), looks.milestone_every + 1), &looks, capstone), Some(UiSound::LevelUp));
    }

    /// Of the levels the quest-book bot reaches by the lit Crucible Kiln (docs/first-days.md), most
    /// open nothing and pass without a banner; those that open something, and tens, have one.
    #[test]
    fn most_early_levels_pass_without_a_banner() {
        let assets = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
        let content = voxmar_server::load_content(&assets).unwrap();
        let locale = Locale::load(&assets.join("content"), "en");
        let launch = Launch { name: "tester".into(), host: false, content };
        let looks = base();
        let (mut all, mut shown) = (0, 0);
        for (skill, reached) in [("mining", 12), ("crafting", 18), ("engineering", 18), ("cooking", 3), ("construction", 15)] {
            let id = launch.content.skills.id(&format!("core:{skill}")).unwrap();
            for level in 2..=reached {
                all += 1;
                shown += usize::from(looks.milestone_at(level) || !opened_at(&locale, &launch, id, level).is_empty());
            }
        }
        eprintln!("banners for {shown} of {all} levels");
        assert!(shown * 2 <= all && shown >= 8, "banners for {shown} of {all} levels");
    }

    /// A quest finished by reaching a level shows first, even when the level was told first;
    /// the level cuts in once the quest has held its turn, and nothing more waits after.
    #[test]
    fn moments_take_turns() {
        let looks = base();
        let mut stage = Stage::default();
        stage.ask(Moment::Level(SkillId(2), 5));
        stage.ask(Moment::Quest("first_fire".into()));
        assert_eq!(stage.next(0.0, true, &looks), Some(&Moment::Quest("first_fire".into())));
        assert_eq!(stage.next(looks.quest.hold - 0.01, true, &looks), None);
        assert_eq!(stage.next(looks.quest.hold, true, &looks), Some(&Moment::Level(SkillId(2), 5)));
        assert_eq!(stage.next(100.0, true, &looks), None);
        // The level showing, told again (or lower), does not come round a second time.
        stage.ask(Moment::Level(SkillId(2), 5));
        stage.ask(Moment::Level(SkillId(2), 4));
        assert!(stage.waiting.is_empty());
        stage.ask(Moment::Level(SkillId(2), 6));
        assert_eq!(stage.waiting, [Moment::Level(SkillId(2), 6)]);
        // Something come upon in a fight waits for its end, and lets what is not held pass.
        let met = Moment::Found { page: Page::Monsters, name: "base:shambler".into(), title: "Shambler".into() };
        stage.waiting.clear();
        stage.ask(met.clone());
        assert_eq!(stage.next(200.0, false, &looks), None);
        stage.ask(Moment::Level(SkillId(2), 7));
        assert_eq!(stage.next(200.0, false, &looks), Some(&Moment::Level(SkillId(2), 7)));
        assert_eq!(stage.next(300.0, true, &looks), Some(&met));
        // One showing as a fight breaks out has only its fade left.
        stage.give_way(300.5, &looks);
        let banner = &looks.discovery.banner;
        assert!(stage.showing.as_ref().is_some_and(|(_, at)| (300.5 - at - (banner.seconds - banner.fade)).abs() < 1e-3));
    }

    /// Leaving the game takes a showing banner down and forgets what waited.
    #[test]
    fn leaving_takes_the_banner_down() {
        use bevy::ecs::system::RunSystemOnce;
        let mut world = World::new();
        let mut stage = Stage::default();
        stage.ask(Moment::Quest("a".into()));
        world.insert_resource(stage);
        let row = world.spawn((BannerRow, Visibility::Inherited)).id();
        world.run_system_once(leave).unwrap();
        assert_eq!(world.get::<Visibility>(row), Some(&Visibility::Hidden));
        assert!(world.resource::<Stage>().waiting.is_empty());
    }

    /// A quest finished in play is a moment; after leaving, another world whose first states
    /// arrive with that quest done (before the game shows a frame) replays nothing.
    #[test]
    fn another_world_replays_no_quests() {
        use bevy::ecs::system::RunSystemOnce;
        let state = |done| vec![QuestState { name: "a".into(), done, claimed: false, tasks: Vec::new() }];
        let mut world = World::new();
        world.insert_resource(Stage::default());
        let mut player = LocalPlayer::default();
        (player.quests, player.quests_rev) = (state(false), 1);
        world.insert_resource(player);
        world.run_system_once(take_quests).unwrap();
        assert!(world.resource::<Stage>().waiting.is_empty(), "joining is no moment");
        (world.resource_mut::<LocalPlayer>().quests, world.resource_mut::<LocalPlayer>().quests_rev) = (state(true), 2);
        world.run_system_once(take_quests).unwrap();
        assert_eq!(world.resource::<Stage>().waiting, [Moment::Quest("a".into())]);
        world.spawn((BannerRow, Visibility::Inherited));
        world.run_system_once(leave).unwrap();
        // Another save: its first states already hold the quest done.
        let mut player = LocalPlayer::default();
        (player.quests, player.quests_rev) = (state(true), 1);
        world.insert_resource(player);
        world.run_system_once(take_quests).unwrap();
        assert!(world.resource::<Stage>().waiting.is_empty(), "another world's quest done replayed");
    }

    /// The banner keeps off every screen and the debug overlay; play and the chat line
    /// leave it up.
    #[test]
    fn the_banner_keeps_off_open_screens() {
        assert!(!covered(&UiState::default(), false, false));
        assert!(!covered(&UiState { console_open: true, ..default() }, false, false));
        for ui in [
            UiState { inventory_open: true, ..default() },
            UiState { character_open: true, ..default() },
            UiState { journal_open: true, ..default() },
            UiState { quests_open: true, ..default() },
            UiState { menu_open: true, ..default() },
            UiState { recipes_open: true, ..default() },
        ] {
            assert!(covered(&ui, false, false));
        }
        assert!(covered(&UiState::default(), true, false), "dead");
        assert!(covered(&UiState::default(), false, true), "debug overlay");
    }

    /// Levels in one skill reached together show once, as the highest; other skills and a
    /// quest asked twice keep their own single turn, the quest ahead.
    #[test]
    fn levels_together_show_once() {
        let mut stage = Stage::default();
        for moment in [Moment::Level(SkillId(1), 4), Moment::Level(SkillId(1), 6), Moment::Level(SkillId(3), 2), Moment::Level(SkillId(1), 5), Moment::Quest("a".into()), Moment::Quest("a".into())] {
            stage.ask(moment);
        }
        assert_eq!(stage.waiting, [Moment::Quest("a".into()), Moment::Level(SkillId(1), 6), Moment::Level(SkillId(3), 2)]);
    }

    /// Only quests that turn done between two states are moments, and none on joining.
    #[test]
    fn only_quests_just_finished_are_moments() {
        let state = |name: &str, done| QuestState { name: name.into(), done, claimed: false, tasks: Vec::new() };
        let before = [state("a", false), state("b", true), state("c", false)];
        let now = [state("a", true), state("b", true), state("c", false)];
        assert_eq!(finished(&before, &now), ["a"]);
        assert!(finished(&[], &now).is_empty());
    }

    /// The banner pops past its size and settles, fades in quickly and out over its fade.
    #[test]
    fn the_banner_pops_and_fades() {
        let banner = Banner { seconds: 3.0, fade: 0.5, pop: 1.2, shine: false };
        let (start, scale_start) = banner_at(&banner, 0.0);
        assert!(start == 0.0 && scale_start < 1.0);
        assert!((banner_at(&banner, POP_SECONDS / 3.0).1 - 1.2).abs() < 1e-4);
        assert_eq!(banner_at(&banner, 1.0), (1.0, 1.0));
        assert!((banner_at(&banner, 2.75).0 - 0.5).abs() < 1e-4);
        assert_eq!(banner_at(&banner, 3.0).0, 0.0);
    }

    /// Motes start around the player and fly as their burst says: sparks arc and land at the
    /// feet, rising motes drift up; colours come from the burst's.
    #[test]
    fn motes_follow_their_burst() {
        let looks = base();
        let feet = Vec3::new(5.0, 64.0, -3.0);
        for burst in looks.milestone.bursts.iter() {
            let mote = mote(burst, feet, Vec3::X, [0.99, 0.5, 0.5]);
            assert!((mote.position.x - feet.x - burst.ring).abs() < 1e-4);
            assert!(mote.velocity.y > 0.0 && mote.glow);
            assert_eq!(mote.motion == Motion::Ballistic, burst.gravity > 0.0);
            let (r, g, b) = *burst.colors.last().unwrap();
            assert_eq!(mote.color, [r, g, b, 255]);
        }
    }

    /// What a player asked for shows before what merely happened: a reward taken, a quest, a
    /// level, then what was discovered; and a find, unlike a new land, is the glittering one.
    #[test]
    fn moments_wait_in_order_of_weight() {
        let looks = base();
        let found = |page: Page| Moment::Found { page, name: "base:x".into(), title: "X".into() };
        let mut stage = Stage::default();
        for moment in [found(Page::Biomes), Moment::Level(SkillId(1), 2), Moment::Quest("base:a".into()), Moment::Reward("base:a".into())] {
            stage.ask(moment);
        }
        let order: Vec<Moment> = stage.waiting.iter().cloned().collect();
        assert_eq!(order, [Moment::Reward("base:a".into()), Moment::Quest("base:a".into()), Moment::Level(SkillId(1), 2), found(Page::Biomes)]);
        assert_eq!((looks.look(&found(Page::Discoveries)), looks.look(&found(Page::Biomes))), (&looks.find, &looks.discovery));
        assert!(looks.discoveries.contains(&Page::Places) && !looks.discoveries.contains(&Page::Plants));
        // Only what was waiting to be claimed counts as claimed.
        let state = |done, claimed| vec![QuestState { name: "base:a".into(), done, claimed, tasks: Vec::new() }];
        assert_eq!(claimed(&state(true, false), &state(true, true)), ["base:a"]);
        assert!(claimed(&state(false, false), &state(true, true)).is_empty() && claimed(&[], &state(true, true)).is_empty());
    }
}
