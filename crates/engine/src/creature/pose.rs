//! Posing a modelled creature ([`super::rig`]): clips sampled and mixed bone by bone, a
//! flinch laid over them, the head turned to what it watches, and legs bent to put a foot
//! where it stands. All of it in the bones' own frames until [`Pose::globals`] says where
//! each bone is.

use glam::{Affine3A, Quat, Vec3};

use super::rig::{Bone, Leg, Rig};

/// A bone in its parent's frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Local {
    pub turn: Quat,
    pub place: Vec3,
    pub size: f32,
}

impl Default for Local {
    fn default() -> Self {
        Self { turn: Quat::IDENTITY, place: Vec3::ZERO, size: 1.0 }
    }
}

impl Local {
    /// `inner`, given in this one's frame, in the frame this one is in.
    pub fn then(self, inner: Local) -> Local {
        Local { turn: self.turn * inner.turn, place: self.place + self.turn * (inner.place * self.size), size: self.size * inner.size }
    }

    pub fn affine(self) -> Affine3A {
        Affine3A::from_scale_rotation_translation(Vec3::splat(self.size), self.turn, self.place)
    }
}

/// Every bone's place in its parent's frame.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Pose(pub Vec<Local>);

impl Pose {
    /// Where every bone is in model space, parents worked out before children.
    pub fn globals(&self, rig: &Rig) -> Vec<Affine3A> {
        self.globals_of(&rig.bones)
    }

    pub(super) fn globals_of(&self, bones: &[Bone]) -> Vec<Affine3A> {
        self.placed(bones).into_iter().map(Local::affine).collect()
    }

    fn placed(&self, bones: &[Bone]) -> Vec<Local> {
        let mut out: Vec<Local> = Vec::with_capacity(self.0.len());
        for (local, bone) in self.0.iter().zip(bones) {
            out.push(bone.parent.map_or(*local, |p| out[p].then(*local)));
        }
        out
    }

    /// As [`Pose::globals`], as turns and places.
    pub fn placed_in(&self, rig: &Rig, out: &mut Vec<Local>) {
        out.clear();
        for (local, bone) in self.0.iter().zip(&rig.bones) {
            let at = bone.parent.map_or(*local, |p| out[p].then(*local));
            out.push(at);
        }
    }

    /// Lays `clip`'s pose at `time` over this one as a change from its first frame, `share`
    /// of it.
    pub fn add(&mut self, rig: &Rig, clip: usize, time: f32, share: f32, scratch: &mut (Pose, Pose)) {
        let clip = &rig.clips[clip];
        let (from, to) = scratch;
        from.0.clone_from(&self.0);
        to.0.clone_from(&self.0);
        clip.sample(0.0, from);
        clip.sample(time, to);
        for ((bone, a), b) in self.0.iter_mut().zip(&from.0).zip(&to.0) {
            let turn = a.turn.inverse() * b.turn;
            bone.turn = (bone.turn * Quat::IDENTITY.lerp(if turn.w < 0.0 { -turn } else { turn }, share)).normalize();
            bone.place += (b.place - a.place) * share;
            bone.size += (b.size - a.size) * share;
        }
    }

    /// Turns `bone` by `turn`, a turn in model space, about itself; `placed` is where the
    /// bones are, before.
    pub fn turn(&mut self, rig: &Rig, placed: &[Local], bone: usize, turn: Quat) {
        let above = rig.bones[bone].parent.map_or(Quat::IDENTITY, |p| placed[p].turn);
        let local = &mut self.0[bone];
        local.turn = (above.inverse() * turn * above * local.turn).normalize();
    }
}

/// A mix of poses by weight.
#[derive(Clone, Debug, Default)]
pub struct Mix {
    sum: Vec<(glam::Vec4, Vec3, f32)>,
    total: f32,
}

impl Mix {
    pub fn clear(&mut self, bones: usize) {
        self.sum.clear();
        self.sum.resize(bones, (glam::Vec4::ZERO, Vec3::ZERO, 0.0));
        self.total = 0.0;
    }

    pub fn add(&mut self, pose: &Pose, weight: f32) {
        self.total += weight;
        for ((turn, place, size), local) in self.sum.iter_mut().zip(&pose.0) {
            let q = glam::Vec4::from(local.turn);
            *turn += if turn.dot(q) < 0.0 { -q } else { q } * weight;
            *place += local.place * weight;
            *size += local.size * weight;
        }
    }

    /// The mix, into `out`; unchanged if nothing was added.
    pub fn write(&self, out: &mut Pose) {
        if self.total <= 1e-5 {
            return;
        }
        let k = 1.0 / self.total;
        for ((turn, place, size), local) in self.sum.iter().zip(&mut out.0) {
            *local = Local { turn: Quat::from_vec4(*turn).normalize(), place: *place * k, size: *size * k };
        }
    }
}

/// Bends `leg` so its toe joint moves by `by` (model space), its foot keeping its turn.
/// `placed` is where the bones are, and is brought up to date for the leg. A foot out of
/// reach goes as far as the leg does.
pub fn step(rig: &Rig, pose: &mut Pose, placed: &mut [Local], leg: &Leg, by: Vec3) {
    let (hip, knee, ankle) = (placed[leg.upper].place, placed[leg.lower].place, placed[leg.foot].place);
    let (long, short) = (hip.distance(knee), knee.distance(ankle));
    let to = ankle + by - hip;
    let reach = to.length().clamp((long - short).abs() * 1.02 + 1e-4, (long + short) * 0.999);
    let along = to.normalize_or(Vec3::NEG_Y);
    // The knee stays in the plane it is in now.
    let across = (knee - hip).cross(ankle - knee) * leg.bend;
    let axis = (across - along * across.dot(along)).normalize_or(Vec3::X) * leg.bend;
    let angle = ((long * long + reach * reach - short * short) / (2.0 * long * reach).max(1e-6)).clamp(-1.0, 1.0).acos();
    let bent = Quat::from_axis_angle(axis, -angle) * along;
    let (new_knee, new_ankle) = (hip + bent * long, hip + along * reach);
    let upper = Quat::from_rotation_arc((knee - hip).normalize_or(Vec3::NEG_Y), (new_knee - hip).normalize_or(Vec3::NEG_Y));
    let lower = Quat::from_rotation_arc((ankle - knee).normalize_or(Vec3::NEG_Y), (new_ankle - new_knee).normalize_or(Vec3::NEG_Y));
    let moved = new_ankle - ankle;
    placed[leg.upper].turn = upper * placed[leg.upper].turn;
    placed[leg.lower] = Local { turn: lower * placed[leg.lower].turn, place: new_knee, ..placed[leg.lower] };
    placed[leg.foot].place = new_ankle;
    placed[leg.toe].place += moved;
    for bone in [leg.upper, leg.lower, leg.foot] {
        let above = rig.bones[bone].parent.map_or(Quat::IDENTITY, |p| placed[p].turn);
        pose.0[bone].turn = (above.inverse() * placed[bone].turn).normalize();
    }
}
