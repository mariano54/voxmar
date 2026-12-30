//! The day's light by the sun's height (`day_light.ron`): the sun's own colour, the sky's
//! light, the zenith, the horizon and the glow around the sun, from noon through the golden
//! hour to the last of the dusk, and how a morning differs from an evening. Below the last of
//! them it is night, whose light is `night_light.ron`'s. Every package may give the file, the
//! last one winning.

use bevy::prelude::*;
use serde::Deserialize;
use voxmar_engine::content::ContentFile;

pub const FILE: &str = "day_light.ron";

/// The light with the sun at one height, linear RGB before the shader pack's scales and tints.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
pub struct Hour {
    /// The sine of the sun's height above the horizon.
    pub height: f32,
    /// The sun's direct light on a face turned to it.
    pub sun: Vec3,
    /// The sky's light on open ground, all that lights the shade.
    pub ambient: Vec3,
    pub zenith: Vec3,
    pub horizon: Vec3,
    /// The glow around the sun, in the sky and the haze.
    pub glow: Vec3,
}

impl Hour {
    fn mix(&self, other: &Self, t: f32) -> Self {
        Self {
            height: self.height.lerp(other.height, t),
            sun: self.sun.lerp(other.sun, t),
            ambient: self.ambient.lerp(other.ambient, t),
            zenith: self.zenith.lerp(other.zenith, t),
            horizon: self.horizon.lerp(other.horizon, t),
            glow: self.glow.lerp(other.glow, t),
        }
    }

    fn colours(&self) -> [(&'static str, Vec3); 5] {
        [("sun", self.sun), ("ambient", self.ambient), ("zenith", self.zenith), ("horizon", self.horizon), ("glow", self.glow)]
    }
}

#[derive(Resource, Clone, Debug, PartialEq, Deserialize)]
pub struct DayLight {
    /// From the lowest sun to the highest.
    pub hours: Vec<Hour>,
    /// What a morning's low sun makes of each colour, against an evening's: cooler and
    /// clearer, as the night's air is.
    pub morning: Vec3,
    /// The sun's height under which its side of the sky is warmer than the other, most at the
    /// horizon.
    pub dusk: f32,
}

impl Default for DayLight {
    /// The base package's days.
    fn default() -> Self {
        let source = include_str!("../../../../assets/content/base/day_light.ron");
        ron::from_str(source).expect("the base package's day_light.ron reads")
    }
}

impl DayLight {
    /// Reads every package's file in order, the last one giving the day.
    pub fn load(files: &[ContentFile]) -> Result<Self, String> {
        let mut day = None;
        for file in files.iter().filter(|f| f.name == FILE) {
            day = Some(ron::from_str::<DayLight>(&file.source).map_err(|e| format!("{}/{FILE}: {e}", file.package))?);
        }
        let day = day.ok_or(format!("no package gives {FILE}"))?;
        day.check().map_err(|e| format!("{FILE}: {e}"))?;
        Ok(day)
    }

    fn check(&self) -> Result<(), String> {
        if self.hours.len() < 2 || !self.hours.windows(2).all(|pair| pair[0].height < pair[1].height) {
            return Err("hours must be at least two, from the lowest sun to the highest".into());
        }
        for hour in &self.hours {
            for (name, colour) in hour.colours() {
                if !colour.is_finite() || colour.min_element() < 0.0 || colour.max_element() > 4.0 {
                    return Err(format!("{name} {colour} at height {} must be within 0..=4", hour.height));
                }
            }
        }
        Ok(())
    }

    /// The light with the sun at `height`, `morning` (0 or 1) as it rises rather than sets.
    pub fn at(&self, height: f32, morning: f32) -> Hour {
        let above = self.hours.partition_point(|hour| hour.height <= height).clamp(1, self.hours.len() - 1);
        let (low, high) = (&self.hours[above - 1], &self.hours[above]);
        let mut hour = low.mix(high, ((height - low.height) / (high.height - low.height)).clamp(0.0, 1.0));
        // The morning's own air, gone by the time the sun stands high.
        let own = Vec3::ONE.lerp(self.morning, morning * (1.0 - super::smoothstep(0.15, 0.45, height)));
        hour.sun *= Vec3::ONE.lerp(own, 0.5);
        hour.ambient *= Vec3::ONE.lerp(own, 0.5);
        hour.horizon *= own;
        hour.glow *= own;
        hour
    }

    /// How strongly the side of the sky towards the sun is warmer than the side away (0..1).
    pub fn dusk(&self, height: f32) -> f32 {
        (1.0 - super::smoothstep(0.3 * self.dusk, self.dusk, height)) * super::smoothstep(-0.25, 0.0, height)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LUMINANCE: Vec3 = Vec3::new(0.2126, 0.7152, 0.0722);

    /// The base day has a golden hour: a sun still strong but far warmer than noon's while it
    /// stands low, over shade cooler than it, and light that never rises as the sun sinks.
    #[test]
    fn the_base_day_turns_golden_before_it_ends() {
        let day = DayLight::default();
        day.check().unwrap();
        let warmth = |c: Vec3| c.x / c.z;
        let (noon, golden) = (day.at(1.0, 0.0), day.at(0.15, 0.0));
        assert!(warmth(golden.sun) > 2.0 * warmth(noon.sun) && golden.sun.x > 0.8 * noon.sun.x, "{golden:?}");
        assert!(warmth(golden.ambient) < 0.5 * warmth(golden.sun));
        let light = |height: f32| {
            let hour = day.at(height, 0.0);
            (hour.sun * height.max(0.0) + hour.ambient).dot(LUMINANCE)
        };
        assert!((-20..100).all(|i| light(i as f32 / 100.0) <= light((i + 1) as f32 / 100.0) + 1e-4));
        // A morning is cooler than an evening, and noon is noon.
        assert!(warmth(day.at(0.1, 1.0).horizon) < warmth(day.at(0.1, 0.0).horizon));
        assert_eq!(day.at(0.9, 1.0), day.at(0.9, 0.0));
    }

    #[test]
    fn hours_out_of_order_or_bounds_are_refused() {
        let mut day = DayLight::default();
        day.hours[0].height = 2.0;
        assert!(day.check().unwrap_err().contains("lowest"));
        let mut day = DayLight::default();
        day.hours[1].sun.x = -1.0;
        assert!(day.check().unwrap_err().contains("sun"));
        assert!(DayLight::load(&[]).unwrap_err().contains("no package"));
    }
}
