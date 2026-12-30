//! The interface's motion: short eased movements that say where a thing came from and that
//! it was felt. Nothing here moves layout: a node is drawn moved or grown by its
//! [`UiTransform`], so what is around it stands still and what is at rest costs nothing (the
//! component goes with the movement). Reduce Motion (`Settings::reduce_motion`) shows
//! everything where it ends up.

use bevy::prelude::*;
use bevy::ui::{UiTransform, Val2};

use crate::settings::Settings;

pub struct MotionPlugin;

impl Plugin for MotionPlugin {
    fn build(&self, app: &mut App) {
        // Before layout places nodes, after whatever spawned or struck them this frame.
        app.add_systems(PostUpdate, (arrive, bounce).before(bevy::ui::UiSystems::Prepare));
    }
}

/// Starts fast and settles.
pub fn ease_out(t: f32) -> f32 {
    1.0 - (1.0 - t.clamp(0.0, 1.0)).powi(3)
}

/// Goes a little past its place and comes back to it.
pub fn ease_back(t: f32) -> f32 {
    const OVER: f32 = 1.4;
    let t = t.clamp(0.0, 1.0) - 1.0;
    1.0 + (OVER + 1.0) * t.powi(3) + OVER * t.powi(2)
}

/// A node coming in: from `from` (screen pixels from its place) and `scale` of its size to
/// where it belongs, over `seconds`, after `delay` out of sight.
#[derive(Component, Clone, Copy, Debug)]
pub struct Arrive {
    from: Vec2,
    scale: f32,
    delay: f32,
    seconds: f32,
    age: f32,
}

impl Arrive {
    /// A card rising into place.
    pub fn rise() -> Self {
        Self { from: Vec2::new(0.0, 14.0), scale: 0.97, delay: 0.0, seconds: 0.18, age: 0.0 }
    }

    /// A note sliding in from the side `from` pixels away.
    pub fn slide(from: Vec2) -> Self {
        Self { from, scale: 1.0, delay: 0.0, seconds: 0.22, age: 0.0 }
    }

    /// A small thing growing into place, a tooltip or a mark.
    pub fn pop() -> Self {
        Self { from: Vec2::ZERO, scale: 0.8, delay: 0.0, seconds: 0.12, age: 0.0 }
    }

    /// `seconds` later, as the next of several in turn.
    pub fn after(self, seconds: f32) -> Self {
        Self { delay: seconds, ..self }
    }
}

fn arrive(mut commands: Commands, time: Res<Time<Real>>, settings: Res<Settings>, mut nodes: Query<(Entity, &mut Arrive, &mut UiTransform)>) {
    for (entity, mut arrive, mut transform) in &mut nodes {
        // Its first frame shows where it starts, whatever that frame took to make.
        let first = arrive.is_added();
        if !first {
            arrive.age += time.delta_secs();
        }
        let t = (arrive.age - arrive.delay) / arrive.seconds;
        if settings.reduce_motion || t >= 1.0 {
            *transform = UiTransform::IDENTITY;
            commands.entity(entity).remove::<Arrive>();
            continue;
        }
        // Waiting its turn, it is not there yet.
        let scale = if t < 0.0 { 0.0 } else { arrive.scale + (1.0 - arrive.scale) * ease_back(t) };
        *transform = moved(arrive.from * (1.0 - ease_out(t)), scale);
    }
}

/// A node struck: it swells by `by` of its size and settles, as an icon does when its
/// stack grows.
#[derive(Component, Clone, Copy, Debug)]
pub struct Bounce {
    by: f32,
    age: f32,
}

impl Bounce {
    const SECONDS: f32 = 0.22;

    pub fn by(by: f32) -> Self {
        Self { by, age: 0.0 }
    }
}

fn bounce(mut commands: Commands, time: Res<Time<Real>>, settings: Res<Settings>, mut nodes: Query<(Entity, &mut Bounce, &mut UiTransform)>) {
    for (entity, mut bounce, mut transform) in &mut nodes {
        bounce.age += time.delta_secs();
        let t = bounce.age / Bounce::SECONDS;
        if settings.reduce_motion || t >= 1.0 {
            *transform = UiTransform::IDENTITY;
            commands.entity(entity).remove::<Bounce>();
            continue;
        }
        *transform = moved(Vec2::ZERO, 1.0 + bounce.by * (1.0 - ease_out(t)));
    }
}

/// Drawn `by` screen pixels from its place, at `scale` of its size.
pub fn moved(by: Vec2, scale: f32) -> UiTransform {
    UiTransform { translation: Val2::px(by.x, by.y), scale: Vec2::splat(scale), ..UiTransform::IDENTITY }
}

/// A whole number counting up to what it stands for, for readouts that change in steps:
/// experience earned.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RollUp(f32);

impl RollUp {
    /// How fast it closes on its number, a share of what is left a second.
    const PACE: f32 = 9.0;

    /// Moves toward `to`, or lands on it `at_once`; it goes down at once too, a new number
    /// being no loss to watch.
    pub fn step(&mut self, to: u32, dt: f32, at_once: bool) {
        let left = to as f32 - self.0;
        // The last step lands: a count never stops short of its number.
        self.0 = if at_once || left < 0.6 { to as f32 } else { self.0 + left * (1.0 - (-Self::PACE * dt).exp()) };
    }

    /// The number to show now.
    pub fn shown(self) -> u32 {
        self.0 as u32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn eases_start_and_end_in_place() {
        for ease in [ease_out, ease_back] {
            assert!(ease(0.0).abs() < 1e-5 && (ease(1.0) - 1.0).abs() < 1e-5);
            assert!((ease(2.0) - 1.0).abs() < 1e-5, "past the end it stays");
        }
        assert!((1..10).any(|i| ease_back(i as f32 / 10.0) > 1.0), "it goes past its place and comes back");
    }

    #[test]
    fn a_roll_up_lands_on_its_number() {
        let mut roll = RollUp::default();
        let mut last = 0;
        for _ in 0..200 {
            roll.step(125, 1.0 / 60.0, false);
            assert!((last..=125).contains(&roll.shown()), "it only climbs");
            last = roll.shown();
        }
        assert_eq!(last, 125);
        roll.step(40, 0.0, false);
        assert_eq!(roll.shown(), 40, "a smaller number shows at once");
        roll.step(90, 0.0, true);
        assert_eq!(roll.shown(), 90, "Reduce Motion shows it at once");
    }
}
