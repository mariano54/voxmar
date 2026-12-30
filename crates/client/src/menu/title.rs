//! The title screen: the game's name cut out of its own ground, over a living view of a
//! world, and the way into everything else down its left. The last world played is one
//! click (or Enter) away.

use bevy::prelude::*;
use voxmar_server::ServerConfig;
use voxmar_server::save::{list_worlds, unix_time};

use super::worlds::{ago, worlds_dir};
use super::{Notice, Screen};
use crate::lang::{Locale, Localized, TightLine};
use crate::session::{self, Launch};
use crate::ui::motion::Arrive;
use crate::ui::skin::{PX, Piece};
use crate::ui::widgets::{BODY, ButtonStyle, ERROR, MUTED, Pressed, SOFT, TEXT, UiFont, button_row, shadowed, space, spawn_button, text};

pub struct TitlePlugin;

impl Plugin for TitlePlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(Screen::Title), spawn).add_systems(Update, click.run_if(in_state(Screen::Title)));
    }
}

#[derive(Component, Clone, Copy, PartialEq)]
enum Action {
    /// Into the world played last.
    Continue,
    Singleplayer,
    Multiplayer,
    Settings,
    Quit,
}

/// The world played last, which Continue opens.
#[derive(Resource)]
struct LastWorld(std::path::PathBuf);

/// The menu's width, and how far in from the window's left edge it and the logo stand.
const WIDTH: f32 = 172.0 * PX;
const IN: f32 = 44.0 * PX;
/// Seconds between one button's coming in and the next's.
const STAGGER: f32 = 0.045;

fn spawn(mut commands: Commands, font: Res<UiFont>, locale: Res<Locale>, mut notice: ResMut<Notice>) {
    let font = &font.0;
    // Dark behind the menu at the left, fading out over the view, and a little along the foot.
    let night = Color::srgb(0.02, 0.03, 0.07);
    let shade = BackgroundGradient(vec![
        LinearGradient::to_right(vec![ColorStop::percent(night.with_alpha(0.72), 0.0), ColorStop::percent(night.with_alpha(0.40), 26.0), ColorStop::percent(night.with_alpha(0.0), 58.0)]).into(),
        LinearGradient::to_bottom(vec![ColorStop::percent(night.with_alpha(0.0), 72.0), ColorStop::percent(night.with_alpha(0.45), 100.0)]).into(),
    ]);
    let root = Node {
        position_type: PositionType::Absolute,
        width: Val::Percent(100.0),
        height: Val::Percent(100.0),
        flex_direction: FlexDirection::Column,
        justify_content: JustifyContent::Center,
        align_items: AlignItems::FlexStart,
        padding: UiRect::left(Val::Px(IN)),
        ..default()
    };
    // The last one that can be opened; the worlds' screen shows any that cannot.
    let last = worlds_dir().and_then(|dir| list_worlds(&dir).into_iter().find_map(|world| Some((world.save, world.meta.ok()?))));
    commands.spawn((DespawnOnExit(Screen::Title), root, shade)).with_children(|root| {
        let logo = Piece::Logo.size();
        // The letters' outline starts a little in from the art's edge: their face lines up
        // with the buttons.
        let node = Node { width: Val::Px(logo.x), height: Val::Px(logo.y), margin: UiRect::new(Val::Px(-3.0 * PX), Val::ZERO, Val::ZERO, Val::Px(space::OUTER + space::SECTION)), ..default() };
        root.spawn((node, Piece::Logo.image(), Arrive::slide(Vec2::new(0.0, -26.0))));

        root.spawn(Node { width: Val::Px(WIDTH), flex_direction: FlexDirection::Column, row_gap: Val::Px(space::INNER), ..default() }).with_children(|menu| {
            let mut turn = 0.0;
            let mut come = || {
                turn += 1.0;
                Arrive::slide(Vec2::new(-40.0, 0.0)).after(turn * STAGGER)
            };
            if let Some((_, meta)) = &last {
                // The last world, by its name and when it was played.
                menu.spawn((button_row(0.0), come())).with_children(|row| {
                    let button = spawn_button(row, font, "", ButtonStyle::Primary, Action::Continue);
                    let node = Node { height: Val::Px(32.0 * PX), flex_direction: FlexDirection::Column, justify_content: JustifyContent::Center, align_items: AlignItems::Center, row_gap: Val::Px(space::HAIR), flex_grow: 1.0, ..default() };
                    row.commands().entity(button).insert(node).despawn_children().with_children(|words| {
                        words.spawn((Localized("menu.continue"), shadowed(font, "", BODY, TEXT), TightLine));
                        let world = format!("{}{}{}", meta.name, locale.get("language.dot"), ago(&locale, meta.last_played, unix_time()));
                        words.spawn(Node::default()).with_child((shadowed(font, world, BODY, SOFT), TightLine));
                    });
                });
            }
            let first = if last.is_some() { ButtonStyle::Secondary } else { ButtonStyle::Primary };
            for (key, style, action) in [
                ("menu.singleplayer", first, Action::Singleplayer),
                ("menu.multiplayer", ButtonStyle::Secondary, Action::Multiplayer),
                ("menu.settings", ButtonStyle::Secondary, Action::Settings),
                ("menu.quit", ButtonStyle::Secondary, Action::Quit),
            ] {
                menu.spawn((button_row(0.0), come())).with_children(|row| {
                    spawn_button(row, font, key, style, action);
                });
            }
            if let Some(message) = notice.0.take() {
                menu.spawn(text(font, message, BODY, ERROR));
            }
        });

        let corner = Node { position_type: PositionType::Absolute, left: Val::Px(IN), bottom: Val::Px(space::SECTION), ..default() };
        root.spawn((corner, shadowed(font, concat!("voxmar ", env!("CARGO_PKG_VERSION")), BODY, MUTED)));
    });
    match last {
        Some((save, _)) => commands.insert_resource(LastWorld(save.dir().to_owned())),
        None => commands.remove_resource::<LastWorld>(),
    }
}

#[allow(clippy::too_many_arguments)]
fn click(
    mut commands: Commands,
    buttons: Query<(&Action, &Interaction), Pressed>,
    keys: Res<ButtonInput<KeyCode>>,
    last: Option<Res<LastWorld>>,
    launch: Res<Launch>,
    locale: Res<Locale>,
    mut notice: ResMut<Notice>,
    mut next: ResMut<NextState<Screen>>,
    mut exit: MessageWriter<AppExit>,
) {
    let pressed = buttons.iter().filter(|(_, interaction)| **interaction == Interaction::Pressed).map(|(action, _)| *action);
    let entered = keys.just_pressed(KeyCode::Enter).then_some(if last.is_some() { Action::Continue } else { Action::Singleplayer });
    for action in pressed.chain(entered) {
        match action {
            Action::Continue => {
                let Some(last) = &last else { continue };
                match launch.singleplayer(ServerConfig { world: Some(last.0.clone()), ..ServerConfig::default() }) {
                    Ok(net) => session::play(&mut commands, &mut next, net),
                    // The worlds' screen says why, beside the others to try.
                    Err(error) => {
                        notice.0 = Some(error.words(&locale));
                        next.set(Screen::Worlds);
                    }
                }
            }
            Action::Singleplayer => next.set(Screen::Worlds),
            Action::Multiplayer => next.set(Screen::Join),
            Action::Settings => next.set(Screen::Settings),
            Action::Quit => {
                exit.write(AppExit::Success);
            }
        }
    }
}
