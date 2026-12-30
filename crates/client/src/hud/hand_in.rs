//! Handing in a finished quest where the player stands: while rewards wait, a line over the
//! pinned quests says how many and the key that takes them, one quest a press. The quest book's Claim
//! button still does it too; the server pays either way (`ClientMessage::ClaimQuest`), and
//! what came is one of the HUD's moments (`celebrate`).

use bevy::prelude::*;
use bevy::ui::UiTransform;
use voxmar_engine::content::Content;

use super::quests::claimable;
use crate::lang::{Locale, TightLine};
use crate::menu::Screen;
use crate::net::Net;
use crate::player::{LocalPlayer, UiState};
use crate::session::Launch;
use crate::settings::Settings;
use crate::ui::motion::Arrive;
use crate::ui::skin::{PX, Piece};
use crate::ui::widgets::{BODY, GOLD, TEXT, UiFont, key_cap, shadowed, space};

pub struct HandInPlugin;

impl Plugin for HandInPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(PostStartup, spawn)
            .add_systems(Update, (hand_in, show).chain().after(crate::interact::InteractSystems).run_if(in_state(Screen::InGame)))
            .add_systems(OnExit(Screen::InGame), |mut line: Query<&mut Visibility, With<Waiting>>| {
                for mut shown in &mut line {
                    shown.set_if_neq(Visibility::Hidden);
                }
            });
    }
}

/// Seconds a claim sent is waited on before the key asks for the same quest again.
const ASKED: f32 = 1.0;
/// How long a beat of its mark takes, seconds.
const GLIMMER: f32 = 1.6;

/// The line that says rewards wait.
#[derive(Component)]
pub struct Waiting;

/// Its words, its key, and the mark that glimmers.
#[derive(Component)]
struct WaitingWords;
#[derive(Component)]
struct WaitingKey;
#[derive(Component)]
struct WaitingMark;

fn spawn(mut commands: Commands, font: Res<UiFont>) {
    let font = &font.0;
    // Just over the pinned quests (`quests::spawn_tracker`), on the same shade as they are.
    let row = Node {
        position_type: PositionType::Absolute,
        right: Val::Px(space::SECTION),
        top: Val::Percent(4.0),
        align_items: AlignItems::Center,
        column_gap: Val::Px(space::INNER),
        padding: UiRect::new(Val::Px(space::OUTER + space::GAP), Val::Px(space::HAIR), Val::Px(space::HAIR), Val::Px(space::HAIR)),
        ..default()
    };
    let dusk = Color::srgba(0.03, 0.045, 0.10, 0.88);
    let shade = LinearGradient::to_right(vec![ColorStop::percent(dusk.with_alpha(0.0), 0.0), ColorStop::percent(dusk, 25.0), ColorStop::percent(dusk, 100.0)]);
    commands.spawn((row, BackgroundGradient::from(shade), GlobalZIndex(0), Visibility::Hidden, Waiting)).with_children(|row| {
        row.spawn((Node { width: Val::Px(9.0 * PX), height: Val::Px(9.0 * PX), flex_shrink: 0.0, ..default() }, Piece::QuestReady.image(), WaitingMark));
        row.spawn((shadowed(font, "", BODY, GOLD), TightLine, WaitingWords));
        row.spawn(key_cap()).with_child((shadowed(font, "", BODY, TEXT), TightLine, WaitingKey));
    });
}

/// The finished quests whose rewards wait: those pinned first, then in the book's order.
fn waiting<'a>(content: &'a Content, player: &LocalPlayer, pinned: &[String]) -> Vec<&'a str> {
    let all = || content.quests.iter().map(|quest| quest.name.as_str()).filter(|name| claimable(player, name));
    let first = |name: &&str| pinned.iter().any(|p| p == name);
    all().filter(first).chain(all().filter(|name| !first(name))).collect()
}

/// The key takes the first waiting quest's rewards.
fn hand_in(
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    ui: Res<UiState>,
    launch: Res<Launch>,
    settings: Res<Settings>,
    player: Res<LocalPlayer>,
    net: Option<Res<Net>>,
    mut asked: Local<Vec<(String, f32)>>,
) {
    let now = time.elapsed_secs();
    asked.retain(|(_, at)| now - at < ASKED);
    if !ui.cursor_locked || player.dead || !keys.just_pressed(settings.claim_key.0) {
        return;
    }
    let Some(net) = net else { return };
    if let Some(name) = waiting(&launch.content, &player, &settings.pinned_quests).into_iter().find(|name| !asked.iter().any(|(n, _)| n == name)) {
        net.claim_quest(name);
        asked.push((name.to_owned(), now));
    }
}

#[allow(clippy::too_many_arguments)]
fn show(
    mut commands: Commands,
    time: Res<Time>,
    ui: Res<UiState>,
    launch: Res<Launch>,
    settings: Res<Settings>,
    locale: Res<Locale>,
    player: Res<LocalPlayer>,
    mut line: Query<(Entity, &mut Visibility), With<Waiting>>,
    mut words: Query<&mut Text, (With<WaitingWords>, Without<WaitingKey>)>,
    mut key: Query<&mut Text, (With<WaitingKey>, Without<WaitingWords>)>,
    mut mark: Query<&mut UiTransform, With<WaitingMark>>,
    mut counted: Local<(u32, usize)>,
) {
    let before = counted.1;
    if counted.0 != player.quests_rev {
        *counted = (player.quests_rev, waiting(&launch.content, &player, &[]).len());
    }
    let screen = ui.inventory_open || ui.character_open || ui.journal_open || ui.quests_open || ui.menu_open || ui.recipes_open || player.dead;
    let Ok((entity, mut shown)) = line.single_mut() else { return };
    if counted.1 == 0 || screen || player.quests.is_empty() {
        shown.set_if_neq(Visibility::Hidden);
        return;
    }
    shown.set_if_neq(Visibility::Inherited);
    // One more to take slides the line in again.
    if counted.1 > before {
        commands.entity(entity).insert(Arrive::slide(Vec2::new(60.0, 0.0)));
    }
    let said = locale.format("quest.waiting", &[("count", &counted.1)]);
    for (query, said) in [(words.single_mut().ok(), said), (key.single_mut().ok(), settings.claim_key.name(&locale))] {
        if let Some(mut text) = query
            && text.0 != said
        {
            text.0 = said;
        }
    }
    if let Ok(mut mark) = mark.single_mut() {
        let beat = 0.5 + 0.5 * (time.elapsed_secs() / GLIMMER * std::f32::consts::TAU).sin();
        let scale = Vec2::splat(if settings.reduce_motion { 1.0 } else { 1.0 + 0.16 * beat });
        if mark.scale != scale {
            mark.scale = scale;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use voxmar_engine::quest::QuestState;

    /// The rewards that wait are the finished quests' not yet claimed, a pinned one's first.
    #[test]
    fn rewards_wait_pinned_quests_first() {
        let content = voxmar_server::load_content(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets")).unwrap();
        let mut names = content.quests.iter().filter(|q| q.pays()).map(|q| q.name.clone());
        let [a, b, c, d] = std::array::from_fn(|_| names.next().unwrap());
        let state = |name: &str, done, claimed| QuestState { name: name.into(), done, claimed, tasks: Vec::new() };
        let player = LocalPlayer { quests: vec![state(&a, true, false), state(&b, true, true), state(&c, true, false), state(&d, false, false)], ..Default::default() };
        assert_eq!(waiting(&content, &player, &[]), [a.as_str(), c.as_str()]);
        assert_eq!(waiting(&content, &player, &[d.clone(), c.clone()]), [c.as_str(), a.as_str()]);
    }
}
