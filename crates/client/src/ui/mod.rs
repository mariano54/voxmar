//! The interface's shared look and parts: the pixel skin, the widgets screens are built
//! from, the blur behind menus, the sounds buttons make, and typing through the system's
//! input method.

pub mod blur;
pub mod fit;
pub mod ime;
pub mod motion;
pub mod presence;
pub mod skin;
pub mod sound;
pub mod widgets;

use bevy::prelude::*;
use bevy::window::PrimaryWindow;

use crate::settings::Settings;

pub struct UiPlugin;

impl Plugin for UiPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<UiSizes>().add_plugins((widgets::WidgetsPlugin, blur::BlurPlugin, sound::UiSoundPlugin, ime::ImePlugin, presence::PresencePlugin, motion::MotionPlugin))
            .add_systems(Update, (change_font.run_if(resource_changed::<Settings>).after(presence::PresenceSystems), fit_scale));
    }
}

/// The smallest view the interface is laid out for at full size, in logical pixels: every
/// screen fits a 720p window whole.
pub const FULL_SIZE: Vec2 = Vec2::new(1280.0, 720.0);

/// The size the interface is laid out on, in the window's points: the window's own size (the
/// world's camera may draw into a smaller image, the resolution setting, which the interface
/// is not), or without a window (captures, the gate) the image drawn off screen.
pub fn view_size(windows: &Query<&Window, With<PrimaryWindow>>, cameras: &Query<&Camera, With<Camera3d>>) -> Option<Vec2> {
    match windows.single() {
        Ok(window) => Some(Vec2::new(window.width(), window.height())),
        Err(_) => cameras.iter().filter_map(Camera::logical_viewport_size).reduce(Vec2::max),
    }
}

/// The sizes the interface can be drawn at in this window, in percent, for the settings to
/// name: a size asked for that would be drawn ragged or not fit is not one of them.
#[derive(Resource, Default, Clone, PartialEq, Debug)]
pub struct UiSizes {
    /// The one it takes left to itself.
    pub auto: i32,
    /// All, smallest first.
    pub all: Vec<i32>,
}

impl UiSizes {
    fn of(density: f32, view: Vec2) -> Self {
        let drawn = |wanted: f32| (sharp_scale(wanted, density, view) * 100.0).round() as i32;
        let mut all: Vec<i32> = crate::settings::UI_SCALES.iter().filter(|percent| **percent > 0).map(|&percent| drawn(percent as f32 / 100.0)).collect();
        all.dedup();
        Self { auto: drawn(auto_scale(view)), all }
    }
}

/// Draws the interface at the size nearest the setting's that fits the view and draws each
/// texel of its art on a whole number of the screen's pixels. Between those sizes some
/// texels would come out a pixel wider than their neighbours: letters with one thick stem,
/// frames with one thin side.
fn fit_scale(settings: Res<Settings>, windows: Query<&Window, With<PrimaryWindow>>, cameras: Query<&Camera, With<Camera3d>>, mut scale: ResMut<UiScale>, mut sizes: ResMut<UiSizes>, mut was: Local<(f32, Vec2)>) {
    let Some(view) = view_size(&windows, &cameras) else { return };
    // The screen's pixels to one of the interface's.
    let density = match windows.single() {
        Ok(window) => window.scale_factor(),
        Err(_) => cameras.iter().filter_map(Camera::target_scaling_factor).reduce(f32::max).unwrap_or(1.0),
    };
    if *was != (density, view) {
        *was = (density, view);
        sizes.set_if_neq(UiSizes::of(density, view));
    }
    let wanted = if settings.ui_scale == 0 { auto_scale(view) } else { settings.ui_scale.clamp(50, 200) as f32 / 100.0 };
    let wanted = sharp_scale(wanted, density, view);
    if scale.0 != wanted {
        scale.0 = wanted;
    }
}

/// The scale that suits `view` left to itself: a window's height of interface about as tall
/// as a full HD screen's, so the hotbar takes the same share of the screen on any.
fn auto_scale(view: Vec2) -> f32 {
    // Never under full size where that fits.
    (view / AUTO_SIZE).min_element().max((view / FULL_SIZE).min_element().min(1.0))
}

/// The view an interface at full size suits: every screen with air round it.
const AUTO_SIZE: Vec2 = Vec2::new(1760.0, 990.0);

/// The scale nearest `wanted` that puts a whole number of pixels (`density` to a point) in
/// each texel, and no larger than fits `view`.
fn sharp_scale(wanted: f32, density: f32, view: Vec2) -> f32 {
    let texel = skin::PX * density;
    let most = ((view / FULL_SIZE).min_element() * texel + 1e-3).floor();
    // Half way rounds up: too small is harder to read than too large.
    let pixels = (wanted * texel + 0.5).floor().min(most).max(1.0);
    pixels / texel
}

/// Rebuilds the font when the setting changes, and lays every text out again in it.
fn change_font(settings: Res<Settings>, mut fonts: ResMut<Assets<Font>>, mut texts: Query<&mut TextFont>, mut built: Local<Option<skin::InterfaceFont>>) {
    // Startup built the saved choice.
    let current = *built.get_or_insert(settings.font);
    if current == settings.font {
        return;
    }
    *built = Some(settings.font);
    skin::set_font(settings.font, &mut fonts);
    for mut font in &mut texts {
        font.set_changed();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_texel_is_always_whole_pixels() {
        for density in [1.0, 1.25, 1.5, 2.0] {
            for wanted in [0.5, 0.75, 1.0, 1.25, 1.5, 2.0] {
                for view in [Vec2::new(1280.0, 720.0), Vec2::new(1600.0, 1000.0), Vec2::new(2560.0, 1440.0)] {
                    let scale = sharp_scale(wanted, density, view);
                    let pixels = scale * skin::PX * density;
                    assert!((pixels - pixels.round()).abs() < 1e-3 && pixels > 0.9, "{wanted} at {density}: {pixels} pixels a texel");
                    assert!((FULL_SIZE * scale).cmple(view + 0.5).all(), "{wanted} at {density} does not fit {view}");
                }
            }
        }
    }

    #[test]
    fn the_scale_is_the_nearest_that_is_sharp() {
        let full_hd = Vec2::new(1920.0, 1080.0);
        assert_eq!(sharp_scale(0.75, 2.0, full_hd), 0.75, "three pixels a texel on a Retina display");
        assert_eq!(sharp_scale(0.75, 1.0, full_hd), 1.0, "one and a half would be ragged: two");
        assert_eq!(sharp_scale(2.0, 1.0, full_hd), 1.5, "no larger than fits");
        assert_eq!(sharp_scale(1.0, 1.0, Vec2::new(900.0, 600.0)), 0.5, "a small window gets the largest that fits");
    }

    /// What the settings offer is what is drawn: each a different size, and asked for by
    /// its own number drawn at that number.
    #[test]
    fn every_size_offered_is_the_size_drawn() {
        for density in [1.0, 1.25, 1.5, 2.0] {
            for view in [Vec2::new(1280.0, 720.0), Vec2::new(1600.0, 1000.0), Vec2::new(2560.0, 1440.0), Vec2::new(3840.0, 2160.0)] {
                let sizes = UiSizes::of(density, view);
                assert!(sizes.all.windows(2).all(|pair| pair[0] < pair[1]), "{sizes:?}");
                assert!(sizes.all.contains(&sizes.auto) || sizes.auto > 200, "{sizes:?}");
                for size in &sizes.all {
                    assert_eq!((sharp_scale(*size as f32 / 100.0, density, view) * 100.0).round() as i32, *size, "at {density} in {view}");
                }
            }
        }
        assert_eq!(UiSizes::of(1.0, Vec2::new(1920.0, 1080.0)).all, [50, 100, 150]);
    }

    #[test]
    fn left_to_itself_it_grows_with_the_screen() {
        let auto = |width: f32, height: f32, density: f32| {
            let view = Vec2::new(width, height);
            sharp_scale(auto_scale(view), density, view)
        };
        assert_eq!(auto(1280.0, 720.0, 1.0), 1.0, "a small window still gets the size it was laid out for");
        assert_eq!(auto(1920.0, 1080.0, 1.0), 1.0);
        assert_eq!(auto(2560.0, 1440.0, 1.0), 1.5);
        assert_eq!(auto(3840.0, 2160.0, 1.0), 2.0);
        assert_eq!(auto(1920.0, 1080.0, 2.0), 1.0, "a 4K display at twice the density is a full HD one, finer");
    }
}
