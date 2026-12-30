//! `--studio NAME[:SCENE+SCENE...]`: a creature by itself on a clean floor high above the
//! world, with no grass, hand or interface before it, doing what is asked, for judging how
//! it looks and moves in the game's own light. Used with `--capture`, which shoots
//! the first scene, or with `--clip SECONDS` too, which plays the scenes in turn.
//!
//!     --capture out.png --studio wolf:walk --view 90,-8,2.6 --clip 2
//!     --capture out.png --studio wolf:attack+hit+death --view 130,-10,3 --clip 4.5
//!
//! Scenes: `idle`, `look` (it watches the eye), `walk`, `run`, `amble`, `turn`, `stalk`,
//! `circle`, `eat`, `sleep`, `alert`, `warn`, `attack`, `move1` and on (a boss's moves),
//! `hit`, `stagger`, `death`, `herd` (60 of them walking, to measure), `fly`, `glide` and
//! `land` (down out of the air, for what has wings), `wake` (a boss gets up: asleep, then
//! rising), `rear` (between its phases), `hill` (its fore feet a step higher than its hind),
//! `none` (the bare floor). `=SECONDS` after one
//! sets how long it lasts. `--view YAW,PITCH,DISTANCE` puts the eye round it: 0 behind it, 90
//! at its right, 180 before it, in degrees; pitch looks down when negative; blocks away.
//! `--coat N` gives every one of its genes its N-th allele.
//!
//! The creature is a puppet the server knows nothing of: views made here, taken in as the
//! server's are, so everything the client does with a creature is as in play.

use bevy::prelude::*;
use voxmar_engine::creature::brain::Pose;
use voxmar_engine::creature::motion::GRAVITY;
use voxmar_engine::creature::{CreatureDef, Style};
use voxmar_engine::genes::{Gene, GeneKind, Genome};
use voxmar_protocol::{CreatureGone, CreatureView, STAGGERED};

use crate::creatures::Creatures;
use crate::menu::Screen;
use crate::player::LocalPlayer;
use crate::session::Launch;

/// What `--studio`, `--view` and `--coat` ask for.
#[derive(Clone, Debug, Resource)]
pub struct Studio {
    pub name: String,
    pub scenes: Vec<(String, f32)>,
    /// Degrees round and up, and blocks away.
    pub view: Option<[f32; 3]>,
    pub coat: Option<u8>,
}

const SCENES: [&str; 24] = [
    "idle", "look", "walk", "run", "amble", "turn", "stalk", "circle", "eat", "sleep", "alert", "warn", "attack", "hit", "stagger", "death", "herd", "fly", "glide", "land", "rear", "wake", "none", "hill",
];

impl Studio {
    pub fn parse(given: &str) -> Result<Self, String> {
        let (name, scenes) = given.split_once(':').unwrap_or((given, "idle"));
        let scenes = scenes
            .split('+')
            .map(|scene| {
                let (scene, seconds) = scene.split_once('=').map_or((scene, Ok(None)), |(s, t)| (s, t.parse::<f32>().map(Some)));
                let known = SCENES.contains(&scene) || scene.strip_prefix("move").is_some_and(|n| n.parse::<u8>().is_ok_and(|n| n > 0));
                if !known {
                    return Err(format!("--studio: no scene `{scene}` (there are {}, and move1 on)", SCENES.join(", ")));
                }
                let usual = match scene {
                    "hit" => 0.9,
                    "attack" | "death" => 1.9,
                    _ => 2.5,
                };
                Ok((scene.to_owned(), seconds.map_err(|e| format!("--studio: {scene}: {e}"))?.unwrap_or(usual)))
            })
            .collect::<Result<_, _>>()?;
        Ok(Self { name: name.to_owned(), scenes, view: None, coat: None })
    }

    /// Where in a clip a time is: the scene, seconds into it, and how many came before.
    fn at(&self, mut time: f32) -> (usize, f32) {
        let whole: f32 = self.scenes.iter().map(|(_, s)| s).sum();
        time = time.rem_euclid(whole.max(0.1));
        for (i, (_, seconds)) in self.scenes.iter().enumerate() {
            if time < *seconds {
                return (i, time);
            }
            time -= seconds;
        }
        (0, 0.0)
    }
}

/// The puppet's id, past any the server gives, and how high the floor is laid.
const PUPPET: u32 = u32::MAX - 60_000;
const FLOOR: i32 = 180;
/// The studio's lens, degrees from top to bottom: long, so nothing near looms.
const LENS: f32 = 34.0;
/// Half the floor's side, in blocks.
const HALF: i32 = 24;

/// Where the show stands.
#[derive(Resource, Default)]
struct Show {
    middle: Option<Vec3>,
    /// Seconds of the scenes shown, and which one of them all (counting on past the end).
    time: f32,
    scene: Option<(usize, u32)>,
    /// Where the puppet is, which way it faces, and how far it has gone.
    at: Vec3,
    yaw: f32,
    struck: bool,
    died: bool,
    count: u32,
    rolling: bool,
    /// How far a lunge has carried it from there; the eye follows a little behind.
    lunged: f32,
    follows: f32,
}

pub struct StudioPlugin(pub Studio);

impl Plugin for StudioPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(self.0.clone())
            .add_systems(Startup, |mut creatures: ResMut<Creatures>| creatures.only_from = PUPPET)
            .init_resource::<Show>()
            .add_systems(Update, (lay, bare_hand, perform).chain().before(crate::creatures::ShowCreatures).run_if(in_state(Screen::InGame)))
            .add_systems(PostUpdate, look.run_if(in_state(Screen::InGame)).before(crate::render::update_environment).before(TransformSystems::Propagate).before(bevy::camera::CameraUpdateSystems));
    }
}

/// Lays the floor and keeps the player under it, out of sight.
fn lay(studio: Res<Studio>, mut show: ResMut<Show>, mut player: ResMut<LocalPlayer>, mut console: ResMut<crate::hud::console::Console>) {
    if !player.joined {
        return;
    }
    if show.middle.is_none() {
        let middle = IVec3::new(player.position.x.floor() as i32, FLOOR, player.position.z.floor() as i32);
        show.at = middle.as_vec3() + Vec3::new(0.5, 0.0, 0.5);
        show.middle = Some(show.at);
        let (a, b) = (middle - IVec3::new(HALF, 1, HALF), middle + IVec3::new(HALF, -1, HALF));
        console.run_when_joined(vec![
            "/gamemode creative".into(),
            format!("/tp {} {} {}", show.at.x, FLOOR - 14, show.at.z),
            format!("/fill {} {} {} {} {} {} packed_earth", a.x, a.y, a.z, b.x, b.y, b.z),
        ]);
        if studio.scenes.iter().any(|(s, _)| s == "hill") {
            console.run_when_joined(vec![format!("/fill {} {} {} {} {} {} packed_earth", a.x, FLOOR, a.z, b.x, FLOOR, middle.z - 1)]);
        }
    }
    player.flying = true;
    player.velocity = Vec3::ZERO;
}

/// Nothing is drawn in the hand.
fn bare_hand(mut handled: ResMut<crate::held::Handled>) {
    if handled.0.is_some() {
        handled.0 = None;
    }
}

/// Genes with every allele the `coat`-th, or the wild kind's.
fn genes(def: &CreatureDef, coat: Option<u8>) -> [u16; voxmar_engine::genes::MOST] {
    let genome = Genome(
        def.genes
            .iter()
            .map(|gene| match &gene.kind {
                GeneKind::Alleles(alleles) => {
                    let n = coat.unwrap_or(0).min(alleles.len().saturating_sub(1) as u8);
                    Gene::Pair(n, n)
                }
                GeneKind::Number { mean, .. } => Gene::Number(*mean),
            })
            .collect(),
    );
    voxmar_engine::genes::pack(&genome)
}

fn perform(time: Res<Time>, studio: Res<Studio>, launch: Res<Launch>, capture: Res<crate::capture::Capture>, mut show: ResMut<Show>, mut creatures: ResMut<Creatures>, mut exit: MessageWriter<AppExit>) {
    let Some(middle) = show.middle else { return };
    let Some(species) = launch.content.creatures.find(&studio.name) else {
        error!("--studio: no creature called `{}`", studio.name);
        exit.write(AppExit::error());
        return;
    };
    let creature = launch.content.creatures.get(species);
    let def = &creature.def;
    let dt = time.delta_secs();
    // The scenes begin again as a clip does; until then it warms up in the first of them.
    if capture.rolling() && !show.rolling {
        (show.rolling, show.time) = (true, 0.0);
    } else {
        show.time += dt;
    }
    let whole: f32 = studio.scenes.iter().map(|(_, s)| s).sum();
    let (index, into) = if show.rolling { studio.at(show.time) } else { (0, show.time % studio.scenes[0].1) };
    let scene = (index, (show.time / if show.rolling { whole } else { studio.scenes[0].1 }) as u32);
    let (name, seconds) = &studio.scenes[index];
    if show.scene != Some(scene) {
        if show.died {
            show.count += 1;
        }
        (show.scene, show.struck, show.died) = (Some(scene), false, false);
        show.at.z -= std::mem::take(&mut show.lunged);
        // Scene after scene of charges would carry it off the floor.
        if show.at.distance(middle) > HALF as f32 * 0.3 && !matches!(name.as_str(), "walk" | "run" | "amble" | "stalk" | "herd") {
            show.at = middle;
        }
        show.follows = 0.0;
        show.yaw = 0.0;
    }
    let id = PUPPET + show.count;
    let mut view = CreatureView {
        id,
        species,
        position: show.at,
        velocity: Vec3::ZERO,
        yaw: show.yaw,
        pose: Pose::Idle,
        tell: 0,
        health: def.health,
        scale: 1.0,
        seed: 1 + show.count,
        kept: false,
        owner: None,
        young: false,
        ready: false,
        trust: 0,
        genes: genes(def, studio.coat),
    };
    let attack = |index: usize| if index == 0 { def.attack.as_ref() } else { def.moves.get(index - 1).map(|m| &m.attack) };
    match name.as_str() {
        "walk" | "run" | "amble" | "stalk" | "herd" => {
            let pace = pace_of(name, def);
            show.at -= Vec3::Z * pace * dt;
            // Round again before it runs off the floor.
            if show.at.z < middle.z - HALF as f32 + 2.0 {
                show.at.z += 2.0 * HALF as f32 - 4.0;
            }
            (view.position, view.velocity) = (show.at, Vec3::NEG_Z * pace);
            if name == "stalk" {
                view.pose = Pose::Crouched;
            }
            // One that hops is lifted by the server, hop by hop, as its body goes.
            if def.movement.style == Style::Hopper {
                let left = def.movement.jump.min(6.0) * 0.75;
                let aloft = show.time % (2.0 * left / GRAVITY + 0.05);
                view.velocity.y = (left - GRAVITY * aloft).max(-left);
                view.position.y += (left * aloft - GRAVITY * aloft * aloft * 0.5).max(0.0);
            }
        }
        "fly" | "glide" => {
            // Round and round over the floor; a glide goes down as it goes.
            let (round, pace) = (HALF as f32 * 0.4, if def.movement.fly > 0.0 { def.movement.fly } else { def.movement.run });
            let angle = show.time * pace / round;
            let sink = if name == "glide" { -0.8 } else { 0.0 };
            let up = if name == "glide" { 3.0 - 0.8 * into } else { 2.0 + 0.25 * (into * 1.7).sin() };
            view.position = middle + Vec3::new(angle.sin() * round, up.max(0.4), angle.cos() * round);
            view.yaw = angle + std::f32::consts::FRAC_PI_2;
            view.velocity = Vec3::new(angle.cos(), 0.0, -angle.sin()) * pace + Vec3::Y * sink;
            show.at = view.position;
        }
        "land" => {
            // Down out of the air ahead of the floor's middle, and standing.
            let left = (1.2 - into).max(0.0);
            view.position = middle + Vec3::new(0.0, left * 2.0, left * 2.4);
            view.velocity = if left > 0.0 { Vec3::new(0.0, -2.0, -2.4) } else { Vec3::ZERO };
        }
        "wake" | "rear" => {
            if name == "wake" && !show.died {
                // Seen for the first time as it rises, as one that has slept is.
                creatures.receive(vec![], vec![CreatureGone { id: id.saturating_sub(1), died: false }, CreatureGone { id, died: false }]);
                show.count += 1;
                show.died = true;
            }
            view.id = PUPPET + show.count;
            if name == "wake" || into > 0.4 {
                view.tell = voxmar_protocol::REARING;
            }
        }
        "hill" => {
            show.at = middle + Vec3::new(0.0, 1.0, -0.4);
            view.position = show.at;
        }
        "none" => {
            creatures.receive(vec![], vec![CreatureGone { id, died: false }]);
            return;
        }
        "circle" => {
            // Round a point ahead of it, facing it all the while, as a hunter does the player.
            let (round, pace) = (2.6, def.movement.run * 0.55);
            let angle = into * pace / round;
            let from = Vec3::new(angle.sin(), 0.0, angle.cos());
            (view.position, view.yaw) = (middle + from * round, angle);
            view.velocity = Vec3::new(angle.cos(), 0.0, -angle.sin()) * pace;
        }
        "turn" => {
            view.yaw = if into < seconds * 0.5 { std::f32::consts::FRAC_PI_2 * 1.4 } else { 0.0 };
        }
        "eat" => view.pose = Pose::Grazing,
        "sleep" => view.pose = Pose::Resting,
        "alert" => view.pose = Pose::Alert,
        "warn" => view.pose = Pose::Warning,
        "stagger" if into < 1.4 => view.tell = STAGGERED,
        "hit" => {
            if into > 0.15 && !show.struck {
                show.struck = true;
                let damage = (def.health / 4).max(1);
                creatures.struck(id, damage, voxmar_engine::combat::Blow::Beat, false, time.elapsed_secs());
            }
        }
        "death" => {
            if into > 0.3 && !show.died {
                show.died = true;
                creatures.struck(id, def.health, voxmar_engine::combat::Blow::Beat, true, time.elapsed_secs());
                creatures.receive(vec![], vec![CreatureGone { id, died: true }]);
            }
            if show.died {
                return;
            }
        }
        name if name == "attack" || name.starts_with("move") => {
            let index = name.strip_prefix("move").and_then(|n| n.parse::<usize>().ok()).unwrap_or(0);
            let windup = attack(index).and_then(|a| a.windup).unwrap_or(launch.content.combat.feel.creature_windup);
            let lunge = attack(index).and_then(|a| a.lunge).unwrap_or(1.2);
            if (0.35..0.35 + windup).contains(&into) {
                (view.pose, view.tell) = (Pose::Attacking, index as u8);
            } else if into >= 0.35 + windup {
                // Its lunge, as the server moves it: over a tenth of a second or so.
                let after = into - 0.35 - windup;
                let charge = attack(index).and_then(|a| a.charge);
                let gone = charge.map_or((after / 0.12).min(1.0) * lunge * 0.6, |c| (after * c.speed).min(c.distance.min(12.0)));
                if let Some(charge) = charge.filter(|c| after * c.speed < c.distance.min(12.0)) {
                    view.velocity = Vec3::NEG_Z * charge.speed;
                }
                view.position = show.at + Vec3::NEG_Z * gone;
                show.lunged = gone;
            }
        }
        _ => {}
    }
    if name == "herd" {
        let views = (0..60).map(|i| {
            let off = Vec3::new((i % 10) as f32 * 2.2 - 10.0, 0.0, (i / 10) as f32 * 2.6 - 6.0);
            CreatureView { id: id + 100 + i, position: view.position + off, seed: i, ..view }
        });
        creatures.receive(views.collect(), vec![]);
    } else {
        creatures.receive(vec![view], vec![]);
    }
}

fn pace_of(scene: &str, def: &CreatureDef) -> f32 {
    match scene {
        "run" => def.movement.run,
        "amble" => def.movement.walk * 0.45,
        "stalk" => def.movement.walk * 0.5,
        _ => def.movement.walk,
    }
}

/// Puts the eye round it.
fn look(studio: Res<Studio>, launch: Res<Launch>, mut show: ResMut<Show>, time: Res<Time>, mut camera: Query<(&mut Transform, &mut Projection), With<Camera3d>>) {
    let (Some(middle), Ok((mut transform, mut projection))) = (show.middle, camera.single_mut()) else { return };
    let size = launch.content.creatures.find(&studio.name).map_or((1.0, 1.0), |id| launch.content.creatures.get(id).def.body.size);
    let [round, up, away] = studio.view.unwrap_or([125.0, -10.0, 2.9 * size.1.max(size.0 * 1.5)]);
    let turn = Quat::from_rotation_y(round.to_radians()) * Quat::from_rotation_x(up.to_radians());
    if let Projection::Perspective(lens) = &mut *projection {
        lens.fov = LENS.to_radians();
    }
    let circling = show.scene.is_some_and(|(index, _)| studio.scenes[index].0 == "circle");
    let lunged = show.lunged;
    show.follows += (lunged - show.follows) * (6.0 * time.delta_secs()).min(1.0);
    let at = if circling { middle } else { show.at - Vec3::Z * show.follows } + Vec3::Y * size.1 * 0.5;
    transform.rotation = turn;
    transform.translation = at + turn * Vec3::Z * away;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scenes_are_read_and_come_in_turn() {
        let studio = Studio::parse("wolf:walk=1.5+attack+death=2").unwrap();
        assert_eq!(studio.name, "wolf");
        assert_eq!(studio.at(0.5), (0, 0.5));
        assert_eq!(studio.at(2.0).0, 1);
        assert_eq!(studio.at(4.0).0, 2);
        assert_eq!(studio.at(6.0).0, 0, "round again");
        assert_eq!(Studio::parse("fox").unwrap().scenes[0].0, "idle");
        assert!(Studio::parse("fox:dance").unwrap_err().contains("dance"));
        assert!(Studio::parse("rootmother:move2").is_ok());
    }
}
