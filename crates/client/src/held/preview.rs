//! The hands drawn without a GPU, through the same maths as the game: contact sheets of
//! every movement to look at (`VOXMAR_HELD_PREVIEW=DIR cargo test -p voxmar_client
//! held_sheets -- --ignored`, `VOXMAR_HELD_ONLY=sword,bow` for some kinds of thing).

use super::motion::{Doing, Motion, Swung};
use super::tests::{Stage, stage};
use super::*;

/// One over the tangent of half the hands' field of view (`view_model.wgsl`'s `FOCAL`).
pub const FOCAL: f32 = 1.732_050_8;

/// Where a point of the view is on screen, -1 to 1 each way.
pub fn on_screen(at: Vec3, aspect: f32) -> Vec2 {
    Vec2::new(at.x / aspect, at.y) * FOCAL / (-at.z).max(1e-4)
}

/// A picture of `shown` on a sky, `width` by `height`.
pub fn draw(stage: &Stage, shown: &Shown, width: usize, height: usize) -> Vec<[u8; 3]> {
    let (w, h) = (width * 2, height * 2);
    let aspect = width as f32 / height as f32;
    let mut colour: Vec<Vec3> = (0..w * h).map(|i| if (i / w) as f32 > h as f32 * 0.5 { Vec3::new(0.36, 0.47, 0.30) } else { Vec3::new(0.52, 0.68, 0.86) }).collect();
    let mut depth = vec![0.0f32; w * h];
    let key = Vec3::new(-0.45, 1.25, 0.35).normalize();
    let sun = Vec3::new(0.35, 0.75, 0.35).normalize();
    for model in &shown.models {
        for tri in stage.bank.triangles(model) {
            let near = 0.1;
            if tri.iter().any(|(p, _)| -p.z < near) {
                continue;
            }
            let normal = (tri[1].0 - tri[0].0).cross(tri[2].0 - tri[0].0);
            let mirrored = matches!(model.place, Place::View(a) if a.matrix3.determinant() < 0.0);
            let normal = if mirrored { -normal } else { normal }.normalize_or(Vec3::Z);
            if normal.dot(-tri[0].0) <= 0.0 {
                continue;
            }
            let p = tri.map(|(at, _)| {
                let s = on_screen(at, aspect);
                Vec3::new((s.x * 0.5 + 0.5) * w as f32, (0.5 - s.y * 0.5) * h as f32, 1.0 / -at.z)
            });
            let area = (p[1] - p[0]).truncate().perp_dot((p[2] - p[0]).truncate());
            if area.abs() < 1e-6 {
                continue;
            }
            let (x0, x1) = (p.iter().map(|p| p.x).fold(f32::MAX, f32::min).max(0.0) as usize, p.iter().map(|p| p.x).fold(0.0, f32::max).min(w as f32) as usize);
            let (y0, y1) = (p.iter().map(|p| p.y).fold(f32::MAX, f32::min).max(0.0) as usize, p.iter().map(|p| p.y).fold(0.0, f32::max).min(h as f32) as usize);
            let light = (0.42 + 0.22 * normal.dot(key)) + 0.62 * normal.dot(sun).max(0.0);
            for y in y0..=y1.min(h - 1) {
                for x in x0..=x1.min(w - 1) {
                    let at = Vec2::new(x as f32 + 0.5, y as f32 + 0.5);
                    let edge = |a: Vec3, b: Vec3| (b.truncate() - a.truncate()).perp_dot(at - a.truncate()) / area;
                    let (a, b, c) = (edge(p[1], p[2]), edge(p[2], p[0]), edge(p[0], p[1]));
                    if a < 0.0 || b < 0.0 || c < 0.0 {
                        continue;
                    }
                    let z = a * p[0].z + b * p[1].z + c * p[2].z;
                    if z <= depth[y * w + x] {
                        continue;
                    }
                    depth[y * w + x] = z;
                    let texel = [0, 1].map(|k| (a * p[0].z * tri[0].1[k] + b * p[1].z * tri[1].1[k] + c * p[2].z * tri[2].1[k]) / z);
                    let paint = stage.bank.colour(model.palette, texel);
                    colour[y * w + x] = Vec3::new(paint[0] as f32, paint[1] as f32, paint[2] as f32) / 255.0 * light;
                }
            }
        }
    }
    // The ribbon, plainly.
    for pair in shown.swept.windows(2) {
        for step in 0..60 {
            for out in 0..60 {
                let (t, o) = (step as f32 / 60.0, out as f32 / 60.0);
                let at = pair[0].0.lerp(pair[1].0, t).lerp(pair[0].1.lerp(pair[1].1, t), o);
                let s = on_screen(at, aspect);
                let (x, y) = ((s.x * 0.5 + 0.5) * w as f32, (0.5 - s.y * 0.5) * h as f32);
                if at.z < -0.1 && x >= 0.0 && y >= 0.0 && x < w as f32 && y < h as f32 {
                    let i = y as usize * w + x as usize;
                    colour[i] = colour[i].lerp(Vec3::ONE, 0.10 * o * pair[0].2);
                }
            }
        }
    }
    let mut out = Vec::with_capacity(width * height);
    for y in 0..height {
        for x in 0..width {
            let sum: Vec3 = [(0, 0), (1, 0), (0, 1), (1, 1)].iter().map(|(dx, dy)| colour[(y * 2 + dy) * w + x * 2 + dx]).sum();
            let middle = x.abs_diff(width / 2) + y.abs_diff(height / 2) < 4 && (x == width / 2 || y == height / 2);
            out.push(if middle { [255; 3] } else { (sum / 4.0 * 255.0).clamp(Vec3::ZERO, Vec3::splat(255.0)).to_array().map(|c| c as u8) });
        }
    }
    out
}

/// Writes frames as one sheet, `across` a row.
fn sheet(path: &std::path::Path, frames: &[Vec<[u8; 3]>], width: usize, height: usize, across: usize) {
    let rows = frames.len().div_ceil(across);
    let mut image = image::RgbImage::new((across * (width + 2)) as u32, (rows * (height + 2)) as u32);
    for (i, frame) in frames.iter().enumerate() {
        let (ox, oy) = ((i % across) * (width + 2), (i / across) * (height + 2));
        for (j, pixel) in frame.iter().enumerate() {
            image.put_pixel((ox + j % width) as u32, (oy + j / width) as u32, image::Rgb(*pixel));
        }
    }
    image.save(path).unwrap();
}

#[test]
#[ignore = "writes contact sheets to look at"]
fn held_sheets() {
    let dir = std::path::PathBuf::from(std::env::var("VOXMAR_HELD_PREVIEW").expect("VOXMAR_HELD_PREVIEW says where to"));
    std::fs::create_dir_all(&dir).unwrap();
    let only = std::env::var("VOXMAR_HELD_ONLY").unwrap_or_default();
    let stage = stage();
    let handling = &stage.handling;
    const W: usize = 256;
    const H: usize = 160;
    for kind in handling.all_kinds().filter(|k| only.is_empty() || only.split(',').any(|o| o == k.tag)) {
        let moves = handling.moves_of(kind);
        let windup = stage.windup(kind);
        // At rest and in every stance, large.
        let mut stills = Vec::new();
        for (guarding, eating, speed) in [(false, false, 0.0), (true, false, 0.0), (false, false, 6.0), (false, true, 0.0)] {
            let mut motion = Motion::default();
            let doing = Doing { guarding, eating, speed, ..Doing::default() };
            let mut both = Both::default();
            for _ in 0..80 {
                both = motion.step(doing, 1.0 / 60.0, &handling.body, &moves, rest_of(kind));
            }
            stills.push(draw(&stage, &stage.shown(kind, &motion, both), 640, 400));
        }
        // And with a shield on the arm, if the hand is free for one.
        if kind.off == Off::None {
            for guarding in [false, true] {
                let mut motion = Motion::default();
                let mut both = Both::default();
                for _ in 0..80 {
                    both = motion.step(Doing { guarding, shielded: true, ..Doing::default() }, 1.0 / 60.0, &handling.body, &moves, rest_of(kind));
                }
                stills.push(draw(&stage, &stage.shielded(kind, &motion, both), 640, 400));
            }
        }
        sheet(&dir.join(format!("{}-stances.png", kind.tag)), &stills, 640, 400, 2);
        // Blow after blow on the beat, then the flourish, each frame at 60 a second.
        let mut frames = Vec::new();
        let mut motion = Motion::default();
        for _ in 0..60 {
            motion.step(Doing::default(), 1.0 / 60.0, &handling.body, &moves, rest_of(kind));
        }
        let cooldown = stage.cooldown(kind);
        for blow in 0..=moves.attack.len() {
            let count = (cooldown * 60.0) as usize;
            for frame in 0..count {
                let swung = (frame == 0).then_some(Swung { connect: windup, flourish: blow == moves.attack.len() });
                let both = motion.step(Doing { swung, ..Doing::default() }, 1.0 / 60.0, &handling.body, &moves, rest_of(kind));
                if frame < 24 {
                    frames.push(draw(&stage, &stage.shown(kind, &motion, both), W, H));
                }
            }
        }
        sheet(&dir.join(format!("{}-attack.png", kind.tag)), &frames, W, H, 8);
        let mut frames = Vec::new();
        let mut motion = Motion::default();
        for frame in 0..60 {
            let tap = 1.0 / 3.0 - (frame as f32 / 60.0) % (1.0 / 3.0);
            let both = motion.step(Doing { digging: true, tap: Some(tap), ..Doing::default() }, 1.0 / 60.0, &handling.body, &moves, rest_of(kind));
            if frame >= 20 && frame < 44 {
                frames.push(draw(&stage, &stage.shown(kind, &motion, both), W, H));
            }
        }
        sheet(&dir.join(format!("{}-dig.png", kind.tag)), &frames, W, H, 8);
    }
}
