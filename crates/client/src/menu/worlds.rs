//! Singleplayer: the saved worlds, most recently played first, to play, create or delete.
//! One that cannot be read stays in the list, saying what can be done about it.

use std::io;
use std::path::{Path, PathBuf};
use std::process::Stdio;

use bevy::prelude::*;
use voxmar_server::ServerConfig;
use voxmar_server::save::{AlreadyPlayed, GameMode, ListedWorld, WorldSave, list_worlds, unix_time};

use crate::lang::{Locale, Localized};
use crate::ui::motion::Arrive;
use crate::ui::skin::{PX, Piece};
use crate::ui::widgets::{
    BODY, ButtonStyle, Disabled, ERROR, GOLD, MUTED, Pressed, SCRIM, SOFT, ScrollList, TEXT, UiFont, button_row, panel, screen,
    shadowed, spawn_button, spawn_heading, text,
};
use crate::ui::widgets::space;
use super::{Notice, Screen};
use crate::session::{self, Launch, OpenError};
use crate::settings::config_dir;

pub struct WorldsPlugin;

impl Plugin for WorldsPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(Screen::Worlds), spawn)
            .add_systems(Update, (pick_world, click, show_state).chain().run_if(in_state(Screen::Worlds)));
    }
}

/// `voxmar/worlds` in the platform's configuration directory.
pub fn worlds_dir() -> Option<PathBuf> {
    Some(config_dir()?.join("worlds"))
}

#[derive(Resource)]
struct WorldList {
    worlds: Vec<ListedWorld>,
    selected: Option<usize>,
    /// Asking whether to delete the selected world.
    confirming: bool,
    /// Row and time of the last click, to open a world with a double click.
    last_click: Option<(usize, f32)>,
    /// A world was double-clicked.
    open: bool,
}

impl WorldList {
    fn chosen(&self) -> Option<&ListedWorld> {
        self.worlds.get(self.selected?)
    }
}

#[derive(Component, Clone, Copy, PartialEq, Eq)]
enum Action {
    Play,
    /// Puts back a damaged world's `world.ron` from its copy, in Play's place.
    Restore,
    /// Shows the files of one with no copy to restore, there too.
    Folder,
    Create,
    Delete,
    Back,
    ConfirmDelete,
    CancelDelete,
}

#[derive(Component)]
struct WorldRow(usize);
#[derive(Component)]
struct Rows;
/// The usual buttons, or the delete confirmation that replaces them.
#[derive(Component)]
struct Confirmation(bool);
#[derive(Component)]
struct ConfirmText;
#[derive(Component)]
struct ErrorText;
/// What can be done about the selected world when it is damaged.
#[derive(Component)]
struct Help;

fn spawn(mut commands: Commands, font: Res<UiFont>, locale: Res<Locale>, mut notice: ResMut<Notice>) {
    let font = &font.0;
    let worlds = worlds_dir().map(|dir| list_worlds(&dir)).unwrap_or_default();
    let selected = (!worlds.is_empty()).then_some(0);
    commands.spawn((DespawnOnExit(Screen::Worlds), screen(SCRIM))).with_children(|root| {
        root.spawn((panel(340.0 * PX), Arrive::rise())).with_children(|panel| {
            spawn_heading(panel, font, "menu.singleplayer");
            let list = Node {
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(space::INNER),
                max_height: Val::Px(160.0 * PX),
                margin: UiRect::bottom(Val::Px(space::GAP)),
                overflow: Overflow::scroll_y(),
                ..default()
            };
            panel.spawn((Rows, ScrollList, list)).with_children(|list| spawn_rows(list, font, &locale, &worlds));
            panel.spawn((Help, Node { margin: UiRect::bottom(Val::Px(space::GAP)), display: Display::None, ..default() }, text(font, "", BODY, SOFT)));
            let error = notice.0.take().unwrap_or_default();
            panel.spawn((ErrorText, Node { margin: UiRect::bottom(Val::Px(space::INNER)), ..default() }, text(font, error, BODY, ERROR)));

            let normal = Node { flex_direction: FlexDirection::Column, ..default() };
            panel.spawn((Confirmation(false), normal)).with_children(|column| {
                column.spawn(button_row(0.0)).with_children(|row| {
                    spawn_button(row, font, "worlds.play", ButtonStyle::Primary, Action::Play);
                    spawn_button(row, font, "worlds.restore", ButtonStyle::Primary, Action::Restore);
                    spawn_button(row, font, "worlds.open_folder", ButtonStyle::Primary, Action::Folder);
                    spawn_button(row, font, "worlds.create", ButtonStyle::Secondary, Action::Create);
                });
                column.spawn(button_row(4.0 * PX)).with_children(|row| {
                    spawn_button(row, font, "worlds.delete", ButtonStyle::Secondary, Action::Delete);
                    spawn_button(row, font, "menu.back", ButtonStyle::Secondary, Action::Back);
                });
            });
            let confirm = Node { flex_direction: FlexDirection::Column, display: Display::None, ..default() };
            panel.spawn((Confirmation(true), confirm)).with_children(|column| {
                column.spawn((ConfirmText, text(font, "", BODY, SOFT)));
                column.spawn(button_row(5.0 * PX)).with_children(|row| {
                    spawn_button(row, font, "worlds.delete_forever", ButtonStyle::Danger, Action::ConfirmDelete);
                    spawn_button(row, font, "menu.cancel", ButtonStyle::Secondary, Action::CancelDelete);
                });
            });
        });
    });
    commands.insert_resource(WorldList { worlds, selected, confirming: false, last_click: None, open: false });
}

fn spawn_rows(list: &mut ChildSpawnerCommands, font: &Handle<Font>, locale: &Locale, worlds: &[ListedWorld]) {
    if worlds.is_empty() {
        let node = Node { padding: UiRect::vertical(Val::Px(space::OUTER)), justify_content: JustifyContent::Center, ..default() };
        list.spawn(node).with_child((Localized("worlds.none"), text(font, "", BODY, MUTED)));
        return;
    }
    let now = unix_time();
    for (index, world) in worlds.iter().enumerate() {
        let node = Node {
            flex_direction: FlexDirection::Column,
            flex_shrink: 0.0,
            row_gap: Val::Px(space::HAIR),
            padding: UiRect::axes(Val::Px(space::GAP), Val::Px(space::INNER)),
            ..default()
        };
        let played = ago(locale, world.played, now);
        let (details, color) = match &world.meta {
            Ok(meta) => {
                let mode = locale.get(match meta.mode {
                    GameMode::Survival => "mode.survival",
                    GameMode::Creative => "mode.creative",
                });
                (locale.format("worlds.details", &[("mode", &mode), ("seed", &meta.seed), ("played", &played)]), MUTED)
            }
            Err(_) => (locale.format("worlds.damaged", &[("played", &played)]), ERROR),
        };
        list.spawn((Button, WorldRow(index), node, Piece::Button.image())).with_children(|row| {
            row.spawn(shadowed(font, world.name(), BODY, TEXT));
            row.spawn(text(font, details, BODY, color));
        });
    }
}

/// What to tell of a world that cannot be read, and what can be done.
fn help(locale: &voxmar_engine::lang::Lang, world: &ListedWorld, error: &io::Error) -> String {
    if let Some(copy) = &world.backup {
        return locale.format("worlds.restore_help", &[("played", &ago(locale, copy.last_played, unix_time()))]);
    }
    match error.kind() {
        io::ErrorKind::InvalidData | io::ErrorKind::NotFound => locale.get("worlds.damaged_help").into(),
        _ => locale.format("worlds.unreadable_help", &[("error", error)]),
    }
}

/// Shows `folder` in the desktop's file manager.
fn show_folder(folder: &Path) -> io::Result<()> {
    let opener = if cfg!(target_os = "macos") { "open" } else if cfg!(windows) { "explorer" } else { "xdg-open" };
    let mut child = std::process::Command::new(opener).arg(folder).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn()?;
    // Waited for, so that it does not stay behind as a finished process of the game's.
    std::thread::spawn(move || child.wait());
    Ok(())
}

/// How long ago `then` was, in words.
pub(super) fn ago(locale: &voxmar_engine::lang::Lang, then: u64, now: u64) -> String {
    const MINUTE: u64 = 60;
    const HOUR: u64 = 60 * MINUTE;
    const DAY: u64 = 24 * HOUR;
    let seconds = now.saturating_sub(then);
    let (count, unit) = match seconds {
        s if s < MINUTE => return locale.get("time.just_now").into(),
        s if s < HOUR => (s / MINUTE, "time.minutes_ago"),
        s if s < DAY => (s / HOUR, "time.hours_ago"),
        s if s < 2 * DAY => return locale.get("time.yesterday").into(),
        s if s < 30 * DAY => (s / DAY, "time.days_ago"),
        s if s < 365 * DAY => (s / (30 * DAY), "time.months_ago"),
        s => (s / (365 * DAY), "time.years_ago"),
    };
    locale.count(unit, count, &[])
}

/// Selects a world on click; a second click soon after plays it.
fn pick_world(time: Res<Time>, rows: Query<(&WorldRow, &Interaction), Changed<Interaction>>, mut list: ResMut<WorldList>) {
    for (row, interaction) in &rows {
        if *interaction != Interaction::Pressed {
            continue;
        }
        let now = time.elapsed_secs();
        list.open = list.last_click.is_some_and(|(last, at)| last == row.0 && now - at < 0.4);
        list.last_click = Some((row.0, now));
        list.selected = Some(row.0);
        list.confirming = false;
    }
}

#[allow(clippy::too_many_arguments)]
fn click(
    mut commands: Commands,
    buttons: Query<(&Action, &Interaction), Pressed>,
    keys: Res<ButtonInput<KeyCode>>,
    mut list: ResMut<WorldList>,
    launch: Res<Launch>,
    font: Res<UiFont>,
    locale: Res<Locale>,
    row_lists: Query<Entity, With<Rows>>,
    mut errors: Query<&mut Text, With<ErrorText>>,
    mut next: ResMut<NextState<Screen>>,
) {
    let mut actions: Vec<Action> = buttons.iter().filter(|(_, i)| **i == Interaction::Pressed).map(|(a, _)| *a).collect();
    let open = list.open;
    if open {
        list.open = false;
    }
    if open || keys.just_pressed(KeyCode::Enter) {
        actions.push(if list.confirming { Action::ConfirmDelete } else { Action::Play });
    }
    let mut error = None;
    for action in actions {
        let selected = list.chosen().map(|world| (world.save.dir().to_owned(), world.name(), world.meta.is_ok()));
        match (action, selected) {
            (Action::Play, Some((dir, _, true))) => {
                let config = ServerConfig { world: Some(dir), ..ServerConfig::default() };
                match launch.singleplayer(config) {
                    Ok(net) => session::play(&mut commands, &mut next, net),
                    Err(e) => error = Some(e.words(&locale)),
                }
            }
            (Action::Restore, Some((dir, name, false))) => match WorldSave::new(&dir).restore_meta() {
                Ok(_) => {
                    info!("restored world {name} in {}", dir.display());
                    error = Some(String::new());
                    if let Some(root) = worlds_dir() {
                        list.worlds = list_worlds(&root);
                    }
                    list.selected = list.worlds.iter().position(|world| world.save.dir() == dir);
                    for entity in &row_lists {
                        commands.entity(entity).despawn_children().with_children(|rows| spawn_rows(rows, &font.0, &locale, &list.worlds));
                    }
                }
                Err(e) if AlreadyPlayed::is(&e) => error = Some(OpenError::Played.words(&locale)),
                Err(e) => error = Some(locale.format("worlds.restore_failed", &[("world", &name), ("error", &e)])),
            },
            (Action::Folder, Some((dir, ..))) => {
                if let Err(e) = show_folder(&dir) {
                    error = Some(locale.format("worlds.folder_failed", &[("folder", &dir.display()), ("error", &e)]));
                }
            }
            (Action::Create, _) => next.set(Screen::CreateWorld),
            (Action::Delete, Some(_)) => list.confirming = true,
            (Action::Back, _) => next.set(Screen::Title),
            (Action::ConfirmDelete, Some((dir, name, _))) => {
                list.confirming = false;
                match std::fs::remove_dir_all(&dir) {
                    Ok(()) => {
                        info!("deleted world {name} in {}", dir.display());
                        let index = list.selected.unwrap_or(0);
                        list.worlds.remove(index);
                        list.selected = (!list.worlds.is_empty()).then(|| index.min(list.worlds.len() - 1));
                        for entity in &row_lists {
                            commands.entity(entity).despawn_children().with_children(|rows| spawn_rows(rows, &font.0, &locale, &list.worlds));
                        }
                    }
                    Err(e) => error = Some(locale.format("worlds.delete_failed", &[("world", &name), ("error", &e)])),
                }
            }
            (Action::CancelDelete, _) => list.confirming = false,
            _ => {}
        }
    }
    if let Some(error) = error
        && let Ok(mut text) = errors.single_mut()
    {
        text.0 = error;
    }
}

/// Highlights the selected world, enables the buttons that need one, says what can be done
/// about a damaged one, and swaps in the delete confirmation.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn show_state(
    mut commands: Commands,
    list: Res<WorldList>,
    mut rows: Query<(&WorldRow, &Interaction, &mut ImageNode, &Children)>,
    mut names: Query<&mut TextColor>,
    mut buttons: Query<(Entity, &Action, &mut Node), Without<Confirmation>>,
    mut groups: Query<(&Confirmation, &mut Node)>,
    mut confirm_text: Query<&mut Text, With<ConfirmText>>,
    mut help_text: Query<(&mut Text, &mut Node), (With<Help>, Without<ConfirmText>, Without<Action>, Without<Confirmation>)>,
    locale: Res<Locale>,
) {
    for (row, interaction, mut image, children) in &mut rows {
        let selected = list.selected == Some(row.0);
        let piece = match (selected, interaction) {
            (_, Interaction::Hovered | Interaction::Pressed) => Piece::ButtonHover,
            (true, Interaction::None) => Piece::ButtonSelected,
            (false, Interaction::None) => Piece::Button,
        };
        if image.image != piece.handle() {
            image.image = piece.handle();
        }
        if let Some(mut color) = children.first().and_then(|&name| names.get_mut(name).ok()) {
            color.set_if_neq(TextColor(if selected { GOLD } else { TEXT }));
        }
    }
    if !list.is_changed() {
        return;
    }
    let damage = list.chosen().and_then(|world| Some((world, world.meta.as_ref().err()?)));
    // What the first button does for the selected world.
    let first = match damage {
        None => Action::Play,
        Some((world, _)) if world.backup.is_some() => Action::Restore,
        Some(_) => Action::Folder,
    };
    if let Ok((mut text, mut node)) = help_text.single_mut() {
        node.display = if damage.is_some() { Display::Flex } else { Display::None };
        text.0 = damage.map(|(world, error)| help(&locale, world, error)).unwrap_or_default();
    }
    for (entity, action, mut node) in &mut buttons {
        if matches!(action, Action::Play | Action::Restore | Action::Folder) {
            node.display = if *action == first { Display::Flex } else { Display::None };
        }
        if matches!(action, Action::Play | Action::Delete) {
            if list.selected.is_some() {
                commands.entity(entity).remove::<Disabled>();
            } else {
                commands.entity(entity).insert(Disabled);
            }
        }
    }
    for (group, mut node) in &mut groups {
        node.display = if group.0 == list.confirming { Display::Flex } else { Display::None };
    }
    if let Ok(mut text) = confirm_text.single_mut()
        && let Some(world) = list.chosen()
    {
        text.0 = locale.format("worlds.confirm_delete", &[("world", &world.name())]);
    }
}

#[cfg(test)]
mod tests {
    use super::ago;

    #[test]
    fn times_read_naturally() {
        let content = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/content");
        let english = voxmar_engine::lang::Lang::load(&content, "en");
        let ago = |then, now| ago(&english, then, now);
        let now = 1_000_000_000;
        assert_eq!(ago(now - 5, now), "just now");
        assert_eq!(ago(now - 60, now), "1 minute ago");
        assert_eq!(ago(now - 3 * 3600 - 5, now), "3 hours ago");
        assert_eq!(ago(now - 30 * 3600, now), "yesterday");
        assert_eq!(ago(now - 5 * 86400, now), "5 days ago");
        assert_eq!(ago(now - 400 * 86400, now), "1 year ago");
        assert_eq!(ago(now + 100, now), "just now");
        let japanese = voxmar_engine::lang::Lang::load(&content, "ja");
        assert_eq!(super::ago(&japanese, now - 3 * 3600, now), "3時間前");
    }
}
