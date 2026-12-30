//! A modelled creature's skin in an individual's coat: every texel says which of the
//! palette's colours it is and how light a shade of it ([`super::rig::Slot`]), so a gene
//! that changes a colour repaints whatever is drawn in it, light and shadow and all; and
//! each knows where on the body it lies, so a gene's marking (a dorsal stripe, dapples, a
//! blaze) falls in the right place on any model.

use glam::Vec3;

use super::rig::Rig;
use super::skin::Marking;
use super::{mix, unit_from};
use crate::genes::Traits;

/// An image of RGBA texels, sRGB.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Pixels {
    pub width: u32,
    pub height: u32,
    pub data: Vec<u8>,
}

/// What an individual's genes make of its species' colours. Two alike wear one skin.
#[derive(Clone, Debug, PartialEq)]
pub struct Coat {
    pub colours: Vec<[u8; 3]>,
    /// Markings its genes add to the species' own, which are painted on the skin.
    pub markings: Vec<Marking>,
    pub plain: bool,
    /// Where scattered markings fall: 0 for a coat without any, which many share.
    pub seed: u32,
}

impl Coat {
    pub fn new(colours: &[[u8; 3]], traits: &Traits, seed: u32) -> Self {
        let mut colours = colours.to_vec();
        for &(index, rgb) in &traits.colours {
            if let Some(colour) = colours.get_mut(index as usize) {
                *colour = rgb;
            }
        }
        // Eight ways the spots may fall are plenty, and keep a herd's skins few.
        let scattered = traits.markings.iter().any(|m| matches!(m, Marking::Spots { .. }));
        Self { colours, markings: traits.markings.clone(), plain: traits.plain, seed: if scattered { 1 + seed % 8 } else { 0 } }
    }
}

/// What a texel is part of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Region {
    Torso,
    Neck,
    Head,
    Ear,
    Tail,
    Leg,
}

#[derive(Clone, Copy, Debug)]
struct Texel {
    at: Vec3,
    normal: Vec3,
    region: Region,
}

/// Where on the body every texel of a rig's skin lies.
#[derive(Clone, Debug)]
pub struct Chart {
    texels: Vec<Option<Texel>>,
    /// The trunk's middle and half its length, the head's front, back and half width, the
    /// tail's root and length, the ears' foot and tip, and the height the legs leave it.
    trunk: (f32, f32),
    head: (f32, f32, f32),
    tail: (Vec3, f32),
    ears: (f32, f32),
    legs: f32,
}

impl Chart {
    pub fn new(rig: &Rig, width: u32, height: u32) -> Self {
        let mesh = &rig.mesh;
        let region = |v: usize| {
            let (joint, _) = mesh.joints[v].iter().zip(&mesh.weights[v]).max_by(|a, b| a.1.total_cmp(b.1)).unwrap_or((&0, &1.0));
            let name = rig.bones[*joint as usize].name.as_str();
            match name {
                "head" | "jaw" | "lids" => Region::Head,
                _ if name.starts_with("neck") => Region::Neck,
                _ if name.starts_with("ear") => Region::Ear,
                _ if name.starts_with("tail") => Region::Tail,
                _ if name.ends_with("_lower") || name.ends_with("_foot") || name.ends_with("_toe") => Region::Leg,
                _ => Region::Torso,
            }
        };
        let mut texels = vec![None; (width * height) as usize];
        let (mut trunk, mut head, mut ears) = ((f32::MAX, f32::MIN), (f32::MAX, f32::MIN, 0.0f32), (f32::MAX, f32::MIN));
        let (mut root, mut long, mut legs) = (Vec3::ZERO, 1e-3f32, 0.0f32);
        for (v, p) in mesh.positions.iter().enumerate() {
            let p = Vec3::from(*p);
            match region(v) {
                Region::Torso => trunk = (trunk.0.min(p.z), trunk.1.max(p.z)),
                Region::Head => head = (head.0.min(p.z), head.1.max(p.z), head.2.max(p.x.abs())),
                Region::Ear => ears = (ears.0.min(p.y), ears.1.max(p.y)),
                Region::Leg => legs = legs.max(p.y),
                _ => {}
            }
        }
        if let Some(&first) = rig.tail.first() {
            let start = Vec3::from(rig.bones[first].inverse_bind.inverse().w_axis.truncate());
            root = start;
            let far = (0..mesh.positions.len()).filter(|&v| region(v) == Region::Tail).map(|v| start.distance(mesh.positions[v].into()));
            long = far.fold(1e-3, f32::max);
        }
        for t in mesh.indices.chunks_exact(3) {
            let [a, b, c] = [t[0], t[1], t[2]].map(|i| i as usize);
            let uv = |v: usize| glam::Vec2::from(mesh.uvs[v]) * glam::Vec2::new(width as f32, height as f32);
            let p = |v: usize| Vec3::from(mesh.positions[v]);
            let (ua, ub, uc) = (uv(a), uv(b), uv(c));
            let area = (ub - ua).perp_dot(uc - ua);
            if area.abs() < 1e-6 {
                continue;
            }
            let normal = (p(b) - p(a)).cross(p(c) - p(a)).normalize_or(Vec3::Y);
            // A texel over, so the skin's edges are marked as their faces are.
            let low = ua.min(ub).min(uc).floor() - 1.0;
            let high = ua.max(ub).max(uc).ceil() + 1.0;
            for y in low.y.max(0.0) as u32..(high.y as u32).min(height) {
                for x in low.x.max(0.0) as u32..(high.x as u32).min(width) {
                    let q = glam::Vec2::new(x as f32 + 0.5, y as f32 + 0.5);
                    let (wa, wb) = ((ub - q).perp_dot(uc - q) / area, (uc - q).perp_dot(ua - q) / area);
                    let wc = 1.0 - wa - wb;
                    let inside = wa.min(wb).min(wc) >= -1e-4;
                    let slot = &mut texels[(y * width + x) as usize];
                    if !inside && (slot.is_some() || wa.min(wb).min(wc) < -0.6) {
                        continue;
                    }
                    let nearest = if wa >= wb && wa >= wc { a } else if wb >= wc { b } else { c };
                    *slot = Some(Texel { at: p(a) * wa + p(b) * wb + p(c) * wc, normal, region: region(nearest) });
                }
            }
        }
        Self { texels, trunk: ((trunk.0 + trunk.1) / 2.0, (trunk.1 - trunk.0) / 2.0), head, tail: (root, long), ears, legs: legs.max(1e-3) }
    }

    /// The colour `marking` gives a texel, if it covers it.
    fn marked(&self, marking: &Marking, texel: &Texel, seed: u32) -> Option<[u8; 3]> {
        let Texel { at, normal, region } = *texel;
        let back = matches!(region, Region::Torso | Region::Neck);
        let coat = !matches!(region, Region::Leg | Region::Ear);
        let (front, rear, wide) = self.head;
        match *marking {
            Marking::Spots { colour, size, density } => {
                if !coat || normal.y < -0.5 {
                    return None;
                }
                let cell = (size * 2.2).max(0.0625);
                let base = (at / cell).floor();
                for i in 0..27 {
                    let c = base + Vec3::new((i % 3) as f32 - 1.0, (i / 3 % 3) as f32 - 1.0, (i / 9) as f32 - 1.0);
                    let key = mix(mix(mix(u64::from(seed) ^ 41, c.x as i64 as u64), c.y as i64 as u64), c.z as i64 as u64);
                    let jitter = Vec3::new(unit_from(mix(key, 1)), unit_from(mix(key, 2)), unit_from(mix(key, 3)));
                    if unit_from(key) <= density && at.distance((c + jitter) * cell) < size / 2.0 * (0.7 + 0.6 * unit_from(mix(key, 4))) {
                        return Some(colour);
                    }
                }
                None
            }
            Marking::Stripes { colour, width, spacing } => {
                let along = (at.z + (at.y * 9.0 + at.x * 3.0).sin() * spacing * 0.14).rem_euclid(spacing);
                (coat && normal.y > -0.5 && along < width).then_some(colour)
            }
            Marking::Socks { colour, height } => (region == Region::Leg && at.y < height * self.legs).then_some(colour),
            Marking::TailTip { colour, length } => (region == Region::Tail && at.distance(self.tail.0) > (1.0 - length) * self.tail.1).then_some(colour),
            Marking::Mask { colour } => (region == Region::Head && (front + (rear - front) * 0.4..front + (rear - front) * 0.62).contains(&at.z)).then_some(colour),
            Marking::Muzzle { colour } => (region == Region::Head && at.z < front + (rear - front) * 0.42).then_some(colour),
            Marking::Blaze { colour } => (region == Region::Head && at.x.abs() < wide * 0.24 && (normal.y > 0.3 || normal.z < -0.6)).then_some(colour),
            Marking::EarTips { colour } => (region == Region::Ear && at.y > self.ears.0 + (self.ears.1 - self.ears.0) * 0.62).then_some(colour),
            Marking::Hood { colour } => matches!(region, Region::Head | Region::Neck).then_some(colour),
            Marking::Collar { colour, width } => (back && at.z > rear && at.z < rear + width).then_some(colour),
            Marking::Saddle { colour } => (region == Region::Torso && normal.y > 0.25 && (at.z - self.trunk.0).abs() < self.trunk.1 * 0.55).then_some(colour),
            Marking::Dorsal { colour, width } => ((back || region == Region::Tail) && normal.y > 0.5 && at.x.abs() < width / 2.0).then_some(colour),
        }
    }
}

/// A colour at a shade of itself (1 as given), its shadows a little cool and its lights a
/// little warm; `tools/models/kit/skin.py` paints with the same.
pub fn ramp(base: Vec3, shade: f32) -> Vec3 {
    let colour = base * shade + Vec3::splat((shade - 1.0).max(0.0) * 0.10);
    let (dark, light) = ((1.0 - shade).clamp(0.0, 1.0), (shade - 1.0).clamp(0.0, 1.0));
    (colour * (Vec3::ONE + dark * Vec3::new(-0.10, -0.03, 0.14) + light * Vec3::new(0.06, 0.0, -0.12))).clamp(Vec3::ZERO, Vec3::ONE)
}

/// A rig's skin painted in `coat`: `skin` as drawn, `slots` its slots if it has them.
/// Without them the skin is worn as it is.
pub fn paint(rig: &Rig, chart: &Chart, skin: &Pixels, slots: Option<&Pixels>, coat: &Coat) -> Pixels {
    let mut out = skin.clone();
    // What glows says so in the skin's alpha: 255 for none.
    for texel in out.data.chunks_exact_mut(4) {
        texel[3] = 255;
    }
    let Some(slots) = slots.filter(|s| (s.width, s.height) == (skin.width, skin.height)) else { return out };
    let colour = |rgb: [u8; 3]| Vec3::from(rgb.map(f32::from)) / 255.0;
    let palette: Vec<Option<Vec3>> = rig
        .palette
        .iter()
        .map(|slot| {
            let base = coat.colours.get(slot.of? as usize).or(coat.colours.last())?;
            let kept = if coat.plain { slot.plain } else { 1.0 };
            Some((colour(*base) * (Vec3::ONE + (Vec3::from(slot.tint) - Vec3::ONE) * kept)).min(Vec3::ONE))
        })
        .collect();
    for ((texel, slot), place) in out.data.chunks_exact_mut(4).zip(slots.data.chunks_exact(4)).zip(&chart.texels) {
        if slot[2] == 0 {
            continue;
        }
        if let Some(glow) = rig.palette.get(slot[0] as usize).map(|s| s.glow).filter(|&g| g > 0.0) {
            texel[3] = (255.0 * (1.0 - glow.min(1.0))).round() as u8;
        }
        let Some(Some(mut base)) = palette.get(slot[0] as usize).copied() else { continue };
        if let Some(place) = place {
            for marking in &coat.markings {
                if let Some(rgb) = chart.marked(marking, place, coat.seed) {
                    base = colour(rgb);
                }
            }
        }
        let painted = ramp(base, f32::from(slot[1]) / 128.0) * 255.0;
        texel[..3].copy_from_slice(&[painted.x.round() as u8, painted.y.round() as u8, painted.z.round() as u8]);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::creature::rig::Slot;

    /// A coat repaints the texels of the colour it changes, at the shade each was drawn, and
    /// leaves an eye alone; a plain coat loses most of what marks it.
    #[test]
    fn a_coat_repaints_its_own_colour_and_no_other() {
        let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/models/creatures/wolf.glb");
        let mut rig = Rig::read(&std::fs::read(folder).unwrap()).unwrap();
        let slot = |of: Option<u8>, tint: [f32; 3], plain: f32| Slot { name: String::new(), of, tint, plain, rgb: None, glow: 0.0, shine: 0.0 };
        rig.palette = vec![slot(Some(0), [1.0; 3], 1.0), slot(None, [1.0; 3], 1.0), slot(Some(0), [0.5; 3], 0.2)];
        let skin = Pixels { width: 4, height: 1, data: vec![9, 9, 9, 255, 8, 8, 8, 255, 7, 7, 7, 255, 6, 6, 6, 255] };
        let slots = Pixels { width: 4, height: 1, data: vec![0, 128, 255, 255, 1, 128, 255, 255, 2, 128, 255, 255, 0, 64, 255, 255] };
        let chart = Chart::new(&rig, 4, 1);
        let coat = |plain| Coat { colours: vec![[200, 100, 50]], markings: Vec::new(), plain, seed: 0 };
        let worn = paint(&rig, &chart, &skin, Some(&slots), &coat(false));
        let at = |p: &Pixels, i: usize| [p.data[i * 4], p.data[i * 4 + 1], p.data[i * 4 + 2]];
        assert_eq!(at(&worn, 0), [200, 100, 50]);
        assert_eq!(at(&worn, 1), [8, 8, 8], "an eye keeps its colour");
        assert_eq!(at(&worn, 2), [100, 50, 25], "a marking is a tint of the coat");
        let shadow = at(&worn, 3);
        assert!(shadow[0] < 110 && shadow[2] > 25, "a shade of it, a little cool: {shadow:?}");
        assert_eq!(at(&paint(&rig, &chart, &skin, Some(&slots), &coat(true)), 2), [180, 90, 45], "a plain coat keeps a fifth of the marking");
        assert_eq!(paint(&rig, &chart, &skin, None, &coat(false)), skin, "no slots: worn as it is");
    }

    /// Genes that only change colours share a skin whatever the seed; dapples fall eight ways.
    #[test]
    fn a_herd_shares_its_skins() {
        let plain = Traits { colours: vec![(0, [1, 2, 3])], ..Default::default() };
        assert_eq!(Coat::new(&[[9, 9, 9]], &plain, 4), Coat::new(&[[9, 9, 9]], &plain, 700));
        let dappled = Traits { markings: vec![Marking::Spots { colour: [255; 3], size: 0.1, density: 0.5 }], ..Default::default() };
        let coats: std::collections::BTreeSet<u32> = (0..200).map(|seed| Coat::new(&[[9, 9, 9]], &dappled, seed).seed).collect();
        assert_eq!(coats.len(), 8);
    }
}
