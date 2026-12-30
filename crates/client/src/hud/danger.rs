//! What says the player is in trouble, felt at the edge of sight rather than read: an arc
//! round the crosshair toward where a blow came from, the edges of the view reddening at a
//! blow, and with little health left the same red pulsing with the heart on the health bar.
//! All of it is gone while health is fine and nothing strikes.

use bevy::math::Rot2;
use bevy::prelude::*;
use bevy::ui::UiTransform;

use super::HealthHeart;
use crate::creatures::Creatures;
use crate::fight::Fighting;
use crate::fight_fx::{CameraKick, FightLook, Reacted};
use crate::menu::Screen;
use crate::player::{LocalPlayer, UiState};
use crate::settings::Settings;
use crate::ui::skin::{PX, Piece};

/// At this share of full health and under, the heart beats and the edges redden.
const LOW: f32 = 0.3;
/// Heartbeats a second at that share, and with almost nothing left.
const BEATS: (f32, f32) = (1.1, 2.2);
/// Seconds a blow's arc lasts.
const ARC_SECONDS: f64 = 1.1;
/// Arcs shown at once.
const ARCS: usize = 4;
/// How far from the crosshair an arc lies, in screen pixels.
const RADIUS: f32 = 62.0 * PX;
/// How far out from the middle the edges stay clear, as a share of the way to a corner.
const CLEAR: f32 = 0.5;
const RED: Color = Color::srgb(0.86, 0.10, 0.14);

pub struct DangerPlugin;

impl Plugin for DangerPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(PostStartup, spawn)
            .add_systems(Update, (arcs, edges.after(Reacted)).run_if(in_state(Screen::InGame)))
            .add_systems(OnExit(Screen::InGame), |mut marks: Query<&mut Visibility, Or<(With<Arc>, With<Edges>)>>| {
                marks.iter_mut().for_each(|mut visibility| *visibility = Visibility::Hidden);
            });
    }
}

/// An arc toward one of the latest blows, the newest first.
#[derive(Component)]
struct Arc(usize);
/// The red round the edges of the view: for a blow, as `combat_fx.ron` has it, and pulsing
/// while little health is left.
#[derive(Component)]
pub struct Edges;

/// White, clear in the middle and full in the corners, to be tinted and stretched over the
/// view, which gives it the view's own shape.
fn vignette() -> Image {
    const SIDE: u32 = 64;
    let along = |i: u32| (i as f32 + 0.5) / SIDE as f32 * 2.0 - 1.0;
    let pixels = (0..SIDE * SIDE).flat_map(|i| {
        let far = Vec2::new(along(i % SIDE), along(i / SIDE)).length() / std::f32::consts::SQRT_2;
        let share = ((far - CLEAR) / (1.0 - CLEAR)).clamp(0.0, 1.0);
        [255, 255, 255, (share * share * (3.0 - 2.0 * share) * 255.0) as u8]
    });
    let mut image = crate::portraits::image(pixels.collect(), (SIDE, SIDE));
    image.sampler = bevy::image::ImageSampler::linear();
    image
}

fn spawn(mut commands: Commands, mut images: ResMut<Assets<Image>>) {
    let whole = || Node { position_type: PositionType::Absolute, width: Val::Percent(100.0), height: Val::Percent(100.0), ..default() };
    commands.spawn((Edges, whole(), ImageNode::new(images.add(vignette())).with_mode(NodeImageMode::Stretch), Visibility::Hidden, GlobalZIndex(-1)));
    let middle = Node { justify_content: JustifyContent::Center, align_items: AlignItems::Center, ..whole() };
    commands.spawn(middle).with_children(|middle| {
        for i in 0..ARCS {
            let size = Piece::Hurt.size();
            let node = Node { position_type: PositionType::Absolute, width: Val::Px(size.x), height: Val::Px(size.y), ..default() };
            middle.spawn((Arc(i), node, Piece::Hurt.image(), Visibility::Hidden));
        }
    });
}

fn arcs(
    time: Res<Time>,
    ui: Res<UiState>,
    player: Res<LocalPlayer>,
    fighting: Res<Fighting>,
    creatures: Res<Creatures>,
    mut arcs: Query<(&Arc, &mut ImageNode, &mut UiTransform, &mut Visibility)>,
    mut idle: Local<bool>,
) {
    let now = time.elapsed_secs_f64();
    let fresh = |at: f64| now - at < ARC_SECONDS;
    // The newest blow of each striker, so one creature's quick bites keep one arc.
    let mut blows: Vec<(u32, u16, f64)> = Vec::new();
    for &(creature, damage, _, at) in fighting.hurt.iter().rev().filter(|h| h.1 > 0 && fresh(h.3)) {
        if !blows.iter().any(|b| b.0 == creature) {
            blows.push((creature, damage, at));
        }
    }
    let covered = ui.menu_open || ui.inventory_open || ui.character_open || ui.journal_open || ui.quests_open || ui.recipes_open || player.dead;
    if covered {
        blows.clear();
    }
    if blows.is_empty() && *idle {
        return;
    }
    *idle = blows.is_empty();
    for (arc, mut image, mut transform, mut visibility) in &mut arcs {
        let shown = blows.get(arc.0).and_then(|&(creature, damage, at)| creatures.body(creature).map(|(_, position, _)| (position, damage, at)));
        let Some((position, damage, at)) = shown else {
            visibility.set_if_neq(Visibility::Hidden);
            continue;
        };
        let angle = super::home::bearing(player.eye(), player.yaw, position);
        let left = 1.0 - ((now - at) / ARC_SECONDS) as f32;
        // Bolder for a blow that took more of what they have.
        let weight = (damage as f32 / player.max_health.max(1) as f32 * 5.0).clamp(0.45, 1.0);
        image.color = RED.with_alpha((left * 1.6).min(1.0) * weight);
        *transform = UiTransform {
            translation: bevy::ui::Val2::px(angle.sin() * RADIUS, -angle.cos() * RADIUS),
            rotation: Rot2::radians(angle),
            scale: Vec2::splat(1.0 + 0.25 * (1.0 - (((now - at) / 0.12) as f32).min(1.0))),
        };
        visibility.set_if_neq(Visibility::Inherited);
    }
}

/// How hard a heart squeezes `beat` of the way through one: twice in quick turn, then rest.
fn squeeze(beat: f32) -> f32 {
    let pulse = |at: f32, wide: f32| (1.0 - ((beat - at) / wide).abs()).max(0.0);
    pulse(0.12, 0.12).max(0.6 * pulse(0.38, 0.12))
}

fn edges(
    time: Res<Time>,
    ui: Res<UiState>,
    settings: Res<Settings>,
    player: Res<LocalPlayer>,
    (look, kick): (Option<Res<FightLook>>, Res<CameraKick>),
    mut edges: Query<(&mut ImageNode, &mut Visibility), With<Edges>>,
    mut heart: Query<&mut UiTransform, With<HealthHeart>>,
    mut beat: Local<f32>,
    mut idle: Local<bool>,
) {
    let (Ok((mut image, mut visibility)), Ok(mut heart)) = (edges.single_mut(), heart.single_mut()) else { return };
    let share = player.health as f32 / player.max_health.max(1) as f32;
    let low = player.health > 0 && !player.dead && share <= LOW && player.joined;
    let shock = look.as_ref().map_or(0.0, |look| kick.edges(&look.camera, time.elapsed_secs()));
    let shock = if shock > 0.002 { shock } else { 0.0 };
    if (!low && shock == 0.0) || ui.menu_open {
        if !*idle {
            *idle = true;
            visibility.set_if_neq(Visibility::Hidden);
            *heart = UiTransform::IDENTITY;
        }
        return;
    }
    *idle = false;
    let need = if low { 1.0 - share / LOW } else { 0.0 };
    *beat = (*beat + time.delta_secs() * (BEATS.0 + (BEATS.1 - BEATS.0) * need)).fract();
    let pulse = if !low { 0.0 } else if settings.reduce_motion { 0.4 } else { squeeze(*beat) };
    if !settings.reduce_motion {
        *heart = UiTransform::from_scale(Vec2::splat(1.0 + 0.3 * pulse));
    }
    let glow = if low { 0.30 + 0.25 * need + 0.2 * pulse } else { 0.0 };
    let red = look.as_ref().map_or(RED, |look| look.camera.vignette.color());
    image.color = red.with_alpha(glow.max(shock));
    visibility.set_if_neq(Visibility::Inherited);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_heart_beats_twice_and_rests() {
        let beats: Vec<f32> = (0..100).map(|i| squeeze(i as f32 / 100.0)).collect();
        let peaks = beats.windows(3).filter(|w| w[1] > w[0] && w[1] >= w[2] && w[1] > 0.3).count();
        assert_eq!(peaks, 2);
        assert!(beats[60..].iter().all(|b| *b == 0.0), "then it rests");
    }
}
