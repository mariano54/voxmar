//! Each frame's schedules run on the thread that starts them.
//!
//! Bevy's own executor hands every system of a schedule to a pool of threads. The render
//! world alone runs some three hundred systems a frame, nearly all of them microseconds
//! long, and for each a sleeping thread was woken and the waking thread went to sleep: half
//! of the time the render thread spent waiting, no thread of the game was running at all
//! (a wall-clock profile of the default spawn, 2026-12-30). On a machine that is building
//! beside the game each of those wakings waits its turn for a processor, and a frame of 5 ms
//! took 12 to 17 (p99 25 to 37). One after another they take less time than the handing over
//! did: 5.1 to 2.7 ms in a forest, 3.6 to 2.8 in a village, 8 on the busy machine. The main
//! and render worlds still run beside each other, and work worth splitting still splits
//! inside its own system.

use bevy::ecs::schedule::{MultiThreadedExecutor, ScheduleLabel, Schedules, SingleThreadedExecutor};
use bevy::prelude::*;
use bevy::render::view::{ExtractedWindows, WindowSurfaces, need_surface_configuration};
use bevy::render::{Render, RenderApp, RenderScheduleOrder};

/// Whether a window's surface must be made on the main thread, as on Apple's systems: Bevy's
/// executor sends the system that makes it there, which the render thread cannot by itself.
const SURFACES_ON_MAIN: bool = cfg!(any(target_os = "macos", target_os = "ios"));

pub struct SchedulesPlugin;

impl Plugin for SchedulesPlugin {
    fn build(&self, _: &mut App) {}

    // Once every plugin has added its systems.
    fn finish(&self, app: &mut App) {
        on_one_thread(app.world_mut());
        let Some(render) = app.get_sub_app_mut(RenderApp) else { return };
        on_one_thread(render.world_mut());
        if SURFACES_ON_MAIN {
            choose_executor_for_surfaces(render.world_mut());
        }
    }
}

fn on_one_thread(world: &mut World) {
    for (_, schedule) in world.resource_mut::<Schedules>().iter_mut() {
        schedule.set_executor(SingleThreadedExecutor::new());
    }
}

/// Runs before `Render`, to give it Bevy's executor for the frames in which a window's
/// surface is made or changes.
#[derive(ScheduleLabel, Clone, Debug, PartialEq, Eq, Hash)]
struct BeforeRender;

fn choose_executor_for_surfaces(world: &mut World) {
    let mut schedule = Schedule::new(BeforeRender);
    schedule.set_executor(SingleThreadedExecutor::new()).add_systems(for_surfaces);
    world.add_schedule(schedule);
    let mut order = world.resource_mut::<RenderScheduleOrder>();
    let render = Render.intern();
    let at = order.labels.iter().position(|&label| label == render).expect("the render world runs Render");
    order.labels.insert(at, BeforeRender.intern());
}

fn for_surfaces(windows: Res<ExtractedWindows>, surfaces: Res<WindowSurfaces>, mut schedules: ResMut<Schedules>, mut parallel: Local<bool>) {
    let needed = need_surface_configuration(windows, surfaces);
    if needed == *parallel {
        return;
    }
    *parallel = needed;
    let Some(schedule) = schedules.get_mut(Render) else { return };
    if needed {
        schedule.set_executor(MultiThreadedExecutor::new());
    } else {
        schedule.set_executor(SingleThreadedExecutor::new());
    }
}
