//! Recipes redrawn at a finer resolution: the same texture with `k` times the texels
//! across, for packs drawn at 32×32 (or more) over books written at 16×16.
//!
//! A recipe is a description, not a grid of texels, so most of it is already independent
//! of resolution: noise, cells and ridges are laid out in lattice cells across the
//! texture, and per-texel terms (grain, speckle, dither) simply get finer, which is what a
//! higher-resolution texture is for. Everything measured in texels (brick and board sizes,
//! borders, circles, fringes, blob sizes, grid sprites and stamp offsets) is multiplied by
//! `k` here so shapes keep their proportions; sprites are smoothed as they grow. One-texel touches a pixel artist adds (the
//! shadow and lit rim of a painted area or a blob) stay one texel wide: at the finer
//! resolution they read as the crisper edges hand-drawn high-resolution packs have.

use crate::recipe::{Clusters, Cut, Grid, Layer, Paint, Scatter, Shift, Stamp, Term};

/// `layer` at `k` times the resolution.
pub fn layer(layer: &Layer, k: u32) -> Layer {
    let f = k as f32;
    match layer {
        Layer::Paint(p) => Layer::Paint(Paint { shade: terms(&p.shade, k), mask: terms(&p.mask, k), ..p.clone() }),
        Layer::Grid(g) => Layer::Grid(grid(g, k)),
        Layer::Clusters(c) => Layer::Clusters(Clusters {
            size: (c.size.0 * k * k, c.size.1 * k * k),
            spacing: c.spacing * f,
            margin: c.margin * k,
            ..c.clone()
        }),
        Layer::Scatter(s) => Layer::Scatter(Scatter {
            sprites: s.sprites.iter().map(|rows| finer(rows, k)).collect(),
            spacing: s.spacing * f,
            margin: s.margin * k,
            ..s.clone()
        }),
        Layer::Shift(s) => Layer::Shift(Shift { by: terms(&s.by, k), mask: terms(&s.mask, k), ..s.clone() }),
        Layer::Cut(c) => Layer::Cut(Cut { mask: terms(&c.mask, k), ..c.clone() }),
        // The stamped texture is itself drawn `k` times finer (see `Library`), so only
        // offsets in texels grow; relative offsets are in sixteenths of it already.
        Layer::Stamp(s) if s.relative => layer.clone(),
        Layer::Stamp(s) => Layer::Stamp(Stamp { at: s.at.iter().map(|&(x, y)| (x * k as i32, y * k as i32)).collect(), ..s.clone() }),
        Layer::Corners(_) => layer.clone(),
    }
}

fn terms(terms: &[Term], k: u32) -> Vec<Term> {
    terms.iter().map(|t| term(t, k)).collect()
}

fn term(term: &Term, k: u32) -> Term {
    let f = k as f32;
    let mut t = term.clone();
    match &mut t {
        // Laid out across the texture, or one value per texel: unchanged.
        Term::Flat(_) | Term::Noise(_) | Term::Ridge(_) | Term::Speckle(_) | Term::Grain(..) | Term::Gradient(_) | Term::Dither(_) => {}
        Term::Cells(c) => {
            c.width *= f;
            c.warp *= f;
        }
        Term::Bricks(b) => {
            b.size = (b.size.0 * k, b.size.1 * k);
            b.offset = b.offset.map(|o| o * k);
        }
        Term::Boards(b) => b.height *= k,
        Term::Rings(r) => {
            r.centre = r.centre.map(|(x, y)| (x * f, y * f));
            r.spacing *= f;
            r.wobble *= f;
        }
        Term::Stripes(s) => {
            s.period *= f;
            s.warp *= f;
            s.phase *= f;
        }
        Term::Border(b) => b.width *= k,
        Term::Bevel(b) => b.width *= k,
        Term::Fringe(fr) => fr.depth = (fr.depth.0 * k, fr.depth.1 * k),
        Term::Circle(c) => {
            c.centre = c.centre.map(|(x, y)| (x * f, y * f));
            c.radius *= f;
            c.soft *= f;
            c.rough *= f;
        }
    }
    t
}

/// A text sprite `k` times finer.
fn grid(g: &Grid, k: u32) -> Grid {
    Grid { rows: finer(&g.rows, k), at: g.at.iter().map(|&(x, y)| (x * k as i32, y * k as i32)).collect(), ..g.clone() }
}

/// Rows of characters `k` times finer: doubled as often as it goes (see [`doubled`]), and
/// each character repeated for the rest.
fn finer(rows: &[String], mut k: u32) -> Vec<String> {
    let mut chars: Vec<Vec<char>> = rows.iter().map(|row| row.chars().collect()).collect();
    while k > 1 && k % 2 == 0 {
        chars = doubled(&chars);
        k /= 2;
    }
    let repeat = k as usize;
    chars
        .into_iter()
        .flat_map(|row| {
            let wide: String = row.into_iter().flat_map(|c| std::iter::repeat_n(c, repeat)).collect();
            std::iter::repeat_n(wide, repeat)
        })
        .collect()
}

/// Twice as fine with the Scale2x rule (Andrea Mazzoleni's): each character becomes four,
/// and a corner of the four takes the character it is stepped against when the two beside
/// it agree, so stairs of a drawing's outline turn into the finer line they stand for while
/// straight edges, dots and dithers stay as drawn.
fn doubled(rows: &[Vec<char>]) -> Vec<Vec<char>> {
    let mut fine = Vec::with_capacity(rows.len() * 2);
    for (y, row) in rows.iter().enumerate() {
        let (mut top, mut bottom) = (Vec::with_capacity(row.len() * 2), Vec::with_capacity(row.len() * 2));
        for (x, &p) in row.iter().enumerate() {
            let at = |row: Option<&Vec<char>>, x: Option<usize>| row.zip(x).and_then(|(row, x)| row.get(x)).copied();
            let up = at(y.checked_sub(1).and_then(|y| rows.get(y)), Some(x));
            let down = at(rows.get(y + 1), Some(x));
            let left = at(Some(row), x.checked_sub(1));
            let right = at(Some(row), Some(x + 1));
            // `a` and `b` meet at the corner, with the other two neighbours across from them.
            // Past the drawing's edge there is nothing to go by: a corner of the drawing,
            // where both of those are missing, stays square.
            let corner = |a: Option<char>, b: Option<char>, other_a: Option<char>, other_b: Option<char>| {
                let stepped = a == b && other_a.or(other_b).is_some() && a != Some(other_a.unwrap_or(p)) && b != Some(other_b.unwrap_or(p));
                a.filter(|_| stepped).unwrap_or(p)
            };
            top.push(corner(left, up, right, down));
            top.push(corner(up, right, down, left));
            bottom.push(corner(down, left, up, right));
            bottom.push(corner(right, down, left, up));
        }
        fine.push(top);
        fine.push(bottom);
    }
    fine
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stair_turns_into_a_finer_one_and_a_block_stays() {
        let rows = |text: &[&str]| text.iter().map(|r| r.to_string()).collect::<Vec<_>>();
        assert_eq!(finer(&rows(&["#..", ".#.", "..#"]), 2), rows(&["##....", "###...", ".###..", "..###.", "...###", "....##"]));
        assert_eq!(finer(&rows(&["##..", "##.."]), 2), rows(&["####....", "####....", "####....", "####...."]));
        assert_eq!(finer(&rows(&["ab"]), 3), rows(&["aaabbb", "aaabbb", "aaabbb"]));
    }
}
