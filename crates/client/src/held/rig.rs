//! The hands and arms round what is held: from where the grip is to the models drawn. An arm
//! runs from the hand's wrist toward its elbow, low and out of sight, bent a little to the
//! hand's own line, so a hand may be put anywhere and its arm follows.

use bevy::math::Affine3A;
use bevy::prelude::*;

use super::book::{Body, Fingers, Frame};
use crate::render::models::{ModelBank, ModelId, ModelInstance, PaletteId, Place};

/// The models of a hand and its forearm, and the player's own colours.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Limbs {
    pub hand: ModelId,
    pub arm: ModelId,
    pub palette: PaletteId,
}

/// The forearm's length as modelled, blocks from the wrist (`tools/models/held/hand.py`).
const ARM: f32 = 0.34;
/// The most a wrist bends across what it grips, and toward the heel of the hand along it
/// (degrees).
pub(super) const BEND: f32 = 50.0;
const GIVE: f32 = 68.0;

/// A frame as a model's own transform, mirrored for the left.
pub fn placed(frame: Frame, left: bool) -> Affine3A {
    Affine3A::from_scale_rotation_translation(Vec3::new(if left { -1.0 } else { 1.0 }, 1.0, 1.0), frame.turn, frame.at)
}

/// Where a forearm lies for a hand at `hand`: from its wrist back toward the elbow, and how
/// much longer than modelled it must be to reach it.
pub fn forearm(hand: Frame, wrist: Vec3, left: bool, body: &Body) -> (Frame, f32) {
    let side = if left { -1.0 } else { 1.0 };
    let wrist = hand.point(Vec3::new(wrist.x * side, wrist.y, wrist.z));
    let elbow = Vec3::new(body.elbow[0] * side, body.elbow[1], -body.elbow[2]);
    let reach = elbow - wrist;
    // A hand's own line: back from its knuckles, or some way toward the heel of the hand, as
    // a wrist gives most in the plane of what it grips.
    let toward = hand.turn.inverse() * reach;
    let give = (-toward.y).atan2(toward.z).clamp(-0.15, GIVE.to_radians());
    let own = hand.turn * Vec3::new(0.0, -give.sin(), give.cos());
    let mut way = reach.normalize_or(Vec3::Z).lerp(own, body.wrist).normalize_or(own);
    let bend = way.angle_between(own);
    let most = BEND.to_radians();
    if bend > most {
        way = Quat::from_scaled_axis(way.cross(own).normalize_or(Vec3::X) * (bend - most)) * way;
    }
    // Turned with the hand: its back is the hand's.
    let back = hand.turn * Vec3::X;
    let x = (back - way * back.dot(way)).normalize_or(way.any_orthonormal_vector());
    let turn = Quat::from_mat3(&Mat3::from_cols(x, way.cross(x), way));
    (Frame { at: wrist, turn }, (reach.length() / ARM).clamp(1.0, 2.2))
}

/// A hand's poses to draw between, and how far.
#[derive(Clone, Copy, Debug)]
pub struct Shaped {
    pub from: Fingers,
    pub to: Fingers,
    pub blend: f32,
}

impl Shaped {
    pub fn still(fingers: Fingers) -> Self {
        Self { from: fingers, to: fingers, blend: 0.0 }
    }
}

/// The hand and forearm of one side, gripping at `hand`.
pub fn limb(limbs: Limbs, bank: &ModelBank, hand: Frame, left: bool, shaped: Shaped, body: &Body, light: [u8; 2]) -> [ModelInstance; 2] {
    let wrist = bank.anchor(limbs.hand, "wrist").unwrap_or(Vec3::new(0.03, 0.0, 0.08));
    let (arm, longer) = forearm(hand, wrist, left, body);
    let instance = |model, place, poses, blend| ModelInstance { model, palette: limbs.palette, place: Place::View(place), poses, blend, light, flash: 0.0 };
    [
        instance(limbs.hand, placed(hand, left), (shaped.from as u32, shaped.to as u32), shaped.blend),
        instance(limbs.arm, placed(arm, left) * Affine3A::from_scale(Vec3::new(1.0, 1.0, longer)), (0, 0), 0.0),
    ]
}
