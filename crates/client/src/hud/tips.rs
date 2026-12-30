//! A one-line tip the first time the player meets a mechanic: opens the inventory, holds
//! seeds, faces an animal. Each tip comes once, on the moment the player first meets its
//! mechanic, and stays while that lasts (the inventory open, the seeds held), until the
//! player has had time to read it; then never again, remembered in the settings. Tips come
//! one at a time and not close together: one that would crowd another waits for the next
//! time its moment comes.

use bevy::prelude::*;

use crate::interact::Target;
use crate::lang::Locale;
use crate::menu::Screen;
use crate::player::{LocalPlayer, UiState};
use crate::session::Launch;
use crate::settings::Settings;
use crate::ui::skin::{PX, Piece};
use crate::ui::widgets::{GOLD, TEXT, UiFont, shadowed, space, text, BODY};

pub struct TipsPlugin;

impl Plugin for TipsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Tips>()
            .add_systems(PostStartup, spawn)
            .add_systems(Update, (notice, show_tip).chain().run_if(in_state(Screen::InGame)))
            .add_systems(OnExit(Screen::InGame), |mut tips: ResMut<Tips>| *tips = Tips::default());
    }
}

/// A tip stays at least this long, however soon its moment passes, and at most this long
/// while it lasts.
const LEAST: f32 = 6.0;
const MOST: f32 = 14.0;
/// Seconds after one tip goes before another may come.
const APART: f32 = 90.0;
/// Seconds into a game with no quest done before the book is pointed out: the tracker names its
/// key all along, so only to one who has not found their way.
const LOST: f32 = 150.0;
/// How wide a tip is in play, and under an open screen, where it lies low: as far as the
/// hotbar in the smallest window.
const WIDTH: f32 = 150.0 * PX;
const WIDE: f32 = 200.0 * PX;

/// How far down it stands in play, between the readout of what is pointed at and the chat.
const IN_PLAY: Val = Val::Px(76.0 * PX);

/// Every tip, by name: its words are `tip.<name>`.
pub const TIPS: [&str; 8] = ["quests", "fight", "inventory", "recipes", "seed", "food", "creature", "catalogue"];

/// The tip showing, since when and whether its moment still lasts; when the last went; and
/// each mechanic's moment as last seen, to tell when one begins.
#[derive(Resource, Default)]
pub struct Tips {
    pub showing: Option<(&'static str, f32)>,
    lasting: bool,
    gone_at: Option<f32>,
    met: Vec<(&'static str, bool)>,
    /// When the game began, as first looked at.
    began: Option<f32>,
}

impl Tips {
    /// Puts the showing tip away at once, as if its time were up long ago (for the gate).
    pub fn dismiss(&mut self) {
        self.showing = None;
        self.gone_at = None;
    }
}

/// A tip a screenshot shows and holds (`--tip`).
#[derive(Resource)]
pub struct HeldTip(pub String);

#[derive(Component)]
pub(super) struct TipPlate;
#[derive(Component)]
struct TipCorner;
#[derive(Component)]
struct TipWords;

fn spawn(mut commands: Commands, font: Res<UiFont>) {
    // Down the left side (`show_tip` places it): the player's hand and what it holds rest at
    // the right, the quests over them, and the hotbar in the middle.
    let corner = Node { position_type: PositionType::Absolute, left: Val::Px(space::SECTION), top: IN_PLAY, ..default() };
    let plate = Node {
        width: Val::Px(WIDTH),
        flex_direction: FlexDirection::Column,
        row_gap: Val::Px(space::HAIR),
        padding: UiRect::axes(Val::Px(space::GAP), Val::Px(space::INNER)),
        ..default()
    };
    commands.spawn((corner, GlobalZIndex(1), TipCorner)).with_children(|corner| {
        corner.spawn((plate, Piece::Tooltip.image(), TipPlate, Visibility::Hidden)).with_children(|plate| {
            plate.spawn((shadowed(&font.0, "", BODY, GOLD), crate::lang::Localized("tip.label")));
            plate.spawn((text(&font.0, "", BODY, TEXT), TipWords));
        });
    });
}

/// Each mechanic's moment now, and the tip for one that has just begun, if the player has
/// not seen it and no other is showing or has just gone.
#[allow(clippy::too_many_arguments)]
fn notice(
    time: Res<Time>,
    ui: Res<UiState>,
    player: Res<LocalPlayer>,
    launch: Res<Launch>,
    target: Res<Target>,
    hovered: Res<super::recipes::HoveredItem>,
    fighting: Res<crate::fight::Fighting>,
    creatures: Res<crate::creatures::Creatures>,
    mut settings: ResMut<Settings>,
    mut tips: ResMut<Tips>,
) {
    let content = &launch.content;
    let held = player.inventory.get(player.selected).map(|stack| stack.item);
    let began = *tips.began.get_or_insert(time.elapsed_secs());
    let lost = time.elapsed_secs() - began > LOST && !player.quests.is_empty() && player.quests.iter().all(|quest| !quest.done);
    let since = time.elapsed_secs_f64();
    let tameable = target.creature.and_then(|id| creatures.living().find(|(living, ..)| *living == id)).is_some_and(|(_, kind, _)| !content.creatures.get(kind).tame_food.is_empty());
    let met: [(&'static str, bool); 8] = [
        // Where the quests are. It lasts until the book opens.
        ("quests", lost && !ui.quests_open),
        // A creature's blow just came at them: how not to take the next.
        ("fight", fighting.hurt.iter().any(|&(.., at)| since - at < 4.0)),
        ("inventory", ui.inventory_open),
        ("recipes", ui.inventory_open && hovered.0.is_some()),
        ("seed", held.is_some_and(|item| content.crops.planted_by(item).is_some())),
        ("food", held.is_some_and(|item| content.blocks.def(item).tags.iter().any(|tag| tag == "edible"))),
        // One that can be tamed, and no fight on.
        ("creature", tameable && !fighting.hurt.iter().any(|&(.., at)| since - at < 20.0)),
        ("catalogue", ui.inventory_open && player.allow_flight),
    ];
    let now = time.elapsed_secs();
    // The showing tip's moment: does it still last?
    if let Some((name, _)) = tips.showing {
        tips.lasting = met.iter().any(|(m, on)| *m == name && *on);
    }
    let before = std::mem::replace(&mut tips.met, met.to_vec());
    let free = tips.showing.is_none() && tips.gone_at.is_none_or(|gone| now - gone > APART);
    if !free {
        return;
    }
    for (name, on) in met {
        debug_assert!(TIPS.contains(&name), "the tip {name} has no words listed");
        let began = on && !before.iter().any(|(m, was)| *m == name && *was);
        if began && !settings.tips_seen.iter().any(|s| s == name) {
            tips.showing = Some((name, now));
            tips.lasting = true;
            settings.tips_seen.push(name.to_owned());
            settings.save();
            break;
        }
    }
}

/// Shows the tip while its moment lasts, from `LEAST` to `MOST` seconds.
#[allow(clippy::too_many_arguments)]
fn show_tip(
    time: Res<Time>,
    locale: Res<Locale>,
    settings: Res<Settings>,
    mut tips: ResMut<Tips>,
    mut plate: Query<(&mut Visibility, &mut Node), (With<TipPlate>, Without<TipCorner>)>,
    mut words: Query<&mut Text, With<TipWords>>,
    mut corner: Query<&mut Node, With<TipCorner>>,
    held: Option<Res<HeldTip>>,
    (ui, player): (Res<UiState>, Res<LocalPlayer>),
) {
    let now = time.elapsed_secs();
    if let Some(name) = held.and_then(|held| TIPS.iter().find(|name| **name == held.0)) {
        tips.showing = Some((name, now));
    }
    if let Some((_, since)) = tips.showing {
        let shown = now - since;
        if shown > MOST || (shown > LEAST && !tips.lasting) {
            tips.showing = None;
            tips.gone_at = Some(now);
        }
    }
    // In the corner under an open screen, where the chat is in play.
    let screen = super::celebrate::covered(&ui, false, false);
    if let Ok(mut node) = corner.single_mut() {
        let (top, bottom) = if screen { (Val::Auto, Val::Px(space::SECTION)) } else { (IN_PLAY, Val::Auto) };
        if node.top != top {
            (node.top, node.bottom) = (top, bottom);
        }
    }
    let Ok((mut visibility, mut node)) = plate.single_mut() else { return };
    // The menu covers the game, and what a tip is about with it; the dead have other cares.
    visibility.set_if_neq(if tips.showing.is_some() && !ui.menu_open && !player.dead { Visibility::Inherited } else { Visibility::Hidden });
    let width = Val::Px(if screen { WIDE } else { WIDTH });
    if node.width != width {
        node.width = width;
    }
    if let Some((name, _)) = tips.showing
        && let Ok(mut text) = words.single_mut()
    {
        let keys = bound_keys(&settings).map(|(name, key)| (name, key.name(&locale)));
        let args: Vec<(&str, &dyn std::fmt::Display)> = keys.iter().map(|(name, key)| (*name, key as &dyn std::fmt::Display)).collect();
        let wanted = locale.format(&format!("tip.{name}"), &args);
        if text.0 != wanted {
            text.0 = wanted;
        }
    }
}

/// The keys a tip may name (`{character}` in its words), as bound.
fn bound_keys(settings: &Settings) -> [(&'static str, crate::keys::Key); 6] {
    [("character", settings.character_key), ("recipes", settings.recipes_key), ("uses", settings.uses_key), ("quests", settings.quests_key), ("inventory", settings.inventory_key), ("dodge", settings.dodge_key)]
}

#[cfg(test)]
mod tests {
    use crate::lang::Locale;

    /// Every tip has its words in English and Japanese, naming only the keys it is given.
    #[test]
    fn every_tip_has_words() {
        // This checkout's own words, not the installed game's.
        let content = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/content");
        for code in ["en", "ja"] {
            let locale = Locale::load(&content, code);
            for name in super::TIPS.iter().map(|name| format!("tip.{name}")).chain(["tip.label".to_owned()]) {
                assert!(locale.find(&name).is_some(), "{code}: no words for {name}");
            }
            // Each key a tip names is one it is given.
            let given = super::bound_keys(&crate::settings::Settings::default()).map(|(name, _)| name);
            for name in super::TIPS.iter().map(|name| format!("tip.{name}")) {
                let words = locale.get(&name);
                for placeholder in words.split('{').skip(1).filter_map(|part| part.split_once('}')).map(|(placeholder, _)| placeholder) {
                    assert!(given.contains(&placeholder), "{code}: {name} names {{{placeholder}}}, which no tip is given (see bound_keys)");
                }
            }
        }
    }
}
