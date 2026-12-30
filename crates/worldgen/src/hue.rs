//! Colour harmony: how well the colours of trees, plants and ground blocks sit together.
//!
//! Every candidate's colour is worked out once at load: its block's average colour, times
//! the grass or foliage colour where the game tints it. A biome has a palette, an anchor
//! colour for its canopy (its foliage colour, from its climate or set in data) and for its
//! flowers where data sets one; candidates are weighed by how near their colour lies to the
//! anchor, in Oklab, where distance follows what the eye sees. Hue and saturation count
//! fully and lightness little. Tinted leaves take the place's foliage colour, so any number
//! of green trees grow together; a crown of its own colour (a pink cherry, a blue
//! silverwood, a red maple) grows only where the biome's palette is built around a colour
//! like it, and never as a speck among other colours. Flowers and lone plants much brighter
//! than the grass are rarer accents. A mod's new tree joins any biome its colour and climate
//! suit. The ground keeps to its colours the same way: the blocks of a mixed material are
//! weighed against its main block, and patches unlike the ground's colour grow fewer and
//! smaller (`crate::surface`).

use voxmar_engine::block::{BlockDef, Tint};

use crate::same::Same;
use crate::content::{Axis, BiomeDef, WorldContent};

/// How far from its palette's anchor a canopy's colour may lie and still grow freely; at
/// three times this distance a tree is a rare accent.
pub(crate) const CANOPY_SPREAD: f32 = 0.07;
/// Likewise for a crown of its own colour that a biome without a canopy colour names,
/// against the biome's foliage: looser, as the foliage is no colour the biome chose.
pub(crate) const FOLIAGE_SPREAD: f32 = 0.1;
/// Likewise for flowers against a palette set in data.
pub(crate) const FLOWER_SPREAD: f32 = 0.08;
/// Likewise for the blocks mixed in a ground material, against its main block.
pub(crate) const GROUND_SPREAD: f32 = 0.09;
/// Likewise for carpeting plants against the grass: tight, so the carpet reads as one
/// surface and straw-coloured tufts keep to straw-coloured grass.
pub(crate) const CARPET_SPREAD: f32 = 0.05;
/// Below this harmony with its palette, a crown of its own colour does not grow at all.
pub(crate) const CLASH: f32 = 0.2;
/// Flowers and lone plants unlike the grass's colour grow this much rarer at the most,
/// judged over a wide spread so only the brightest contrasts count fully.
pub(crate) const ACCENT_RARITY: f32 = 0.75;
pub(crate) const CONTRAST_SPREAD: f32 = 0.2;

/// sRGB (0 ..= 255) to Oklab (Björn Ottosson's colour space, as in `voxmar_texgen`).
pub(crate) fn oklab(rgb: [f32; 3]) -> [f32; 3] {
    let linear = rgb.map(|c| {
        let c = (c / 255.0).clamp(0.0, 1.0);
        if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).same_powf(2.4) }
    });
    let [r, g, b] = linear;
    let l = (0.412_221_5 * r + 0.536_332_5 * g + 0.051_445_99 * b).same_cbrt();
    let m = (0.211_903_5 * r + 0.680_699_5 * g + 0.107_396_96 * b).same_cbrt();
    let s = (0.088_302_46 * r + 0.281_718_85 * g + 0.629_978_7 * b).same_cbrt();
    [
        0.210_454_26 * l + 0.793_617_8 * m - 0.004_072_047 * s,
        1.977_998_5 * l - 2.428_592_2 * m + 0.450_593_7 * s,
        0.025_904_037 * l + 0.782_771_77 * m - 0.808_675_77 * s,
    ]
}

/// Oklab to sRGB (0 ..= 255), clamped into gamut.
pub(crate) fn from_oklab([l, a, b]: [f32; 3]) -> [f32; 3] {
    let l_ = l + 0.396_337_78 * a + 0.215_803_76 * b;
    let m_ = l - 0.105_561_346 * a - 0.063_854_17 * b;
    let s_ = l - 0.089_484_18 * a - 1.291_485_5 * b;
    let (l, m, s) = (l_ * l_ * l_, m_ * m_ * m_, s_ * s_ * s_);
    [
        4.076_741_7 * l - 3.307_711_6 * m + 0.230_969_94 * s,
        -1.268_438 * l + 2.609_757_4 * m - 0.341_319_38 * s,
        -0.004_196_086_3 * l - 0.703_418_6 * m + 1.707_614_7 * s,
    ]
    .map(|c| {
        let c = c.clamp(0.0, 1.0);
        255.0 * if c <= 0.003_130_8 { c * 12.92 } else { 1.055 * c.same_powf(1.0 / 2.4) - 0.055 }
    })
}

/// How `soften_grass` changes a colour: the share of its saturation it keeps, how far it
/// turns at most (radians, in Oklab) and the hue it turns to (yellow; 1.9 is pure), and how
/// much lighter it comes out.
const CHROMA: f32 = 0.72;
const WARM: f32 = 0.16;
const TOWARD: f32 = 1.75;
const LIGHT: f32 = 0.025;

/// The grass as the eye should meet it: every grass colour, the climate's and a biome's
/// own, a little less saturated, turned a few degrees towards yellow and a touch lighter,
/// so a meadow reads soft and warm rather than a saturated green. Being the same change
/// everywhere, it keeps every difference between places: forests stay deeper, dry land
/// straw, jungles lusher.
pub(crate) fn soften_grass(rgb: [f32; 3]) -> [f32; 3] {
    let [l, a, b] = oklab(rgb);
    let chroma = a.same_hypot(b) * CHROMA;
    let hue = b.same_atan2(a);
    // Turn towards yellow, but never past it: straw stays straw.
    let hue = hue + (TOWARD - hue).clamp(-WARM, WARM);
    let (sin, cos) = hue.same_sin_cos();
    from_oklab([l + LIGHT, chroma * cos, chroma * sin])
}

/// The grass a block shows, in whole steps of colour: the colours of the biomes about it,
/// softened (`soften_grass`), by their weights. A cell's whole climate cost less than the
/// powers and roots of that softening, and all but its first few digits are rounded away: so
/// it is first worked out nearly (`softened_nearly`), and exactly only where that comes too
/// near the edge between two steps to tell which side it is. The same step either way
/// (`quick_grass_is_the_grass`).
pub(crate) fn grass_of(corners: &[(f32, [f32; 3])]) -> [u8; 3] {
    let sum = |soften: &dyn Fn([f32; 3]) -> Option<[f32; 3]>| {
        let mut total = [0.0f32; 3];
        // Inside a biome all are one colour, softened once.
        let mut last: Option<([f32; 3], [f32; 3])> = None;
        for &(weight, colour) in corners {
            let soft = match last {
                Some((same, soft)) if same == colour => soft,
                _ => soften(colour)?,
            };
            last = Some((colour, soft));
            for k in 0..3 {
                total[k] += weight * soft[k];
            }
        }
        Some(total)
    };
    let told = |c: &[f32; 3]| c.iter().all(|&v| ((v - 0.5) - (v - 0.5).round()).abs() > NEARLY);
    let total = sum(&softened_nearly).filter(told).unwrap_or_else(|| sum(&|c| Some(soften_grass(c))).expect("always exact"));
    total.map(|v| v.round().clamp(0.0, 255.0) as u8)
}

/// How far from `soften_grass` `softened_nearly` may be, in steps of colour, with room to
/// spare: it is held to half of this by its test.
const NEARLY: f32 = 0.004;

/// As `soften_grass`, to within half of `NEARLY`, by tables and a turn worked out from the
/// colour's place in Oklab rather than its angle; none for the few colours it is not that
/// near for (almost black, or on the side of the wheel where the turn changes way).
fn softened_nearly(rgb: [f32; 3]) -> Option<[f32; 3]> {
    use std::sync::LazyLock;
    const STEPS: usize = 1024;
    // sRGB (0 ..= 255) to linear, and the square root of linear to sRGB (0 ..= 255).
    static LINEAR: LazyLock<[f32; STEPS + 2]> = LazyLock::new(|| {
        std::array::from_fn(|i| {
            let c = i as f32 / STEPS as f32;
            if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).same_powf(2.4) }
        })
    });
    static SHOWN: LazyLock<[f32; STEPS + 2]> = LazyLock::new(|| std::array::from_fn(|i| 255.0 * (1.055 * (i as f32 / STEPS as f32).same_powf(2.0 / 2.4) - 0.055)));
    let look = |table: &[f32; STEPS + 2], at: f32| {
        let at = at * STEPS as f32;
        let i = at as usize;
        table[i] + (table[i + 1] - table[i]) * (at - i as f32)
    };
    if rgb.iter().any(|&c| !(8.0..=255.0).contains(&c)) {
        return None;
    }
    // A cube root to f32's own rounding: a guess from the number's bits, twice bettered.
    let root = |x: f32| {
        let mut y = f32::from_bits(x.to_bits() / 3 + 0x2a51_19f2);
        for _ in 0..2 {
            let cube = y * y * y;
            y *= (cube + 2.0 * x) / (2.0 * cube + x);
        }
        y
    };
    let [r, g, b] = rgb.map(|c| look(&LINEAR, c / 255.0));
    let l = root(0.412_221_5 * r + 0.536_332_5 * g + 0.051_445_99 * b);
    let m = root(0.211_903_5 * r + 0.680_699_5 * g + 0.107_396_96 * b);
    let s = root(0.088_302_46 * r + 0.281_718_85 * g + 0.629_978_7 * b);
    let light = 0.210_454_26 * l + 0.793_617_8 * m - 0.004_072_047 * s;
    let (a, b) = (1.977_998_5 * l - 2.428_592_2 * m + 0.450_593_7 * s, 0.025_904_037 * l + 0.782_771_77 * m - 0.808_675_77 * s);
    // Where the angle runs from a half turn back to minus one, the way it turns changes.
    if a < 0.0 && b.abs() < 1e-3 {
        return None;
    }
    // The cosine and sine of the hue it turns to (`TOWARD`), and of how far it may (`WARM`).
    const TO: (f32, f32) = (-0.178_246_06, 0.983_985_95);
    const TURN: (f32, f32) = (0.987_227_26, 0.159_318_2);
    let chroma = (a * a + b * b).sqrt();
    let (across, along) = (TO.0 * b - TO.1 * a, TO.0 * a + TO.1 * b);
    let (a, b) = if along > 0.0 && across.abs() <= TURN.1 * chroma {
        (chroma * TO.0, chroma * TO.1)
    } else if b < 0.0 || across < 0.0 {
        (a * TURN.0 - b * TURN.1, a * TURN.1 + b * TURN.0)
    } else {
        (a * TURN.0 + b * TURN.1, b * TURN.0 - a * TURN.1)
    };
    let (light, a, b) = (light + LIGHT, a * CHROMA, b * CHROMA);
    let l = light + 0.396_337_78 * a + 0.215_803_76 * b;
    let m = light - 0.105_561_346 * a - 0.063_854_17 * b;
    let s = light - 0.089_484_18 * a - 1.291_485_5 * b;
    let (l, m, s) = (l * l * l, m * m * m, s * s * s);
    let shown = [
        4.076_741_7 * l - 3.307_711_6 * m + 0.230_969_94 * s,
        -1.268_438 * l + 2.609_757_4 * m - 0.341_319_38 * s,
        -0.004_196_086_3 * l - 0.703_418_6 * m + 1.707_614_7 * s,
    ]
    .map(|c| look(&SHOWN, c.clamp(0.0, 1.0).sqrt()));
    // Near black a hair of light is a whole step.
    shown.iter().all(|&c| c > 12.0).then_some(shown)
}

/// How well colour `a` sits with `b`, 1 for the same hue and saturation, falling off as a
/// bell over `spread` (Oklab distance, lightness counted at a third).
pub(crate) fn harmony(a: [f32; 3], b: [f32; 3], spread: f32) -> f32 {
    let (a, b) = (oklab(a), oklab(b));
    let d2 = (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2) + (0.33 * (a[0] - b[0])).powi(2);
    (-d2 / (spread * spread)).same_exp()
}

/// The hue angle of a colour, radians, for ordering by colour.
pub(crate) fn hue(rgb: [f32; 3]) -> f32 {
    let [_, a, b] = oklab(rgb);
    b.same_atan2(a)
}

/// The colour a block shows: its average colour, or the grass or foliage colour where the
/// game tints it.
pub(crate) fn shown(def: &BlockDef, grass: [f32; 3], foliage: [f32; 3]) -> [f32; 3] {
    match def.tint.drawn() {
        // A tinted texture is grey: the tint is its colour.
        Tint::Grass => grass,
        Tint::Foliage => foliage,
        Tint::None | Tint::Water => def.color.map(f32::from),
    }
}

/// Grass and foliage colours of a climate, from temperature and humidity as `Site::tint`
/// gives them (0 ..= 1): blue-green when cold, olive when hot and dry, deep green when hot
/// and wet.
pub(crate) fn climate_tints(t: f32, h: f32) -> [[f32; 3]; 2] {
    let mix = |a: [f32; 3], b: [f32; 3], t: f32| -> [f32; 3] { std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t) };
    let grass = mix([128.0, 167.0, 140.0], mix([191.0, 183.0, 85.0], [71.0, 176.0, 26.0], h), t);
    let foliage = mix([97.0, 140.0, 110.0], mix([174.0, 164.0, 42.0], [48.0, 150.0, 18.0], h), t);
    [grass, foliage]
}

/// The middle of a biome's climate, °C and moisture, from the bands of its first climate
/// box (or of the biome it is a variant or ecotone of); `None` along an axis it leaves open.
pub(crate) fn centre(content: &WorldContent, biome: &BiomeDef) -> (Option<f32>, Option<f32>) {
    let parent = || {
        let ecotone = biome.ecotone.as_ref().map(|e| e.between.0.as_str());
        content.biomes.iter().find(|b| b.variants.iter().any(|(v, _)| *v == biome.name) || Some(b.name.as_str()) == ecotone)
    };
    let Some(climate) = biome.climate.first().or_else(|| parent()?.climate.first()) else { return (None, None) };
    let mid = |axis: Axis| {
        let (from, to) = climate.bands(axis)?;
        let bands = content.bands(axis);
        let index = |name: &str| bands.names.iter().position(|n| n == name);
        let (lo, hi) = (index(from)? as isize, index(to)? as isize);
        Some((crate::biome::band_edge(&bands.edges, lo - 1) + crate::biome::band_edge(&bands.edges, hi)) / 2.0)
    };
    (mid(Axis::Temperature), mid(Axis::Moisture))
}

/// A biome's grass and foliage colours: its own where it sets them, else its climate's at
/// the middle of its climate.
pub(crate) fn biome_tints(content: &WorldContent, biome: &BiomeDef) -> [[f32; 3]; 2] {
    let (t, m) = centre(content, biome);
    let climate = climate_tints(((t.unwrap_or(12.0) + 5.0) / 25.0).clamp(0.0, 1.0), ((m.unwrap_or(1.0) - 0.1) / 1.1).clamp(0.0, 1.0));
    let own = |set: Option<(u8, u8, u8)>, climate: [f32; 3]| set.map_or(climate, |(r, g, b)| [r as f32, g as f32, b as f32]);
    [soften_grass(own(biome.colors.grass, climate[0])), own(biome.colors.foliage, climate[1])]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grass_softens_without_losing_its_differences() {
        let back = from_oklab(oklab([120.0, 160.0, 70.0]));
        assert!(back.iter().zip([120.0, 160.0, 70.0]).all(|(a, b)| (a - b).abs() < 1.0), "{back:?}");
        let saturation = |c: [f32; 3]| { let [_, a, b] = oklab(c); a.same_hypot(b) };
        let meadow = [96.0, 150.0, 64.0];
        let soft = soften_grass(meadow);
        assert!(saturation(soft) < saturation(meadow) * 0.8);
        // Warmer: more red against green than before.
        assert!(soft[0] / soft[1] > meadow[0] / meadow[1]);
        // Forest grass stays darker than meadow grass, and straw stays yellower than green.
        let forest = soften_grass([70.0, 120.0, 50.0]);
        assert!(forest[1] < soft[1]);
        let straw = soften_grass([190.0, 172.0, 90.0]);
        assert!(straw[0] / straw[1] > soft[0] / soft[1]);
    }

    /// The quick way to a grass colour is within half of `NEARLY` of the exact one for every
    /// colour it answers, and `grass_of` gives the step the exact sum rounds to: over a million
    /// and a half colours spread through them all, alone and in mixes of four.
    #[test]
    fn quick_grass_is_the_grass() {
        let (mut most, mut answered, mut all, mut exactly) = (0.0f32, 0u32, 0u32, 0u32);
        let steps = |n: u32, salt: u32| (0..n).map(move |i| ((i.wrapping_mul(2_654_435_761).wrapping_add(salt)) >> 8) as f32 / (1u32 << 24) as f32 * 262.0 - 3.0);
        let mut last = [[90.0, 140.0, 60.0]; 4];
        for ((r, g), b) in steps(1_500_000, 7).zip(steps(1_500_000, 0x1234_5678).map(|v| v * 0.999)).zip(steps(1_500_000, 0x9abc_def0)) {
            // Taken apart from one another by their places in the run.
            let colour = [r, (g * 7.0 + b * 3.0).rem_euclid(262.0) - 3.0, (b * 11.0 + r * 5.0).rem_euclid(262.0) - 3.0];
            let exact = soften_grass(colour);
            all += 1;
            if let Some(quick) = softened_nearly(colour) {
                answered += 1;
                let off = quick.iter().zip(exact).map(|(q, e)| (q - e).abs()).fold(0.0, f32::max);
                assert!(off < NEARLY / 2.0, "{colour:?}: {quick:?} for {exact:?}");
                most = most.max(off);
            }
            last.rotate_left(1);
            last[3] = colour;
            let weights = [0.4, 0.3, 0.2, 0.1];
            let corners: Vec<(f32, [f32; 3])> = weights.into_iter().zip(last).collect();
            let sum: [f32; 3] = std::array::from_fn(|k| corners.iter().fold(0.0, |sum, (w, c)| sum + w * soften_grass(*c)[k]));
            assert_eq!(grass_of(&corners), sum.map(|v| v.round().clamp(0.0, 255.0) as u8), "{corners:?}");
            exactly += u32::from(grass_of(&[(1.0, colour)]) == exact.map(|v| v.round().clamp(0.0, 255.0) as u8));
        }
        assert_eq!(exactly, all, "a colour alone");
        assert!(answered > all / 2, "{answered} of {all} answered");
        println!("off by {most} at most, {answered} of {all} answered");
    }

    #[test]
    fn greens_sit_together_and_strong_hues_stand_out() {
        let green = [70.0, 140.0, 40.0];
        assert!(harmony([60.0, 120.0, 45.0], green, CANOPY_SPREAD) > 0.6, "a darker green");
        for (name, other) in [("red maple", [190.0, 80.0, 40.0]), ("pink cherry", [235.0, 165.0, 195.0]), ("blue silverwood", [130.0, 175.0, 195.0])] {
            assert!(harmony(other, green, CANOPY_SPREAD) < 0.05, "{name}: {}", harmony(other, green, CANOPY_SPREAD));
        }
    }
}
