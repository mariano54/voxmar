//! A boss, as the screen tells of it: its entrance, its name across the view the first time
//! it is seen or struck, between two dark bands that come and go in a few seconds; and its
//! bar at the top of the screen while the fight goes on, its name on a plate over its
//! health, a stone where the fight will change, and what a blow took bright until it drains.
//! Every other creature shows its health only while it is pointed at (`levels`).
//!
//! A mod's boss has all of it by `boss: true` in its RON; `boss.NS.NAME.title` in a language
//! file is the line under its name.

use bevy::prelude::*;
use bevy::ui::UiTransform;
use rustc_hash::FxHashSet;
use voxmar_engine::creature::CreatureDef;
use voxmar_engine::physics::raycast;

use crate::creatures::Creatures;
use crate::lang::{Locale, TightLine};
use crate::menu::Screen;
use crate::player::{LocalPlayer, UiState};
use crate::session::Launch;
use crate::settings::Settings;
use crate::ui::motion::{Arrive, Bounce, ease_out, moved};
use crate::ui::skin::{PX, Piece, font_size};
use crate::ui::widgets::{BODY, GOLD, LARGE, Meter, SOFT, UiFont, set_meter, shadowed, spawn_fill};
use crate::world::ClientWorld;

/// Seconds after the last blow either way that the bar stays, and how far off the boss may
/// be: long enough to circle it, short enough that running away ends it.
const LINGERS: f32 = 12.0;
const WITHIN: f32 = 40.0;
/// How near a boss is announced from, once it is in plain sight.
const SEEN_WITHIN: f32 = 24.0;
/// How long its entrance lasts, and how much of that it takes to come and to go.
const ENTRANCE: f32 = 3.4;
const COMES: f32 = 0.35;
const GOES: f32 = 0.6;
/// How tall each dark band of the entrance is, a share of the view.
const BAND: f32 = 9.0;

const TOP: f32 = 24.0 * PX;
const WIDTH: f32 = 280.0 * PX;
const PLATE: f32 = 19.0 * PX;
/// The frame's art: how far down it stands under the plate, and where the bar lies in it.
const FRAME_AT: f32 = 14.0 * PX;
const FRAME: f32 = 23.0 * PX;
const INSET: Vec2 = Vec2::new(23.0 * PX, 8.0 * PX);
const HEIGHT: f32 = FRAME_AT + FRAME;
/// Where the bar ends, which what is announced under it keeps clear of.
pub const FOOT: f32 = TOP + HEIGHT + 4.0 * PX;
/// Seconds the bar shudders at a blow, and is lit as the fight changes.
const SHUDDER: f32 = 0.18;
const CHANGE: f32 = 0.9;

pub struct BossPlugin;

impl Plugin for BossPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<BossFight>()
            .add_systems(PostStartup, spawn)
            .add_systems(Update, (watch, show, enter).chain().run_if(in_state(Screen::InGame)))
            .add_systems(OnExit(Screen::InGame), |mut fight: ResMut<BossFight>, mut shown: Query<&mut Visibility, Or<(With<BossBar>, With<Entrance>)>>| {
                *fight = BossFight::default();
                shown.iter_mut().for_each(|mut v| *v = Visibility::Hidden);
            });
    }
}

/// The boss near, and how far the telling of it has come.
#[derive(Resource, Default)]
pub struct BossFight {
    /// The one fought, while its bar should show.
    fought: Option<u32>,
    /// The one announced, and since when.
    entering: Option<(u32, f32)>,
    /// Those announced already this visit.
    met: FxHashSet<u32>,
}

impl BossFight {
    /// Whether a boss is being announced or fought.
    pub fn on(&self) -> bool {
        self.fought.is_some() || self.entering.is_some()
    }

    /// Whether creature `id` has its name across the view or its bar over it, so nothing
    /// else need say who it is and how it fares.
    pub fn tells(&self, id: u32) -> bool {
        self.fought == Some(id) || self.entering.is_some_and(|(entering, _)| entering == id)
    }
}

#[derive(Component)]
pub struct BossBar;
/// What shudders at a blow: the bar and its plate.
#[derive(Component)]
struct BossFrame;
#[derive(Component)]
struct BossName;
#[derive(Component)]
struct BossHealth;
/// Where the stones stand on the bar.
#[derive(Component)]
struct Stones;
/// The stone where health falls to this share.
#[derive(Component)]
struct Stone(f32);
/// The entrance, a band of it (its top or its foot), and its words.
#[derive(Component)]
struct Entrance;
#[derive(Component)]
struct Band {
    top: bool,
}
#[derive(Component)]
struct Announced;
#[derive(Component)]
struct EntranceName;
#[derive(Component)]
struct EntranceLine;
/// The rules either side of the line under its name, drawn out from the middle.
#[derive(Component)]
struct Rule;

fn spawn(mut commands: Commands, font: Res<UiFont>) {
    let font = &font.0;
    let over = |left: f32, top: f32| Node { position_type: PositionType::Absolute, left: Val::Px(left), top: Val::Px(top), ..default() };
    let row = Node { position_type: PositionType::Absolute, top: Val::Px(TOP), width: Val::Percent(100.0), justify_content: JustifyContent::Center, ..default() };
    commands.spawn((row, BossBar, Visibility::Hidden, GlobalZIndex(0))).with_children(|row| {
        row.spawn((BossFrame, Node { width: Val::Px(WIDTH), height: Val::Px(HEIGHT), ..default() }, UiTransform::default())).with_children(|bar| {
            let inside = Node { width: Val::Px(WIDTH - 2.0 * INSET.x), height: Val::Px(7.0 * PX), ..over(INSET.x, FRAME_AT + INSET.y) };
            let frame = Node { width: Val::Px(WIDTH), height: Val::Px(FRAME), ..over(0.0, FRAME_AT) };
            bar.spawn((frame, Piece::BossFrame.image()));
            let mut track = bar.spawn((inside.clone(), BossHealth));
            let mut meter = None;
            track.with_children(|track| meter = Some(spawn_fill(track, Piece::BarBoss)));
            track.insert(meter.expect("spawned above"));
            bar.spawn((inside, Stones));
            // The plate over the middle of the rail.
            bar.spawn(Node { width: Val::Percent(100.0), justify_content: JustifyContent::Center, ..over(0.0, 0.0) }).with_children(|middle| {
                let plate = Node { height: Val::Px(PLATE), min_width: Val::Px(96.0 * PX), padding: UiRect::axes(Val::Px(18.0 * PX), Val::ZERO), justify_content: JustifyContent::Center, align_items: AlignItems::Center, ..default() };
                middle.spawn((plate, Piece::Plate.image())).with_child((shadowed(font, "", LARGE, GOLD), TightLine, BossName));
            });
        });
    });

    let whole = Node { position_type: PositionType::Absolute, width: Val::Percent(100.0), height: Val::Percent(100.0), flex_direction: FlexDirection::Column, align_items: AlignItems::Center, ..default() };
    commands.spawn((whole, Entrance, Visibility::Hidden, GlobalZIndex(1))).with_children(|view| {
        for top in [true, false] {
            let (above, below) = if top { (Val::ZERO, Val::Auto) } else { (Val::Auto, Val::ZERO) };
            let band = Node { position_type: PositionType::Absolute, left: Val::ZERO, top: above, bottom: below, width: Val::Percent(100.0), height: Val::Percent(BAND), ..default() };
            view.spawn((band, Band { top }, UiTransform::default(), BackgroundColor(Color::srgb(0.012, 0.014, 0.03))));
        }
        let words = Node { margin: UiRect::top(Val::Percent(12.0)), flex_direction: FlexDirection::Column, align_items: AlignItems::Center, row_gap: Val::Px(2.0 * PX), padding: UiRect::axes(Val::Px(60.0 * PX), Val::Px(8.0 * PX)), ..default() };
        view.spawn((words, Announced, UiTransform::default(), BackgroundGradient::default())).with_children(|words| {
            words.spawn((shadowed(font, "", font_size(6), GOLD), TightLine, EntranceName));
            words.spawn(Node { align_items: AlignItems::Center, column_gap: Val::Px(6.0 * PX), ..default() }).with_children(|row| {
                let rule = || (Rule, Node { width: Val::Px(54.0 * PX), height: Val::Px(PX), ..default() }, UiTransform::default(), BackgroundColor(GOLD));
                row.spawn(rule());
                row.spawn((shadowed(font, "", BODY, SOFT), EntranceLine));
                row.spawn(rule());
            });
        });
    });
}

/// Finds the boss the player fights and the one they have just come upon.
fn watch(
    time: Res<Time>,
    ui: Res<UiState>,
    settings: Res<Settings>,
    player: Res<LocalPlayer>,
    launch: Res<Launch>,
    (creatures, fighting, world): (Res<Creatures>, Res<crate::fight::Fighting>, Res<ClientWorld>),
    mut struck_by: Local<Option<(u32, f64)>>,
    mut fight: ResMut<BossFight>,
) {
    let now = time.elapsed_secs();
    // The last creature struck, or else the last to strike; one falling is still it.
    if let Some(&(creature, .., at)) = fighting.hurt.last() {
        *struck_by = Some((creature, at));
    }
    let near = |id: u32, within: f32| creatures.body(id).filter(|(species, at, _)| launch.content.creatures.get(*species).def.boss && at.distance(player.position) < within);
    let lately = |id: &u32| near(*id, WITHIN).is_some();
    let fought = creatures
        .fighting(now, LINGERS)
        .filter(lately)
        .or(struck_by.filter(|(_, at)| time.elapsed_secs_f64() - at < f64::from(LINGERS)).map(|(id, _)| id).filter(lately))
        // Still at it, though no blow has landed for a while.
        .or(fight.fought.filter(|id| lately(id) && creatures.stirred(*id, now, LINGERS)))
        .filter(|_| !player.dead);
    if fight.fought != fought {
        fight.fought = fought;
    }
    if fight.entering.is_some_and(|(id, at)| now - at > ENTRANCE || player.dead || creatures.body(id).is_none()) {
        fight.entering = None;
    }
    if fight.entering.is_some() || player.dead || super::celebrate::covered(&ui, player.dead, settings.debug_overlay) {
        return;
    }
    let (eye, ahead) = (player.eye(), player.look_direction());
    let seen = || {
        creatures.living().filter(|(id, species, at)| !fight.met.contains(id) && launch.content.creatures.get(*species).def.boss && at.distance(eye) < SEEN_WITHIN).find_map(|(id, species, at)| {
            let to = at + Vec3::Y * launch.content.creatures.get(species).def.body.size.1 * 0.6 - eye;
            let hidden = raycast(eye, to.normalize_or_zero(), to.length(), |cell| world.block(cell).is_some_and(|b| world.registry.info(b).solid));
            (ahead.dot(to.normalize_or_zero()) > 0.75 && hidden.is_none()).then_some(id)
        })
    };
    if let Some(id) = fought.filter(|id| !fight.met.contains(id)).or_else(seen) {
        fight.met.insert(id);
        fight.entering = Some((id, now));
    }
}

/// The line under a boss's name, if a language file has one.
fn title_of(locale: &Locale, def: &CreatureDef) -> String {
    let (package, name) = def.name.split_once(':').unwrap_or(("base", &def.name));
    locale.get_or(&format!("boss.{package}.{name}.title"), "").to_owned()
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn show(
    mut commands: Commands,
    time: Res<Time>,
    (ui, settings, player, launch, locale): (Res<UiState>, Res<Settings>, Res<LocalPlayer>, Res<Launch>, Res<Locale>),
    (creatures, fight): (Res<Creatures>, Res<BossFight>),
    mut bar: Query<(Entity, &mut Visibility), With<BossBar>>,
    mut frame: Query<&mut UiTransform, With<BossFrame>>,
    mut name: Query<&mut Text, With<BossName>>,
    meter: Query<&Meter, With<BossHealth>>,
    stones: Query<Entity, With<Stones>>,
    mut stone: Query<(Entity, &Stone, &mut ImageNode)>,
    mut fills: Query<&mut ImageNode, Without<Stone>>,
    mut nodes: Query<&mut Node>,
    children: Query<&Children>,
    mut texts: Query<&mut Text, Without<BossName>>,
    // Whose bar it was last frame, at what health, when it was last struck and when its
    // fight last changed.
    mut was: Local<(Option<u32>, u16, f32, f32)>,
) {
    let Ok((entity, mut visibility)) = bar.single_mut() else { return };
    let now = time.elapsed_secs();
    // It comes in as its entrance goes.
    let told = fight.entering.is_none_or(|(_, at)| now - at > ENTRANCE - GOES);
    let boss = fight.fought.filter(|_| told && !super::celebrate::covered(&ui, player.dead, settings.debug_overlay)).and_then(|id| Some((id, creatures.sighting(id)?)));
    let Some((id, seen)) = boss else {
        visibility.set_if_neq(Visibility::Hidden);
        was.0 = None;
        return;
    };
    let def = &launch.content.creatures.get(seen.species).def;
    let share = |health: u16| health as f32 / def.health.max(1) as f32;
    if was.0 != Some(id) {
        *was = (Some(id), seen.health, f32::MIN, f32::MIN);
        if let Ok(mut text) = name.single_mut() {
            text.0 = locale.creature(def);
        }
        if let Ok(stones) = stones.single() {
            commands.entity(stones).despawn_children().with_children(|stones| {
                for phase in &def.phases {
                    let size = Piece::BossStone.size();
                    // By its middle, over the bar's.
                    let node = Node { position_type: PositionType::Absolute, left: Val::Percent(phase.below * 100.0), top: Val::Px((7.0 * PX - size.y) / 2.0), width: Val::Px(size.x), height: Val::Px(size.y), margin: UiRect::left(Val::Px(-size.x / 2.0)), ..default() };
                    let piece = if share(seen.health) <= phase.below { Piece::BossStoneSpent } else { Piece::BossStone };
                    stones.spawn((Stone(phase.below), node, piece.image()));
                }
            });
        }
    }
    if *visibility == Visibility::Hidden {
        *visibility = Visibility::Inherited;
        commands.entity(entity).insert(Arrive::slide(Vec2::new(0.0, -60.0)));
    }
    if seen.health < was.1 {
        was.2 = now;
        for (stone, Stone(below), mut image) in &mut stone {
            if share(seen.health) <= *below && share(was.1) > *below {
                was.3 = now;
                *image = Piece::BossStoneSpent.image();
                commands.entity(stone).insert(Bounce::by(1.2));
            }
        }
    }
    was.1 = seen.health;
    if let Ok(meter) = meter.single() {
        set_meter(meter, share(seen.health), "", &mut nodes, &children, &mut texts);
        // Lit as the fight changes.
        let lit = 1.0 + 1.6 * (1.0 - (now - was.3) / CHANGE).clamp(0.0, 1.0);
        let colour = Color::srgb(lit, lit, lit);
        if let Ok(mut fill) = fills.get_mut(meter.fill())
            && fill.color != colour
        {
            fill.color = colour;
        }
    }
    if let Ok(mut frame) = frame.single_mut() {
        let left = (1.0 - (now - was.2) / SHUDDER).clamp(0.0, 1.0);
        let by = if left == 0.0 || settings.reduce_motion { Vec2::ZERO } else { Vec2::new((now * 95.0).sin(), (now * 71.0).cos()) * 2.0 * PX * left };
        let wanted = moved(by.round(), 1.0);
        if *frame != wanted {
            *frame = wanted;
        }
    }
}

/// Plays the entrance.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn enter(
    time: Res<Time>,
    (ui, settings, player, launch, locale): (Res<UiState>, Res<Settings>, Res<LocalPlayer>, Res<Launch>, Res<Locale>),
    (creatures, fight): (Res<Creatures>, Res<BossFight>),
    mut view: Query<&mut Visibility, With<Entrance>>,
    mut bands: Query<(&Band, &mut UiTransform, &mut BackgroundColor), Without<Announced>>,
    mut words: Query<(&mut UiTransform, &mut BackgroundGradient), With<Announced>>,
    mut rules: Query<(&mut UiTransform, &mut BackgroundColor), (With<Rule>, Without<Announced>, Without<Band>)>,
    mut lines: Query<(&mut Text, &mut TextColor, &mut TextShadow, Has<EntranceName>), Or<(With<EntranceName>, With<EntranceLine>)>>,
    mut told: Local<Option<u32>>,
) {
    let Ok(mut visibility) = view.single_mut() else { return };
    let playing = fight.entering.filter(|_| !super::celebrate::covered(&ui, player.dead, settings.debug_overlay)).and_then(|(id, at)| Some((id, at, creatures.body(id)?.0)));
    let Some((id, at, species)) = playing else {
        visibility.set_if_neq(Visibility::Hidden);
        *told = None;
        return;
    };
    visibility.set_if_neq(Visibility::Inherited);
    let since = time.elapsed_secs() - at;
    let shown = ease_out(since / COMES).min(((ENTRANCE - since) / GOES).clamp(0.0, 1.0));
    if *told != Some(id) {
        *told = Some(id);
        let def = &launch.content.creatures.get(species).def;
        for (mut text, .., name) in &mut lines {
            text.0 = if name { locale.creature(def) } else { title_of(&locale, def) };
        }
    }
    let still = settings.reduce_motion;
    for (band, mut transform, mut colour) in &mut bands {
        let away = if still { 0.0 } else { (1.0 - shown) * if band.top { -100.0 } else { 100.0 } };
        *transform = UiTransform { translation: Val2::percent(0.0, away), ..UiTransform::IDENTITY };
        colour.0.set_alpha(0.86 * if still { shown } else { 1.0 });
    }
    if let Ok((mut transform, mut dusk)) = words.single_mut() {
        // It draws nearer all the while, slowly.
        *transform = moved(Vec2::ZERO, if still { 1.0 } else { 0.94 + 0.02 * since + 0.02 * shown });
        let night = Color::srgb(0.02, 0.02, 0.05);
        *dusk = BackgroundGradient::from(RadialGradient::new(
            UiPosition::CENTER,
            RadialGradientShape::Ellipse(Val::Percent(50.0), Val::Percent(56.0)),
            vec![ColorStop::percent(night.with_alpha(0.62 * shown), 0.0), ColorStop::percent(night.with_alpha(0.0), 100.0)],
        ));
    }
    let drawn = ease_out((since - 0.2) / 0.7);
    for (mut transform, mut colour) in &mut rules {
        transform.scale = Vec2::new(if still { 1.0 } else { drawn.max(0.001) }, 1.0);
        colour.0.set_alpha(0.8 * shown);
    }
    for (_, mut colour, mut shadow, name) in &mut lines {
        let alpha = if name { shown } else { shown.min(((since - 0.35) / 0.4).clamp(0.0, 1.0)) };
        colour.0.set_alpha(alpha);
        shadow.color.set_alpha(alpha);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every boss of the game has a line under its name in both languages.
    #[test]
    fn every_boss_has_a_title() {
        let assets = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
        let content = voxmar_server::load_content(&assets).unwrap();
        for code in ["en", "ja"] {
            let locale = Locale::load(&assets.join("content"), code);
            for (_, species) in content.creatures.iter().filter(|(_, species)| species.def.boss) {
                assert!(!title_of(&locale, &species.def).is_empty(), "{code}: no title for {}", species.def.name);
            }
        }
    }
}
