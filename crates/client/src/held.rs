//! The player's own hands and what is in them, seen from their eyes: a hand gripping a
//! weapon or a tool, a block on an open palm, food between finger and thumb, a shield on the
//! other arm, or the bare fists. They breathe, walk, run, guard, eat, put one thing away and
//! take up another, strike, and work at blocks, all timed by the same things that time
//! those: a blow's swing meets the moment it is judged, a stroke at a block its tap.
//!
//! - [`book`] is what a pack's `held.ron` says of all of it.
//! - [`motion`] moves the hands, knowing nothing of drawing.
//! - [`rig`] puts a hand and its arm where the motion says.
//! - [`glb`] reads the models (`assets/models/held`, made by `tools/models/held`), which
//!   `render::models` draws, in the view and always in front. What has no model is drawn by
//!   `render::items`, a block as a cube and anything else as its icon given thickness.
//!
//! The hands take the light where the player stands, so they are dark in a dark cave.

use std::collections::BTreeMap;

use bevy::prelude::*;
use rustc_hash::FxHashMap;
use voxmar_engine::creature::people::{Dye, People};
use voxmar_engine::block::{BlockId, BlockRegistry};
use voxmar_engine::combat::Slot;

use crate::breaking::sky_light;
use crate::drops::{block_light, look_of};
use crate::fight::Fighting;
use crate::people::Wardrobe;
use crate::interact::Target;
use crate::menu::Screen;
use crate::player::{LocalPlayer, UiState};
use crate::render::items::{Held, ItemModel, ItemModels, Shape};
use crate::render::models::{ModelBank, ModelId, ModelInstance, ModelInstances, PaletteId, Place};
use crate::render::particles::TexturePieces;
use crate::render::trails::Trail;
use crate::session::Launch;
use crate::world::ClientWorld;

pub mod book;
pub mod glb;
pub mod motion;
#[cfg(test)]
mod preview;
pub mod rig;

pub use book::{Book, FILE, Handled, Handling, load};
use book::{Fingers, Frame, Kind, Off, Ramp};
pub use motion::Motion;
use motion::{Both, Doing, Swung, smoothstep};
use rig::{Limbs, Shaped, limb, placed};

/// Where the models are, under the assets, each `NAME.glb`; a pack's own are at
/// `models/held/NAME.glb` in it.
pub const MODELS: &str = "models/held";

/// The least sky light the hands have (0 to 15): deep in a cave or under water they are dim,
/// never a black shape.
const LEAST_LIGHT: u8 = 4;

pub struct HeldPlugin;

impl Plugin for HeldPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Handled>()
            .init_resource::<Catalog>()
            .init_resource::<Motion>()
            .init_resource::<HeldClock>()
            .add_systems(Update, crate::render::models::paint)
            .add_systems(Update, show.in_set(Moved).after(crate::drops::shelf_things).after(crate::figures::show).after(crate::fight_fx::Reacted).run_if(in_state(Screen::InGame)))
            .add_systems(OnExit(Screen::InGame), |mut motion: ResMut<Motion>, mut trail: ResMut<Trail>| {
                *motion = Motion::default();
                trail.swept.clear();
            });
    }
}

/// The hands moved this frame: what shows or sounds a blow by its stroke runs after.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct Moved;

/// The models of the hands and of every item that has one.
#[derive(Resource, Default)]
pub struct Catalog {
    hand: Option<(ModelId, ModelId)>,
    items: FxHashMap<BlockId, (ModelId, PaletteId)>,
    /// What each class of weapon looses, and how far it tumbles a block.
    missiles: FxHashMap<String, (ModelId, PaletteId, f32)>,
}

impl Catalog {
    /// The model an item is drawn with, and its colours.
    pub fn of(&self, item: BlockId) -> Option<(ModelId, PaletteId)> {
        self.items.get(&item).copied()
    }

    /// What a class of weapon looses as it flies, and how far it tumbles for each block.
    pub fn missile(&self, class: &str) -> Option<(ModelId, PaletteId, f32)> {
        self.missiles.get(class).copied()
    }

    /// Reads the models `handling` draws items with into `bank`; `read` gives a model's file
    /// by its name. One that cannot be read is said, and its items keep their icons.
    pub fn load(handling: &Handling, registry: &BlockRegistry, bank: &mut ModelBank, mut read: impl FnMut(&str) -> Option<Vec<u8>>) -> Self {
        let mut model = |bank: &mut ModelBank, name: &str| {
            if let Some(id) = bank.named(name) {
                return Some(id);
            }
            let added = read(name).ok_or("there is no such file".to_owned()).and_then(|bytes| glb::Glb::read(&bytes)).and_then(|glb| bank.add(name, &glb));
            added.map_err(|e| warn!("the held model `{name}`: {e}")).ok()
        };
        let hand = model(bank, "hand").zip(model(bank, "arm"));
        let mut found = BTreeMap::new();
        for drawn in &handling.drawn {
            if let Some(id) = model(bank, &drawn.model) {
                let palette = bank.palette(handling.palette(&drawn.palette, &BTreeMap::new()));
                found.insert((drawn.model.clone(), drawn.palette.clone()), (id, palette));
            }
        }
        let mut items = FxHashMap::default();
        for item in registry.ids() {
            if let Some(drawn) = handling.drawn_as(|word| named(registry, item, word))
                && let Some(&as_) = found.get(&(drawn.model.clone(), drawn.palette.clone()))
            {
                items.insert(item, as_);
            }
        }
        let mut missiles = FxHashMap::default();
        for (class, missile) in &handling.missiles {
            if let Some(id) = model(bank, &missile.model) {
                let palette = bank.palette(handling.palette(&missile.palette, &BTreeMap::new()));
                missiles.insert(class.clone(), (id, palette, missile.tumbles));
            }
        }
        Self { hand, items, missiles }
    }
}

/// Whether `word` is an item's name (with its package or without) or a tag of its.
fn named(registry: &BlockRegistry, item: BlockId, word: &str) -> bool {
    let def = registry.def(item);
    word == def.name || Some(word) == def.name.rsplit(':').next() || def.has_tag(word)
}

/// Seconds each frame moves the hand on whatever the frame took: the gate's, so a slow
/// machine shows the same swing (unset: the frame's own game seconds).
#[derive(Resource, Default)]
pub struct HeldClock {
    pub step: Option<f32>,
}

/// Everything the hands show this frame, as [`pose`] lays it out.
#[derive(Default)]
pub struct Shown {
    pub models: Vec<ModelInstance>,
    pub item: Option<(Held, f32)>,
    /// The edge's path lately, for its ribbon.
    pub swept: Vec<(Vec3, Vec3, f32)>,
}

/// What is in the hands, for [`pose`].
#[derive(Clone, Copy, Default)]
pub struct Bearing {
    pub thing: Option<(ModelId, PaletteId)>,
    pub shield: Option<(ModelId, PaletteId)>,
    /// What it shoots, on its string as it is drawn.
    pub shot: Option<(ModelId, PaletteId)>,
    /// Something is held, model or none.
    pub held: bool,
    pub light: [u8; 2],
    pub kick: Vec3,
    pub flash: f32,
}

/// Where the hands rest holding a `kind` of thing.
pub fn rest_of(kind: &Kind) -> Both {
    let off = match kind.off {
        Off::Free(grip) | Off::String(grip) => grip.frame(),
        Off::None | Off::Haft { .. } => Frame::default(),
    };
    Both { main: kind.rest.frame(), off, draw: 0.0 }
}

/// Lays out the hands and what they hold as `motion` has them.
pub fn pose(motion: &Motion, both: Both, kind: &Kind, handling: &Handling, bank: &ModelBank, limbs: Limbs, bearing: Bearing) -> Shown {
    let moves = handling.moves_of(kind);
    let body = &handling.body;
    let Bearing { light, kick, flash, .. } = bearing;
    let mut shown = Shown::default();
    let main = motion.laid(both.main, &moves, body, kick, kind.left);
    let closed = |fingers: Fingers| Shaped { from: fingers, to: kind.clench.unwrap_or(fingers), blend: motion.clenched() };
    shown.models.extend(limb(limbs, bank, main, kind.left, closed(kind.fingers), body, light));
    if let Some((model, palette)) = bearing.thing {
        shown.models.push(ModelInstance { model, palette, place: Place::View(placed(main, false)), poses: (0, 1), blend: both.draw, light, flash });
        if let (Some(near), Some(far)) = (bank.anchor(model, "edge0"), bank.anchor(model, "edge1")) {
            shown.swept = motion
                .swept(&moves, body.ribbon.seconds, 18)
                .into_iter()
                .map(|(frame, through)| {
                    let frame = motion.laid(frame, &moves, body, kick, kind.left);
                    (frame.point(near), frame.point(far), smoothstep((1.0 - through) * 3.0) * smoothstep(through * 5.0 + 0.2))
                })
                .collect();
        }
    } else if let Some(sits) = kind.sits.filter(|_| bearing.held) {
        let [pitch, yaw, roll] = sits.turn.map(f32::to_radians);
        let at = main.point(Vec3::from(sits.at));
        let turn = main.turn * Quat::from_euler(EulerRot::YXZ, yaw, pitch, roll);
        shown.item = Some((Held { at: Vec3::new(at.x, at.y, -at.z), turn: turn.to_scaled_axis() }, sits.size));
    }
    match kind.off {
        Off::Haft { along, turn } => {
            let off = Frame { at: main.point(Vec3::Y * along), turn: main.turn * Quat::from_rotation_y(turn.to_radians()) };
            shown.models.extend(limb(limbs, bank, off, !kind.left, Shaped::still(Fingers::Grip), body, light));
        }
        Off::Free(_) => {
            let off = motion.laid(both.off, &moves, body, kick * 0.4, !kind.left);
            shown.models.extend(limb(limbs, bank, off, !kind.left, closed(kind.fingers), body, light));
        }
        Off::String(_) => {
            // At the string as soon as it is drawn at all, else at its own rest.
            let away = motion.laid(both.off, &moves, body, Vec3::ZERO, !kind.left);
            let nock = |name| bearing.thing.and_then(|(model, _)| bank.anchor(model, name)).unwrap_or(Vec3::Z * 0.1);
            let string = Frame { at: main.point(nock("nock0").lerp(nock("nock1"), both.draw)), turn: main.turn };
            let off = away.lerp(string, smoothstep(both.draw * 6.0));
            if let Some((model, palette)) = bearing.shot.filter(|_| both.draw > 0.04) {
                shown.models.push(ModelInstance { model, palette, place: Place::View(placed(off, false)), poses: (0, 0), blend: 0.0, light, flash: 0.0 });
            }
            shown.models.extend(limb(limbs, bank, off, !kind.left, Shaped::still(Fingers::Pinch), body, light));
        }
        Off::None => {
            if let Some((model, palette)) = bearing.shield {
                let arm = motion.shield(&handling.shield, &moves, body, kick);
                shown.models.extend(limb(limbs, bank, arm, true, Shaped::still(Fingers::Fist), body, light));
                shown.models.push(ModelInstance { model, palette, place: Place::View(placed(arm, false)), poses: (0, 0), blend: 0.0, light, flash });
            }
        }
    }
    shown
}

/// The colours of a player's own hands and sleeves, by their name.
pub fn own_colours(people: &People, name: &str) -> BTreeMap<&'static str, Ramp> {
    let own = people.player(name, []).dyes[0];
    let (skin, shirt) = (own[Dye::Skin as usize], own[Dye::Shirt as usize]);
    let skin_ramp = Ramp::of(skin);
    let pale = skin.map(|c| (c as f32 + (255.0 - c as f32) * 0.28) as u8);
    let hem = shirt.map(|c| (c as f32 + (235.0 - c as f32) * 0.22) as u8);
    BTreeMap::from([("skin", skin_ramp), ("nail", Ramp::of(pale)), ("sleeve", Ramp::of(shirt)), ("cuff", Ramp::of(hem))])
}

/// Moves the hands on and puts them, and what they hold, among the models to draw.
#[allow(clippy::too_many_arguments)]
fn show(
    time: Res<Time>,
    mouse: Res<ButtonInput<MouseButton>>,
    ui: Res<UiState>,
    player: Res<LocalPlayer>,
    target: Res<Target>,
    fighting: Res<Fighting>,
    (launch, wardrobe, camera): (Res<Launch>, Res<Wardrobe>, Query<&Transform, With<Camera3d>>),
    world: Res<ClientWorld>,
    pieces: Option<Res<TexturePieces>>,
    (handled, catalog): (Res<Handled>, Res<Catalog>),
    mut motion: ResMut<Motion>,
    (mut bank, mut items, mut models, mut trail): (ResMut<ModelBank>, ResMut<ItemModels>, ResMut<ModelInstances>, ResMut<Trail>),
    clock: Res<HeldClock>,
    (stop, kick, shots): (Option<Res<crate::fight_fx::HitStop>>, Option<Res<crate::fight_fx::HandKick>>, Option<Res<crate::fight_fx::shot::Shots>>),
    mut seen: Local<Seen>,
) {
    trail.swept.clear();
    let Some(handling) = &handled.0 else { return };
    let Some((hand, arm)) = catalog.hand.filter(|_| player.joined && !player.dead) else {
        motion.drawn = 0;
        return;
    };
    let now = time.elapsed_secs();
    let clocked = time.elapsed_secs_f64();
    let dt = clock.step.unwrap_or(time.delta_secs());
    let combat = &launch.content.combat;
    let held = player.inventory.get(player.selected).map(|s| s.item);
    let level = |skill| launch.content.skills.level(player.skills.xp(skill));
    let weapon = combat.wielded(held, level);
    let guarding = fighting.guard.is_some();
    let eating = target.eating_until > now;

    // A swing starts as it is clicked, one held for the beat too, and its blow is judged when
    // the rhythm says; a shot's as its string is let go.
    let shot = shots.as_ref().and_then(|s| s.letting_go()).filter(|_| !combat.ammo(&weapon).is_empty());
    let pending = fighting.rhythm.pending();
    let whiffed = motion.whiff_began(fighting.whiffs);
    let swung = match (shot, pending) {
        (Some(due), _) => motion.swing_began(Some(due as f64)).then_some((due - now, false)),
        (None, Some(_)) if !combat.ammo(&weapon).is_empty() => None,
        (None, swing) => {
            let flourish = swing.is_some_and(|s| s.on_beat && fighting.rhythm.pips(clocked, &combat.feel) >= combat.feel.pips);
            motion.swing_began(swing.map(|s| s.starts)).then_some(()).and(swing).map(|s| ((s.lands - clocked) as f32, flourish))
        }
    };
    let swung = swung.or(whiffed.then(|| (combat.timing(&weapon).windup, false))).map(|(connect, flourish)| Swung { connect, flourish });
    if swung.is_some() {
        seen.awaited = (target.creature.is_some() && weapon.style.is_melee()).then_some(fighting.struck_count);
        seen.flourish = swung.is_some_and(|s| s.flourish);
    }
    let answered = swung.is_none() && seen.awaited.is_some_and(|awaited| awaited != fighting.struck_count);
    if answered {
        seen.awaited = None;
    }
    let cancelled = fighting.cancels != seen.cancels;
    seen.cancels = fighting.cancels;

    let item = motion.take(held, &handling.body, swung.is_some(), dt);
    // Lit where it is drawn, at the camera: a capture's pose moves that away from the player.
    let eye_cell = camera.single().map_or(player.eye(), |c| c.translation).floor().as_ivec3();
    let icon = item.map(|item| look_of(&world, pieces.as_deref(), item, eye_cell));
    let kind = match (item, &handling.bare) {
        (Some(item), _) => {
            let def = world.registry.def(item);
            handling.kind_of(|tag| def.has_tag(tag), icon.as_ref().is_some_and(|look| look.shape == Shape::Cube), catalog.of(item).is_some())
        }
        (None, Some(bare)) => bare,
        (None, None) => &handling.sprite,
    };
    let locked = ui.cursor_locked;
    let at_block = target.hit.is_some() || target.block_hit.is_some() || target.breaking.is_some();
    let digging = locked && at_block && mouse.pressed(MouseButton::Left) && target.creature.is_none();
    let two_handed = combat.class_of(&weapon).is_some_and(|class| class.two_handed) && item.is_some();
    let worn = player.inventory.worn[Slot::Shield.index()].map(|s| s.item).filter(|_| !two_handed);
    let doing = Doing {
        digging,
        tap: target.next_tap(),
        swung,
        meets: seen.awaited.is_some(),
        answered,
        cancelled,
        dodged: motion.dodge_began(fighting.dash.map(|(dir, ..)| dir), player.rotation() * Vec3::X),
        flinched: motion.flinch_began(fighting.hurt_count, fighting.hurt.iter().rev().map(|&(_, damage, defended, _)| (damage, defended))),
        using: locked && mouse.pressed(MouseButton::Right),
        guarding,
        shielded: worn.is_some(),
        eating,
        speed: if player.on_ground { player.velocity.xz().length() } else { 0.0 },
        rising: player.velocity.y,
        look: Vec2::new(player.yaw, player.pitch),
        frozen: stop.is_some_and(|stop| stop.holds(now)),
    };
    let moves = handling.moves_of(kind);
    let both = motion.step(doing, dt, &handling.body, &moves, rest_of(kind));

    // Measured again as the player moves on and every so often where they stand: a torch
    // put down beside them or a roof built over them changes it.
    let measured = match motion.lit {
        Some((cell, light, at)) if cell == eye_cell && now - at < handling.body.measure_seconds => light,
        _ => {
            let light = [sky_light(&world, eye_cell).max(LEAST_LIGHT), block_light(&world, eye_cell)];
            motion.lit = Some((eye_cell, light, now));
            light
        }
    };
    // A light in the hand lights the hand.
    let own = launch.content.tools.held_light(item.unwrap_or(BlockId(0))).min(15);
    let light = motion.light([measured[0], measured[1].max(own)], dt, handling.body.light_rate);

    // Their own skin and shirt, or the gloves and the coat they wear.
    let clad = [Slot::Hands, Slot::Body].map(|slot| player.inventory.worn[slot.index()].map(|s| s.item));
    let palette = match &seen.colours {
        Some((name, was, palette)) if *name == launch.name && *was == clad => *palette,
        _ => {
            let mut colours = own_colours(&wardrobe.people, &launch.name);
            for (item, parts) in clad.iter().zip([["skin", "nail"], ["sleeve", "cuff"]]) {
                if let Some((ramp, trim)) = item.and_then(|item| handling.clad_in(|word| named(&world.registry, item, word))) {
                    colours.extend([(parts[0], ramp.clone()), (parts[1], trim.clone())]);
                }
            }
            let palette = bank.palette(handling.palette("hand", &colours));
            seen.colours = Some((launch.name.clone(), clad, palette));
            palette
        }
    };
    let bearing = Bearing {
        thing: item.and_then(|item| catalog.of(item)),
        shield: worn.and_then(|item| catalog.of(item)),
        shot: combat.ammo(&weapon).iter().find_map(|&item| catalog.of(item)),
        held: item.is_some(),
        light,
        kick: kick.as_ref().map_or(Vec3::ZERO, |kick| kick.offset(now) * Vec3::new(1.0, 1.0, -1.0)),
        flash: kick.as_ref().map_or(0.0, |kick| kick.flash(now)),
    };
    let shown = pose(&motion, both, kind, handling, &bank, Limbs { hand, arm, palette }, bearing);
    motion.drawn = shown.models.len() + shown.item.is_some() as usize;
    let ribbon = handling.body.ribbon;
    // Of the metal that swings, but a flourish's its own.
    let own = bearing.thing.map_or(Vec3::ONE, |(model, palette)| bank.sheen(model, palette));
    trail.colour = if seen.flourish { Vec3::from(ribbon.flourish) } else { Vec3::from(ribbon.colour) * own };
    trail.swept = shown.swept;
    // First, not last: the renderer keeps the first of them, and when there are too many it
    // is the furthest thing on the ground that goes, not the hand.
    models.0.splice(0..0, shown.models);
    if let (Some((held, size)), Some(icon)) = (shown.item, icon) {
        items.0.insert(0, ItemModel {
            center: Vec3::ZERO,
            phase: 0.0,
            offset: Vec3::ZERO,
            size,
            shape: icon.shape,
            layers: icon.layers,
            tinted: icon.tinted,
            tint: icon.tint,
            light,
            held: Some(held),
            posed: None,
        });
    }
}

/// What [`show`] keeps from frame to frame that is no motion of the hands.
#[derive(Default)]
struct Seen {
    /// The blows the server had answered as the swing under way began, if it meets a
    /// creature.
    awaited: Option<u32>,
    flourish: bool,
    cancels: u32,
    /// The player's name, what they wear on their hands and body, and their hands' colours.
    colours: Option<(String, [Option<BlockId>; 2], PaletteId)>,
}

#[cfg(test)]
mod tests;
