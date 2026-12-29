//! Keeps closed full-screen UI overlays out of Bevy UI's layout, stacking, clipping,
//! focus and rendering passes by disabling their subtrees while hidden.
//!
//! Hidden overlays spawned with `Visibility::Hidden` still run full Taffy layout,
//! stack traversal, clipping, focus and render preparation every frame unless their
//! entities carry [`Disabled`]. A root tagged with [`PruneWhenHidden`] stays enabled
//! for a few frames after startup or whenever global UI state (locale, settings, screen,
//! scale, window size) changes so localization, control sync and Taffy registration run
//! normally, then disables itself and all descendants until opened.

use bevy::ecs::entity_disabling::Disabled;
use bevy::ecs::query::Allow;
use bevy::prelude::*;
use bevy::window::WindowResized;

use crate::hud::prayers::PrayerBook;
use crate::hud::screens::ScreenSystems;
use crate::lang::Locale;
use crate::menu::Screen;
use crate::player::{LocalPlayer, UiState};
use crate::settings::{Rebinding, Settings};

/// Frames a hidden overlay stays enabled after spawn or a global UI refresh before
/// pruning its subtree again.
const SETTLE_FRAMES: u8 = 3;

/// Which closed overlay a root represents, so it can wake on the same frame its open
/// state flips — before the screen's own `Update` systems run.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PruneKind {
    Menu,
    Inventory,
    Quests,
    Journal,
    Character,
    Prayers,
    Catalogue,
    Recipes,
    Death,
    HotkeyBar,
}

impl PruneKind {
    fn is_open(self, screen: Screen, ui: &UiState, player: &LocalPlayer, book: bool) -> bool {
        let in_game = screen == Screen::InGame;
        match self {
            PruneKind::Menu => (in_game && ui.menu_open) || screen == Screen::Settings,
            PruneKind::Inventory => in_game && ui.inventory_open && !ui.recipes_open,
            PruneKind::Quests => in_game && ui.quests_open && !ui.recipes_open,
            PruneKind::Journal => in_game && ui.journal_open,
            PruneKind::Character => in_game && ui.character_open && !ui.recipes_open && !book,
            PruneKind::Prayers => in_game && ui.character_open && book && !ui.recipes_open,
            PruneKind::Catalogue => in_game && ui.inventory_open && !ui.recipes_open,
            PruneKind::Recipes => in_game && ui.recipes_open,
            PruneKind::Death => in_game && player.dead && !ui.menu_open,
            PruneKind::HotkeyBar => {
                in_game && (ui.inventory_open || ui.character_open || ui.journal_open || ui.quests_open || ui.menu_open)
            }
        }
    }
}

/// Marks a top-level overlay UI root whose subtree is disabled while hidden.
#[derive(Component)]
pub struct PruneWhenHidden {
    pub kind: PruneKind,
    wait: u8,
}

impl PruneWhenHidden {
    pub fn new(kind: PruneKind) -> Self {
        Self { kind, wait: SETTLE_FRAMES }
    }
}

/// Runs right after `ScreenSystems` to re-enable any screen that just opened before the
/// screen's own `Update` systems run.
#[derive(SystemSet, Clone, Debug, PartialEq, Eq, Hash)]
pub struct PruneWakeSystems;

pub struct PrunePlugin;

impl Plugin for PrunePlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, wake_screens.in_set(PruneWakeSystems).after(ScreenSystems)).add_systems(
            PostUpdate,
            sync_pruned
                .before(bevy::ui::UiSystems::Prepare)
                .before(TransformSystems::Propagate)
                .before(bevy::camera::visibility::VisibilitySystems::VisibilityPropagate),
        );
    }
}

fn walk_subtree(root: Entity, children_query: &Query<&Children, Allow<Disabled>>, out: &mut Vec<Entity>) {
    out.clear();
    out.push(root);
    let mut i = 0;
    while i < out.len() {
        let entity = out[i];
        i += 1;
        if let Ok(children) = children_query.get(entity) {
            out.extend(children.iter());
        }
    }
}

fn enable_subtree(
    commands: &mut Commands,
    root: Entity,
    children_query: &Query<&Children, Allow<Disabled>>,
    nodes: &mut Query<&mut Node, Allow<Disabled>>,
    scratch: &mut Vec<Entity>,
) {
    walk_subtree(root, children_query, scratch);
    for &entity in scratch.iter() {
        commands.entity(entity).remove::<Disabled>();
        if let Ok(mut node) = nodes.get_mut(entity) {
            node.set_changed();
        }
    }
}

fn disable_subtree(
    commands: &mut Commands,
    root: Entity,
    children_query: &Query<&Children, Allow<Disabled>>,
    scratch: &mut Vec<Entity>,
) {
    walk_subtree(root, children_query, scratch);
    for &entity in scratch.iter() {
        commands.entity(entity).insert(Disabled);
    }
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn wake_screens(
    mut commands: Commands,
    screen: Res<State<Screen>>,
    ui: Res<UiState>,
    player: Res<LocalPlayer>,
    book: Option<Res<PrayerBook>>,
    locale: Res<Locale>,
    settings: Res<Settings>,
    rebinding: Option<Res<Rebinding>>,
    scale: Res<UiScale>,
    mut resized: MessageReader<WindowResized>,
    mut roots: Query<(Entity, &mut PruneWhenHidden, &Visibility, Has<Disabled>), Allow<Disabled>>,
    children_query: Query<&Children, Allow<Disabled>>,
    mut nodes: Query<&mut Node, Allow<Disabled>>,
    mut scratch: Local<Vec<Entity>>,
) {
    let global_refresh = locale.is_changed()
        || settings.is_changed()
        || rebinding.is_some_and(|r| r.is_changed())
        || screen.is_changed()
        || scale.is_changed()
        || resized.read().next().is_some();
    let book_open = book.is_some_and(|b| b.0);
    let cur_screen = *screen.get();

    for (entity, mut prune, vis, disabled) in &mut roots {
        let open = prune.kind.is_open(cur_screen, &ui, &player, book_open) || *vis != Visibility::Hidden;
        if global_refresh {
            prune.wait = SETTLE_FRAMES;
        }
        if (open || global_refresh) && disabled {
            enable_subtree(&mut commands, entity, &children_query, &mut nodes, &mut scratch);
        }
    }
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn sync_pruned(
    mut commands: Commands,
    screen: Res<State<Screen>>,
    ui: Res<UiState>,
    player: Res<LocalPlayer>,
    book: Option<Res<PrayerBook>>,
    mut roots: Query<(Entity, &mut PruneWhenHidden, &Visibility, Has<Disabled>), Allow<Disabled>>,
    children_query: Query<&Children, Allow<Disabled>>,
    mut nodes: Query<&mut Node, Allow<Disabled>>,
    mut scratch: Local<Vec<Entity>>,
) {
    let book_open = book.is_some_and(|b| b.0);
    let cur_screen = *screen.get();

    for (entity, mut prune, vis, disabled) in &mut roots {
        let open = prune.kind.is_open(cur_screen, &ui, &player, book_open) || *vis != Visibility::Hidden;
        if open {
            prune.wait = 1;
            if disabled {
                enable_subtree(&mut commands, entity, &children_query, &mut nodes, &mut scratch);
            }
        } else if prune.wait > 0 {
            prune.wait -= 1;
        } else if !disabled {
            disable_subtree(&mut commands, entity, &children_query, &mut scratch);
        }
    }
}
