//! Other players, drawn as people (`people`, docs/models.md): a body of their own by their
//! name (`people.ron`'s `player`), wearing what they wear, with what is in their hand held in
//! their right fist. Each follows where the server says they are, eased in, and moves as they
//! do (`creature_anim`): walking, running, leaping, falling, swimming, climbing, sitting,
//! their head turned where they look. Their fight is shown as the server has it
//! (`PlayerView::fight`): each class of weapon's own blow, wound up as long as it winds and
//! struck as it lands, the guard held behind a shield or the weapon, a bow drawn and loosed.

use bevy::camera::visibility::NoFrustumCulling;
use bevy::math::Affine3A;
use bevy::mesh::skinning::{SkinnedMesh, SkinnedMeshInverseBindposes};
use bevy::prelude::*;
use rustc_hash::FxHashMap;
use serde::Deserialize;
use voxmar_engine::block::{BlockId, BlockRegistry};
use voxmar_engine::combat::CombatRegistry;
use voxmar_engine::content::ContentFile;
use voxmar_engine::creature::people::PersonLook;
use voxmar_engine::creature::pose::Local;
use voxmar_protocol::{Busy, FightView, PlayerId, PlayerView, WORN_SEEN};

use crate::breaking::sky_light;
use crate::creature_anim::{Animator, Blow, Frame};
use crate::creature_rig::BodyLight;
use crate::drops::block_light;
use crate::held::Catalog;
use crate::held::book::Grip;
use crate::menu::Screen;
use crate::net::RemotePlayers;
use crate::people::{Dressed, PersonMaterial, Wardrobe};
use crate::render::items::{ItemModel, ItemModels, Shape};
use crate::render::models::{ModelBank, ModelInstance, ModelInstances, Place};
use crate::session::Launch;
use crate::world::ClientWorld;

pub const FILE: &str = "player_look.ron";

/// Further than this from where the server says they are, a player is shown there at once
/// (a teleport) rather than eased toward it.
const SNAP: f32 = 8.0;

/// How much larger than in a player's own view a modelled thing is in another's hand.
const HELD_SCALE: f32 = 1.4;

/// How other players are shown moving (`player_look.ron`); how they look is `people.ron`'s.
#[derive(Resource, Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlayerLook {
    pub follow: f32,
    pub turn: f32,
    /// How much of their look up and down their head takes, and the most of it (degrees).
    pub look: f32,
    pub look_most: f32,
    /// Seconds a blow is brought down and gathered in from, after it lands.
    pub strike: f32,
    /// Seconds after a fight they stand ready for more.
    pub wary: f32,
    /// How wide what is in their hand is drawn: flat things, and blocks.
    pub flat: f32,
    pub block: f32,
}

impl PlayerLook {
    /// Reads every package's file in order, the last one giving the look, and refuses one
    /// that cannot be drawn.
    pub fn load(files: &[ContentFile]) -> Result<Self, String> {
        let mut look = None;
        for file in files.iter().filter(|f| f.name == FILE) {
            look = Some(ron::from_str::<PlayerLook>(&file.source).map_err(|e| format!("{}/{FILE}: {e}", file.package))?);
        }
        let look = look.ok_or(format!("no package gives {FILE}"))?;
        look.check().map_err(|e| format!("{FILE}: {e}"))?;
        Ok(look)
    }

    pub fn check(&self) -> Result<(), String> {
        let numbers = [
            ("follow", self.follow, 1.0, 60.0),
            ("turn", self.turn, 1.0, 60.0),
            ("look", self.look, 0.0, 1.0),
            ("look_most", self.look_most, 0.0, 90.0),
            ("strike", self.strike, 0.1, 2.0),
            ("wary", self.wary, 0.0, 60.0),
            ("flat", self.flat, 0.05, 1.5),
            ("block", self.block, 0.05, 1.5),
        ];
        for (name, value, least, most) in numbers {
            if !(least..=most).contains(&value) {
                return Err(format!("`{name}` must be {least} to {most}, not {value}"));
            }
        }
        Ok(())
    }
}

/// The clips a player's fight and ways of getting about are shown by.
#[derive(Clone, Debug, Default)]
struct Clips {
    /// By a weapon class's name; a sword's second blow comes back the other way.
    blows: FxHashMap<String, Vec<usize>>,
    other: Option<usize>,
    draw: Option<usize>,
    loose: Option<usize>,
    ready: Option<usize>,
    guard: Option<usize>,
    guard_weapon: Option<usize>,
    guard_long: Option<usize>,
    jump: Option<usize>,
    fall: Option<usize>,
    land: Option<usize>,
    dodge: Option<usize>,
    swim: Option<usize>,
    tread: Option<usize>,
    climb: Option<usize>,
    sit: Option<usize>,
    hold: Option<usize>,
    eat: Option<usize>,
    mine: Option<usize>,
}

impl Clips {
    fn of(wardrobe: &Wardrobe) -> Self {
        let clip = |name: &str| wardrobe.clip(name);
        let blows = [("fist", &["punch"][..]), ("dagger", &["stab"]), ("sword", &["slash", "slash_back"]), ("axe", &["chop_down"]), ("mace", &["chop_down"]), ("spear", &["thrust"]), ("sling", &["sling"])];
        Self {
            blows: blows.into_iter().map(|(class, clips)| (class.to_owned(), clips.iter().filter_map(|c| clip(c)).collect())).collect(),
            other: clip("slash"),
            draw: clip("draw"),
            loose: clip("loose"),
            ready: clip("ready"),
            guard: clip("guard"),
            guard_weapon: clip("guard_weapon"),
            guard_long: clip("guard_spear"),
            jump: clip("jump"),
            fall: clip("fall"),
            land: clip("land"),
            dodge: clip("dodge"),
            swim: clip("swim"),
            tread: clip("tread"),
            climb: clip("climb"),
            sit: clip("sit"),
            hold: clip("hold"),
            eat: clip("eat"),
            mine: clip("mine"),
        }
    }

    /// The clip for the `count`-th blow of `class`.
    fn blow(&self, class: &str, count: u8) -> Option<usize> {
        match self.blows.get(class).filter(|clips| !clips.is_empty()) {
            Some(clips) => Some(clips[usize::from(count) % clips.len()]),
            None => self.other,
        }
    }
}

/// A swing as the figure shows it.
#[derive(Clone, Debug, Default)]
struct Fighting {
    /// The swing under way as last told (seconds into it), and as run on since.
    told: Option<f32>,
    into: f32,
    /// The blows counted as last seen, and seconds since the last one landed, with its clip.
    struck: u8,
    striking: Option<(usize, f32)>,
    /// Seconds since a shot was loosed, and since any of it.
    loosed: Option<f32>,
    since: f32,
    /// How far a bow is drawn, eased, and the guard up.
    drawing: f32,
    guarding: f32,
}

/// What a figure's fight is this frame.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Show {
    blow: Option<(usize, Blow)>,
    /// A stance held with its time in the clip, if it is not the clip's own.
    stance: Option<(usize, Option<f32>)>,
}

impl Fighting {
    /// Runs on by `dt` from what the server last told: the swing's seconds run on between
    /// messages, and a blow counted is struck.
    fn frame(&mut self, view: &FightView, class: &str, shield: bool, clips: &Clips, draws: impl Fn(usize) -> f32, strike: f32, wary: f32, dt: f32) -> Show {
        match view.swing {
            Some(swing) if self.told != Some(swing.into) => (self.told, self.into) = (Some(swing.into), swing.into),
            Some(_) => self.into += dt,
            None => self.told = None,
        }
        self.since += dt;
        if view.swing.is_some() || view.guard {
            self.since = 0.0;
        }
        let bow = class == "bow";
        if view.struck != self.struck {
            self.struck = view.struck;
            self.since = 0.0;
            // The blow counted is the one wound up before it was.
            if bow {
                self.loosed = Some(0.0);
            } else {
                self.striking = clips.blow(class, view.struck.wrapping_sub(1)).map(|clip| (clip, 0.0));
            }
        } else if let Some((_, t)) = self.striking.as_mut() {
            *t += dt;
        }
        self.striking = self.striking.filter(|(_, t)| *t < strike);
        self.loosed = self.loosed.map(|t| t + dt).filter(|t| *t < 0.7);
        let ease = 1.0 - (-14.0 * dt).exp();
        // The string comes back with the hand, over the whole of the wind-up.
        let wound = view.swing.map_or(0.0, |swing| (self.into / swing.windup.max(1e-3)).clamp(0.0, 1.0));
        self.drawing += (if bow { wound } else { 0.0 } - self.drawing) * ease;
        self.guarding += (f32::from(u8::from(view.guard && view.swing.is_none())) - self.guarding) * ease;
        // A swing begun takes over from the last blow's gathering in.
        if view.swing.is_some() && self.into >= 0.0 {
            if bow {
                return Show { stance: clips.draw.map(|clip| (clip, Some(wound * draws(clip)))), ..Default::default() };
            }
            if self.striking.is_none_or(|(_, t)| t > 0.18) {
                return Show { blow: clips.blow(class, view.struck).map(|clip| (clip, Blow::Winding(wound))), ..Default::default() };
            }
        }
        if let Some((clip, since)) = self.striking {
            return Show { blow: Some((clip, Blow::Struck { since, recovery: strike })), ..Default::default() };
        }
        if let Some(t) = self.loosed {
            return Show { stance: clips.loose.map(|clip| (clip, Some(t))), ..Default::default() };
        }
        let stance = if view.guard {
            if shield { clips.guard } else if class == "spear" { clips.guard_long } else { clips.guard_weapon }
        } else if self.since < wary {
            clips.ready
        } else {
            None
        };
        Show { stance: stance.map(|clip| (clip, None)), ..Default::default() }
    }
}

/// One other player as drawn.
struct Figure {
    root: Entity,
    body: Entity,
    bones: Vec<Entity>,
    material: Handle<PersonMaterial>,
    made: Dressed,
    animator: Animator,
    /// What they were dressed from: their name as told, and what they wear.
    name: String,
    worn: [Option<BlockId>; WORN_SEEN],
    position: Vec3,
    yaw: f32,
    pitch: f32,
    /// How fast they go over the ground and up, eased, the way they go against the way they
    /// face, and how fast they turn.
    pace: f32,
    rise: f32,
    drift: f32,
    spin: f32,
    /// Seconds off the ground, and since they came down on it or darted aside.
    aloft: f32,
    landed: Option<f32>,
    darted: Option<f32>,
    fight: Fighting,
    /// Seconds they have been at what keeps their hand busy: a bite, or a block to break.
    busy: f32,
    held_at: Option<Vec3>,
}

/// Other players as drawn, by id.
#[derive(Resource, Default)]
pub struct Figures {
    /// The gate's fixed step of their time each frame, in place of the frame's.
    pub step: Option<f32>,
    clips: Option<Clips>,
    warmed: bool,
    shown: FxHashMap<PlayerId, Figure>,
}

/// What a figure shows, for the gate.
#[derive(Clone, Copy, Debug)]
pub struct FigureRead {
    pub position: Vec3,
    pub bones: usize,
    /// How far its right arm (from the shoulder to the hand) and its left thigh are swung
    /// from hanging, radians, forward positive; and its left arm.
    pub arm: f32,
    pub leg: f32,
    pub left: f32,
    /// How far its face is tilted up (positive) or down, radians.
    pub head: f32,
    /// Where its right hand is, and the middle of what is in it, if anything is.
    pub hand: Vec3,
    pub held_at: Option<Vec3>,
    /// How far its guard is up and a bow drawn, 0 to 1, and whether a blow is being struck.
    pub guarding: f32,
    pub drawing: f32,
    pub striking: bool,
}

impl Figures {
    /// Where another player's body is drawn, once it is (what the eye sees of them, eased
    /// behind where the server says they are).
    pub fn drawn_at(&self, id: PlayerId) -> Option<Vec3> {
        self.shown.get(&id).map(|f| f.position)
    }

    pub fn read(&self, id: PlayerId) -> Option<FigureRead> {
        let f = self.shown.get(&id)?;
        let rig = &f.made.rig;
        let at = |name: &str| rig.bone(name).and_then(|i| f.animator.placed.get(i)).copied().unwrap_or_default();
        let swung = |from: &str, to: &str| {
            let d = at(to).place - at(from).place;
            (-d.z).atan2(-d.y)
        };
        let head = rig.bone("head")?;
        let face = f.animator.placed.get(head)?.turn * rig.bones[head].inverse_bind.to_scale_rotation_translation().1 * Vec3::NEG_Z;
        let turn = Quat::from_rotation_y(f.yaw + f.drift);
        Some(FigureRead {
            position: f.position,
            bones: f.bones.len(),
            arm: swung("arm_r", "hand_r"),
            leg: swung("thigh_l", "shin_l"),
            left: swung("arm_l", "hand_l"),
            head: face.y.clamp(-1.0, 1.0).asin(),
            hand: f.position + turn * at("grip_r").place * f.made.size,
            held_at: f.held_at,
            guarding: f.fight.guarding,
            drawing: f.fight.drawing,
            striking: f.fight.striking.is_some(),
        })
    }
}

pub struct FiguresPlugin;

impl Plugin for FiguresPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Figures>()
            .add_systems(Update, show.after(crate::drops::shelf_things).run_if(in_state(Screen::InGame)))
            .add_systems(OnExit(Screen::InGame), |mut figures: ResMut<Figures>, mut made: Made| {
                for (_, figure) in figures.shown.drain() {
                    made.forget(&figure);
                }
                // The warm figure went with the world: the next world makes one of its own.
                figures.warmed = false;
            });
    }
}

/// The things that have models of their own, as people hold them.
#[derive(bevy::ecs::system::SystemParam)]
pub struct Things<'w> {
    catalog: Res<'w, Catalog>,
    pub bank: Res<'w, ModelBank>,
    launch: Res<'w, Launch>,
}

impl Things<'_> {
    /// How `item` is drawn in a hand closed at some place (by `grip`), its holder so large,
    /// if it has a model; and whether it is a bow, which the left hand holds.
    pub fn held(&self, item: BlockId) -> Option<(impl Fn(Local, f32) -> ModelInstance + use<>, bool)> {
        let (model, palette) = self.catalog.of(item)?;
        let bow = class_of(&self.launch.content.combat, Some(item)) == "bow";
        // Its tip away along the haft and its edge down, or a bow's upper limb up and its
        // arrow away.
        let gripped = if bow { Grip { at: [0.0; 3], tip: [0.0, 1.0, 0.0], edge: [0.0, 0.0, 1.0] } } else { Grip { at: [0.0; 3], tip: [0.0, 0.0, 1.0], edge: [0.0, -1.0, 0.0] } };
        let turn = gripped.frame().turn;
        let place = move |at: Local, size: f32| Place::World(Affine3A::from_scale_rotation_translation(Vec3::splat(HELD_SCALE * size), at.turn * turn, at.place));
        Some((move |at, size| ModelInstance { model, palette, place: place(at, size), poses: (0, 1), blend: 0.0, light: [15, 0], flash: 0.0 }, bow))
    }
}

/// What figures are made of.
#[derive(bevy::ecs::system::SystemParam)]
pub(crate) struct Made<'w> {
    meshes: ResMut<'w, Assets<Mesh>>,
    binds: ResMut<'w, Assets<SkinnedMeshInverseBindposes>>,
    materials: ResMut<'w, Assets<PersonMaterial>>,
    images: ResMut<'w, Assets<Image>>,
}

impl Made<'_> {
    /// Lets go of what was made for one figure.
    fn forget(&mut self, figure: &Figure) {
        self.materials.remove(&figure.material);
        self.meshes.remove(&figure.made.mesh);
        self.binds.remove(&figure.made.binds);
    }
}

/// Eases `from` toward `to` at `rate` a second, the short way round.
fn ease_angle(from: f32, to: f32, rate: f32, dt: f32) -> f32 {
    let gap = (to - from + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
    from + gap * (1.0 - (-rate * dt).exp())
}

/// Eases a look up or down (`pitch`, clamped, never round the circle) from `from` toward
/// `to` at `rate` a second: straight through the level, never over the top.
fn ease_pitch(from: f32, to: f32, rate: f32, dt: f32) -> f32 {
    from + (to - from) * (1.0 - (-rate * dt).exp())
}

/// Where a figure at `from` is after `dt` seconds following the server's `to` at `rate`,
/// and how it moved: from more than `SNAP` off it is there at once, and a snap (a
/// respawn, a teleport) is no step, so it swings no limb.
fn follow(from: Vec3, to: Vec3, rate: f32, dt: f32) -> (Vec3, Vec3) {
    if from.distance(to) > SNAP {
        return (to, Vec3::ZERO);
    }
    let at = from.lerp(to, 1.0 - (-rate * dt).exp());
    (at, at - from)
}

/// Which way the legs go under a body going `way` (level, in its own frame): the turn of the
/// body toward that way, radians to its left, and whether it steps backwards.
fn stepping(way: Vec3) -> (f32, bool) {
    let angle = (-way.x).atan2(-way.z);
    let half = std::f32::consts::FRAC_PI_2 + 0.25;
    if angle.abs() > half { ((angle.abs() - std::f32::consts::PI) * angle.signum(), true) } else { (angle, false) }
}

/// The look of the player `name`, wearing the items `worn`.
pub fn look_of(wardrobe: &Wardrobe, blocks: &BlockRegistry, name: &str, worn: &[Option<BlockId>]) -> PersonLook {
    wardrobe.people.player(name, worn.iter().flatten().map(|&item| blocks.def(item).name.as_str()))
}

/// The class `held` is wielded as, by its name.
fn class_of(combat: &CombatRegistry, held: Option<BlockId>) -> &str {
    combat.wielded(held, |_| u8::MAX).class.and_then(|class| combat.classes().get(class)).map_or("fist", |class| class.name.as_str())
}

/// Spawns a figure's root at `at`, a joint for each bone and its skinned body: the root, the
/// joints and the body.
fn spawn_figure(commands: &mut Commands, made: &Dressed, material: Handle<PersonMaterial>, at: Vec3) -> (Entity, Vec<Entity>, Entity) {
    let root = commands.spawn((Transform::from_translation(at), Visibility::Inherited, DespawnOnExit(Screen::InGame))).id();
    let bones: Vec<Entity> = made.rig.bones.iter().map(|_| commands.spawn((Transform::default(), ChildOf(root))).id()).collect();
    let skinned = SkinnedMesh { inverse_bindposes: made.binds.clone(), joints: bones.clone() };
    let body = commands.spawn((Mesh3d(made.mesh.clone()), MeshMaterial3d(material), skinned, Transform::default(), Visibility::default(), ChildOf(root))).id();
    (root, bones, body)
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn show(
    mut commands: Commands,
    time: Res<Time>,
    look: Res<PlayerLook>,
    launch: Res<Launch>,
    remote: Res<RemotePlayers>,
    world: Res<ClientWorld>,
    pieces: Option<Res<crate::render::particles::TexturePieces>>,
    (lamps, atmosphere): (Res<crate::render::lamps::Lamps>, Res<crate::render::atmosphere::SharedAtmosphere>),
    mut wardrobe: ResMut<Wardrobe>,
    mut figures: ResMut<Figures>,
    (mut models, mut modelled, things): (ResMut<ItemModels>, ResMut<ModelInstances>, Things),
    mut made: Made,
    mut transforms: Query<&mut Transform>,
) {
    let Some(atmosphere) = atmosphere.get() else { return };
    let dt = figures.step.unwrap_or(time.delta_secs());
    let figures = &mut *figures;
    let (blocks, combat) = (&launch.content.blocks, &launch.content.combat);
    // Gone players' figures go.
    figures.shown.retain(|&id, figure| {
        let here = remote.views().any(|view| view.id == id);
        if !here {
            commands.entity(figure.root).despawn();
            made.forget(figure);
        }
        here
    });
    let clips = &*figures.clips.get_or_insert_with(|| Clips::of(&wardrobe));
    let mut dress = |name: &str, worn: &[Option<BlockId>], made: &mut Made| {
        let look = look_of(&wardrobe, blocks, name, worn);
        let dressed = wardrobe.dress(&look, &mut made.meshes, &mut made.binds);
        let material = wardrobe.material(&look, &mut made.images, &atmosphere);
        (dressed, made.materials.add(material))
    };
    if !figures.warmed {
        // A figure drawn as another player's is, kept a speck at the eye from the world's
        // load (`render::warm`): its pipelines compile now, not when another player or a
        // villager first comes into view.
        figures.warmed = true;
        let (dressed, material) = dress("", &[], &mut made);
        let (root, _, body) = spawn_figure(&mut commands, &dressed, material, Vec3::ZERO);
        commands.entity(body).insert(NoFrustumCulling);
        crate::render::warm::at_eye(&mut commands, root);
    }
    for view in remote.views() {
        let name = view.name.as_deref().unwrap_or_default();
        let figure = figures.shown.entry(view.id).or_insert_with(|| {
            let (dressed, material) = dress(name, &view.worn, &mut made);
            let (root, bones, body) = spawn_figure(&mut commands, &dressed, material.clone(), view.position);
            let animator = Animator::new(&dressed.rig, &dressed.moves, voxmar_engine::creature::people::name_hash(name) as u32, false);
            Figure {
                root,
                body,
                bones,
                material,
                made: dressed,
                animator,
                name: name.to_owned(),
                worn: view.worn,
                position: view.position,
                yaw: view.yaw,
                pitch: view.pitch,
                pace: 0.0,
                rise: 0.0,
                drift: 0.0,
                spin: 0.0,
                aloft: 0.0,
                landed: None,
                darted: None,
                fight: Fighting { struck: view.fight.struck, since: f32::MAX, ..Default::default() },
                busy: 0.0,
                held_at: None,
            }
        });
        // Something put on or taken off, or a name told since: dressed again, moving on as
        // they were.
        let renamed = view.name.as_deref().is_some_and(|name| name != figure.name);
        if renamed || view.worn != figure.worn {
            if renamed {
                figure.name = name.to_owned();
            }
            figure.worn = view.worn;
            let (dressed, material) = dress(&figure.name, &view.worn, &mut made);
            made.forget(figure);
            let skinned = SkinnedMesh { inverse_bindposes: dressed.binds.clone(), joints: figure.bones.clone() };
            commands.entity(figure.body).insert((Mesh3d(dressed.mesh.clone()), MeshMaterial3d(material.clone()), skinned));
            if dressed.rig.fit != figure.made.rig.fit {
                figure.animator = Animator::new(&dressed.rig, &dressed.moves, voxmar_engine::creature::people::name_hash(&figure.name) as u32, false);
            }
            (figure.made, figure.material) = (dressed, material);
        }
        advance(figure, view, &look, clips, &world, combat, dt);
        let turn = Quat::from_rotation_y(figure.yaw + figure.drift);
        let root = Transform { translation: figure.position, rotation: turn, scale: Vec3::splat(figure.made.size) };
        if dt > 0.0 && figure.aloft == 0.0 {
            let Figure { animator, made, .. } = figure;
            animator.plant(&made.rig, &root, dt);
        }
        if let Ok(mut transform) = transforms.get_mut(figure.root) {
            *transform = root;
        }
        for (bone, at) in figure.bones.iter().zip(&figure.animator.placed) {
            if let Ok(mut transform) = transforms.get_mut(*bone) {
                *transform = Transform { translation: at.place, rotation: at.turn, scale: Vec3::splat(at.size) };
            }
        }
        // Lit as the ground it stands on, as creatures are.
        let cell = (figure.position + Vec3::Y * 0.5).floor().as_ivec3();
        let (sky, block) = (sky_light(&world, cell), block_light(&world, cell));
        let lit = BodyLight::new(sky, block, false).by_lamp(&lamps, figure.position);
        if made.materials.get(&figure.material).is_some_and(|m| m.extension.light != lit)
            && let Some(mut material) = made.materials.get_mut(&figure.material)
        {
            material.extension.light = lit;
        }
        // What is in the hand, held still in the right fist (a bow in the left, as it is
        // drawn).
        figure.held_at = None;
        let Some(item) = view.held else { continue };
        let thing = things.held(item);
        let Some(grip) = grip(figure, if thing.as_ref().is_some_and(|(_, bow)| *bow) { "grip_l" } else { "grip_r" }) else { continue };
        if let Some((instance, _)) = thing {
            let at = Local { turn: root.rotation * grip.turn, place: root.transform_point(grip.place), size: 1.0 };
            figure.held_at = Some(at.place);
            modelled.0.push(ModelInstance { blend: figure.fight.drawing, light: [sky, block], ..instance(at, figure.made.size) });
            continue;
        }
        let looks = crate::drops::look_of(&world, pieces.as_deref(), item, figure.position.floor().as_ivec3());
        let flat = looks.shape == Shape::Sprite;
        let size = if flat { look.flat } else { look.block };
        // An icon's thing runs from its lower left to its upper right: turned to lie along
        // the haft, held a little above its foot.
        let frame = root.rotation * grip.turn;
        let (reach, across) = if flat { (Vec3::new(0.0, 0.0, -size * 0.34), Quat::from_rotation_y(std::f32::consts::FRAC_PI_2) * Quat::from_rotation_z(-std::f32::consts::FRAC_PI_4)) } else { (Vec3::new(0.0, 0.0, -size * 0.5), Quat::IDENTITY) };
        let center = root.transform_point(grip.place) + frame * reach;
        figure.held_at = Some(center);
        // At the front: the drops before it are cut to what is drawn (`drops::show`, nearest
        // first), and what a player holds is never the one left out.
        models.0.insert(0, ItemModel {
            center,
            phase: 0.0,
            offset: Vec3::ZERO,
            size,
            shape: looks.shape,
            layers: looks.layers,
            tinted: looks.tinted,
            tint: looks.tint,
            light: [sky, block],
            held: None,
            posed: Some((frame * across).to_scaled_axis()),
        });
    }
}

/// Where a hand closes, in the figure's own space, turned so that a haft in it runs along −Z
/// and its edge looks down (−Y).
fn grip(figure: &Figure, name: &str) -> Option<Local> {
    let rig = &figure.made.rig;
    let bone = rig.bone(name)?;
    let at = *figure.animator.placed.get(bone)?;
    Some(Local { turn: at.turn * rig.bones[bone].inverse_bind.to_scale_rotation_translation().1, ..at })
}

/// Moves a figure on by `dt` toward what the server says of it: where it is, and what it does.
fn advance(figure: &mut Figure, view: &PlayerView, look: &PlayerLook, clips: &Clips, world: &ClientWorld, combat: &CombatRegistry, dt: f32) {
    let moved;
    (figure.position, moved) = follow(figure.position, view.position, look.follow, dt);
    let before = figure.yaw;
    figure.yaw = ease_angle(figure.yaw, view.yaw, look.turn, dt);
    figure.pitch = ease_pitch(figure.pitch, view.pitch, look.turn, dt);
    let level = moved.with_y(0.0);
    if dt > 0.0 {
        let ease = 1.0 - (-10.0 * dt).exp();
        figure.pace += (level.length() / dt - figure.pace) * ease;
        figure.rise += (moved.y / dt - figure.rise) * ease;
        let turned = (figure.yaw - before + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
        figure.spin += (turned / dt - figure.spin) * ease;
    }
    let facing = Quat::from_rotation_y(figure.yaw);
    let (way, backing) = if figure.pace > 0.4 && level.length() > 1e-5 { stepping(facing.inverse() * level) } else { (0.0, false) };
    let class = class_of(combat, view.held);
    let shield = view.worn[WORN_SEEN - 1].is_some();
    let rig = figure.made.rig.clone();
    let fight = figure.fight.frame(&view.fight, class, shield, clips, |clip| rig.clips[clip].meta.drawn.unwrap_or(rig.clips[clip].seconds), look.strike, look.wary, dt);
    // Striking, they face what they strike; else their legs go the way they go.
    let to = if fight.blow.is_some() { 0.0 } else { way };
    figure.drift += (to - figure.drift) * (1.0 - (-9.0 * dt).exp());

    // What is about their feet.
    let at = |up: f32| (figure.position + Vec3::Y * up).floor().as_ivec3();
    let info = |cell| world.block(cell).map(|b| world.registry.info(b));
    let wet = |up: f32| info(at(up)).is_some_and(|i| i.fluid.is_some());
    let climbs = info(at(0.1)).is_some_and(|i| i.climbable);
    let seated = [0.1, -0.4].into_iter().any(|up| world.block(at(up)).is_some_and(|b| world.registry.def(b).has_tag("seat")));
    let stands = [(0.0, 0.0), (0.28, 0.28), (-0.28, 0.28), (0.28, -0.28), (-0.28, -0.28)].into_iter().any(|(x, z)| world.is_solid((figure.position + Vec3::new(x, -0.12, z)).floor().as_ivec3()));
    let air = !stands && !climbs && !wet(0.3);
    let fell = figure.aloft;
    figure.aloft = if air { figure.aloft + dt } else { 0.0 };
    if fell > 0.25 && !air {
        figure.landed = Some(0.0);
    }
    if figure.pace > DARTS && !air && figure.darted.is_none_or(|t| t > 0.6) {
        figure.darted = Some(0.0);
    }
    let seconds = |clip: Option<usize>| clip.map_or(0.0, |c| rig.clips[c].seconds);
    figure.landed = figure.landed.map(|t| t + dt).filter(|t| *t < seconds(clips.land) && figure.pace < 2.0);
    figure.darted = figure.darted.map(|t| t + dt).filter(|t| *t < 1.0);
    let still = figure.pace < 0.35;
    let (mut act, mut act_time) = (None, None);
    if wet(0.3) && wet(0.9) {
        act = if figure.pace > 0.5 { clips.swim } else { clips.tread };
    } else if climbs && !stands {
        act = clips.climb;
    } else if figure.aloft > 0.07 {
        act = if figure.rise > -1.5 && figure.aloft < 0.6 { clips.jump } else { clips.fall };
    } else if figure.darted.is_some_and(|t| t < seconds(clips.dodge)) {
        act = clips.dodge;
    } else if still && seated {
        act = clips.sit;
    } else if figure.landed.is_some() {
        act = clips.land;
    }
    // A stance is the whole body's standing, and only the arms' over anything else.
    let mut over = None;
    if let Some((clip, time)) = fight.stance {
        if act.is_none() && still {
            (act, act_time) = (Some(clip), time);
        } else if Some(clip) != clips.ready {
            over = Some((clip, time));
        }
    }
    // A bite taken, or a block being broken: blow after blow, or mouthful after mouthful.
    let busy = match view.busy {
        Busy::Nothing => None,
        Busy::Eating => clips.eat,
        Busy::Working => clips.mine,
    };
    figure.busy = if busy.is_some() { figure.busy + dt } else { 0.0 };
    if let Some(clip) = busy.filter(|_| over.is_none() && fight.blow.is_none()) {
        if act == clips.ready {
            act = None;
        }
        over = Some((clip, Some(figure.busy % rig.clips[clip].seconds.max(0.1))));
    }
    // Something in the hand is held up before them, unless they run.
    if over.is_none() && fight.blow.is_none() && act.is_none() && view.held.is_some() && figure.pace < 3.0 {
        over = clips.hold.map(|clip| (clip, None));
    }
    let pitch = (figure.pitch * look.look).clamp(-look.look_most.to_radians(), look.look_most.to_radians());
    let frame = Frame {
        dt,
        scale: figure.made.size,
        pace: if backing { -figure.pace } else { figure.pace },
        went: if backing { -level.length() } else { level.length() },
        spin: if still { figure.spin } else { 0.0 },
        blow: fight.blow,
        look: (-figure.drift, pitch),
        act: act.map(|clip| (clip, act_time)),
        over,
        ..Default::default()
    };
    let moves = figure.made.moves.clone();
    figure.animator.frame(&rig, &moves, &frame);
}

/// Faster than any run, blocks a second: a dodge.
const DARTS: f32 = 8.0;

#[cfg(test)]
mod tests {
    use super::*;
    use voxmar_protocol::SwingView;

    fn shipped() -> (PlayerLook, Wardrobe) {
        let assets = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
        let files: Vec<ContentFile> = [FILE, voxmar_engine::creature::people::FILE]
            .into_iter()
            .map(|name| ContentFile { package: "base".into(), name: name.into(), source: std::fs::read_to_string(assets.join("content/base").join(name)).unwrap() })
            .collect();
        (PlayerLook::load(&files).unwrap(), Wardrobe::load(&assets, &files).unwrap())
    }

    /// A remote player who respawns or is teleported is drawn there at once, and the jump
    /// is no stride: it does not run on the spot.
    #[test]
    fn a_teleported_figure_is_there_at_once_without_a_step() {
        let from = Vec3::ZERO;
        let (at, moved) = follow(from, Vec3::new(SNAP + 40.0, 0.0, 0.0), 12.0, 1.0 / 60.0);
        assert_eq!((at, moved), (Vec3::new(SNAP + 40.0, 0.0, 0.0), Vec3::ZERO), "a snap swings no limb");
        let (at, moved) = follow(from, Vec3::new(1.0, 0.0, 0.0), 12.0, 1.0 / 60.0);
        assert!(moved.x > 0.0 && moved == at, "a walk is a step: {moved} to {at}");
    }

    /// A look from all but straight down to all but straight up passes the level, never
    /// over the top, though that is more than half a turn.
    #[test]
    fn a_look_up_from_down_passes_the_level() {
        let (mut pitch, mut passed) = (-1.55_f32, false);
        for _ in 0..120 {
            let next = ease_pitch(pitch, 1.55, 12.0, 1.0 / 60.0);
            assert!(next >= pitch && next <= 1.55, "{pitch} to {next}");
            passed |= next.abs() < 0.2;
            pitch = next;
        }
        assert!(passed && pitch > 1.5, "the look ended at {pitch}");
    }

    #[test]
    fn the_shipped_look_loads_and_a_broken_one_is_refused() {
        let (look, _) = shipped();
        for (name, low) in [("follow", 0.0), ("look_most", -1.0), ("strike", 0.0), ("flat", 9.0)] {
            let mut broken = look.clone();
            *match name {
                "follow" => &mut broken.follow,
                "look_most" => &mut broken.look_most,
                "strike" => &mut broken.strike,
                _ => &mut broken.flat,
            } = low;
            assert!(broken.check().is_err_and(|e| e.contains(&format!("`{name}`"))), "{name} {low} passed");
        }
    }

    /// Sidestepping turns the legs the way they go; backing off they step backwards.
    #[test]
    fn legs_go_the_way_the_body_goes() {
        let (ahead, back) = stepping(Vec3::NEG_Z);
        assert!(ahead.abs() < 1e-3 && !back);
        let (left, back) = stepping(Vec3::NEG_X);
        assert!((left - std::f32::consts::FRAC_PI_2).abs() < 1e-3 && !back, "to its left: {left}");
        let (off, back) = stepping(Vec3::Z);
        assert!(off.abs() < 1e-3 && back, "backing off: {off}");
    }

    const DT: f32 = 1.0 / 60.0;

    /// Runs `frames` frames, the server telling `view` at each twentieth of a second (its
    /// ticks), the swing's seconds moved on by that much each time.
    fn run(fight: &mut Fighting, clips: &Clips, class: &str, shield: bool, view: &mut FightView, frames: u32) -> Show {
        let mut show = Show::default();
        for frame in 0..frames {
            if frame % 3 == 0
                && frame > 0
                && let Some(swing) = view.swing.as_mut()
            {
                swing.into += 0.05;
            }
            show = fight.frame(view, class, shield, clips, |_| 0.9, 0.5, 4.0, DT);
        }
        show
    }

    /// A swing told by the server winds up the weapon's own blow as long as it winds up; its
    /// blow, counted, strikes; and once that is gathered in they stand ready a while.
    #[test]
    fn a_swing_winds_up_and_strikes_as_the_server_has_it() {
        let (_, wardrobe) = shipped();
        let clips = Clips::of(&wardrobe);
        let mut fight = Fighting { since: f32::MAX, ..Default::default() };
        for (class, name) in [("sword", "slash"), ("axe", "chop_down"), ("spear", "thrust"), ("dagger", "stab"), ("fist", "punch")] {
            let before = fight.struck;
            let mut view = FightView { swing: Some(SwingView { into: 0.0, windup: 0.4, shot: false }), struck: before, guard: false };
            let wound = run(&mut fight, &clips, class, false, &mut view, 24);
            let Some((clip, Blow::Winding(share))) = wound.blow else { panic!("{class}: wound up it shows {wound:?}") };
            assert!(share > 0.85 && share <= 1.0, "{class}: wound up {share}");
            if class != "sword" {
                assert_eq!(wardrobe.rig.clips[clip].name, name);
            }
            view = FightView { swing: None, struck: before.wrapping_add(1), guard: false };
            let hit = run(&mut fight, &clips, class, false, &mut view, 1);
            assert!(matches!(hit.blow, Some((c, Blow::Struck { since, .. })) if c == clip && since == 0.0), "{class}: its blow shows {hit:?}");
            let after = run(&mut fight, &clips, class, false, &mut view, 45);
            assert_eq!(after, Show { stance: clips.ready.map(|c| (c, None)), ..Default::default() }, "{class}: after its blow");
        }
        let mut view = FightView { struck: fight.struck, ..Default::default() };
        let rest = run(&mut fight, &clips, "sword", false, &mut view, 60 * 5);
        assert_eq!(rest, Show::default(), "the fight long over");
    }

    /// A sword's blows come from one side and then the other.
    #[test]
    fn a_swords_second_blow_comes_back() {
        let (_, wardrobe) = shipped();
        let clips = Clips::of(&wardrobe);
        assert_ne!(clips.blow("sword", 0), clips.blow("sword", 1));
        assert_eq!(clips.blow("sword", 0), clips.blow("sword", 2));
    }

    /// The guard is held as told, behind a shield if there is one; a bow is drawn over its
    /// wind-up, and loosing it strikes nothing down.
    #[test]
    fn a_guard_and_a_draw_are_held_as_told() {
        let (_, wardrobe) = shipped();
        let clips = Clips::of(&wardrobe);
        let mut fight = Fighting::default();
        let mut view = FightView { guard: true, ..Default::default() };
        assert_eq!(run(&mut fight, &clips, "sword", false, &mut view, 30).stance, clips.guard_weapon.map(|c| (c, None)));
        assert_eq!(run(&mut fight, &clips, "sword", true, &mut view, 30).stance, clips.guard.map(|c| (c, None)));
        assert!(fight.guarding > 0.95);
        view = FightView { swing: Some(SwingView { into: 0.0, windup: 0.5, shot: true }), struck: 0, guard: false };
        let drawn = run(&mut fight, &clips, "bow", false, &mut view, 40);
        assert!(drawn.stance.is_some_and(|(c, t)| Some(c) == clips.draw && t == Some(0.9)) && fight.drawing > 0.95, "drawing: {drawn:?}");
        view = FightView { swing: None, struck: 1, guard: false };
        let loosed = run(&mut fight, &clips, "bow", false, &mut view, 1);
        assert!(loosed.blow.is_none() && loosed.stance.is_some_and(|(c, _)| Some(c) == clips.loose), "a shot loosed: {loosed:?}");
    }

    /// A bite taken and a block broken show in the arm, over and over, whatever the legs do.
    #[test]
    fn eating_and_mining_show() {
        let (_, wardrobe) = shipped();
        let clips = Clips::of(&wardrobe);
        for clip in [clips.eat, clips.mine] {
            let clip = clip.expect("a clip for it");
            assert!(wardrobe.rig.clips[clip].meta.upper, "it holds the legs still");
        }
    }
}
