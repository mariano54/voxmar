//! The boss fought, across the top of the screen: its name over a long bar of its health,
//! from the first blow either way until it falls or is left behind. Every other creature
//! shows its health only while it is pointed at (`levels`).

use bevy::prelude::*;

use crate::creatures::Creatures;
use crate::lang::{Locale, TightLine};
use crate::menu::Screen;
use crate::player::{LocalPlayer, UiState};
use crate::session::Launch;
use crate::ui::motion::Arrive;
use crate::ui::skin::{PX, Piece};
use crate::ui::widgets::{LARGE, Meter, TEXT, UiFont, set_meter, shadowed, space, spawn_meter};

/// Seconds after the last blow either way that the bar stays, and how far off the boss may
/// be: long enough to circle it, short enough that running away ends it.
const LINGERS: f32 = 12.0;
const WITHIN: f32 = 40.0;
const WIDTH: f32 = 230.0 * PX;
const TOP: f32 = 26.0 * PX;
/// Where the bar ends, which what is announced under it keeps clear of.
pub const FOOT: f32 = TOP + 34.0 * PX;

pub struct BossPlugin;

impl Plugin for BossPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(PostStartup, spawn)
            .add_systems(Update, show.run_if(in_state(Screen::InGame)))
            .add_systems(OnExit(Screen::InGame), |mut bar: Query<&mut Visibility, With<BossBar>>| bar.iter_mut().for_each(|mut v| *v = Visibility::Hidden));
    }
}

#[derive(Component)]
pub struct BossBar;
#[derive(Component)]
struct BossName;
#[derive(Component)]
struct BossHealth;

fn spawn(mut commands: Commands, font: Res<UiFont>) {
    let font = &font.0;
    let row = Node { position_type: PositionType::Absolute, top: Val::Px(TOP), width: Val::Percent(100.0), justify_content: JustifyContent::Center, ..default() };
    commands.spawn((row, BossBar, Visibility::Hidden, GlobalZIndex(0))).with_children(|row| {
        let column = Node { width: Val::Px(WIDTH), flex_direction: FlexDirection::Column, align_items: AlignItems::Center, row_gap: Val::Px(space::HAIR), ..default() };
        row.spawn(column).with_children(|column| {
            column.spawn((shadowed(font, "", LARGE, TEXT), TightLine, BossName));
            spawn_meter(column, font, Piece::BarHealth, Val::Percent(100.0), BossHealth);
        });
    });
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn show(
    mut commands: Commands,
    time: Res<Time>,
    ui: Res<UiState>,
    player: Res<LocalPlayer>,
    launch: Res<Launch>,
    locale: Res<Locale>,
    (creatures, fighting): (Res<Creatures>, Res<crate::fight::Fighting>),
    mut struck_by: Local<Option<(u32, f64)>>,
    mut bar: Query<(Entity, &mut Visibility), With<BossBar>>,
    mut name: Query<&mut Text, With<BossName>>,
    meter: Query<&Meter, With<BossHealth>>,
    mut nodes: Query<&mut Node>,
    children: Query<&Children>,
    mut texts: Query<&mut Text, Without<BossName>>,
) {
    let Ok((entity, mut visibility)) = bar.single_mut() else { return };
    let covered = ui.menu_open || ui.inventory_open || ui.character_open || ui.journal_open || ui.quests_open || ui.recipes_open || player.dead;
    // The last creature struck, or else the last to strike.
    if let Some(&(creature, .., at)) = fighting.hurt.last() {
        *struck_by = Some((creature, at));
    }
    let struck = creatures.fighting(time.elapsed_secs(), LINGERS);
    let boss = struck.or(struck_by.filter(|(_, at)| time.elapsed_secs_f64() - at < LINGERS as f64).map(|(id, _)| id)).filter(|_| !covered).and_then(|id| {
        let (species, position, _) = creatures.body(id)?;
        let def = &launch.content.creatures.get(species).def;
        (def.boss && position.distance(player.position) < WITHIN).then_some((def, creatures.sighting(id)?.health))
    });
    let Some((def, health)) = boss else {
        visibility.set_if_neq(Visibility::Hidden);
        return;
    };
    if *visibility == Visibility::Hidden {
        *visibility = Visibility::Inherited;
        commands.entity(entity).insert(Arrive::slide(Vec2::new(0.0, -60.0)));
    }
    let called = locale.creature(def);
    if let Ok(mut text) = name.single_mut()
        && text.0 != called
    {
        text.0 = called;
    }
    if let Ok(meter) = meter.single() {
        set_meter(meter, health as f32 / def.health.max(1) as f32, "", &mut nodes, &children, &mut texts);
    }
}
