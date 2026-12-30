//! The player as others see them, in the inventory and on the character screen: the body
//! their name gives them (`people`), wearing what they wear and holding what they hold. They
//! stand about as people do (`creature_anim`), look at the pointer, and turn when dragged
//! round. Drawn by `portraits`, thirty times a second and only while a screen shows them.

use std::sync::Arc;

use bevy::asset::uuid::Uuid;
use bevy::math::{Mat4, Quat, Vec3};
use bevy::prelude::*;
use bevy::ui::UiGlobalTransform;
use bevy::window::PrimaryWindow;
use voxmar_engine::block::BlockId;
use voxmar_engine::combat::Slot;
use voxmar_engine::creature::pose::Local;

use super::HudImages;
use crate::creature_anim::{Animator, Frame, Moves};
use crate::figures::PlayerLook;
use crate::menu::Screen;
use crate::people::Wardrobe;
use crate::player::{LocalPlayer, UiState};
use crate::portraits::{self, Finish, Held, Model, Paint, TEXEL, View};
use crate::session::Launch;
use crate::settings::Settings;
use crate::ui::skin::PX;
use crate::ui::sound::Silent;

/// The picture's size in texels.
const SIZE: (u32, u32) = (132, 276);
/// Seconds between pictures.
const EVERY: f32 = 1.0 / 30.0;
/// How far they stand turned from the viewer, in radians: their left side nearer, the face of
/// a shield on that arm to us and what is in the right hand clear of the body.
const TURNED: f32 = 0.35;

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
    /// What is worn, by slot, as the figure shows it.
    worn: Option<[Option<BlockId>; Slot::ALL.len()]>,
    figure: Option<(Model, Arc<Moves>, Animator)>,
    /// How far it has been dragged round, and when it was last drawn.
    dragged: f32,
    drawn_at: f32,
    from: Option<f32>,
}

fn on_show(ui: &UiState) -> bool {
    (ui.inventory_open || ui.character_open) && !ui.recipes_open
}

/// Dresses the figure again when what is worn changes; it goes on standing as it stood.
fn dress(player: Res<LocalPlayer>, launch: Res<Launch>, wardrobe: Res<Wardrobe>, mut state: ResMut<Dressed>) {
    let worn: [Option<BlockId>; Slot::ALL.len()] = std::array::from_fn(|i| player.inventory.worn.get(i).copied().flatten().map(|stack| stack.item));
    if !player.joined || state.worn == Some(worn) {
        return;
    }
    let look = crate::figures::look_of(&wardrobe, &launch.content.blocks, &launch.name, &worn);
    let (rig, moves, dyed) = wardrobe.sitter(&look);
    let animator = state.figure.take().map_or_else(|| Animator::new(&rig, &moves, 1, false), |(.., animator)| animator);
    state.figure = Some((Model { rig, paint: Paint::Person(dyed), glows: false }, moves, animator));
    (state.worn, state.drawn_at) = (Some(worn), 0.0);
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
    (icons, things): (Res<HudImages>, crate::figures::Things),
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
    let Some((model, moves, animator)) = &mut state.figure else { return };
    let dt = (now - state.drawn_at).clamp(0.0, 0.1);
    state.drawn_at = now;
    // Where the pointer is from the figure's eyes, in its own heights; ahead without one.
    let toward = window.single().ok().and_then(Window::cursor_position).and_then(|at| {
        let (node, place, _) = dolls.iter().find(|(.., shown)| shown.get())?;
        let middle = place.translation * node.inverse_scale_factor();
        Some((at / scale.0 - middle) / (node.size().y * node.inverse_scale_factor()).max(1.0) + Vec2::new(0.0, 0.32))
    });
    let gaze = toward.unwrap_or(Vec2::ZERO).clamp(Vec2::splat(-1.2), Vec2::splat(1.2));
    let holding = player.inventory.get(player.selected).map(|stack| stack.item);
    let yaw = TURNED + state.dragged;
    // Turned away, they look ahead; else to the pointer, from however they stand.
    let away = (yaw + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
    let aside = if away.abs() < 1.9 { (away + gaze.x * 1.1).clamp(-1.1, 1.1) } else { 0.0 };
    let frame = Frame {
        dt: if settings.reduce_motion { 0.0 } else { dt },
        look: (aside, (-gaze.y * 0.7).clamp(-0.5, 0.5)),
        over: holding.and_then(|_| model.rig.clip("hold")).map(|clip| (clip, None)),
        ..default()
    };
    animator.frame(&model.rig, moves, &frame);
    let mut held = Vec::new();
    let grip = |name: &str| {
        let bone = model.rig.bone(name)?;
        let at = animator.placed[bone];
        Some(Local { turn: at.turn * model.rig.bones[bone].inverse_bind.to_scale_rotation_translation().1, ..at })
    };
    if let Some((instance, bow)) = holding.and_then(|item| things.held(item))
        && let Some(at) = grip(if bow { "grip_l" } else { "grip_r" })
    {
        held.push(Held::Thing(&things.bank, instance(at, 1.0)));
    } else if let (Some((pixels, side)), Some(at)) = (holding.and_then(|item| art(&icons, &images, item)), grip("grip_r")) {
        // Its art runs from its foot at the lower left to its head: laid along the haft.
        let laid = at.turn * Quat::from_rotation_y(std::f32::consts::FRAC_PI_2) * Quat::from_rotation_z(-std::f32::consts::FRAC_PI_4);
        held.push(Held::Art { pixels, side, place: Mat4::from_scale_rotation_translation(Vec3::splat(look.flat), laid, at.place + at.turn * Vec3::NEG_Z * look.flat * 0.34) });
    }
    let globals: Vec<_> = animator.placed.iter().map(|at| at.affine()).collect();
    // Framed the same whatever is worn or held, so nothing shifts as they dress.
    let view = View { yaw, pitch: 0.12, size: SIZE, frame: Some((Vec3::new(0.0, 0.94, 0.0), 1.03)) };
    let pixels = model.draw(&globals, &held, &view, Finish::Painted);
    if let Some(mut image) = images.get_mut(&PICTURE) {
        image.data = Some(pixels);
    }
}
