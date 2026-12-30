//! The cover shown while joining a world, until the ground under the player has arrived
//! and been meshed. Behind it plays a pre-rendered flight over a world, softened and tinted
//! blue: `assets/ui/loading.png`, a sheet of frames (see `REEL`), crossfaded so a few
//! frames a second move smoothly. Without the sheet the cover is plain.

use bevy::prelude::*;
use voxmar_engine::coords::ColumnPos;

use super::Screen;
use crate::lang::Locale;
use crate::ui::skin::{PX, Piece};
use crate::ui::widgets::{BODY, GOLD, LARGE, SOFT, UiFont, shadowed, window};
use crate::ui::widgets::space;
use crate::net::Net;
use crate::player::LocalPlayer;
use crate::world::ClientWorld;

pub struct LoadingPlugin;

impl Plugin for LoadingPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(Screen::InGame), spawn).add_systems(Update, (update, play_reel).run_if(in_state(Screen::InGame)));
    }
}

#[derive(Component)]
pub struct Cover;

/// Keeps the cover up once the world has loaded (`--loading`, to capture it).
#[derive(Resource)]
pub struct HoldCover;
#[derive(Component)]
struct Title;
#[derive(Component)]
struct Detail;
/// The sliding bar showing that something is happening.
#[derive(Component)]
struct Pulse;

/// The loading reel's sheet: frames left to right, then top to bottom, each this many
/// pixels, shown this many a second.
const REEL: &str = "ui/loading.png";
const REEL_COLUMNS: u32 = 6;
const REEL_FRAMES: u32 = 36;
const REEL_FRAME: Vec2 = Vec2::new(320.0, 180.0);
const REEL_FPS: f32 = 6.0;

/// A layer of the reel: the frame it shows, or the next one fading in over it.
#[derive(Component)]
struct ReelLayer {
    next: bool,
}

const BAR: f32 = 110.0 * PX;
const PULSE: f32 = 30.0 * PX;

fn spawn(mut commands: Commands, font: Res<UiFont>, assets: Res<AssetServer>) {
    let font = &font.0;
    let reel: Option<Handle<Image>> = voxmar_server::assets_dir().join(REEL).is_file().then(|| assets.load(REEL));
    let root = Node {
        position_type: PositionType::Absolute,
        width: Val::Percent(100.0),
        height: Val::Percent(100.0),
        flex_direction: FlexDirection::Column,
        justify_content: JustifyContent::Center,
        align_items: AlignItems::Center,
        row_gap: Val::Px(space::GAP),
        ..default()
    };
    // Above the HUD and the settings panel, which may open meanwhile.
    let cover = (Cover, DespawnOnExit(Screen::InGame), root, BackgroundColor(Color::srgb(0.05, 0.055, 0.085)), GlobalZIndex(2));
    commands.spawn(cover).with_children(|cover| {
        let full = || Node { position_type: PositionType::Absolute, width: Val::Percent(100.0), height: Val::Percent(100.0), ..default() };
        for next in [false, true].into_iter().filter(|_| reel.is_some()) {
            let image = ImageNode { image: reel.clone().unwrap_or_default(), image_mode: NodeImageMode::Stretch, rect: Some(frame_rect(0)), ..default() };
            cover.spawn((full(), image, ReelLayer { next }));
        }
        // A wash of night blue over the reel, deepest where the words are, keeps them readable.
        let night = |alpha: f32| Color::srgba(0.03, 0.05, 0.12, alpha);
        let wash = LinearGradient::to_bottom(vec![ColorStop::percent(night(0.25), 0.0), ColorStop::percent(night(0.60), 50.0), ColorStop::percent(night(0.45), 100.0)]);
        cover.spawn((full(), BackgroundGradient::from(wash)));
        let logo = Piece::Logo.size();
        cover.spawn((Node { width: Val::Px(logo.x), height: Val::Px(logo.y), margin: UiRect::bottom(Val::Px(space::OUTER)), ..default() }, Piece::Logo.image()));
        cover.spawn((Title, shadowed(font, "", LARGE, GOLD)));
        cover.spawn((Detail, shadowed(font, "", BODY, SOFT)));
        let track = Node {
            width: Val::Px(BAR),
            height: Val::Px(8.0 * PX),
            margin: UiRect::top(Val::Px(space::SECTION)),
            padding: UiRect::all(Val::Px(2.0 * PX)),
            ..default()
        };
        let pulse = Node { width: Val::Px(PULSE), height: Val::Percent(100.0), ..default() };
        // Its shadow is a window's: drawn first here, its pipeline is built behind the cover
        // rather than on the frame the first window opens.
        cover.spawn((track, Piece::Meter.image(), window().2)).with_child((Pulse, pulse, Piece::Bar.image()));
    });
}

/// Where frame `index` sits in the reel's sheet.
fn frame_rect(index: u32) -> Rect {
    let (column, row) = (index % REEL_COLUMNS, index / REEL_COLUMNS);
    let min = Vec2::new(column as f32, row as f32) * REEL_FRAME;
    Rect::from_corners(min, min + REEL_FRAME)
}

/// Plays the reel: one layer shows a frame and the other fades the next in over it.
fn play_reel(time: Res<Time>, mut layers: Query<(&ReelLayer, &mut ImageNode)>) {
    // Forwards, then back, so the end never jumps to the start.
    let at = time.elapsed_secs() * REEL_FPS;
    let step = at as u32 % (2 * REEL_FRAMES - 2);
    let frame = |step: u32| if step < REEL_FRAMES { step } else { 2 * REEL_FRAMES - 2 - step };
    let fade = at.fract();
    for (layer, mut image) in &mut layers {
        let index = if layer.next { frame((step + 1) % (2 * REEL_FRAMES - 2)) } else { frame(step) };
        image.rect = Some(frame_rect(index));
        image.color = Color::WHITE.with_alpha(if layer.next { fade } else { 1.0 });
    }
}

/// Columns on each side of the player's that must be built before the cover lifts, and
/// seconds everything must have been ready before it does.
const NEAR: i32 = 2;
const SETTLE: f32 = 0.4;

/// When the cover went up and each thing it waits for first came, for the log: what a slow
/// join was waiting on. By the clock on the wall, not the game's: that one counts a frame as
/// a quarter of a second at most, and a join's longest frames are what there is to see.
#[derive(Default)]
struct Reached {
    cover: Option<Entity>,
    up: f32,
    joined: Option<f32>,
    ground: Option<f32>,
    weather: Option<f32>,
    frames: u32,
    longest: f32,
}

impl Reached {
    fn note(&mut self, cover: Entity, now: f32, frame: f32, joined: bool, ground: bool, weather: bool) {
        if self.cover != Some(cover) {
            *self = Self { cover: Some(cover), up: now, ..Self::default() };
        } else {
            self.frames += 1;
            self.longest = self.longest.max(frame);
        }
        for (at, come) in [(&mut self.joined, joined), (&mut self.ground, ground), (&mut self.weather, weather)] {
            if come {
                at.get_or_insert(now);
            }
        }
    }

    fn told(&self, now: f32) -> String {
        let after = |at: Option<f32>| at.map_or("never".to_owned(), |at| format!("{:.1} s", at - self.up));
        let (joined, ground, weather) = (after(self.joined), after(self.ground), after(self.weather));
        let (frames, longest) = (self.frames, self.longest * 1000.0);
        format!("loading: in the world after {:.1} s (joined {joined}, ground {ground}, weather {weather}; {frames} frames, the longest {longest:.0} ms)", now - self.up)
    }
}

#[allow(clippy::too_many_arguments)]
fn update(
    mut commands: Commands,
    time: Res<Time>,
    real: Res<Time<Real>>,
    net: Res<Net>,
    player: Res<LocalPlayer>,
    world: Res<ClientWorld>,
    cover: Query<Entity, With<Cover>>,
    mut title: Query<&mut Text, (With<Title>, Without<Detail>)>,
    mut detail: Query<&mut Text, (With<Detail>, Without<Title>)>,
    mut pulse: Query<&mut Node, With<Pulse>>,
    locale: Res<Locale>,
    hold: Option<Res<HoldCover>>,
    weather_ready: Res<crate::weather::WeatherReady>,
    mut ready_since: Local<Option<f32>>,
    mut reached: Local<Reached>,
) {
    let Ok(cover) = cover.single() else { return };
    // Ready when the ground around the player is built (every column within NEAR of theirs)
    // and the sky shows the world's real weather, then a moment more for what draws first
    // to settle behind the cover; so the game never opens on a half-built ground or a fair
    // sky that turns into the weather a second later.
    let ground = ColumnPos::of_block(player.position.floor().as_ivec3());
    let near = (-NEAR..=NEAR).flat_map(|dx| (-NEAR..=NEAR).map(move |dz| ColumnPos(ground.0 + IVec2::new(dx, dz))));
    let built = player.joined && near.into_iter().all(|column| world.voxels.contains(column)) && world.stats.chunk_entities > 0;
    let weather = weather_ready.0;
    let now = time.elapsed_secs();
    reached.note(cover, real.elapsed_secs(), real.delta_secs(), player.joined, built, weather);
    if !(built && weather) {
        *ready_since = None;
    } else if hold.is_none() && now - *ready_since.get_or_insert(now) > SETTLE {
        commands.entity(cover).despawn();
        info!("{}", reached.told(real.elapsed_secs()));
        return;
    }
    let (heading, message) = match (player.joined, net.is_remote(), built) {
        (false, true, _) => ("loading.joining", "loading.joining.detail"),
        (false, false, _) => ("loading.opening", "loading.opening.detail"),
        (true, _, false) => ("loading.building", "loading.building.detail"),
        (true, _, true) => ("loading.building", "loading.weather.detail"),
    };
    let (heading, message) = (locale.get(heading), locale.get(message));
    if let Ok(mut text) = title.single_mut()
        && text.0 != heading
    {
        heading.clone_into(&mut text.0);
    }
    if let Ok(mut text) = detail.single_mut()
        && text.0 != message
    {
        message.clone_into(&mut text.0);
    }
    if let Ok(mut node) = pulse.single_mut() {
        // Back and forth along the track.
        let phase = (time.elapsed_secs() * 1.4).sin() * 0.5 + 0.5;
        node.left = Val::Px((phase * (BAR - 4.0 * PX - PULSE) / PX).round() * PX);
    }
}
