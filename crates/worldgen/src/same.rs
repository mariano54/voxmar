//! Sine, powers and the like, the same to the last bit on every machine. The standard
//! library's come from the operating system, whose versions round the last digit apart: a
//! world made on a Mac grew a few other blocks on Linux, and a system update could leave a
//! seam in an old world. These are worked out in double precision by plain arithmetic, here
//! and in the `libm` crate, and rounded, so all that makes land uses them, never `f32::sin`
//! and the rest (`terrain_uses_no_math_of_the_system`). (Roots are exact everywhere: `sqrt`
//! stays.)

use voxmar_engine::glam::Vec2;

/// The functions, on `f32`.
pub(crate) trait Same: Copy {
    fn same_sin(self) -> Self;
    fn same_cos(self) -> Self;
    fn same_asin(self) -> Self;
    #[cfg(test)]
    fn same_atan(self) -> Self;
    fn same_exp(self) -> Self;
    fn same_ln(self) -> Self;
    fn same_tanh(self) -> Self;
    fn same_cbrt(self) -> Self;
    fn same_atan2(self, x: Self) -> Self;
    fn same_powf(self, power: Self) -> Self;
    fn same_hypot(self, other: Self) -> Self;
    fn same_sin_cos(self) -> (Self, Self) {
        (self.same_sin(), self.same_cos())
    }
}

impl Same for f32 {
    fn same_sin(self) -> f32 {
        sin_cos(self as f64).0 as f32
    }
    fn same_cos(self) -> f32 {
        sin_cos(self as f64).1 as f32
    }
    fn same_sin_cos(self) -> (f32, f32) {
        let (sin, cos) = sin_cos(self as f64);
        (sin as f32, cos as f32)
    }
    fn same_asin(self) -> f32 {
        libm::asin(self as f64) as f32
    }
    #[cfg(test)]
    fn same_atan(self) -> f32 {
        libm::atan(self as f64) as f32
    }
    fn same_exp(self) -> f32 {
        exp(self as f64) as f32
    }
    fn same_ln(self) -> f32 {
        ln(self as f64) as f32
    }
    fn same_tanh(self) -> f32 {
        libm::tanh(self as f64) as f32
    }
    fn same_cbrt(self) -> f32 {
        cbrt(self as f64) as f32
    }
    fn same_atan2(self, x: f32) -> f32 {
        libm::atan2(self as f64, x as f64) as f32
    }
    fn same_powf(self, power: f32) -> f32 {
        if self > 0.0 && self.is_finite() && power.is_finite() { exp(power as f64 * ln(self as f64)) as f32 } else { libm::pow(self as f64, power as f64) as f32 }
    }
    fn same_hypot(self, other: f32) -> f32 {
        // Neither square is lost in double precision, and the root is exact.
        (self as f64 * self as f64 + other as f64 * other as f64).sqrt() as f32
    }
}

/// `x` rounded to a whole number, for `x` within 2^51 of nought: adding this leaves no room
/// for a fraction. (`f64::round` is a call where the processor is not known to have it.)
const WHOLE: f64 = 6_755_399_441_055_744.0;

/// The sum of `terms[n] x^n`, by pairs, which a processor works out side by side.
#[inline(always)]
fn series<const N: usize>(terms: &[f64; N], x: f64) -> f64 {
    let square = x * x;
    let fourth = square * square;
    let term = |n: usize| if n < N { terms[n] } else { 0.0 };
    let mut sum = 0.0;
    for n in (0..N.div_ceil(4)).rev() {
        let n = 4 * n;
        sum = sum * fourth + ((term(n) + term(n + 1) * x) + (term(n + 2) + term(n + 3) * x) * square);
    }
    sum
}

/// e to the `x`: far closer than an `f32` tells, in a fraction of `libm`'s time, for the
/// climate and its colours ask for it at every block.
#[inline]
fn exp(x: f64) -> f64 {
    if !(-700.0..=700.0).contains(&x) {
        return libm::exp(x);
    }
    let k = (x * std::f64::consts::LOG2_E + WHOLE) - WHOLE;
    let r = (x - k * LN_2_HIGH) - k * LN_2_LOW;
    series(&EXP, r) * f64::from_bits(((1023 + k as i64) as u64) << 52)
}

/// ln 2 in two parts, the first with zeros at its end so that a whole multiple of it is exact.
const LN_2_HIGH: f64 = 6.931_471_803_691_238e-1;
const LN_2_LOW: f64 = 1.908_214_929_270_588e-10;
/// The terms of the series: e^r; ln m, by the square of (m - 1) / (m + 1); the sine and
/// cosine, by the square of the angle.
const EXP: [f64; 12] = [1.0, 1.0, 1.0 / 2.0, 1.0 / 6.0, 1.0 / 24.0, 1.0 / 120.0, 1.0 / 720.0, 1.0 / 5040.0, 1.0 / 40320.0, 1.0 / 362880.0, 1.0 / 3628800.0, 1.0 / 39916800.0];
const LN: [f64; 10] = [2.0, 2.0 / 3.0, 2.0 / 5.0, 2.0 / 7.0, 2.0 / 9.0, 2.0 / 11.0, 2.0 / 13.0, 2.0 / 15.0, 2.0 / 17.0, 2.0 / 19.0];
const SIN: [f64; 8] = [1.0, -1.0 / 6.0, 1.0 / 120.0, -1.0 / 5040.0, 1.0 / 362880.0, -1.0 / 39916800.0, 1.0 / 6227020800.0, -1.0 / 1307674368000.0];
const COS: [f64; 9] = [1.0, -1.0 / 2.0, 1.0 / 24.0, -1.0 / 720.0, 1.0 / 40320.0, -1.0 / 3628800.0, 1.0 / 479001600.0, -1.0 / 87178291200.0, 1.0 / 20922789888000.0];

/// The natural logarithm of `x`.
#[inline]
fn ln(x: f64) -> f64 {
    if !(f64::MIN_POSITIVE..=f64::MAX).contains(&x) {
        return libm::log(x);
    }
    // x = m 2^e with m from about 0.71 to 1.41, and ln m = 2 atanh((m - 1) / (m + 1)).
    let bits = x.to_bits() + (0x3ff0_0000_0000_0000 - 0x3fe6_a09e_667f_3bcd);
    let e = (bits >> 52) as i64 - 1023;
    let m = f64::from_bits((bits & 0x000f_ffff_ffff_ffff) + 0x3fe6_a09e_667f_3bcd);
    let s = (m - 1.0) / (m + 1.0);
    e as f64 * LN_2_LOW + s * series(&LN, s * s) + e as f64 * LN_2_HIGH
}

/// The sine and cosine of `x`.
#[inline]
fn sin_cos(x: f64) -> (f64, f64) {
    if x.is_nan() || x.abs() > 1e6 {
        return (libm::sin(x), libm::cos(x));
    }
    // The nearest quarter turn, and what is left of it, at most an eighth of a turn.
    let k = (x * std::f64::consts::FRAC_2_PI + WHOLE) - WHOLE;
    let r = (x - k * QUARTER_HIGH) - k * QUARTER_LOW;
    let (sin, cos) = (r * series(&SIN, r * r), series(&COS, r * r));
    match k as i64 & 3 {
        0 => (sin, cos),
        1 => (cos, -sin),
        2 => (-sin, -cos),
        _ => (-cos, sin),
    }
}

/// A quarter turn in two parts, as ln 2 above.
const QUARTER_HIGH: f64 = 1.570_796_326_734_125_6;
const QUARTER_LOW: f64 = 6.077_100_506_506_192e-11;

/// The cube root of `x`: a first guess from its bits (a third of its exponent), then
/// Halley's step, which triples the figures that are right each time.
#[inline]
fn cbrt(x: f64) -> f64 {
    if !(f64::MIN_POSITIVE..=f64::MAX).contains(&x) {
        return libm::cbrt(x);
    }
    let mut root = f64::from_bits(x.to_bits() / 3 + 0x2a9f_7893_0000_0000);
    for _ in 0..3 {
        let cube = root * root * root;
        root *= (cube + 2.0 * x) / (2.0 * cube + x);
    }
    root
}

/// The unit vector at `angle` (`Vec2::from_angle`).
pub(crate) fn from_angle(angle: f32) -> Vec2 {
    let (sin, cos) = angle.same_sin_cos();
    Vec2::new(cos, sin)
}

/// The angle of `v` (`Vec2::to_angle`).
pub(crate) trait SameAngle {
    fn same_angle(self) -> f32;
}

impl SameAngle for Vec2 {
    fn same_angle(self) -> f32 {
        self.y.same_atan2(self.x)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Known values, to the last bit: the same on every machine that runs this.
    #[test]
    fn the_functions_give_the_same_bits_everywhere() {
        let mut hash = 0u64;
        for i in 1..4096 {
            let x = i as f32 * 0.037 - 70.0;
            for v in [x.same_sin(), x.same_cos(), (x * 0.1).same_exp(), x.abs().same_ln(), x.same_tanh(), x.abs().same_powf(1.7), x.same_atan2(3.0), x.same_cbrt(), x.same_hypot(2.0), (x * 0.01).same_asin()] {
                hash = voxmar_engine::creature::mix(hash, u64::from(v.to_bits()));
            }
        }
        assert_eq!(hash, 0xf9cfdc2809876b94, "{hash:#018x}");
    }

    /// The quick ones are `libm`'s to the last bit of an `f32`, or all but never one off it.
    #[test]
    fn the_quick_functions_are_as_close_as_libms() {
        let mut off = [0; 6];
        let mut tried = 0;
        for i in 0..200_000 {
            let x = (i as f32 * 0.618_034).fract() * 2f32.powi(i % 12 - 6);
            let signed = if i % 2 == 0 { x } else { -x };
            let pairs = [
                (signed.same_exp(), libm::exp(signed as f64) as f32),
                (x.max(1e-30).same_ln(), libm::log(x.max(1e-30) as f64) as f32),
                (signed.same_sin(), libm::sin(signed as f64) as f32),
                (signed.same_cos(), libm::cos(signed as f64) as f32),
                (x.same_powf(1.7), libm::pow(x as f64, 1.7f32 as f64) as f32),
                (x.same_cbrt(), libm::cbrt(x as f64) as f32),
            ];
            tried += 1;
            for (k, (ours, theirs)) in pairs.into_iter().enumerate() {
                assert!((ours.to_bits() as i64 - theirs.to_bits() as i64).abs() <= 1, "function {k} of {signed}: {ours} for {theirs}");
                off[k] += usize::from(ours != theirs);
            }
        }
        assert!(off.iter().all(|&n| n * 10_000 < tried), "{off:?} of {tried} a bit off");
    }

    /// No source of this crate calls the system's.
    #[test]
    fn terrain_uses_no_math_of_the_system() {
        const SYSTEM: [&str; 16] = [".sin(", ".cos(", ".tan(", ".sin_cos(", ".asin(", ".acos(", ".atan(", ".atan2(", ".exp(", ".ln(", ".log2(", ".log10(", ".tanh(", ".cbrt(", ".powf(", ".hypot("];
        let mut found = Vec::new();
        let mut folders = vec![std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/src"))];
        while let Some(folder) = folders.pop() {
            for entry in std::fs::read_dir(folder).unwrap().map(|e| e.unwrap().path()) {
                if entry.is_dir() {
                    folders.push(entry);
                } else if entry.file_name().is_some_and(|name| name != "same.rs") {
                    let source = std::fs::read_to_string(&entry).unwrap();
                    let calls = |line: &str| SYSTEM.iter().chain(&["Vec2::from_angle(", ".to_angle("]).any(|f| line.contains(f));
                    found.extend(source.lines().enumerate().filter(|(_, line)| calls(line)).map(|(i, line)| format!("{}:{}: {}", entry.display(), i + 1, line.trim())));
                }
            }
        }
        assert!(found.is_empty(), "use `same::Same`'s, the same on every machine:\n{}", found.join("\n"));
    }
}
