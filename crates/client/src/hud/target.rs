//! The target readout, RuneScape-style but small, at the top left of the screen: whatever
//! the crosshair rests on is named there, so the player can always tell what they look at.
//! A block is named within reach; a dropped item (with its count when there are several), a
//! creature or another player, further, by `look.ron`; the nearest wins, and a wall hides
//! what is behind it. Names come from the language files, so a mod's content is named for
//! free, and the words are coloured by rarity.
//!
//! A creature (or the one being fought, for a while after the last blow, when only ground is
//! looked at) also shows its combat level, coloured by how it compares with ours; once struck
//! at, a thin bar of its health underneath. A kept animal says so (and whose, when it is
//! someone else's), as do one still young and one ready to breed, in a quiet line under the name.
//! The folk of a settlement or the road show their calling and whose people they are instead,
//! with no level and no health, unless they are fighting the player ([`at_peace`]).
//!
//! A station looked at (a drying rack, a compost heap, a kiln's core) says what is on it and
//! about how long it has left, in the same quiet line: the client asks the server about that
//! one block only (`ClientMessage::LookAtStation`), again while it works, and counts down
//! between answers.

use bevy::color::Mix;
use bevy::prelude::*;

use bevy::ecs::system::SystemParam;
use serde::Deserialize;
use voxmar_engine::block::BlockId;
use voxmar_engine::content::ContentFile;
use voxmar_engine::creature::{CreatureDef, Kind};
use voxmar_engine::inventory::ItemStack;
use voxmar_engine::lang::Words;
use voxmar_engine::physics::raycast;
use voxmar_protocol::{PlayerId, StationLoad};

use crate::breaking::shows_breaking;
use crate::creatures::{Creatures, Keeper, Sighting};
use crate::drops::Drops;
use crate::hud::DebugPlate;
use crate::hud::inventory::rarity_color;
use crate::interact::Target;
use crate::lang::Locale;
use crate::menu::Screen;
use crate::net::{Net, RemotePlayers};
use crate::player::{LocalPlayer, UiState};
use crate::portraits::Portrait;
use crate::session::Launch;
use crate::ui::skin::{PX, Piece};
use crate::ui::widgets::space;
use crate::ui::widgets::{ACCENT, BODY, ERROR, GOLD, MUTED, SOFT, TEXT, UiFont, shadowed, text};
use crate::world::ClientWorld;

/// Seconds the creature last struck at stays in the readout after the crosshair leaves it.
const FIGHTING: f32 = 6.0;
/// Level differences this large or more take the full easy or hard colour.
const SPREAD: f32 = 10.0;
/// The level colour of a creature far below us.
const EASY: Color = Color::srgb(0.56, 0.88, 0.46);
/// Seconds between asks about a station still looked at, so the count down keeps true.
const ASK_EVERY: f64 = 5.0;
/// Seconds after a station is used before it is asked about again.
const AFTER_USE: f64 = 0.3;

/// How far each kind of thing is named from, and how big a box a dropped item is aimed at
/// with (`look.ron`, in `core`); a later package changes what it gives. Read with the rest
/// of the content at launch, which a bad value fails.
#[derive(Resource, Clone, Copy, Debug, PartialEq)]
pub struct LookStyle {
    pub creature: f32,
    pub player: f32,
    pub item: f32,
    pub item_box: f32,
}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct LookFile {
    creature: Option<f32>,
    player: Option<f32>,
    item: Option<f32>,
    item_box: Option<f32>,
}

impl LookStyle {
    pub const FILE: &str = "look.ron";

    pub fn load(files: &[ContentFile]) -> Result<Self, String> {
        let options = ron::Options::default().with_default_extension(ron::extensions::Extensions::IMPLICIT_SOME);
        let mut given = LookFile::default();
        for file in files.iter().filter(|f| f.name == Self::FILE) {
            let next: LookFile = options.from_str(&file.source).map_err(|e| format!("{}/{}: {e}", file.package, Self::FILE))?;
            given = LookFile {
                creature: next.creature.or(given.creature),
                player: next.player.or(given.player),
                item: next.item.or(given.item),
                item_box: next.item_box.or(given.item_box),
            };
        }
        let need = |name: &str, value: Option<f32>| value.ok_or(format!("no package's {} gives {name}", Self::FILE));
        let style = LookStyle { creature: need("creature", given.creature)?, player: need("player", given.player)?, item: need("item", given.item)?, item_box: need("item_box", given.item_box)? };
        for (name, value) in [("creature", style.creature), ("player", style.player), ("item", style.item), ("item_box", style.item_box)] {
            if !(value > 0.0 && value.is_finite()) {
                return Err(format!("{}: {name} must be more than 0 and finite, not {value}", Self::FILE));
            }
        }
        Ok(style)
    }

    /// The furthest anything is named from.
    fn farthest(&self) -> f32 {
        self.creature.max(self.player).max(self.item)
    }
}

pub struct TargetPlugin;

impl Plugin for TargetPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Readout>()
            .add_systems(PostStartup, spawn)
            .init_resource::<StationSeen>()
            .add_systems(Update, (ask, show, place).chain().run_if(in_state(Screen::InGame)))
            .add_systems(OnExit(Screen::InGame), hide);
    }
}

/// What the readout shows, if anything: which creature, its name and level as written,
/// and its share of health once struck at (neither for folk at peace).
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct Readout {
    pub creature: Option<u32>,
    pub name: String,
    /// The name's colour: by rarity for a block or item.
    pub name_colour: Color,
    /// A creature's level, or the count of a stack.
    pub level: String,
    /// The level's colour against our own combat level.
    pub colour: Color,
    pub health: Option<f32>,
    /// Kept, young, ready to breed: each as written, and its colour.
    pub tags: Vec<(String, Color)>,
    /// What its picture is of: a block or an item, or a kind of creature.
    pub picture: Option<Picture>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Picture {
    Item(BlockId),
    Creature(voxmar_engine::creature::CreatureId),
}

/// Tags shown at most: kept, young, ready.
const TAGS: usize = 3;

/// The server's last word on the station looked at, and the last ask about one.
#[derive(Resource, Default)]
pub struct StationSeen {
    /// Which block, what is on it, its fire's seconds left (a kiln), and when that came.
    told: Option<(IVec3, Option<StationLoad>, Option<u32>, f64)>,
    /// Which block was asked about, as which block, and when.
    asked: Option<(IVec3, BlockId, f64)>,
}

impl StationSeen {
    /// The server's answer about the station at `block` (`ServerMessage::Station`).
    pub fn tell(&mut self, block: IVec3, load: Option<StationLoad>, fire: Option<u32>, now: f64) {
        self.told = Some((block, load, fire, now));
    }
}

/// Whether `block` says something when looked at: a station, a fuelled structure's core,
/// or a smouldering one's.
fn says_more(launch: &Launch, block: BlockId) -> bool {
    launch.content.stations.of(block).is_some() || launch.content.multiblocks.with_core(block).any(|m| !m.fuels.is_empty()) || charring(launch, block)
}

/// Whether `block` is a structure's core smouldering (a clamp's flue, at any stage): what it
/// holds it chars, rather than cooks.
fn charring(launch: &Launch, block: BlockId) -> bool {
    launch.content.multiblocks.iter().filter_map(|m| m.smoulder.as_ref()).any(|s| s.is_burning(block))
}

/// Asks the server about the station looked at: once on looking, again when its block
/// changes (loaded, done), soon after it is used (a kiln lit keeps its block), and every
/// few seconds while it works.
fn ask(time: Res<Time>, buttons: Res<ButtonInput<MouseButton>>, net: Option<Res<Net>>, target: Res<Target>, world: Res<ClientWorld>, launch: Res<Launch>, mut seen: ResMut<StationSeen>) {
    let Some(net) = net else { return };
    let Some(at) = target.block_hit.map(|hit| hit.block) else { return };
    let Some(block) = world.block(at).filter(|&b| says_more(&launch, b)) else { return };
    let now = time.elapsed_secs_f64();
    if buttons.just_pressed(MouseButton::Right) {
        // Asked again once the server has had the use: the answer then says what it did.
        seen.asked = Some((at, block, now - ASK_EVERY + AFTER_USE));
        return;
    }
    let fresh = seen.asked.is_none_or(|(pos, was, when)| pos != at || was != block || now - when >= ASK_EVERY);
    if fresh {
        seen.asked = Some((at, block, now));
        net.look_at_station(at);
    }
}

/// Seconds as the plate says them: about so many minutes, or seconds under one.
fn time_left(locale: &Locale, seconds: f64) -> String {
    let seconds = seconds.max(1.0).ceil() as u64;
    if seconds < 60 { locale.format("target.station.seconds", &[("seconds", &seconds)]) } else { locale.format("target.station.minutes", &[("minutes", &seconds.div_ceil(60))]) }
}

/// The quiet line under a station's name: what it holds and makes, and how long it has
/// left; a kiln's fire, or that it is cold. Nothing until the server has said.
/// `ready` when the block itself shows its work done; `charring` for a smouldering
/// structure, whose load is the wood it chars; `name` names an item.
fn station_tags(locale: &Locale, name: impl Fn(BlockId) -> String, at: IVec3, ready: bool, charring: bool, seen: &StationSeen, now: f64) -> Vec<(String, Color)> {
    let Some((_, load, fire, told)) = seen.told.filter(|told| told.0 == at) else { return Vec::new() };
    let gone = now - told;
    let mut tags = Vec::new();
    if let Some(fire) = fire {
        let left = fire as f64 - gone;
        if left > 0.0 {
            tags.push((locale.format("target.station.burning", &[("time", &time_left(locale, left))]), GOLD));
        } else {
            tags.push((locale.get("target.station.cold").to_owned(), MUTED));
        }
    }
    match load {
        Some(load) => {
            let holds = if charring { "target.station.charring" } else { "target.station.holds" };
            tags.push((locale.format(holds, &[("count", &load.count), ("item", &name(load.item))]), if charring { GOLD } else { SOFT }));
            let left = load.seconds as f64 - gone;
            if ready || left <= 0.0 {
                tags.push((locale.format("target.station.ready", &[("count", &load.makes), ("item", &name(load.output))]), ACCENT));
            } else {
                tags.push((locale.format("target.station.makes", &[("count", &load.makes), ("item", &name(load.output)), ("time", &time_left(locale, left))]), SOFT));
            }
        }
        None if fire.is_none() => tags.push((locale.get("target.station.empty").to_owned(), MUTED)),
        None => {}
    }
    tags
}

#[derive(Component)]
struct ReadoutStrip;
#[derive(Component)]
struct ReadoutPlate;
/// The picture beside the words: an item's, or a creature's portrait.
#[derive(Component)]
struct ReadoutItem;
#[derive(Component)]
struct ReadoutPortrait;
#[derive(Component)]
struct ReadoutName;
#[derive(Component)]
struct ReadoutLevel;
#[derive(Component)]
struct ReadoutBar;
#[derive(Component)]
struct ReadoutFill;
#[derive(Component)]
struct ReadoutTags;
#[derive(Component)]
struct ReadoutTag(usize);
#[derive(Component)]
struct ReadoutDot(usize);

fn spawn(mut commands: Commands, font: Res<UiFont>) {
    let font = &font.0;
    let strip = Node { position_type: PositionType::Absolute, left: Val::Px(space::GAP), top: Val::Px(space::GAP), ..default() };
    let plate = Node { align_items: AlignItems::Center, column_gap: Val::Px(space::GAP), padding: UiRect::axes(Val::Px(space::GAP), Val::Px(space::INNER)), ..default() };
    let words = Node { flex_direction: FlexDirection::Column, align_items: AlignItems::Start, row_gap: Val::Px(space::HAIR), ..default() };
    let line = Node { column_gap: Val::Px(space::INNER), ..default() };
    let bar = Node { align_self: AlignSelf::Stretch, min_width: Val::Px(40.0 * PX), height: Val::Px(4.0 * PX), padding: UiRect::all(Val::Px(PX)), ..default() };
    commands.spawn((strip, ReadoutStrip, GlobalZIndex(1))).with_children(|strip| {
        strip.spawn((plate, Piece::Tooltip.image(), ReadoutPlate, Visibility::Hidden)).with_children(|plate| {
            let side = Val::Px(16.0 * PX);
            plate.spawn((Node { width: side, height: side, flex_shrink: 0.0, display: Display::None, ..default() }, ImageNode::default(), ReadoutItem));
            let (portrait, mut frame, image) = Portrait { creature: voxmar_engine::creature::CreatureId(0), known: true, large: false }.framed();
            frame.display = Display::None;
            plate.spawn((portrait, frame, image, ReadoutPortrait));
            plate.spawn(words).with_children(|plate| {
            plate.spawn(line).with_children(|line| {
                line.spawn((shadowed(font, "", BODY, TEXT), ReadoutName));
                line.spawn((shadowed(font, "", BODY, GOLD), ReadoutLevel));
            });
            let tags = Node { column_gap: Val::Px(space::INNER), display: Display::None, ..default() };
            plate.spawn((tags, ReadoutTags)).with_children(|tags| {
                for i in 0..TAGS {
                    // A dot before every tag but the first.
                    if i > 0 {
                        tags.spawn((text(font, "·", BODY, MUTED), ReadoutDot(i)));
                    }
                    tags.spawn((shadowed(font, "", BODY, SOFT), ReadoutTag(i)));
                }
            });
            plate.spawn((bar, Piece::Well.image(), ReadoutBar)).with_child((
                Node { width: Val::Percent(100.0), height: Val::Percent(100.0), ..default() },
                Piece::BarHealth.image(),
                ReadoutFill,
            ));
            });
        });
    });
}

/// A creature's level colour against ours: gold when even, greener the weaker it is and
/// redder the stronger, as RuneScape colours its levels.
pub fn level_colour(theirs: u8, ours: Option<u8>) -> Color {
    let Some(ours) = ours else { return GOLD };
    let difference = theirs as f32 - ours as f32;
    let towards = if difference > 0.0 { ERROR } else { EASY };
    GOLD.mix(&towards, (difference.abs() / SPREAD).min(1.0))
}

/// What the crosshair rests on.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Subject {
    Block(BlockId),
    Item(ItemStack),
    Creature(u32),
    Player(PlayerId),
}

/// The nearest of what lies along the look, each with its distance from the eye.
fn nearest(seen: impl IntoIterator<Item = (f32, Subject)>) -> Option<Subject> {
    seen.into_iter().min_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, subject)| subject)
}

/// Everything the crosshair can rest on.
#[derive(SystemParam)]
struct Sight<'w> {
    world: Res<'w, ClientWorld>,
    player: Res<'w, LocalPlayer>,
    target: Res<'w, Target>,
    launch: Res<'w, Launch>,
    style: Res<'w, LookStyle>,
    creatures: Res<'w, Creatures>,
    drops: Res<'w, Drops>,
    players: Res<'w, RemotePlayers>,
    figures: Res<'w, crate::figures::Figures>,
    fighting: Res<'w, crate::fight::Fighting>,
    wardrobe: Res<'w, crate::people::Wardrobe>,
    boss: Res<'w, super::boss::BossFight>,
}

/// Seconds after a blow between one of the folk and the player that they are still at odds.
const AT_ODDS: f32 = 12.0;

/// Whether creature `id` is one of the folk (a settlement's, or a peaceful one of the road),
/// with no quarrel with the player: they have a calling, not a level to be measured against.
/// One that has struck at the player lately, or that fights back (a guard) and was struck by
/// them, is a fight like any other.
pub fn at_peace(def: &CreatureDef, id: u32, creatures: &Creatures, fighting: &crate::fight::Fighting, time: &Time) -> bool {
    let struck = fighting.hurt.iter().any(|&(by, .., at)| by == id && time.elapsed_secs_f64() - at < f64::from(AT_ODDS));
    let fights_back = def.attack.is_some() && creatures.fighting(time.elapsed_secs(), AT_ODDS) == Some(id);
    def.kind == Kind::Villager && !struck && !fights_back
}

impl Sight<'_> {
    /// What is nearest along the look: the block within reach, a dropped item, a creature or
    /// a player within their distances, unless a wall (any block, however far) is nearer.
    fn subject(&self) -> Option<Subject> {
        let (eye, look) = (self.player.eye(), self.player.look_direction().normalize_or_zero());
        let style = &self.style;
        let block = self.target.block_hit.and_then(|hit| Some((hit.distance, Subject::Block(self.world.block(hit.block)?))));
        let things = [
            self.creatures.looked_at(&self.launch, eye, look, style.creature).map(|(id, d)| (d, Subject::Creature(id))),
            self.players.looked_at(eye, look, style.player, |id| self.figures.drawn_at(id)).map(|(id, d)| (d, Subject::Player(id))),
            self.drops.looked_at(eye, look, style.item, style.item_box).map(|(stack, d)| (d, Subject::Item(stack))),
        ];
        // Beyond reach no block is targeted, but a wall still hides what is behind it.
        let wall = || {
            raycast(eye, look, style.farthest(), |p| self.world.block(p).is_some_and(|b| shows_breaking(self.world.registry.info(b)))).map_or(f32::MAX, |hit| hit.distance)
        };
        let mut seen: Vec<(f32, Subject)> = block.into_iter().collect();
        if things.iter().flatten().next().is_some() {
            let wall = wall();
            seen.extend(things.into_iter().flatten().filter(|&(d, _)| d < wall));
        }
        nearest(seen)
    }
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn show(
    time: Res<Time>,
    locale: Res<Locale>,
    ui: Res<UiState>,
    sight: Sight,
    seen: Res<StationSeen>,
    mut readout: ResMut<Readout>,
    mut plate: Query<&mut Visibility, (With<ReadoutPlate>, Without<ReadoutBar>)>,
    mut bar: Query<&mut Visibility, (With<ReadoutBar>, Without<ReadoutPlate>)>,
    mut fill: Query<&mut Node, With<ReadoutFill>>,
    mut name: Query<(&mut Text, &mut TextColor), (With<ReadoutName>, Without<ReadoutLevel>, Without<ReadoutTag>)>,
    mut level: Query<(&mut Text, &mut TextColor), (With<ReadoutLevel>, Without<ReadoutName>, Without<ReadoutTag>)>,
    mut tag_row: Query<&mut Node, (With<ReadoutTags>, Without<ReadoutFill>)>,
    mut tag_texts: Query<(&ReadoutTag, &mut Text, &mut TextColor, &mut Visibility), (Without<ReadoutName>, Without<ReadoutLevel>, Without<ReadoutPlate>, Without<ReadoutBar>)>,
    mut dots: Query<(&ReadoutDot, &mut Visibility), (Without<ReadoutTag>, Without<ReadoutPlate>, Without<ReadoutBar>)>,
    (images, mut item, mut portrait): (
        Res<crate::hud::HudImages>,
        Query<(&mut Node, &mut ImageNode), (With<ReadoutItem>, Without<ReadoutFill>, Without<ReadoutTags>)>,
        Query<(&mut Node, &mut Portrait), (With<ReadoutPortrait>, Without<ReadoutItem>, Without<ReadoutFill>, Without<ReadoutTags>)>,
    ),
) {
    let screen_open = ui.inventory_open || ui.character_open || ui.journal_open || ui.quests_open || ui.menu_open;
    let (launch, player, creatures, players) = (&sight.launch, &sight.player, &sight.creatures, &sight.players);
    let subject = if screen_open || player.dead {
        None
    } else {
        // Ground or sky looked at while fighting keeps the creature fought in view, with its health.
        match sight.subject() {
            seen @ (None | Some(Subject::Block(_))) => creatures.fighting(time.elapsed_secs(), FIGHTING).map(Subject::Creature).or(seen),
            seen => seen,
        }
        // A boss under its bar is told of there.
        .filter(|seen| !matches!(seen, Subject::Creature(id) if sight.boss.tells(*id)))
    };
    let next = match subject {
        Some(Subject::Creature(id)) => creatures.sighting(id).map(|seen| {
            let def = &launch.content.creatures.get(seen.species).def;
            let ours = player.skills_known.then(|| launch.content.skills.combat_level(&player.skills));
            if at_peace(def, id, creatures, &sight.fighting, &time) {
                // Their calling, and whose people they are.
                let people = sight.wardrobe.people.folk_of(seen.folk).map(|folk| Words::Name(vec![("en".into(), folk.title.0.clone()), ("ja".into(), folk.title.1.clone())]));
                let tags = people.map(|words| (locale.render(&words, &launch.content.blocks), SOFT)).into_iter().collect();
                return Readout { creature: Some(id), name: locale.creature(def), name_colour: TEXT, tags, picture: Some(Picture::Creature(seen.species)), ..Readout::default() };
            }
            Readout {
                creature: Some(id),
                name: locale.creature(def),
                name_colour: TEXT,
                level: locale.format("character.level", &[("level", &def.level)]),
                colour: level_colour(def.level, ours),
                health: seen.struck.then(|| seen.health as f32 / def.health.max(1) as f32),
                tags: tags(&locale, players, &seen),
                picture: Some(Picture::Creature(seen.species)),
            }
        }),
        Some(Subject::Block(block)) => {
            let def = sight.world.registry.def(block);
            let tags = match sight.target.block_hit {
                Some(hit) if says_more(launch, block) => {
                    let ready = launch.content.stations.of(block).is_some_and(|(_, phase)| phase == voxmar_engine::station::Phase::Ready);
                    let name = |item: BlockId| locale.block(sight.world.registry.def(item));
                    station_tags(&locale, name, hit.block, ready, charring(launch, block), &seen, time.elapsed_secs_f64())
                }
                _ => wants(&locale, &launch.content, player, block),
            };
            Some(Readout { name: locale.block(def), name_colour: rarity_color(def.rarity), tags, picture: Some(Picture::Item(block)), ..Readout::default() })
        }
        Some(Subject::Item(stack)) => {
            let def = sight.world.registry.def(stack.item);
            let count = if stack.count > 1 { locale.format("target.count", &[("count", &stack.count)]) } else { String::new() };
            Some(Readout { name: locale.block(def), name_colour: rarity_color(def.rarity), level: count, colour: SOFT, picture: Some(Picture::Item(stack.item)), ..Readout::default() })
        }
        Some(Subject::Player(id)) => players.name(id).map(|who| Readout { name: who.to_owned(), name_colour: ACCENT, ..Readout::default() }),
        None => None,
    }
    .unwrap_or_default();
    if *readout == next {
        return;
    }
    let shown = |node: &mut Node, shown: bool| {
        let display = if shown { Display::Flex } else { Display::None };
        if node.display != display {
            node.display = display;
        }
    };
    if let Ok((mut node, mut image)) = item.single_mut() {
        shown(&mut node, matches!(next.picture, Some(Picture::Item(_))));
        if let Some(Picture::Item(item)) = next.picture {
            image.image = images.icons.get(item.0 as usize).cloned().unwrap_or_default();
        }
    }
    if let Ok((mut node, mut portrait)) = portrait.single_mut() {
        shown(&mut node, matches!(next.picture, Some(Picture::Creature(_))));
        if let Some(Picture::Creature(creature)) = next.picture {
            portrait.set_if_neq(Portrait { creature, ..*portrait });
        }
    }
    if let Ok(mut visibility) = plate.single_mut() {
        visibility.set_if_neq(if next.name.is_empty() { Visibility::Hidden } else { Visibility::Inherited });
    }
    if let Ok(mut visibility) = bar.single_mut() {
        visibility.set_if_neq(if next.health.is_some() { Visibility::Inherited } else { Visibility::Hidden });
    }
    if let Some(share) = next.health
        && let Ok(mut node) = fill.single_mut()
    {
        node.width = Val::Percent(share.clamp(0.0, 1.0) * 100.0);
    }
    if let Ok((mut text, mut color)) = name.single_mut() {
        if text.0 != next.name {
            text.0.clone_from(&next.name);
        }
        color.set_if_neq(TextColor(next.name_colour));
    }
    if let Ok((mut text, mut color)) = level.single_mut() {
        if text.0 != next.level {
            text.0.clone_from(&next.level);
        }
        color.set_if_neq(TextColor(next.colour));
    }
    if let Ok(mut row) = tag_row.single_mut() {
        let display = if next.tags.is_empty() { Display::None } else { Display::Flex };
        if row.display != display {
            row.display = display;
        }
    }
    for (ReadoutDot(i), mut visibility) in &mut dots {
        visibility.set_if_neq(if *i < next.tags.len() { Visibility::Inherited } else { Visibility::Hidden });
    }
    for (ReadoutTag(i), mut text, mut color, mut visibility) in &mut tag_texts {
        match next.tags.get(*i) {
            Some((words, colour)) => {
                if text.0 != *words {
                    text.0.clone_from(words);
                }
                color.set_if_neq(TextColor(*colour));
                visibility.set_if_neq(Visibility::Inherited);
            }
            None => {
                visibility.set_if_neq(Visibility::Hidden);
            }
        }
    }
    *readout = next;
}

/// What breaking `block` wants that the player lacks, in red under its name before they try,
/// in the words its refusal would say (`refusals.ron`): the tool, if what is in hand is not
/// one good enough ("Needs a Stone Pickaxe or better" on coal held with flint), and the level,
/// once the server has said the player's skills, counting what their effects boost it by as
/// the break does (`level::check_level`). Nothing when they have both.
fn wants(locale: &Locale, content: &voxmar_engine::content::Content, player: &LocalPlayer, block: BlockId) -> Vec<(String, Color)> {
    use voxmar_engine::action::Requirement;
    let Some(rule) = content.tools.rule(block) else { return Vec::new() };
    let held = player.inventory.get(player.selected).map(|s| s.item);
    let mut lines = Vec::new();
    if !content.tools.good_enough(held, block)
        && let (Some(key), Some(tool)) = (content.refusals.says(Requirement::ToolGood), rule.tool.and_then(|kind| content.least_tool(kind, rule.tier)))
    {
        lines.push((locale.format(key, &[("tool", &locale.block(content.blocks.def(tool)))]), ERROR));
    }
    if let (true, Some(skill), Some(key)) = (player.skills_known, rule.skill, content.refusals.says(Requirement::BlockLevel))
        && voxmar_engine::level::check_level(&content.skills, &content.effects, &player.skills, &player.vitals.effects, skill) < rule.level
    {
        lines.push((locale.format(key, &[("skill", &locale.skill(content.skills.get(skill))), ("level", &rule.level)]), ERROR));
    }
    lines
}

/// The quiet line under a creature's name: kept (and by whom, when not by us), young, and
/// ready to breed.
fn tags(locale: &Locale, players: &RemotePlayers, seen: &Sighting) -> Vec<(String, Color)> {
    let mut tags = Vec::new();
    match seen.keeper {
        Some(Keeper::Other(owner)) => match players.name(owner) {
            Some(name) => tags.push((locale.format("target.kept_by", &[("owner", &name)]), SOFT)),
            None => tags.push((locale.get("target.kept").to_owned(), SOFT)),
        },
        Some(Keeper::Us | Keeper::Away) => tags.push((locale.get("target.kept").to_owned(), SOFT)),
        None => {}
    }
    if seen.young {
        tags.push((locale.get("target.young").to_owned(), SOFT));
    }
    if seen.ready {
        tags.push((locale.get("target.ready").to_owned(), ACCENT));
    }
    tags
}

/// Keeps the label below the debug overlay while that is open, in the same corner.
fn place(
    debug: Query<(&Visibility, &ComputedNode), With<DebugPlate>>,
    mut strip: Query<&mut Node, With<ReadoutStrip>>,
) {
    let Ok(mut node) = strip.single_mut() else { return };
    let below = debug.single().ok().filter(|(visibility, _)| **visibility != Visibility::Hidden).map_or(0.0, |(_, computed)| computed.size().y * computed.inverse_scale_factor() + space::GAP);
    let top = Val::Px(space::GAP + below);
    if node.top != top {
        node.top = top;
    }
}

fn hide(mut readout: ResMut<Readout>, mut plate: Query<&mut Visibility, With<ReadoutPlate>>) {
    *readout = Readout::default();
    if let Ok(mut visibility) = plate.single_mut() {
        *visibility = Visibility::Hidden;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Folk are at peace until one strikes the player, and again a while after; a wolf is
    /// never.
    #[test]
    fn folk_have_no_level_until_they_fight_the_player() {
        let content = voxmar_server::load_content(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets")).unwrap();
        let def = |name: &str| &content.creatures.get(content.creatures.id(name).unwrap_or_else(|| panic!("no {name}"))).def;
        let creatures = Creatures::default();
        let mut fighting = crate::fight::Fighting::default();
        let mut time = Time::default();
        time.advance_by(std::time::Duration::from_secs(100));
        for name in ["base:baker", "base:guard", "base:pedlar"] {
            assert!(at_peace(def(name), 7, &creatures, &fighting, &time), "{name}");
        }
        assert!(!at_peace(def("base:wolf"), 7, &creatures, &fighting, &time));
        fighting.hurt.push((7, 2, voxmar_engine::combat::Defended::Hit, 99.0));
        assert!(!at_peace(def("base:guard"), 7, &creatures, &fighting, &time), "it struck the player");
        assert!(at_peace(def("base:guard"), 8, &creatures, &fighting, &time), "another did not");
        time.advance_by(std::time::Duration::from_secs(60));
        assert!(at_peace(def("base:guard"), 7, &creatures, &fighting, &time), "it is over");
    }

    #[test]
    fn kept_young_and_ready_animals_say_so() {
        let content = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/content");
        let locale = Locale::load(&content, "en");
        let players = RemotePlayers::default();
        let seen = |keeper, young, ready| Sighting { species: voxmar_engine::creature::CreatureId(0), health: 3, struck: false, keeper, young, ready, folk: 0 };
        let words = |seen: Sighting| tags(&locale, &players, &seen).into_iter().map(|(words, _)| words).collect::<Vec<_>>();
        assert!(words(seen(None, false, false)).is_empty());
        assert_eq!(words(seen(Some(Keeper::Us), true, true)), ["Kept", "Young", "Ready to breed"]);
        // Someone else's, with them away: still kept, without a name to give.
        assert_eq!(words(seen(Some(Keeper::Other(7)), false, false)), ["Kept"]);
    }

    #[test]
    fn a_station_says_what_it_holds_and_counts_down_between_answers() {
        let content = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/content");
        let locale = Locale::load(&content, "en");
        let name = |item: BlockId| if item == BlockId(1) { "Raw Beef".to_owned() } else { "Jerky".to_owned() };
        let at = IVec3::new(4, 60, -2);
        let mut seen = StationSeen::default();
        let words = |seen: &StationSeen, at: IVec3, ready: bool, now: f64| station_tags(&locale, name, at, ready, false, seen, now).into_iter().map(|(words, _)| words).collect::<Vec<_>>();
        assert!(words(&seen, at, false, 0.0).is_empty(), "nothing until the server says");
        let load = StationLoad { item: BlockId(1), count: 6, output: BlockId(2), makes: 6, seconds: 360 };
        seen.tell(at, Some(load), None, 10.0);
        assert_eq!(words(&seen, at, false, 10.0), ["6 Raw Beef", "6 Jerky in about 6 min"]);
        assert_eq!(words(&seen, at, false, 340.0), ["6 Raw Beef", "6 Jerky in 30 s"], "counted down on the client");
        assert_eq!(words(&seen, at, false, 400.0), ["6 Raw Beef", "6 Jerky ready"]);
        assert_eq!(words(&seen, at, true, 11.0), ["6 Raw Beef", "6 Jerky ready"], "the block says done");
        assert!(words(&seen, at + IVec3::X, false, 10.0).is_empty(), "another block's answer is not this one's");
        seen.tell(at, None, None, 20.0);
        assert_eq!(words(&seen, at, false, 20.0), ["Empty"]);
        seen.tell(at, None, Some(150), 20.0);
        assert_eq!(words(&seen, at, false, 20.0), ["Burning, about 3 min left"]);
        assert_eq!(words(&seen, at, false, 200.0), ["Cold"]);
        // A clamp looked at: the wood it chars and what it will make, counted down.
        seen.tell(at, Some(StationLoad { item: BlockId(1), count: 9, output: BlockId(2), makes: 36, seconds: 90 }), None, 30.0);
        let charring = station_tags(&locale, name, at, false, true, &seen, 30.0).into_iter().map(|(words, _)| words).collect::<Vec<_>>();
        assert_eq!(charring, ["Charring 9 Raw Beef", "36 Jerky in about 2 min"]);
    }

    /// Coal looked at with a flint pickaxe in hand says, in red, the stone pickaxe it wants;
    /// copper ore, the Mining level too, once the skills are known; with a stone pickaxe and
    /// the level, or at stone, nothing.
    #[test]
    fn a_block_says_the_tool_and_level_it_wants_before_a_try() {
        let assets = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
        let content = voxmar_server::load_content(&assets).unwrap();
        let id = |n: &str| content.blocks.id(n).unwrap();
        for code in ["en", "ja"] {
            let locale = Locale::load(&assets.join("content"), code);
            let mut player = LocalPlayer::default();
            player.inventory.slots[0] = Some(ItemStack::new(id("base:flint_pickaxe"), 1));
            let tool = |name: &str| (locale.format("tools.needs", &[("tool", &locale.block(content.blocks.def(id(name))))]), ERROR);
            assert_eq!(wants(&locale, &content, &player, id("base:coal_ore")), [tool("base:stone_pickaxe")], "{code}");
            assert_eq!(wants(&locale, &content, &player, id("base:stone")), [], "{code}");
            assert_eq!(wants(&locale, &content, &player, id("base:copper_ore")), [tool("base:stone_pickaxe")], "{code}: skills not yet known");
            player.skills_known = true;
            let mining = content.skills.id("core:mining").unwrap();
            let level = (locale.format("skills.needs", &[("skill", &locale.skill(content.skills.get(mining))), ("level", &5)]), ERROR);
            assert_eq!(wants(&locale, &content, &player, id("base:copper_ore")), [tool("base:stone_pickaxe"), level.clone()], "{code}");
            player.inventory.slots[0] = Some(ItemStack::new(id("base:stone_pickaxe"), 1));
            assert_eq!(wants(&locale, &content, &player, id("base:copper_ore")), [level], "{code}");
            player.skills.grant(mining, content.skills.xp_for(5));
            assert_eq!(wants(&locale, &content, &player, id("base:copper_ore")), [], "{code}");
        }
    }

    /// An effect that boosts Mining counts as the break counts it: four levels short of
    /// copper's 5 with a boost of four, nothing is wanted; with a boost of three, still the level.
    #[test]
    fn a_boosted_level_wants_nothing_the_break_would_allow() {
        let assets = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
        let mut content = voxmar_server::load_content(&assets).unwrap();
        let source = r#"(effects: [(name: "keen", kind: Buff, title: "Keen", description: "Keen.", boosts: [("mining", 4)]), (name: "dull", kind: Buff, title: "Dull", description: "Dull.", boosts: [("mining", 3)])])"#;
        content.effects = std::sync::Arc::new(voxmar_engine::effect::EffectRegistry::new(vec![voxmar_engine::effect::EffectRegistry::read("core", source).unwrap()]).unwrap());
        let locale = Locale::load(&assets.join("content"), "en");
        let mut player = LocalPlayer { skills_known: true, ..LocalPlayer::default() };
        player.inventory.slots[0] = Some(ItemStack::new(content.blocks.id("base:stone_pickaxe").unwrap(), 1));
        let copper = content.blocks.id("base:copper_ore").unwrap();
        let mining = content.skills.id("core:mining").unwrap();
        assert_eq!(content.skills.level(player.skills.xp(mining)), 1);
        let with = |player: &mut LocalPlayer, name: &str| player.vitals.effects = vec![voxmar_engine::effect::ActiveEffect { effect: content.effects.id(&format!("core:{name}")).unwrap(), seconds_left: None }];
        with(&mut player, "dull");
        assert_eq!(wants(&locale, &content, &player, copper).len(), 1, "boosted to 4, still short");
        with(&mut player, "keen");
        assert_eq!(wants(&locale, &content, &player, copper), [], "boosted to 5");
    }

    #[test]
    fn the_nearest_thing_is_named() {
        let item = ItemStack::new(BlockId(3), 4);
        assert_eq!(nearest([]), None);
        assert_eq!(nearest([(4.0, Subject::Block(BlockId(1)))]), Some(Subject::Block(BlockId(1))));
        // A dropped item before the ground it lies on, a creature beyond reach before nothing.
        assert_eq!(nearest([(3.2, Subject::Block(BlockId(1))), (2.9, Subject::Item(item))]), Some(Subject::Item(item)));
        assert_eq!(nearest([(3.0, Subject::Block(BlockId(1))), (12.5, Subject::Creature(7))]), Some(Subject::Block(BlockId(1))));
        assert_eq!(nearest([(12.5, Subject::Creature(7)), (20.0, Subject::Player(2))]), Some(Subject::Creature(7)));
    }

    fn file(package: &str, source: &str) -> ContentFile {
        ContentFile { package: package.to_owned(), name: LookStyle::FILE.to_owned(), source: source.to_owned() }
    }

    #[test]
    fn the_shipped_distances_load_and_a_mod_changes_only_what_it_gives() {
        let core = std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/content/core").join(LookStyle::FILE)).unwrap();
        let shipped = LookStyle::load(&[file("core", &core)]).unwrap();
        assert!(shipped.creature > 5.0, "creatures are named from further than a block can be mined");
        let modded = LookStyle::load(&[file("core", &core), file("mod", "(item: 3.0)")]).unwrap();
        assert_eq!((modded.item, modded.creature, modded.item_box), (3.0, shipped.creature, shipped.item_box));
        assert!(LookStyle::load(&[]).is_err_and(|e| e.contains("gives creature")), "some package must give each");
        assert!(LookStyle::load(&[file("core", &core), file("mod", "(player: 0.0)")]).is_err_and(|e| e.contains("player")));
        assert!(LookStyle::load(&[file("core", &core), file("mod", "(creature: 1.0, typo: 2.0)")]).is_err());
    }

    #[test]
    fn a_stack_is_counted_in_both_languages() {
        let content = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/content");
        for language in ["en", "ja"] {
            let locale = Locale::load(&content, language);
            assert_eq!(locale.format("target.count", &[("count", &12)]), "×12", "{language}");
        }
    }

    #[test]
    fn levels_redden_above_ours_and_green_below() {
        assert_eq!(level_colour(12, Some(12)), GOLD);
        assert_eq!(level_colour(40, Some(3)), ERROR);
        assert_eq!(level_colour(1, Some(30)), EASY);
        assert_eq!(level_colour(5, None), GOLD);
        let (between, gold) = (level_colour(8, Some(3)).to_srgba(), GOLD.to_srgba());
        assert!(between.green < gold.green && between.green > ERROR.to_srgba().green, "five above ours is between: {between:?}");
    }
}
