//! The player as others see them, in the inventory and on the character screen: the body
//! their name gives them (`figures::PlayerLook`), wearing what they wear and holding what
//! they hold. They breathe, look at the pointer, and turn when dragged round. Drawn by
//! `portraits`, thirty times a second and only while a screen shows them.

use bevy::asset::uuid::Uuid;
use bevy::math::{EulerRot, Mat4, Quat, Vec3};
use bevy::prelude::*;
use bevy::tasks::{AsyncComputeTaskPool, Task, block_on, futures_lite::future};
use bevy::ui::UiGlobalTransform;
use bevy::window::PrimaryWindow;
use voxmar_engine::block::BlockId;
use voxmar_engine::combat::Slot;
use voxmar_engine::creature::{Part, Role, Swing};

use super::HudImages;
use crate::figures::PlayerLook;
use crate::menu::Screen;
use crate::player::{LocalPlayer, UiState};
use crate::portraits::{self, Figure, Finish, Held, Outfit, TEXEL, View, about, dressed, icon_colour};
use crate::session::Launch;
use crate::settings::Settings;
use crate::ui::skin::PX;
use crate::ui::sound::Silent;

/// The picture's size in texels.
const SIZE: (u32, u32) = (116, 252);
/// Seconds between pictures.
const EVERY: f32 = 1.0 / 30.0;
/// How far they stand turned from the viewer, in radians: their right side nearer, with what
/// is in that hand before them.
const TURNED: f32 = -0.42;

/// The one picture, wherever it shows.
const PICTURE: Handle<Image> = Handle::Uuid(Uuid::from_u128(0x766f_786d_6172_5f75_695f_646f_6c6c_0000), std::marker::PhantomData);

/// The figure's picture on a screen.
#[derive(Component)]
pub struct Doll;

/// The figure, standing on its shadow before a light on the wall behind it.
pub fn spawn(alcove: &mut ChildSpawnerCommands) {
    let (width, height) = (SIZE.0 as f32 * TEXEL, SIZE.1 as f32 * TEXEL);
    let glow = RadialGradient::new(
        UiPosition::center(Val::ZERO, Val::Percent(-10.0)),
        RadialGradientShape::Ellipse(Val::Px(width * 0.95), Val::Px(height * 0.6)),
        vec![ColorStop::percent(Color::srgba(0.36, 0.50, 0.76, 0.50), 0.0), ColorStop::percent(Color::srgba(0.12, 0.16, 0.28, 0.0), 100.0)],
    );
    // The light spreads past the picture on every side, or its edges would show.
    let light = Node { position_type: PositionType::Absolute, width: Val::Px(width * 1.9), height: Val::Px(height * 1.2), ..default() };
    alcove.spawn((light, BackgroundGradient::from(glow)));
    let picture = Node { width: Val::Px(width), height: Val::Px(height), flex_shrink: 0.0, ..default() };
    alcove.spawn(picture).with_children(|back| {
        let floor = Node { position_type: PositionType::Absolute, left: Val::Percent(8.0), bottom: Val::Px(0.0), width: Val::Percent(84.0), height: Val::Px(11.0 * PX), border_radius: BorderRadius::MAX, ..default() };
        back.spawn((floor, BackgroundColor(Color::srgba(0.0, 0.0, 0.02, 0.45))));
        let whole = Node { width: Val::Percent(100.0), height: Val::Percent(100.0), ..default() };
        back.spawn((Button, Silent, Doll, whole, ImageNode::new(PICTURE)));
    });
}

pub struct DollPlugin;

impl Plugin for DollPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Dressed>()
            .add_systems(Startup, |mut images: ResMut<Assets<Image>>| {
                let _ = images.insert(&PICTURE, portraits::image(vec![0; (SIZE.0 * SIZE.1 * 4) as usize], SIZE));
            })
            .add_systems(Update, (dress, turn, draw).chain().after(crate::ui::presence::PresenceSystems).run_if(in_state(Screen::InGame)));
    }
}

/// What the figure was last dressed in, and the figure.
#[derive(Resource, Default)]
struct Dressed {
    /// What is worn, by slot, as the figure (or the one being made) shows it.
    worn: Option<[Option<BlockId>; Slot::ALL.len()]>,
    figure: Option<Figure>,
    making: Option<Task<Figure>>,
    /// How far it has been dragged round, and when it was last drawn.
    dragged: f32,
    drawn_at: f32,
    from: Option<f32>,
}

fn on_show(ui: &UiState) -> bool {
    (ui.inventory_open || ui.character_open) && !ui.recipes_open
}

/// Makes the figure again when what is worn changes, off the frame's thread and before any
/// screen asks for it: the old one stands until the new one is dressed.
fn dress(player: Res<LocalPlayer>, launch: Res<Launch>, look: Res<PlayerLook>, icons: Res<HudImages>, images: Res<Assets<Image>>, mut state: ResMut<Dressed>) {
    if let Some(task) = &mut state.making
        && let Some(figure) = block_on(future::poll_once(task))
    {
        state.figure = Some(figure);
        state.making = None;
        state.drawn_at = 0.0;
    }
    let worn: [Option<BlockId>; Slot::ALL.len()] = std::array::from_fn(|i| player.inventory.worn.get(i).copied().flatten().map(|stack| stack.item));
    if !player.joined || state.worn == Some(worn) {
        return;
    }
    let colour = |slot: Slot| art(&icons, &images, worn[slot.index()]?).map(|(pixels, _)| icon_colour(pixels));
    let outfit = Outfit { head: colour(Slot::Head), body: colour(Slot::Body), legs: colour(Slot::Legs), hands: colour(Slot::Hands), feet: colour(Slot::Feet) };
    let (body, parts) = dressed(&look.body_of(&launch.name), &outfit);
    state.worn = Some(worn);
    state.making = Some(AsyncComputeTaskPool::get().spawn(async move { Figure::new(&body, parts, 1) }));
}

/// An item's icon, its pixels and its side in texels.
fn art<'a>(icons: &HudImages, images: &'a Assets<Image>, item: BlockId) -> Option<(&'a [u8], u32)> {
    let image = images.get(icons.icons.get(item.0 as usize)?)?;
    Some((image.data.as_deref()?, image.width()))
}

/// Dragged across, the figure turns; let go, it stays.
fn turn(dolls: Query<&Interaction, With<Doll>>, window: Query<&Window, With<PrimaryWindow>>, mut state: ResMut<Dressed>) {
    let held = dolls.iter().any(|i| *i == Interaction::Pressed);
    let at = window.single().ok().and_then(Window::cursor_position).map(|p| p.x).filter(|_| held);
    if let (Some(from), Some(to)) = (state.from, at) {
        state.dragged += (to - from) * 0.012;
        state.drawn_at = 0.0;
    }
    state.from = at;
}

#[allow(clippy::too_many_arguments)]
fn draw(
    time: Res<Time<Real>>,
    ui: Res<UiState>,
    player: Res<LocalPlayer>,
    look: Res<PlayerLook>,
    settings: Res<Settings>,
    icons: Res<HudImages>,
    mut images: ResMut<Assets<Image>>,
    window: Query<&Window, With<PrimaryWindow>>,
    scale: Res<UiScale>,
    dolls: Query<(&ComputedNode, &UiGlobalTransform, &InheritedVisibility), With<Doll>>,
    mut state: ResMut<Dressed>,
) {
    let now = time.elapsed_secs();
    if !on_show(&ui) || now - state.drawn_at < EVERY {
        return;
    }
    let state = &mut *state;
    let Some(figure) = &state.figure else { return };
    state.drawn_at = now;
    // Where the pointer is from the figure's eyes, in its own heights; ahead without one.
    let toward = window.single().ok().and_then(Window::cursor_position).and_then(|at| {
        let (node, place, _) = dolls.iter().find(|(.., shown)| shown.get())?;
        let middle = place.translation * node.inverse_scale_factor();
        Some((at / scale.0 - middle) / (node.size().y * node.inverse_scale_factor()).max(1.0) + Vec2::new(0.0, 0.32))
    });
    let gaze = toward.unwrap_or(Vec2::ZERO).clamp(Vec2::splat(-1.2), Vec2::splat(1.2));
    let breath = if settings.reduce_motion { 0.0 } else { (now * 1.7).sin() };
    let holding = player.inventory.get(player.selected).map(|stack| stack.item);
    let guard = player.inventory.worn.get(Slot::Shield.index()).copied().flatten().map(|stack| stack.item);
    let yaw = TURNED + state.dragged;
    let pose: Vec<Mat4> = figure.parts().iter().map(|part| posed(part, holding.is_some(), guard.is_some(), breath, gaze, yaw, &look)).collect();
    let arm = |right: bool| figure.parts().iter().position(|p| p.role == Role::Arm && (p.pivot.x > 0.0) == right);
    let shoulder = |part: usize| Mat4::from_translation(figure.parts()[part].pivot);
    let mut held = Vec::new();
    if let (Some(part), Some((pixels, side))) = (arm(true), holding.and_then(|item| art(&icons, &images, item))) {
        let hand = &look.hand;
        let (x, y, z) = hand.at;
        let (tx, ty, tz) = hand.turn;
        let turn = Quat::from_euler(EulerRot::XYZ, tx.to_radians(), ty.to_radians(), tz.to_radians());
        held.push(Held { pixels, side, part, place: shoulder(part) * Mat4::from_scale_rotation_translation(Vec3::splat(hand.flat), turn, Vec3::new(x, y, z)) });
    }
    if let (Some(part), Some((pixels, side))) = (arm(false), guard.and_then(|item| art(&icons, &images, item))) {
        let turn = Quat::from_rotation_y(-std::f32::consts::FRAC_PI_2 + 0.5);
        held.push(Held { pixels, side, part, place: shoulder(part) * Mat4::from_scale_rotation_translation(Vec3::splat(0.62), turn, Vec3::new(-0.12, -0.36, -0.12)) });
    }
    // Framed the same whatever is worn or held, so nothing shifts as they dress.
    let view = View { yaw, pitch: 0.12, size: SIZE, frame: Some((Vec3::new(0.0, 0.94, 0.0), 1.03)) };
    let pixels = figure.draw(&pose, &held, &view, Finish::Painted);
    if let Some(mut image) = images.get_mut(&PICTURE) {
        image.data = Some(pixels);
    }
}

/// How a part stands: arms easy at the sides (one forward with something in it), breathing,
/// and the head turned to what they look at.
fn posed(part: &Part, holding: bool, guard: bool, breath: f32, gaze: Vec2, yaw: f32, look: &PlayerLook) -> Mat4 {
    let arm = matches!(part.role, Role::Arm | Role::Neck) && part.pivot.x.abs() > 0.1;
    if arm {
        let right = part.pivot.x > 0.0;
        let forward = if right && holding { look.carry.to_radians() } else if !right && guard { 0.3 } else { 0.0 };
        let out = 0.05 + 0.015 * breath;
        return about(part, Quat::from_rotation_z(if right { out } else { -out }) * Quat::from_rotation_x(forward + 0.02 * breath));
    }
    match part.swing {
        // Towards the pointer, as far as a neck goes: seen from the front, so mirrored.
        Swing::Head => about(part, Quat::from_rotation_y((-gaze.x * 1.1 - yaw * 0.35).clamp(-1.0, 1.0)) * Quat::from_rotation_x((-gaze.y * 0.8).clamp(-0.6, 0.6))),
        Swing::Leg { phase, .. } => about(part, Quat::from_rotation_x(if phase < 0.25 { 0.07 } else { -0.07 })),
        _ => Mat4::from_translation(Vec3::Y * 0.004 * breath),
    }
}
