//! Paints a resolved recipe's layers onto a canvas.

use std::collections::BTreeMap;

use crate::colour::{self, Rgba};
use crate::field::{self, Seed, Size, hash, unit};
use crate::recipe::{Clusters, Cut, Grid, Layer, Paint, Scatter, Shift, Stamp};
use crate::{Error, Image};

/// A recipe with its bases folded in: everything needed to paint it.
pub struct Resolved {
    pub size: (u32, u32),
    pub seed: u32,
    /// Which other drawing this is, if one: its seeds inside the texture change with it.
    pub variant: Option<u32>,
    pub palettes: BTreeMap<String, Vec<Rgba>>,
    /// Layers with their seeds; `None` takes the seed from `seed` and the layer's index.
    pub layers: Vec<(Option<u32>, Layer)>,
    /// Textures that `Stamp` layers draw, already rendered.
    pub stamps: BTreeMap<String, Image>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Texel {
    Clear,
    Colour(Rgba),
    /// A shade of one of the recipe's palettes, by palette index, so later layers can
    /// shift it within its own ramp.
    Shade(u16, u8),
    /// An outline, coloured once all is drawn from what it goes round (see [`outline`]).
    Line,
}

struct Canvas<'a> {
    size: Size,
    texels: Vec<Texel>,
    names: Vec<&'a str>,
    palettes: Vec<&'a [Rgba]>,
}

impl Canvas<'_> {
    fn palette(&self, name: &str) -> Result<u16, Error> {
        self.names.iter().position(|n| *n == name).map(|i| i as u16).ok_or_else(|| Error(format!("no palette `{name}`")))
    }

    /// Lightens (positive) or darkens a texel by whole shades.
    fn shift(&mut self, i: usize, steps: i32) {
        self.texels[i] = match self.texels[i] {
            Texel::Shade(p, s) => {
                let top = self.palettes[p as usize].len() as i32 - 1;
                Texel::Shade(p, (s as i32 + steps).clamp(0, top) as u8)
            }
            Texel::Colour(c) => {
                let f = 1.0 + 0.12 * steps as f32;
                Texel::Colour([0, 1, 2, 3].map(|k| if k == 3 { c[3] } else { (c[k] as f32 * f).clamp(0.0, 255.0) as u8 }))
            }
            same => same,
        }
    }

    fn image(&self) -> Image {
        let mut image = Image::new(self.size.w, self.size.h);
        for (i, texel) in self.texels.iter().enumerate() {
            let colour = match *texel {
                Texel::Clear | Texel::Line => [0; 4],
                Texel::Colour(c) => c,
                Texel::Shade(p, s) => self.palettes[p as usize][s as usize],
            };
            image.pixels[i * 4..i * 4 + 4].copy_from_slice(&colour);
        }
        self.outline(&mut image);
        image
    }

    /// Colours the outline texels: each a deep, cooler shade of the painted texels beside
    /// it, deeper where it lies in the shape's shadow (below and right) than on its lit side.
    fn outline(&self, image: &mut Image) {
        let (w, h) = (self.size.w as i32, self.size.h as i32);
        let drawn = image.clone();
        for i in (0..self.texels.len()).filter(|&i| self.texels[i] == Texel::Line) {
            let (x, y) = (i as i32 % w, i as i32 / w);
            // The nearest painted texels, one or two away; a line round nothing is ink.
            let mut colour = [0.0; 3];
            let (mut weight, mut lean) = (0.0, 0.0);
            for reach in 1..=2 {
                for (dx, dy) in (-reach..=reach).flat_map(|dy| (-reach..=reach).map(move |dx| (dx, dy))) {
                    let (nx, ny) = (x + dx, y + dy);
                    if nx < 0 || ny < 0 || nx >= w || ny >= h || matches!(self.texels[self.size.index(nx, ny)], Texel::Line | Texel::Clear) {
                        continue;
                    }
                    let near = 1.0 / ((dx * dx + dy * dy) as f32);
                    let lab = colour::to_oklab(drawn.get(nx as u32, ny as u32));
                    (0..3).for_each(|k| colour[k] += lab[k] * near);
                    weight += near;
                    lean += (dx + dy).signum() as f32 * near;
                }
                if weight > 0.0 {
                    break;
                }
            }
            let [l, a, b] = if weight > 0.0 { colour.map(|c| c / weight) } else { [0.4, 0.01, 0.02] };
            let depth = 0.46 + 0.1 * lean / weight.max(1.0);
            let mut chroma = 0.85;
            let rgb = loop {
                match colour::from_oklab([(l * depth).max(0.13), a * chroma, b * chroma - 0.008]) {
                    Some(rgb) => break rgb,
                    None if chroma < 0.05 => break [26, 20, 14],
                    None => chroma *= 0.8,
                }
            };
            image.pixels[i * 4..i * 4 + 4].copy_from_slice(&[rgb[0], rgb[1], rgb[2], 255]);
        }
    }
}

pub fn render(recipe: &Resolved) -> Result<Image, Error> {
    let (w, h) = recipe.size;
    if w == 0 || h == 0 || w > 1024 || h > 1024 {
        return Err(Error(format!("size {w}×{h} is out of range")));
    }
    let mut canvas = Canvas {
        size: Size { w, h },
        texels: vec![Texel::Clear; (w * h) as usize],
        names: recipe.palettes.keys().map(String::as_str).collect(),
        palettes: recipe.palettes.values().map(Vec::as_slice).collect(),
    };
    for (index, (layer_seed, layer)) in recipe.layers.iter().enumerate() {
        let seed = layer_seed.unwrap_or_else(|| hash(recipe.seed, index as i32, 0x1a7e));
        let seed = Seed { edge: seed, inner: recipe.variant.map_or(seed, |v| hash(seed, v as i32, 0x0d1f)) };
        match layer {
            Layer::Paint(paint) => draw_paint(&mut canvas, paint, seed)?,
            Layer::Grid(grid) => draw_grid(&mut canvas, grid)?,
            Layer::Clusters(clusters) => draw_clusters(&mut canvas, clusters, seed)?,
            Layer::Scatter(scatter) => draw_scatter(&mut canvas, scatter, seed)?,
            Layer::Shift(shift) => draw_shift(&mut canvas, shift, seed),
            Layer::Cut(cut) => draw_cut(&mut canvas, cut, seed),
            Layer::Stamp(stamp) => draw_stamp(&mut canvas, stamp, &recipe.stamps[&stamp.texture]),
            Layer::Corners(corners) => draw_corners(&mut canvas, corners)?,
        }
    }
    Ok(canvas.image())
}

/// Where a mask lets a layer draw: everywhere when it has no terms.
fn mask(terms: &[crate::recipe::Term], above: f32, size: Size, seed: Seed) -> Vec<bool> {
    if terms.is_empty() {
        return vec![true; size.len()];
    }
    field::sum(terms, size, seed.hash(1, 1)).into_iter().map(|v| v > above).collect()
}

fn draw_paint(canvas: &mut Canvas, paint: &Paint, seed: Seed) -> Result<(), Error> {
    let size = canvas.size;
    let palette = canvas.palette(&paint.palette)?;
    let count = canvas.palettes[palette as usize].len();
    let shade = field::sum(&paint.shade, size, seed);
    let painted = mask(&paint.mask, paint.above, size, seed);
    let mut shades: Vec<u8> = shade
        .iter()
        .map(|&v| ((paint.base + v).clamp(0.0, 0.9999) * count as f32) as u8)
        .collect();
    if paint.clean {
        let before = shades.clone();
        for y in 0..size.h as i32 {
            for x in 0..size.w as i32 {
                let i = size.index(x, y);
                let around = [(1, 0), (-1, 0), (0, 1), (0, -1)].map(|(dx, dy)| size.index(x + dx, y + dy));
                if !painted[i] || around.iter().any(|&n| !painted[n]) {
                    continue;
                }
                let first = before[around[0]];
                if first != before[i] && around.iter().all(|&n| before[n] == first) {
                    shades[i] = first;
                }
            }
        }
    }
    for i in 0..size.len() {
        if painted[i] {
            let gap = paint.cut.is_some_and(|cut| paint.base + shade[i] < cut);
            canvas.texels[i] = if gap { Texel::Clear } else { Texel::Shade(palette, shades[i]) };
        }
    }
    if paint.shadow != 0 {
        rim(canvas, &painted, paint.shadow, 1);
    }
    if paint.light != 0 {
        rim(canvas, &painted, paint.light, -1);
    }
    Ok(())
}

/// Shifts the texels next to a region (but outside it) by `steps`: those right of and
/// below it for `side` 1, left of and above it for -1.
fn rim(canvas: &mut Canvas, region: &[bool], steps: i32, side: i32) {
    let size = canvas.size;
    for y in 0..size.h as i32 {
        for x in 0..size.w as i32 {
            let i = size.index(x, y);
            if !region[i] && (region[size.index(x - side, y)] || region[size.index(x, y - side)]) {
                canvas.shift(i, steps);
            }
        }
    }
}

enum Ink {
    Colour(Rgba),
    Shade(u16, u8),
    Shift(i32),
    Clear,
    Line,
}

fn ink(canvas: &Canvas, text: &str) -> Result<Ink, Error> {
    if text == "clear" {
        return Ok(Ink::Clear);
    }
    if text == "line" {
        return Ok(Ink::Line);
    }
    if text.starts_with('#') {
        return Ok(Ink::Colour(colour::parse(text)?));
    }
    if let Some(steps) = text.strip_prefix('+').or(text.strip_prefix('-').map(|_| text)) {
        return steps.parse().map(Ink::Shift).map_err(|_| Error(format!("`{text}` is not a shade shift")));
    }
    let (name, shade) = text.rsplit_once(':').ok_or_else(|| Error(format!("`{text}` is not a colour, palette:shade, shift, `line` or `clear`")))?;
    let palette = canvas.palette(name)?;
    let count = canvas.palettes[palette as usize].len();
    let bad = || Error(format!("`{text}`: `{shade}` is not a shade number"));
    if shade.contains('.') {
        // Between two shades: a palette of three has five to draw with.
        let at: f32 = shade.parse().map_err(|_| bad())?;
        let shades = canvas.palettes[palette as usize];
        let low = (at.max(0.0) as usize).min(count - 1);
        return Ok(Ink::Colour(colour::mix(shades[low], shades[(low + 1).min(count - 1)], at.fract())));
    }
    let shade: usize = shade.parse().map_err(|_| bad())?;
    // A sprite drawn with more shades than a recolouring palette has takes its lightest:
    // a derived plant can swap in a shorter palette without redrawing its grid.
    Ok(Ink::Shade(palette, shade.min(count - 1) as u8))
}

/// The inks of the characters `rows` use, and no others: a book's shared legend may name
/// palettes that a recipe without those characters does not have.
fn inks(canvas: &Canvas, legend: &BTreeMap<char, String>, rows: &[String]) -> Result<BTreeMap<char, Ink>, Error> {
    legend.iter().filter(|(c, _)| rows.iter().any(|row| row.contains(**c))).map(|(&c, text)| Ok((c, ink(canvas, text)?))).collect()
}

fn draw_grid(canvas: &mut Canvas, grid: &Grid) -> Result<(), Error> {
    let legend = inks(canvas, &grid.legend, &grid.rows)?;
    let origins = if grid.at.is_empty() { vec![(0, 0)] } else { grid.at.clone() };
    let size = canvas.size;
    for (ox, oy) in origins {
        for (row, line) in grid.rows.iter().enumerate() {
            let chars: Vec<char> = line.chars().collect();
            for (column, ch) in chars.iter().enumerate() {
                let column = if grid.mirror { chars.len() - 1 - column } else { column };
                let (mut x, mut y) = (ox + column as i32, oy + row as i32);
                if grid.wrap {
                    (x, y) = (x.rem_euclid(size.w as i32), y.rem_euclid(size.h as i32));
                }
                if x < 0 || y < 0 || x >= size.w as i32 || y >= size.h as i32 {
                    continue;
                }
                let i = size.index(x, y);
                match legend.get(ch) {
                    None => {}
                    Some(Ink::Colour(c)) => canvas.texels[i] = Texel::Colour(*c),
                    Some(Ink::Shade(p, s)) => canvas.texels[i] = Texel::Shade(*p, *s),
                    Some(Ink::Shift(steps)) => canvas.shift(i, *steps),
                    Some(Ink::Clear) => canvas.texels[i] = Texel::Clear,
                    Some(Ink::Line) => canvas.texels[i] = Texel::Line,
                }
            }
        }
    }
    Ok(())
}

/// A shape placed on the texture: its number (which orders and shapes it), its centre and
/// the seed its own choices come from.
#[derive(Clone, Copy)]
struct Spot {
    number: i32,
    centre: (i32, i32),
    seed: u32,
}

/// Places `count` shapes at least `spacing` apart and `margin` from the edges, giving up on
/// one after a few tries. In another drawing of a texture (see [`Seed`]) the shapes that
/// reach its edge (`touches`) stay where they are and the rest move about inside it.
fn spots(count: u32, spacing: f32, margin: u32, size: Size, seed: Seed, touches: impl Fn(Spot) -> bool) -> Vec<Spot> {
    let (w, h, margin) = (size.w as i32, size.h as i32, margin as i32);
    let candidates = |number: i32, seed: u32| {
        (0..24).map(move |attempt| {
            let x = margin + (unit(seed, number, attempt * 2) * (w - 2 * margin).max(1) as f32) as i32;
            let y = margin + (unit(seed, number, attempt * 2 + 1) * (h - 2 * margin).max(1) as f32) as i32;
            Spot { number, centre: (x, y), seed }
        })
    };
    let far = |placed: &[Spot], (x, y): (i32, i32)| {
        placed.iter().all(|&Spot { centre: (cx, cy), .. }| {
            let dx = (x - cx).rem_euclid(w).min((cx - x).rem_euclid(w));
            let dy = (y - cy).rem_euclid(h).min((cy - y).rem_euclid(h));
            ((dx * dx + dy * dy) as f32).sqrt() >= spacing
        })
    };
    let mut placed: Vec<Spot> = Vec::new();
    for number in 0..count as i32 {
        placed.extend(candidates(number, seed.edge).find(|spot| far(&placed, spot.centre)));
    }
    if seed.inner != seed.edge {
        let inside: Vec<i32> = placed.iter().filter(|&&spot| !touches(spot)).map(|spot| spot.number).collect();
        placed.retain(|&spot| touches(spot));
        for number in inside {
            placed.extend(candidates(number, seed.inner).find(|&spot| far(&placed, spot.centre) && !touches(spot)));
        }
        placed.sort_by_key(|spot| spot.number);
    }
    placed
}

fn draw_clusters(canvas: &mut Canvas, clusters: &Clusters, seed: Seed) -> Result<(), Error> {
    let size = canvas.size;
    let palette = canvas.palette(&clusters.palette)?;
    let count = canvas.palettes[palette as usize].len() as i32;
    let middle = clusters.shade.map_or(count / 2, |s| (s as i32).min(count - 1));
    let (w, h) = (size.w as i32, size.h as i32);
    let mut members = vec![false; size.len()];
    let at_edge = |&(x, y): &(i32, i32)| x == 0 || y == 0 || x == w - 1 || y == h - 1;
    let touches = |spot| grow(clusters, size, spot).iter().any(at_edge);
    for spot in spots(clusters.count, clusters.spacing, clusters.margin, size, seed.hash(clusters.seed as i32, 0xc1), touches) {
        let blob = grow(clusters, size, spot);
        let has = |x: i32, y: i32| blob.contains(&(x.rem_euclid(w), y.rem_euclid(h)));
        for &(x, y) in &blob {
            let light = !has(x, y - 1) as i32 + !has(x - 1, y) as i32 - !has(x, y + 1) as i32 - !has(x + 1, y) as i32;
            // Lit edges brighten (the corner most of all), shadowed corners darken, and
            // lone texels keep the middle shade so small blobs still read.
            let step = match light {
                2.. => 2,
                1 => 1,
                ..=-2 => -1,
                _ => 0,
            };
            let shade = (middle + step).clamp(0, count - 1);
            let i = size.index(x, y);
            canvas.texels[i] = Texel::Shade(palette, shade as u8);
            members[i] = true;
        }
    }
    if clusters.shadow != 0 {
        rim(canvas, &members, clusters.shadow, 1);
    }
    Ok(())
}

/// The texels of one blob. It grows compactly: each step adds the neighbouring texel
/// touching the most of it, with some randomness and `spread` favouring one direction.
fn grow(clusters: &Clusters, size: Size, Spot { number: k, centre, seed }: Spot) -> Vec<(i32, i32)> {
    let (w, h) = (size.w as i32, size.h as i32);
    let margin = clusters.margin as i32;
    let inside = |x: i32, y: i32| margin == 0 || (x >= margin && y >= margin && x < w - margin && y < h - margin);
    let (low, high) = (clusters.size.0.max(1), clusters.size.1.max(clusters.size.0.max(1)));
    let target = low + (unit(seed, k, 100) * (high - low + 1) as f32) as u32;
    let mut blob = vec![centre];
    let wrap = |(x, y): (i32, i32)| (x.rem_euclid(w), y.rem_euclid(h));
    for step in 0..target as i32 {
        if blob.len() >= target as usize {
            break;
        }
        let mut best: Option<((i32, i32), f32)> = None;
        for &(bx, by) in &blob {
            for (dx, dy, weight) in [(1, 0, clusters.spread.0), (-1, 0, clusters.spread.0), (0, 1, clusters.spread.1), (0, -1, clusters.spread.1)] {
                let next = wrap((bx + dx, by + dy));
                if blob.contains(&next) || !inside(next.0, next.1) {
                    continue;
                }
                let touching = [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().filter(|(ax, ay)| blob.contains(&wrap((next.0 + ax, next.1 + ay)))).count();
                let mut score = touching as f32 + weight * 1.3 * unit(seed, k * 64 + step, next.0 * 31 + next.1);
                // Big blobs (a high-resolution pack's, or a 16×16 recipe drawn finer)
                // grow outwards from their centre, or packing alone makes them square.
                let round = clusters.round.unwrap_or(if target > 16 { 2.5 } else { 0.0 });
                if round > 0.0 {
                    let (dx, dy) = ((next.0 - centre.0).rem_euclid(w), (next.1 - centre.1).rem_euclid(h));
                    let (dx, dy) = (dx.min(w - dx) as f32 / clusters.spread.0.max(0.1), dy.min(h - dy) as f32 / clusters.spread.1.max(0.1));
                    score -= round * dx.hypot(dy) / (target as f32).sqrt();
                }
                if best.is_none_or(|(_, b)| score > b) {
                    best = Some((next, score));
                }
            }
        }
        match best {
            Some((next, _)) => blob.push(next),
            None => break,
        }
    }
    blob
}

fn draw_scatter(canvas: &mut Canvas, scatter: &Scatter, seed: Seed) -> Result<(), Error> {
    if scatter.sprites.is_empty() {
        return Ok(());
    }
    let size = canvas.size;
    let sprites: Vec<Vec<Vec<char>>> = scatter.sprites.iter().map(|rows| rows.iter().map(|row| row.chars().collect()).collect()).collect();
    let every_row: Vec<String> = scatter.sprites.concat();
    let legend = inks(canvas, &scatter.legend, &every_row)?;
    // Which sprite a spot takes, whether mirrored, and where its corner goes.
    let laid = |spot: Spot| {
        let sprite = &sprites[(unit(spot.seed, spot.number, 200) * sprites.len() as f32) as usize % sprites.len()];
        let (sw, sh) = (sprite.iter().map(Vec::len).max().unwrap_or(0) as i32, sprite.len() as i32);
        let mirrored = scatter.mirror && unit(spot.seed, spot.number, 201) < 0.5;
        (sprite, sw, mirrored, spot.centre.0 - sw / 2, spot.centre.1 - sh / 2)
    };
    let (w, h) = (size.w as i32, size.h as i32);
    let touches = |spot: Spot| {
        let (sprite, sw, _, x, y) = laid(spot);
        x <= 0 || y <= 0 || x + sw >= w || y + sprite.len() as i32 >= h
    };
    let last = (scatter.count as f32 - 1.0).max(1.0);
    for spot in spots(scatter.count, scatter.spacing, scatter.margin, size, seed.hash(scatter.seed as i32, 0x5c), touches) {
        let (sprite, sw, mirrored, left, top) = laid(spot);
        let lift = (scatter.rise * spot.number as f32 / last).round() as i32;
        let mut covered = vec![false; size.len()];
        for (row, line) in sprite.iter().enumerate() {
            for (column, ch) in line.iter().enumerate() {
                let Some(ink) = legend.get(ch) else { continue };
                let x = left + if mirrored { sw - 1 - column as i32 } else { column as i32 };
                let i = size.index(x, top + row as i32);
                if scatter.inside && canvas.texels[i] == Texel::Clear {
                    continue;
                }
                covered[i] = true;
                canvas.texels[i] = match *ink {
                    Ink::Colour(c) => Texel::Colour(c),
                    Ink::Shade(p, s) => Texel::Shade(p, (s as i32 + lift).clamp(0, canvas.palettes[p as usize].len() as i32 - 1) as u8),
                    Ink::Clear => Texel::Clear,
                    Ink::Line => Texel::Line,
                    Ink::Shift(steps) => {
                        canvas.shift(i, steps);
                        continue;
                    }
                };
            }
        }
        if scatter.shadow != 0 {
            rim(canvas, &covered, scatter.shadow, 1);
        }
    }
    Ok(())
}

fn draw_shift(canvas: &mut Canvas, shift: &Shift, seed: Seed) {
    let size = canvas.size;
    let by = field::sum(&shift.by, size, seed);
    let allowed = mask(&shift.mask, shift.above, size, seed);
    for i in 0..size.len() {
        let steps = by[i].round() as i32;
        if allowed[i] && steps != 0 {
            canvas.shift(i, steps);
        }
    }
}

fn draw_stamp(canvas: &mut Canvas, stamp: &Stamp, image: &Image) {
    let size = canvas.size;
    let mut stamped = vec![false; size.len()];
    let origins = if stamp.at.is_empty() { vec![(0, 0)] } else { stamp.at.clone() };
    let unit = if stamp.relative { image.width as i32 / 16 } else { 1 }.max(1);
    for (ox, oy) in origins.into_iter().map(|(x, y)| (x * unit, y * unit)) {
        for sy in 0..image.height as i32 {
            for sx in 0..image.width as i32 {
                let (x, y) = (ox + sx, oy + sy);
                if x < 0 || y < 0 || x >= size.w as i32 || y >= size.h as i32 {
                    continue;
                }
                let source = if stamp.mirror { image.width as i32 - 1 - sx } else { sx };
                let colour = image.get(source as u32, sy as u32);
                if colour[3] > 0 {
                    canvas.texels[size.index(x, y)] = Texel::Colour(colour);
                    stamped[size.index(x, y)] = true;
                }
            }
        }
    }
    if stamp.shadow != 0 {
        rim(canvas, &stamped, stamp.shadow, 1);
    }
}

fn draw_cut(canvas: &mut Canvas, cut: &Cut, seed: Seed) {
    let size = canvas.size;
    let values = field::sum(&cut.mask, size, seed.hash(1, 1));
    for (i, v) in values.into_iter().enumerate() {
        let dark = match (cut.darker_than, canvas.texels[i]) {
            (None, _) => true,
            (Some(limit), Texel::Shade(_, shade)) => shade < limit,
            _ => false,
        };
        if dark && (cut.above.is_some_and(|a| v > a) || cut.below.is_some_and(|b| v < b)) {
            canvas.texels[i] = Texel::Clear;
        }
    }
}

fn draw_corners(canvas: &mut Canvas, corners: &[String; 4]) -> Result<(), Error> {
    let size = canvas.size;
    let colours: Vec<Rgba> = corners.iter().map(|c| colour::parse(c)).collect::<Result<_, _>>()?;
    let lab: Vec<[f32; 3]> = colours.iter().map(|&c| colour::to_oklab(c)).collect();
    for y in 0..size.h {
        for x in 0..size.w {
            let u = x as f32 / (size.w - 1).max(1) as f32;
            let v = y as f32 / (size.h - 1).max(1) as f32;
            let mix = |k: usize| {
                let top = lab[0][k] + (lab[1][k] - lab[0][k]) * u;
                let bottom = lab[2][k] + (lab[3][k] - lab[2][k]) * u;
                top + (bottom - top) * v
            };
            let rgb = colour::from_oklab([mix(0), mix(1), mix(2)]).unwrap_or([0, 0, 0]);
            let alpha = colours[0][3];
            canvas.texels[(y * size.w + x) as usize] = Texel::Colour([rgb[0], rgb[1], rgb[2], alpha]);
        }
    }
    Ok(())
}
