//! Terrain shapes: landforms that rise where the climate calls for them (Decision 7: biomes
//! shape terrain, done the way Tectonic and Terralith do it).
//!
//! Each shape definition (`terrain.ron`) names a kind (dunes, mesas, towers and so on) and
//! the boxes of the band table it rises in. Its weight at a position is a product of ramps
//! on the regional fields biomes are picked by (temperature and moisture at the regional
//! elevation, continentalness and the landform class), each fading in over a short ramp
//! just inside an edge of the biome table (`climate.ron`). So dunes rise where deserts lie,
//! with the desert's edges, yet the terrain never asks which biome won and the picker never
//! sees the shapes; moving a band edge moves biomes and shapes together.
//!
//! Rarer shapes take only some regions of their climate, chosen by a slow mask noise of
//! their own. Every outline follows noise: towers, spires and sea stacks rise where a noise
//! passes a threshold, so no two are alike and none is round. Two kinds are things rather
//! than landscapes, and are seeded on jittered grids instead, as many as their rarity and
//! the world's dials allow, on land, gathered into regions of a mask like the rarer
//! shapes': volcanoes, which really are cones around a vent, warped by a third of their
//! radius so their outlines are irregular, their craters breached; and natural arches, a
//! rare find, one at a site, sometimes two or three, very rarely a field of them. Every
//! shape is a pure function of the seed and the position, and costs nothing where its
//! weight is zero.
//!
//! Most shapes change the height of the land. Volcanoes, mesas, dunes, canyons, hills and
//! sea cliffs are terrain, which the climate cools with; towers, spires and arches are
//! features standing on it, which it does not, so a karst tower in a jungle grows
//! no snow cap. An arch is a short, thick span of rock with a window through it
//! (`Shaped::window`), which generation opens in the column.

use fastnoise_lite::{FastNoiseLite, FractalType};

use crate::same::Same;
use crate::climate::{self, Regional};
use crate::content::{Axis, ClimateBox, ShapeKind, WorldContent};
use crate::dials::WorldDials;
use crate::geology::{COAST, Relief, noise, smootherstep, smoothstep};
use crate::rarity::{Rarity, Tier, name_hash};
use crate::rng::hash3;
use crate::rocks::{ProvinceMask, Rocks};
use crate::SEA_LEVEL;
use voxmar_engine::glam::Vec2;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ShapeId(pub u8);

/// How far inside a box's edge a shape fades in, per table axis: °C of temperature, a
/// share of the edge's moisture, continentalness, and landform class.
const RAMPS: [f32; 4] = [1.5, 0.15, 0.05, 0.06];
/// How far a volcano's outline wanders from a circle, as a share of its radius.
const WANDER: f32 = 0.35;
/// How far inside a matching rock province a shape fades in, in blocks.
const PROVINCE_RAMP: f32 = 250.0;
/// Spacing of the slow noise that picks the regions of a rarer shape, in blocks.
const REGION_SCALE: f32 = 1800.0;

/// What the shapes make of one position.
#[derive(Clone, Copy, Debug, Default)]
pub struct Shaped {
    /// Height the terrain shapes add, negative where they cut: the climate sees it.
    pub terrain: f32,
    /// Height of the features standing on the terrain, which the climate does not see.
    pub features: f32,
    /// The shape that changes the position most, if any does.
    pub shape: Option<ShapeId>,
    /// How much of that shape's full form rises here, 0 ..= 1.
    pub strength: f32,
    /// How high a window opens under the features from their foot, in whole blocks: the
    /// arch of a fin of rock.
    pub window: f32,
}

/// The land a shape stands on.
pub struct Ground<'a> {
    /// The regional climate anywhere, for shapes that stand alone, which rise where the
    /// climate at their centre allows.
    pub regional: &'a dyn Fn(i32, i32) -> Regional,
    /// Height of the ground, hills included.
    pub height: f32,
    /// What the hills add to it, which some shapes smooth away.
    pub hills: f32,
    pub relief: &'a Relief,
}

/// A box of the band table, as a span of each table axis.
pub(crate) struct Gate {
    ramps: [(Option<Ramp>, Option<Ramp>); 4],
}

/// The exact endpoint and subtraction used by a band edge's smoothstep. These are
/// constant for the gate; the width must be the rounded endpoint difference, not the
/// nominal ramp (a small ramp can round away at a large endpoint).
#[derive(Clone, Copy)]
struct Ramp {
    start: f32,
    width: f32,
}

impl Ramp {
    fn weight(self, value: f32) -> f32 {
        let t = ((value - self.start) / self.width).clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    }
}

impl Gate {
    /// The gate of a climate box written on the bands of `climate.ron`.
    pub(crate) fn new(content: &WorldContent, climate: &ClimateBox) -> Self {
        Self::from_spans([Axis::Temperature, Axis::Moisture, Axis::Continentalness, Axis::Erosion].map(|axis| content.span(axis, climate.bands(axis))))
    }

    fn from_spans(spans: [(f32, f32); 4]) -> Self {
        let ramps = std::array::from_fn(|axis| {
            let (lo, hi) = spans[axis];
            let ramp = |edge: f32| if axis == 1 { RAMPS[1] * edge.abs().max(0.3) } else { RAMPS[axis] };
            let lower = lo.is_finite().then(|| Ramp { start: lo, width: (lo + ramp(lo)) - lo });
            let upper = hi.is_finite().then(|| {
                let start = hi - ramp(hi);
                Ramp { start, width: hi - start }
            });
            (lower, upper)
        });
        Gate { ramps }
    }

    /// How far inside the box a climate lies, 0 ..= 1, from its regional temperature,
    /// moisture, continentalness and landform class, fading in just inside each edge.
    pub(crate) fn weight(&self, fields: &[f32; 4]) -> f32 {
        let mut weight = 1.0;
        for (&(lower, upper), &v) in self.ramps.iter().zip(fields) {
            if let Some(ramp) = lower {
                weight *= ramp.weight(v);
            }
            if let Some(ramp) = upper {
                weight *= 1.0 - ramp.weight(v);
            }
            if weight == 0.0 {
                break;
            }
        }
        weight
    }
}

struct Shape {
    kind: ShapeKind,
    /// Where it may rise; everywhere when empty.
    gates: Vec<Gate>,
    province: Option<ProvinceMask>,
    /// For regional rarity: the region noise, and the share of its range the shape takes.
    region: Option<(FastNoiseLite, f32)>,
    /// Whether it stands alone (volcanoes) rather than covering its climate, and then the
    /// chance that a cell of its grid holds one.
    alone: bool,
    chance: f32,
    noises: [FastNoiseLite; 3],
    seed: u64,
}

pub struct Shapes {
    list: Vec<Shape>,
    names: Vec<String>,
    /// Direction the prevailing wind blows towards, which dunes face.
    wind: [f32; 2],
    /// The world's volcanism, which raises its volcanoes higher.
    volcanism: f32,
}

impl Shapes {
    pub fn new(seed: u64, dials: &WorldDials, content: &WorldContent, rocks: &Rocks) -> Self {
        let named: Vec<(&str, Rarity)> = content.shapes.iter().map(|s| (s.name.as_str(), s.rarity)).collect();
        let boost = dials.featured.multipliers("shape", &named);
        let list = content
            .shapes
            .iter()
            .zip(boost)
            .map(|(def, boost)| {
                let seed = seed ^ name_hash(&def.name);
                let share = (def.rarity.multiplier() * boost).min(1.0);
                let alone = matches!(def.kind, ShapeKind::Volcanoes { .. } | ShapeKind::Arches { .. });
                let gates = def.climate.iter().map(|b| Gate::new(content, b)).collect();
                Shape {
                    kind: def.kind,
                    gates,
                    province: def.province.as_deref().map(|p| rocks.mask(p)),
                    // Volcanoes keep to volcanic fields, regions of the same mask; within one,
                    // most cells hold a cone.
                    region: if alone {
                        Some((noise(seed, 0x2e61, 1.0 / REGION_SCALE, FractalType::FBm, 2), standalone_chance(def.kind, share, dials).1))
                    } else {
                        (share < 1.0).then(|| (noise(seed, 0x2e61, 1.0 / REGION_SCALE, FractalType::FBm, 2), share))
                    },
                    alone,
                    chance: if alone { standalone_chance(def.kind, share, dials).0 } else { 1.0 },
                    noises: kind_noises(def.kind, seed),
                    seed,
                }
            })
            .collect();
        Self {
            list,
            names: content.shapes.iter().map(|s| s.name.clone()).collect(),
            wind: dials.wind,
            volcanism: dials.volcanism,
        }
    }

    /// The name of a shape (`base:dunes`).
    pub fn name(&self, id: ShapeId) -> &str {
        &self.names[id.0 as usize]
    }

    /// Whether a shape is a sea cliff, whose foot the waves notch.
    /// Whether a shape stands on the land as a rock feature (towers, spires, arches), whose
    /// rock is one stone however the land under it is dressed.
    pub fn feature(&self, id: ShapeId) -> bool {
        matches!(self.list[id.0 as usize].kind, ShapeKind::Towers { .. } | ShapeKind::Spires { .. } | ShapeKind::Arches { .. })
    }

    pub fn sea_cliff(&self, id: ShapeId) -> bool {
        matches!(self.list[id.0 as usize].kind, ShapeKind::SeaCliffs { .. })
    }

    /// What the shapes make of (x, z), on ground of the given height whose regional climate
    /// is `regional`. The land asks through `shape_lanes`; this is for tests and benchmarks.
    #[cfg(test)]
    pub fn shape(&self, x: i32, z: i32, ground: &Ground, regional: &Regional) -> Shaped {
        self.shape_lanes(&[(x, z)], std::slice::from_ref(ground), std::slice::from_ref(regional))[0]
    }

    /// What the shapes make of one to four positions, each on its ground and in its
    /// regional climate, exactly as `shape` at each. The noises most positions sample
    /// (the masks that keep rarer shapes to some regions, and the rolling hills) are worked
    /// out side by side, one position per lane (see `crate::noise`); lanes past the
    /// positions mean nothing.
    pub fn shape_lanes(&self, at: &[(i32, i32)], grounds: &[Ground], regionals: &[Regional]) -> [Shaped; 4] {
        let n = at.len();
        let x: [f32; 4] = std::array::from_fn(|k| at[k.min(n - 1)].0 as f32);
        let z: [f32; 4] = std::array::from_fn(|k| at[k.min(n - 1)].1 as f32);
        // A noise at the lanes that need it: alone if one does, side by side if more.
        let sample = |noise: &FastNoiseLite, need: &[bool; 4], x: [f32; 4], z: [f32; 4]| -> [f32; 4] {
            let mut lanes = (0..n).filter(|&k| need[k]);
            match (lanes.next(), lanes.next()) {
                (None, _) => [0.0; 4],
                (Some(k), None) => {
                    let mut v = [0.0; 4];
                    v[k] = noise.get_noise_2d(x[k], z[k]);
                    v
                }
                _ => crate::noise::get_2d_x4(noise, x, z),
            }
        };
        let fields: [[f32; 4]; 4] = std::array::from_fn(|k| {
            let Some(r) = regionals.get(k) else { return [0.0; 4] };
            [r.temperature(), r.moisture(), r.continentalness, r.erosion]
        });
        let mut out = [Shaped::default(); 4];
        let mut most = [0.5f32; 4];
        // The height of arches' rock, which alone may have windows under it.
        let mut arches = [0.0f32; 4];
        for (i, shape) in self.list.iter().enumerate() {
            let mut weight = [0.0f32; 4];
            for k in 0..n {
                if shape.reaches(&grounds[k]) {
                    // Shapes that stand alone weigh their climate at their centre instead.
                    weight[k] = if shape.alone { 1.0 } else { shape.climate_weight(x[k], z[k], &fields[k], &regionals[k]) };
                }
            }
            // Risen only where its weight is not zero (a NaN weight would rise, as it always
            // has).
            let active = weight.map(|w| w > 0.0 || w.is_nan());
            // Shapes that stand alone weigh their regions at their centre.
            if let Some((noise, share)) = shape.region.as_ref().filter(|_| !shape.alone) {
                let need = active;
                let mask = sample(noise, &need, x, z);
                for k in (0..n).filter(|&k| need[k]) {
                    weight[k] *= shape.region_share(*share, mask[k]);
                }
            }
            let active = weight.map(|w| w > 0.0 || w.is_nan());
            let rise: [(f32, f32, f32); 4] = match shape.kind {
                ShapeKind::Hills { height, spacing } => {
                    let folded = sample(&shape.noises[0], &active, x.map(|x| x / spacing), z.map(|z| z / spacing));
                    std::array::from_fn(|k| if active[k] { hills(weight[k], height, folded[k]) } else { (0.0, 0.0, 0.0) })
                }
                _ => std::array::from_fn(|k| if k < n && active[k] { self.rise(shape, x[k], z[k], weight[k], &grounds[k]) } else { (0.0, 0.0, 0.0) }),
            };
            for k in (0..n).filter(|&k| active[k]) {
                let (terrain, features, strength) = rise[k];
                out[k].terrain += terrain;
                out[k].features += features;
                if features > 0.0 && matches!(shape.kind, ShapeKind::Arches { .. }) {
                    arches[k] += features;
                    out[k].window = out[k].window.max(self.arches(shape, x[k], z[k], &grounds[k]).1);
                }
                let change = terrain.abs() + features;
                if change > most[k] {
                    most[k] = change;
                    out[k].shape = Some(ShapeId(i as u8));
                    out[k].strength = strength;
                }
            }
        }
        // No window under a tower or spire an arch runs into: it would stand on stilts.
        for k in 0..n {
            if out[k].features > arches[k] + 1.0 {
                out[k].window = 0.0;
            }
        }
        out
    }

    /// What one shape makes of a position where its weight is `weight`: the height it adds
    /// to the terrain and as features, and how much of its full form rises there.
    fn rise(&self, shape: &Shape, x: f32, z: f32, weight: f32, ground: &Ground) -> (f32, f32, f32) {
        let [n0, n1, n2] = &shape.noises;
        match shape.kind {
            ShapeKind::Hills { height, spacing } => hills(weight, height, n0.get_noise_2d(x / spacing, z / spacing)),
            ShapeKind::Dunes { height, spacing } => {
                let [wx, wz] = self.wind;
                let (along, across) = ((x * wx + z * wz) / spacing, (z * wx - x * wz) / (spacing * 2.6));
                let crest = |along: f32| 1.0 - n0.get_noise_2d(along, across).abs();
                // Sampled upwind as well, the lee side of each crest falls away steeply.
                let here = crest(along);
                let dune = (here + 0.6 * (here - crest(along - 0.35))).clamp(0.0, 1.3);
                // Fields of tall dunes with calm margins, and some flattened crests; none on
                // the flanks of ranges.
                let amount = n1.get_noise_2d(x / (spacing * 14.0), z / (spacing * 14.0));
                let size = (1.0 - (amount / 0.6).powi(2)).clamp(0.2, 1.0) * (1.0 - smoothstep(0.1, 0.35, ground.relief.mountain));
                let cap = 0.8 + 0.35 * n2.get_noise_2d(x / (spacing * 4.0), z / (spacing * 4.0));
                let h = dune.min(cap).max(0.0).same_powf(1.4);
                (weight * size * height * h, 0.0, weight * size)
            }
            ShapeKind::Mesas { height, spacing } => {
                // Tiers at three levels of a mesa noise, lower towards the valleys, each mesa
                // its own height; risers a few blocks wide.
                let m = n0.get_noise_2d(x / spacing, z / spacing) - 0.5 * ground.relief.valley;
                let vary = 0.7 + 0.6 * n1.get_noise_2d(x / (spacing * 0.7), z / (spacing * 0.7)).abs();
                let mut level = 0.0;
                for (threshold, share) in [(-0.14, 0.4), (0.06, 0.3), (0.24, 0.3)] {
                    level += share * smoothstep(threshold, threshold + 0.022, m);
                }
                let rise = weight * level * height * vary;
                // The tops are flat: hills are smoothed away under them.
                // Every tier shows the shape's banded ground, from its first riser up.
                (rise - ground.hills * weight * smoothstep(0.0, 0.3, level), 0.0, weight * (level * 4.0).min(1.0))
            }
            ShapeKind::Canyons { depth, width } => {
                // Distance from the canyon's line, in half widths: the noise's typical slope
                // where it crosses zero (measured, about 3 per unit) turns its value into blocks.
                let scale = width * 14.0;
                let t = n0.get_noise_2d(x / scale, z / scale).abs() / (3.0 / scale * width * 0.5);
                if t >= 1.0 {
                    return (0.0, 0.0, 0.0);
                }
                let room = (ground.height - SEA_LEVEL as f32 - 5.0).max(0.0);
                let deep = (depth * (0.7 + 0.6 * n1.get_noise_2d(x / 900.0, z / 900.0).abs())).min(room);
                // Three steps down to a flat floor.
                let s = ((1.0 - t) / 0.75).min(1.0) * 3.0;
                let stepped = (s.floor() + smoothstep(0.75, 1.0, s.fract())) / 3.0;
                let cut = weight * deep * stepped;
                (-cut, 0.0, cut / depth)
            }
            ShapeKind::Towers { height, spacing } => {
                // Towers where a noise rises past a threshold, so each has its own ragged
                // outline and some merge into ridges; the threshold falls where the cluster
                // noise is high, and low knolls stand between them.
                let cluster = n1.get_noise_2d(x / (spacing * 6.0), z / (spacing * 6.0));
                let (wx, wz) = (x + 9.0 * n2.get_noise_2d(x / 23.0, z / 23.0), z + 9.0 * n2.get_noise_2d(x / 23.0 + 41.3, z / 23.0));
                let n = n0.get_noise_2d(wx / spacing, wz / spacing);
                // Towers gather where the cluster noise is high, and the plain between those
                // clusters is open.
                let field = smoothstep(-0.1, 0.2, cluster);
                if field <= 0.0 {
                    return (-0.6 * ground.hills * weight, 0.0, 0.0);
                }
                let threshold = 0.5 - 0.15 * cluster;
                let tall = 0.35 + 0.65 * (0.5 + 0.5 * n1.get_noise_2d(x / (spacing * 1.3) + 7.1, z / (spacing * 1.3)));
                let tower = smoothstep(threshold, threshold + 0.05, n) * (0.75 + 0.25 * smoothstep(threshold, 0.95, n)) * tall * field;
                let knoll = 0.12 * smoothstep(threshold - 0.25, threshold - 0.1, n);
                let rise = tower.max(knoll);
                // The plain between the towers is flat.
                (-0.6 * ground.hills * weight, weight * height * rise, weight * rise)
            }
            ShapeKind::Spires { height, spacing } => {
                // Spikes where a noise rises past a threshold, tapering to points at its
                // peaks, in clusters; outlines ragged with a short warp.
                let cluster = n1.get_noise_2d(x / (spacing * 5.0), z / (spacing * 5.0));
                let (wx, wz) = (x + 4.0 * n2.get_noise_2d(x / 11.0, z / 11.0), z + 4.0 * n2.get_noise_2d(x / 11.0 + 17.3, z / 11.0));
                let n = n0.get_noise_2d(wx / spacing, wz / spacing);
                // Only in a few clusters of a region (where the cluster noise is high), and
                // there a few spikes each: a find in the desert, not its landform.
                let field = smoothstep(0.42, 0.58, cluster);
                if field <= 0.0 {
                    return (0.0, 0.0, 0.0);
                }
                let threshold = 0.66 - 0.1 * cluster;
                let t = ((n - threshold) / (1.0 - threshold)).max(0.0) * field;
                let tall = 0.35 + 0.65 * (0.5 + 0.5 * n1.get_noise_2d(x / (spacing * 1.7) + 3.3, z / (spacing * 1.7)));
                let spike = t.same_powf(0.55).min(1.0) * tall;
                (0.0, weight * height * spike, weight * spike)
            }
            ShapeKind::Volcanoes { height, radius } => {
                // A clean cone: the hills under it are smoothed away towards its summit.
                let (rise, summit) = self.volcano(shape, x, z, height, radius, ground);
                (rise - ground.hills * smoothstep(0.0, 0.5, summit), 0.0, summit)
            }
            ShapeKind::SeaCliffs { height } => {
                // Upland held high right to the shore, then falling sheer to the sea.
                let c = ground.relief.continental;
                let rim = smoothstep(COAST - 0.002, COAST + 0.003, c) * (1.0 - smoothstep(COAST + 0.02, COAST + 0.12, c));
                let tall = weight * height * (0.6 + 0.4 * n0.get_noise_2d(x / 300.0, z / 300.0));
                // Stacks left standing offshore as the cliffs wore back, where a noise rises
                // past a threshold: ragged outlines, some joined into reefs.
                let offshore = smoothstep(COAST - 0.035, COAST - 0.022, c) * (1.0 - smoothstep(COAST - 0.007, COAST - 0.002, c));
                let mut stack = 0.0;
                if offshore > 0.0 {
                    let (wx, wz) = (x + 5.0 * n1.get_noise_2d(x / 9.0, z / 9.0), z + 5.0 * n1.get_noise_2d(x / 9.0 + 23.0, z / 9.0));
                    let n = n2.get_noise_2d(wx / 34.0, wz / 34.0);
                    let pillar = smoothstep(0.55, 0.6, n);
                    let top = SEA_LEVEL as f32 + tall * (0.35 + 0.6 * (0.5 + 0.5 * n1.get_noise_2d(x / 60.0, z / 60.0))) * offshore;
                    stack = pillar * (top - ground.height).max(0.0);
                }
                (tall * rim + stack, 0.0, weight * rim.max(offshore * (stack > 0.0) as u8 as f32))
            }
            ShapeKind::Fjords { depth } => {
                // The floor of a broad valley sinks below the sea where it meets the coast and
                // climbs back out of it inland, between steep walls.
                let inland = smoothstep(COAST, COAST + 0.45, ground.relief.continental);
                let floor = SEA_LEVEL as f32 - depth * (1.0 - inland) + 12.0 * inland;
                // The walls' edge wanders in and out (buttresses and gullies), and they step
                // down in ledges a few blocks high, so a fjord's side is not one plane.
                let wobble = 0.2 * n1.get_noise_2d(x / 40.0, z / 40.0) + 0.07 * n2.get_noise_2d(x / 11.0, z / 11.0);
                let walls = smoothstep(0.55 + wobble, 0.95 + wobble, ground.relief.valley) * (1.0 - smoothstep(0.85, 1.0, inland));
                let cut = weight * walls * (ground.height - floor).max(0.0);
                let step = 7.0 + 6.0 * (0.5 + 0.5 * n2.get_noise_2d(x / 70.0 + 13.0, z / 70.0));
                let (whole, part) = ((cut / step).floor(), (cut / step).fract());
                let terraced = (whole + smoothstep(0.4, 0.6, part)) * step;
                let cut = terraced;
                (-cut, 0.0, weight * walls)
            }
            ShapeKind::Arches { .. } => {
                let (rise, _, strength) = self.arches(shape, x, z, ground);
                (0.0, rise, strength)
            }
        }
    }

    /// The arches at (x, z), if a site of them stands near: the height of their rock, how
    /// high a window opens under it from the ground, and how much of an arch's full form
    /// rises here. A site is one arch, sometimes two or three close together, and very
    /// rarely a field of half a dozen or more; arches stand alone on a jittered grid of
    /// `ARCH_CELL` blocks, gathered into the regions of their climate their rarity allows.
    /// Each is a short, thick span of rock, steep-sided and higher in the middle, with an
    /// opening through the middle that rounds down to legs at both ends, under a lintel a
    /// third of its height; its outline is warped a little by noise.
    fn arches(&self, shape: &Shape, x: f32, z: f32, ground: &Ground) -> (f32, f32, f32) {
        let ShapeKind::Arches { span, height } = shape.kind else { return (0.0, 0.0, 0.0) };
        let Some(site) = self.standalone(shape, x, z, ARCH_CELL, ARCH_REACH, ground) else { return (0.0, 0.0, 0.0) };
        let u = site.units;
        let count = if u[4] > 0.97 { 6 + (u[5] * 4.0) as u32 } else { 1 + u32::from(u[3] > 0.7) + u32::from(u[3] > 0.93) };
        let spread = if count > 3 { 80.0 } else { 36.0 };
        // A small warp, so outlines are not ruled.
        let [_, _, n2] = &shape.noises;
        let (wx, wz) = (x + 1.5 * n2.get_noise_2d(x / 9.0, z / 9.0), z + 1.5 * n2.get_noise_2d(x / 9.0 + 37.1, z / 9.0));
        let full = smoothstep(0.0, 0.5, site.weight);
        let (mut rock, mut window, mut strength) = (0.0f32, 0.0f32, 0.0f32);
        for k in 0..count {
            let h = hash3(shape.seed ^ 0xa4c5, site.cell[0] * 16 + k as i32, 0, site.cell[1]);
            let unit = |i: u32| ((h >> (i * 10)) & 0x3ff) as f32 / 1023.0;
            let centre = if k == 0 {
                Vec2::from(site.centre)
            } else {
                Vec2::from(site.centre) + crate::same::from_angle(unit(0) * std::f32::consts::TAU) * spread * (0.5 + 0.5 * unit(1))
            };
            let (dx, dz) = (wx - centre.x, wz - centre.y);
            let half = span * (0.22 + 0.18 * unit(2));
            let thick = 3.0 + 2.0 * unit(3);
            if dx.abs() > half + thick || dz.abs() > half + thick {
                continue;
            }
            let along = crate::same::from_angle(unit(4) * std::f32::consts::TAU);
            let (s, t) = (dx * along.x + dz * along.y, -dx * along.y + dz * along.x);
            // A rounded oblong, steep at its edges.
            let shape_at = (s / half).powi(4) + (t / thick).powi(2);
            let inside = 1.0 - smoothstep(0.8, 1.0, shape_at);
            if inside <= 0.0 {
                continue;
            }
            let tall = full * height * (0.75 + 0.4 * unit(5));
            rock = rock.max(tall * (0.88 + 0.12 * (1.0 - (s / half).powi(2))) * inside);
            strength = strength.max(site.weight * inside);
            // The opening, between legs a third of the span long at least three blocks.
            let open = half - (0.32 * half).max(3.0);
            if tall >= 9.0 && open > 2.0 && s.abs() < open {
                window = window.max(((1.0 - (s / open).powi(2)).sqrt() * (0.65 * tall).min(tall - 4.0)).floor());
            }
        }
        (rock, window, strength)
    }

    /// The standalone shape of the grid cell holding (x, z), if the cell holds one and it
    /// may reach `reach` blocks from its centre to the position: each sits well inside its
    /// cell, so no other cell can reach the position. Gives its centre, eight uniform values
    /// of its own, and its weight in the climate at its centre.
    fn standalone(&self, shape: &Shape, x: f32, z: f32, cell: f32, reach: f32, ground: &Ground) -> Option<Standalone> {
        let (cx, cz) = ((x / cell).floor() as i32, (z / cell).floor() as i32);
        let a = hash3(shape.seed, cx, 0, cz);
        if (a & 0xffff) as f32 / 65536.0 >= shape.chance {
            return None;
        }
        let b = hash3(shape.seed ^ 0xa1, cx, 0, cz);
        let unit = |k: usize| (([a, b][k / 4] >> (k % 4 * 16)) & 0xffff) as f32 / 65536.0;
        let units = std::array::from_fn(&unit);
        let centre = [(cx as f32 + 0.3 + 0.4 * unit(1)) * cell, (cz as f32 + 0.3 + 0.4 * unit(2)) * cell];
        // Out of its reach, the climate at its centre need not be weighed. (A distance is at
        // least its larger part, which spares most positions the root.)
        let (dx, dz) = (x - centre[0], z - centre[1]);
        if dx.abs() >= reach || dz.abs() >= reach || dx.same_hypot(dz) >= reach {
            return None;
        }
        // Outside the shape's regions (a volcano's fields), before the dearer climate.
        let region = match &shape.region {
            Some((noise, share)) => shape.region_share(*share, noise.get_noise_2d(centre[0], centre[1])),
            None => 1.0,
        };
        if region <= 0.0 {
            return None;
        }
        let regional = (ground.regional)(centre[0] as i32, centre[1] as i32);
        let fields = [regional.temperature(), regional.moisture(), regional.continentalness, regional.erosion];
        // On land: a cone rising from the sea would show as a ring of reefs.
        let weight = region * shape.climate_weight(centre[0], centre[1], &fields, &regional) * smoothstep(0.05, 0.25, regional.continentalness);
        (weight > 0.2).then_some(Standalone { centre, cell: [cx, cz], units, weight })
    }

    /// A volcano's cone at (x, z), if one stands there: the height it adds and how near its
    /// summit the position is, 0 ..= 1.
    fn volcano(&self, shape: &Shape, x: f32, z: f32, height: f32, radius: f32, ground: &Ground) -> (f32, f32) {
        let Some(cone) = self.standalone(shape, x, z, radius * 6.0, radius * 1.25 * (1.0 + WANDER), ground) else { return (0.0, 0.0) };
        let height = height * cone.weight * (0.75 + 0.4 * self.volcanism);
        let u = cone.units;
        let r = radius * (0.75 + 0.5 * u[3]);
        let Some((t, cos, sin, d)) = cone.reach(shape, x, z, r, WANDER) else { return (0.0, 0.0) };
        // Concave flanks that meet the land without a crease, and a crater with a rim.
        let flank = |t: f32| (1.0 - t).same_powf(1.7) * smootherstep(0.0, 0.35, 1.0 - t);
        let crater = 0.14 + 0.12 * u[4];
        let rim = flank(crater);
        let floor = rim - 0.12 - 0.2 * u[5];
        let mut h = if t >= crater { flank(t) } else { floor + (rim - floor) * smoothstep(crater * 0.6, crater, t) };
        // The rim breached on one side, where lava once poured out: a horseshoe crater.
        let (bx, bz) = (u[7] * std::f32::consts::TAU).same_sin_cos();
        let breach = smoothstep(0.6, 0.92, cos * bz + sin * bx) * (1.0 - smoothstep(crater, crater * 2.2, t));
        h -= (rim - floor) * 0.85 * breach;
        // Shallow gullies down the flanks.
        let k = r / 22.0;
        let gully = shape.noises[1].get_noise_3d(cos * k, sin * k, d / 40.0).abs();
        h *= 1.0 - 0.04 * (1.0 - gully) * smoothstep(crater, crater + 0.1, t);
        (height * (0.55 + 0.45 * u[6]) * h, 1.0 - t)
    }
}

/// A standalone shape of a grid cell.
struct Standalone {
    centre: [f32; 2],
    cell: [i32; 2],
    units: [f32; 8],
    /// How strongly the climate at its centre lets it rise, 0 ..= 1.
    weight: f32,
}

impl Standalone {
    /// Where (x, z) lies on a shape of radius `r` whose outline wanders by up to `wander`
    /// of it: its distance from the centre over the radius, the direction from the centre,
    /// and the distance, all measured in warped space. `None` outside it. The warp is a
    /// noise about as wide as the shape, so its contours bend into irregular lobes rather
    /// than the rays of a star that an outline wandering with the angle draws.
    fn reach(&self, shape: &Shape, x: f32, z: f32, r: f32, wander: f32) -> Option<(f32, f32, f32, f32)> {
        let (dx, dz) = (x - self.centre[0], z - self.centre[1]);
        let outside = r * (1.0 + wander);
        if dx.abs() >= outside || dz.abs() >= outside || dx.same_hypot(dz) >= outside {
            return None;
        }
        let (ox, oz) = (self.cell[0] as f32 * 17.0, self.cell[1] as f32 * 17.0);
        let (u, v) = (ox + 0.55 * dx / r, oz + 0.55 * dz / r);
        let warp = |noise: &FastNoiseLite, at: (f32, f32)| wander * r * noise.get_noise_2d(at.0, at.1).clamp(-1.0, 1.0);
        let (dx, dz) = (dx + warp(&shape.noises[0], (u, v)), dz + warp(&shape.noises[2], (u + 31.7, v - 47.3)));
        let d = dx.same_hypot(dz);
        let t = d / r;
        let (cos, sin) = if d > 0.0 { (dx / d, dz / d) } else { (1.0, 0.0) };
        (t < 1.0).then_some((t, cos, sin, d))
    }
}

impl Shape {
    /// Whether the shape can change ground like this at all, whatever its climate: a cheap
    /// test that spares weighing it.
    fn reaches(&self, ground: &Ground) -> bool {
        let c = ground.relief.continental;
        match self.kind {
            ShapeKind::SeaCliffs { .. } => c > COAST - 0.035 && c < COAST + 0.12,
            ShapeKind::Fjords { .. } => ground.relief.valley > 0.55,
            _ => true,
        }
    }

    /// How strongly the shape rises at a position, 0 ..= 1, from its climate gates, rock
    /// province and rarity. (Generation weighs them apart, the cheaper first.)
    #[cfg(test)]
    fn weight(&self, x: f32, z: f32, fields: &[f32; 4], regional: &Regional) -> f32 {
        let weight = self.climate_weight(x, z, fields, regional);
        match &self.region {
            Some((noise, share)) if weight > 0.0 => weight * self.region_share(*share, noise.get_noise_2d(x, z)),
            _ => weight,
        }
    }

    /// How strongly the shape's climate gates and rock province let it rise at a position,
    /// 0 ..= 1: its weight before its rarity takes some regions away (`region_share`).
    fn climate_weight(&self, x: f32, z: f32, fields: &[f32; 4], regional: &Regional) -> f32 {
        let mut weight = if self.gates.is_empty() { 1.0 } else { self.gates.iter().map(|g| g.weight(fields)).fold(0.0, f32::max) };
        if weight > 0.0
            && let Some(province) = &self.province
        {
            weight *= if province.contains(x, z, regional.warp) { smoothstep(0.0, PROVINCE_RAMP, province.depth(x, z, regional.warp)) } else { 0.0 };
        }
        weight
    }

    /// How much of the shape a region whose mask noise is `mask` takes, 0 ..= 1, for a
    /// shape that takes `share` of its climate's regions.
    fn region_share(&self, share: f32, mask: f32) -> f32 {
        region_share(share, mask)
    }
}

/// How much of something that takes `share` of the regions of a slow mask noise a region
/// whose mask is `mask` holds, 0 ..= 1: all of it in the top `share` of the noise's range,
/// fading out over a short ramp, none below.
pub(crate) fn region_share(share: f32, mask: f32) -> f32 {
    let u = climate::uniform(mask);
    let fade = (share / 2.0).min(0.03);
    smoothstep(1.0 - share, 1.0 - share + fade, u)
}

/// Cells of the grid arch sites stand on, and the farthest an arch of a site reaches
/// from its centre: well inside its cell, so no other cell's site reaches a position.
const ARCH_CELL: f32 = 512.0;
const ARCH_REACH: f32 = 130.0;

/// What rolling hills of the given height make of a position where their weight is
/// `weight` and their noise `n`: folded noise, round tops with creased hollows between them.
fn hills(weight: f32, height: f32, n: f32) -> (f32, f32, f32) {
    (weight * height * (2.0 * n.abs()).min(1.5), 0.0, weight)
}

/// The noises each kind reads, at frequency 1 (callers scale positions themselves).
fn kind_noises(kind: ShapeKind, seed: u64) -> [FastNoiseLite; 3] {
    let octaves = match kind {
        ShapeKind::Hills { .. } | ShapeKind::Mesas { .. } | ShapeKind::Canyons { .. } => 2,
        _ => 1,
    };
    [noise(seed, 0x5a7e, 1.0, FractalType::FBm, octaves), noise(seed, 0x5a7f, 1.0, FractalType::FBm, 2), noise(seed, 0x5a80, 1.0, FractalType::FBm, 1)]
}

/// The chance that a cell of a standalone shape's grid holds one where it may, and the
/// share of the world's regions it may: about one volcano per fifteen square kilometres
/// in a moderately volcanic world, at rare, gathered into volcanic fields where most cells
/// hold one, so a field of cones is a place rather than cones scattered everywhere; arch
/// sites likewise gather in arch country.
fn standalone_chance(kind: ShapeKind, share: f32, dials: &WorldDials) -> (f32, f32) {
    // Arches: a site per eight or nine square kilometres of their climate, at very rare.
    let (base, rarity) = match kind {
        ShapeKind::Volcanoes { .. } => (0.15 * (0.15 + 1.4 * dials.volcanism), Rarity::Rare),
        ShapeKind::Arches { .. } => (0.03, Rarity::VeryRare),
        _ => (1.0, Rarity::Rare),
    };
    let overall = (base * share / rarity.multiplier()).min(1.0);
    let fields = (overall / 0.6).clamp(0.05, 0.6);
    ((overall / fields).min(0.9), fields)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Literal precomputed-ramp predecessor; it derives every endpoint at the call,
    /// without reading the production gate's ramps or using its weight helper.
    fn original_gate_weight(spans: &[(f32, f32); 4], fields: &[f32; 4]) -> f32 {
        let mut weight = 1.0;
        for (axis, (&(lo, hi), &v)) in spans.iter().zip(fields).enumerate() {
            let ramp = |edge: f32| if axis == 1 { RAMPS[1] * edge.abs().max(0.3) } else { RAMPS[axis] };
            if lo.is_finite() {
                weight *= smoothstep(lo, lo + ramp(lo), v);
            }
            if hi.is_finite() {
                weight *= 1.0 - smoothstep(hi - ramp(hi), hi, v);
            }
            if weight == 0.0 {
                break;
            }
        }
        weight
    }

    #[test]
    fn gates_precompute_ramps_keep_original_weight_bits() {
        let any = (f32::NEG_INFINITY, f32::INFINITY);
        let nan = f32::from_bits(0x7fc00123);
        let mut checked = 0;
        let mut check = |gate: &Gate, spans: &[(f32, f32); 4], fields: [f32; 4]| {
            let actual = gate.weight(&fields);
            let expected = original_gate_weight(spans, &fields);
            assert_eq!(actual.to_bits(), expected.to_bits(), "spans {spans:?}, fields {fields:?}: {actual} / {expected}");
            checked += 1;
        };
        let values = [f32::NEG_INFINITY, -f32::MAX, -1.0e8, -25.0, -1.0, -0.0, 0.0, 0.1, 0.3, 0.34, 0.5, 1.0, 17.0, 17.5, 25.0, 1.0e8, f32::MAX, f32::INFINITY, nan];
        let bounds = [any, (17.0, f32::INFINITY), (f32::NEG_INFINITY, 0.34), (0.0, 0.5), (0.3, 0.31), (-10.0, 10.0), (-0.0, 0.0), (1.0e8, 1.0e8), (-f32::MAX, f32::MAX), (f32::MAX, f32::INFINITY), (f32::NEG_INFINITY, -f32::MAX), (1.0, -1.0), (nan, 0.34), (17.0, nan), (f32::INFINITY, f32::NEG_INFINITY)];
        // Other axes are unbounded so no earlier zero can hide the edge under test.
        for axis in 0..4 {
            for (lo, hi) in bounds {
                let mut spans = [any; 4];
                spans[axis] = (lo, hi);
                let gate = Gate::from_spans(spans);
                let ramp = |edge: f32| if axis == 1 { RAMPS[1] * edge.abs().max(0.3) } else { RAMPS[axis] };
                let mut probes = values.to_vec();
                for edge in [lo, lo + ramp(lo), hi - ramp(hi), hi].into_iter().filter(|e| e.is_finite()) {
                    probes.extend([edge, f32::from_bits(edge.to_bits().wrapping_sub(1)), f32::from_bits(edge.to_bits().wrapping_add(1))]);
                }
                for value in probes {
                    let mut fields = [25.0, 0.1, 0.3, 0.2];
                    fields[axis] = value;
                    check(&gate, &spans, fields);
                }
            }
        }
        // Exercise the real constructor and every current terrain/tarn climate box,
        // including products of axes and early zeros before a later NaN.
        let registry = crate::test_registry();
        let content = WorldContent::base(&registry).unwrap();
        let boxes = content.shapes.iter().flat_map(|s| &s.climate).chain(content.tarns.iter().flat_map(|t| &t.climate));
        let mut real_boxes = 0;
        for climate in boxes {
            real_boxes += 1;
            let spans = [Axis::Temperature, Axis::Moisture, Axis::Continentalness, Axis::Erosion].map(|axis| content.span(axis, climate.bands(axis)));
            let gate = Gate::new(&content, climate);
            let ramp = |axis: usize, edge: f32| if axis == 1 { RAMPS[1] * edge.abs().max(0.3) } else { RAMPS[axis] };
            let middle = std::array::from_fn(|axis| {
                let (lo, hi) = spans[axis];
                match (lo.is_finite(), hi.is_finite()) {
                    (true, true) => lo + (hi - lo) * 0.5,
                    (true, false) => lo + 2.0 * ramp(axis, lo),
                    (false, true) => hi - 2.0 * ramp(axis, hi),
                    (false, false) => 0.0,
                }
            });
            for axis in 0..4 {
                let (lo, hi) = spans[axis];
                let mut probes = values.to_vec();
                for edge in [lo, lo + ramp(axis, lo), hi - ramp(axis, hi), hi].into_iter().filter(|e| e.is_finite()) {
                    probes.extend([edge, f32::from_bits(edge.to_bits().wrapping_sub(1)), f32::from_bits(edge.to_bits().wrapping_add(1))]);
                }
                probes.extend([0.25, 0.5, 0.75].into_iter().flat_map(|f| [lo + f * ramp(axis, lo), hi - f * ramp(axis, hi)]).filter(|v| v.is_finite()));
                // Keep other axes inside this actual box so an early zero cannot mask
                // its fade values, including ramps between adjacent float probes.
                for value in probes {
                    let mut fields = middle;
                    fields[axis] = value;
                    check(&gate, &spans, fields);
                }
            }
            check(&gate, &spans, [f32::NEG_INFINITY, nan, nan, nan]);
            check(&gate, &spans, [nan, nan, nan, nan]);
        }
        assert!(real_boxes > 0);
        // Storing the nominal 1.5 ramp would differ: this endpoint loses it to rounding.
        let rounded = Gate::from_spans([(1.0e8, f32::INFINITY), any, any, any]);
        assert_eq!(rounded.ramps[0].0.unwrap().width.to_bits(), 0.0f32.to_bits());
        assert!(rounded.weight(&[1.0e8, 0.0, 0.0, 0.0]).is_nan());
        println!("{checked} original full-weight bit comparisons, {real_boxes} real terrain/tarn boxes");
    }

    #[test]
    fn gates_ramp_in_inside_their_edges() {
        // Temperature 17 °C and up, moisture below 0.34.
        let gate = Gate::from_spans([(17.0, f32::INFINITY), (f32::NEG_INFINITY, 0.34), (f32::NEG_INFINITY, f32::INFINITY), (0.0, 0.5)]);
        let at = |t: f32, m: f32| gate.weight(&[t, m, 0.3, 0.2]);
        assert_eq!(at(16.9, 0.1), 0.0);
        assert_eq!(at(25.0, 0.4), 0.0);
        assert_eq!(at(25.0, 0.1), 1.0);
        // Fading in just inside the edges, never past them.
        let (warm, dry) = (at(17.5, 0.1), at(25.0, 0.32));
        assert!(0.0 < warm && warm < 1.0 && 0.0 < dry && dry < 1.0, "{warm} {dry}");
        assert!(at(18.0, 0.1) > warm);
        assert_eq!(gate.weight(&[25.0, 0.1, 0.3, 0.5]), 0.0);
    }
}

#[cfg(test)]
mod timing {
    use super::*;

    /// `cargo test --release -p voxmar_worldgen shape_timing -- --ignored --nocapture`
    /// prints the time each terrain shape takes per position, weighing and rising.
    #[test]
    #[ignore]
    fn shape_timing() {
        let registry = crate::test_registry();
        let world = crate::Overworld::new(7, std::sync::Arc::new(registry));
        let geology = &world.geology;
        let shapes = geology.shapes();
        let points: Vec<(i32, i32, Relief, Regional)> = (0..40_000)
            .map(|i| {
                let (x, z) = (i % 200 * 13 - 1300, i / 200 * 13 - 1300);
                (x, z, geology.relief(x as f32, z as f32), geology.regional(x, z))
            })
            .collect();
        let anywhere = |x: i32, z: i32| geology.regional(x, z);
        for (i, shape) in shapes.list.iter().enumerate() {
            let start = std::time::Instant::now();
            let mut sum = 0.0;
            let mut active = 0;
            for (x, z, relief, regional) in &points {
                let ground = Ground { regional: &anywhere, height: relief.elevation, hills: 0.0, relief };
                if !shape.reaches(&ground) {
                    continue;
                }
                let fields = [regional.temperature(), regional.moisture(), regional.continentalness, regional.erosion];
                let weight = if shape.alone { 1.0 } else { shape.weight(*x as f32, *z as f32, &fields, regional) };
                if weight > 0.0 {
                    active += 1;
                    let (t, f, _) = shapes.rise(shape, *x as f32, *z as f32, weight, &ground);
                    sum += t + f;
                }
            }
            std::hint::black_box(sum);
            println!("{:24} {:6.1} ns, active at {:.0}%", shapes.names[i], start.elapsed().as_nanos() as f64 / points.len() as f64, 100.0 * active as f64 / points.len() as f64);
        }
    }
}
