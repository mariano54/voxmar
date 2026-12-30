//! Sky and block light (4 bits each) for one column, flood-filled over a padded region.
//!
//! Light travels at most 15 blocks, so a column's light, plus the one-block border the
//! mesher samples, depends only on blocks within `LIGHT_PAD` of the column. Computing a
//! column from its 3×3 neighbourhood is therefore exact, needs no shared mutable state,
//! and runs on any worker thread. Edits relight only the columns within reach.

use std::cell::RefCell;
use std::sync::Arc;

use glam::IVec3;

use crate::block::{BlockId, BlockRegistry};
use crate::chunk::Chunk;
use crate::coords::{CHUNK_SIZE, COLUMN_CHUNKS, WORLD_HEIGHT};
use crate::world::Column;

/// Horizontal padding around the column: light reach plus the mesher's border.
pub const LIGHT_PAD: i32 = 17;
const W: i32 = CHUNK_SIZE + 2 * LIGHT_PAD;
const H: i32 = WORLD_HEIGHT;
const PLANE: usize = (W * W) as usize;

pub const MAX_LIGHT: u8 = 15;

/// A column and its eight neighbours, indexed `(dz + 1) * 3 + (dx + 1)`.
pub type Neighborhood = [Arc<Column>; 9];

/// Blocks and light of a column plus `LIGHT_PAD` blocks around it.
///
/// Coordinates passed to accessors are relative to the column origin, so the column itself
/// spans x, z in `0..32` and y in `0..WORLD_HEIGHT`.
pub struct LitRegion {
    blocks: Vec<BlockId>,
    /// Sky light in the high nibble, block light in the low nibble.
    light: Vec<u8>,
    /// Lowest y above which `blocks` is all `AIR` and `light` is all `MAX_LIGHT << 4` (no block light).
    air_above: i32,
}

thread_local! {
    /// Pooled region buffers kept per worker thread so consecutive columns avoid 6.7 MB
    /// allocations, page faults and re-filling the open sky layers above terrain.
    static REGION_POOL: RefCell<Vec<(Vec<BlockId>, Vec<u8>, i32)>> = const { RefCell::new(Vec::new()) };
}

impl Drop for LitRegion {
    fn drop(&mut self) {
        if self.blocks.is_empty() {
            return;
        }
        let blocks = std::mem::take(&mut self.blocks);
        let light = std::mem::take(&mut self.light);
        let air_above = self.air_above;
        let _ = REGION_POOL.try_with(|pool| {
            let mut pool = pool.borrow_mut();
            if pool.len() < 2 {
                pool.push((blocks, light, air_above));
            }
        });
    }
}

#[inline]
fn index(x: i32, y: i32, z: i32) -> usize {
    ((y * W + z) * W + x) as usize
}

struct LightScratch {
    attenuation: Vec<u8>,
    att_dirty_above: i32,
    queue: Vec<u32>,
    floor: Vec<i32>,
    level: Vec<u8>,
}

impl LightScratch {
    const fn new() -> Self {
        Self { attenuation: Vec::new(), att_dirty_above: 0, queue: Vec::new(), floor: Vec::new(), level: Vec::new() }
    }
}

impl LitRegion {
    pub fn compute(registry: &BlockRegistry, columns: &Neighborhood) -> Self {
        let _span = tracing::info_span!("light_column").entered();
        let total = PLANE * H as usize;
        let (mut blocks, mut light, old_air_above) = REGION_POOL
            .with_borrow_mut(|pool| pool.pop())
            .unwrap_or_else(|| (vec![BlockId::AIR; total], vec![MAX_LIGHT << 4; total], 0));

        // Highest chunk layer that is not uniformly air across all 9 columns.
        let mut top_chunks = COLUMN_CHUNKS as usize;
        while top_chunks > 0 && columns.iter().all(|c| c.chunks[top_chunks - 1].as_uniform() == Some(BlockId::AIR)) {
            top_chunks -= 1;
        }
        let new_top = top_chunks as i32 * CHUNK_SIZE;

        // Restore the open-sky invariant for layers that were non-air in the previous column
        // but are uniform air in this one, and zero only the active band below `new_top`.
        if new_top < old_air_above {
            let start = new_top as usize * PLANE;
            let end = old_air_above as usize * PLANE;
            blocks[start..end].fill(BlockId::AIR);
            light[start..end].fill(MAX_LIGHT << 4);
        }
        light[..new_top as usize * PLANE].fill(0);

        let mut region = Self { blocks, light, air_above: new_top };
        thread_local! {
            static SCRATCH: RefCell<LightScratch> = const { RefCell::new(LightScratch::new()) };
        }
        SCRATCH.with_borrow_mut(|scratch| {
            if scratch.attenuation.len() != total {
                scratch.attenuation.resize(total, 1);
                scratch.att_dirty_above = 0;
            }
            if new_top < scratch.att_dirty_above {
                scratch.attenuation[new_top as usize * PLANE..scratch.att_dirty_above as usize * PLANE].fill(1);
            }
            scratch.att_dirty_above = new_top;
            scratch.queue.clear();
            region.copy_blocks(registry, columns, top_chunks, &mut scratch.attenuation, &mut scratch.queue);
            if !scratch.queue.is_empty() {
                // Block light from emitters near `new_top` can spread up to `MAX_LIGHT - 1`
                // layers into the uniform air band above `new_top`.
                region.air_above = (new_top + MAX_LIGHT as i32).min(H);
                region.flood(&scratch.attenuation, &mut scratch.queue, 0);
            }
            region.sky_light(new_top, &scratch.attenuation, &mut scratch.queue, &mut scratch.floor, &mut scratch.level);
            if !scratch.queue.is_empty() {
                region.flood(&scratch.attenuation, &mut scratch.queue, 4);
            }
        });
        region
    }

    /// Block at a column-relative position. Above the world is air; below is `None`.
    #[inline]
    pub fn block(&self, pos: IVec3) -> Option<BlockId> {
        match pos.y {
            y if y >= H => Some(BlockId::AIR),
            y if y < 0 => None,
            _ => Some(self.blocks[index(pos.x + LIGHT_PAD, pos.y, pos.z + LIGHT_PAD)]),
        }
    }

    /// Blocks and light of `len` cells along x from column-relative (x, y, z), with y
    /// inside the world.
    #[inline]
    pub fn row(&self, x: i32, y: i32, z: i32, len: usize) -> (&[BlockId], &[u8]) {
        let start = index(x + LIGHT_PAD, y, z + LIGHT_PAD);
        (&self.blocks[start..start + len], &self.light[start..start + len])
    }

    /// Packed light (sky << 4 | block) at a column-relative position.
    #[inline]
    pub fn light(&self, pos: IVec3) -> u8 {
        match pos.y {
            y if y >= H => MAX_LIGHT << 4,
            y if y < 0 => 0,
            _ => self.light[index(pos.x + LIGHT_PAD, pos.y, pos.z + LIGHT_PAD)],
        }
    }

    /// Clears every block but those at `keep` (column-relative), leaving the light as it was:
    /// what is left is meshed on its own as it stood (a felled tree's blocks). A cell that was
    /// solid and dark beside one kept takes the light round it, so a face it hid is not black.
    pub fn keep_only(&mut self, keep: &rustc_hash::FxHashSet<IVec3>) {
        let inside = |p: IVec3| (-LIGHT_PAD..W - LIGHT_PAD).contains(&p.x) && (-LIGHT_PAD..W - LIGHT_PAD).contains(&p.z) && (0..H).contains(&p.y);
        let at = |p: IVec3| index(p.x + LIGHT_PAD, p.y, p.z + LIGHT_PAD);
        let kept: Vec<(usize, BlockId)> = keep.iter().filter(|&&p| inside(p)).map(|&p| (at(p), self.blocks[at(p)])).collect();
        let sides = [IVec3::X, IVec3::NEG_X, IVec3::Y, IVec3::NEG_Y, IVec3::Z, IVec3::NEG_Z];
        let mut lit = Vec::new();
        for hidden in keep.iter().flat_map(|&p| sides.map(|side| p + side)).filter(|p| !keep.contains(p) && inside(*p)) {
            if self.light[at(hidden)] == 0 {
                let round = sides.map(|side| self.light(hidden + side));
                let most = |shift: u32| round.iter().map(|light| (light >> shift & 15).saturating_sub(1)).max().unwrap_or(0);
                lit.push((at(hidden), most(4) << 4 | most(0)));
            }
        }
        let top = self.air_above.max(0) as usize * PLANE;
        self.blocks[..top].fill(BlockId::AIR);
        for (i, block) in kept {
            self.blocks[i] = block;
        }
        for (i, light) in lit {
            self.light[i] = light;
        }
    }

    /// Copies blocks into the region, fills per-cell attenuation and queues light emitters.
    fn copy_blocks(
        &mut self,
        registry: &BlockRegistry,
        columns: &Neighborhood,
        top_chunks: usize,
        attenuation: &mut [u8],
        queue: &mut Vec<u32>,
    ) {
        // Layer by layer of chunks, and in each the region's rows across all three
        // neighbours along them: where those hold one block (the open sky, deep stone),
        // whole layers are filled at once. Filled a neighbour's short row at a time, the
        // fills cost more than everything else in lighting.
        let mut chunks: [Source; 3] = Default::default();
        let mut indices = [0u16; CHUNK_SIZE as usize];
        for cy in 0..top_chunks {
            let y0 = cy as i32 * CHUNK_SIZE;
            // One block all round.
            let block = columns[0].chunks[cy].as_uniform();
            if let Some(block) = block
                && columns.iter().all(|column| column.chunks[cy].as_uniform() == Some(block))
            {
                let cells = index(0, y0, 0)..index(0, y0 + CHUNK_SIZE, 0);
                let info = registry.info(block);
                self.blocks[cells.clone()].fill(block);
                attenuation[cells.clone()].fill(info.attenuation);
                if info.emission > 0 {
                    for i in cells {
                        self.light[i] = info.emission;
                        queue.push(i as u32);
                    }
                }
                continue;
            }
            for dz in -1..=1 {
                let z_range = local_overlap(dz);
                for (dx, source) in (-1..=1).zip(&mut chunks) {
                    source.read(registry, &columns[((dz + 1) * 3 + dx + 1) as usize].chunks[cy]);
                }
                // One block along the whole width: the rows of each layer at once.
                let one = chunks[0].uniform.filter(|&(block, ..)| chunks.iter().all(|c| c.uniform.is_some_and(|(b, ..)| b == block)));
                for y in 0..CHUNK_SIZE {
                    if let Some((block, att, emission)) = one {
                        let start = index(0, y0 + y, z_range.start + dz * CHUNK_SIZE + LIGHT_PAD);
                        let cells = start..start + z_range.len() * W as usize;
                        self.blocks[cells.clone()].fill(block);
                        attenuation[cells.clone()].fill(att);
                        if emission > 0 {
                            for i in cells {
                                self.light[i] = emission;
                                queue.push(i as u32);
                            }
                        }
                        continue;
                    }
                    for z in z_range.clone() {
                        for (dx, source) in (-1..=1).zip(&chunks) {
                            let x_range = local_overlap(dx);
                            let len = x_range.len();
                            let row = index(x_range.start + dx * CHUNK_SIZE + LIGHT_PAD, y0 + y, z + dz * CHUNK_SIZE + LIGHT_PAD);
                            let (blocks, atts) = (&mut self.blocks[row..row + len], &mut attenuation[row..row + len]);
                            let indices = &mut indices[..len];
                            match source.uniform {
                                Some((block, att, _)) => {
                                    blocks.fill(block);
                                    atts.fill(att);
                                    indices.fill(0);
                                }
                                None => {
                                    source.chunk_indices(((y * CHUNK_SIZE + z) * CHUNK_SIZE + x_range.start) as usize, indices);
                                    for ((block, att), &look) in blocks.iter_mut().zip(atts.iter_mut()).zip(indices.iter()) {
                                        (*block, *att, _) = source.looks[look as usize];
                                    }
                                }
                            }
                            // Most chunks hold no light source.
                            if source.emits {
                                for (i, &look) in (row..).zip(indices.iter()) {
                                    let emission = source.looks[look as usize].2;
                                    if emission > 0 {
                                        self.light[i] = emission;
                                        queue.push(i as u32);
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    /// Straight-down sky light, then queues cells where it can spread sideways.
    fn sky_light(&mut self, top: i32, attenuation: &[u8], queue: &mut Vec<u32>, floor: &mut Vec<i32>, level: &mut Vec<u8>) {
        // Lowest y reached by full-strength sky light, per (x, z).
        floor.resize(PLANE, top);
        // Down through the planes that hold nothing but clear air, the light stays at full
        // strength everywhere.
        let mut y = top;
        while y > 0
            && attenuation[(y - 1) as usize * PLANE..y as usize * PLANE]
                .as_chunks::<{ W as usize }>()
                .0
                .iter()
                .all(|row| row.iter().fold(0, |odd, &a| odd | (a ^ 1)) == 0)
        {
            y -= 1;
            for light in &mut self.light[y as usize * PLANE..(y + 1) as usize * PLANE] {
                *light |= MAX_LIGHT << 4;
            }
        }
        floor.fill(y);
        // Then plane by plane, each (x, z) until its light is spent or blocked; 0 marks one
        // that has stopped. `level[i] == MAX_LIGHT` tracks whether it is still at full strength.
        level.resize(PLANE, MAX_LIGHT);
        level.fill(MAX_LIGHT);
        for y in (0..y).rev() {
            let plane = y as usize * PLANE;
            let (light, attenuation) = (&mut self.light[plane..plane + PLANE], &attenuation[plane..plane + PLANE]);
            let mut lit = false;
            for i in 0..PLANE {
                let mut lv = level[i];
                if lv == 0 {
                    continue;
                }
                let att = attenuation[i];
                lv = if att >= MAX_LIGHT { 0 } else { lv.saturating_sub(att - 1) };
                level[i] = lv;
                if lv == 0 {
                    continue;
                }
                light[i] |= lv << 4;
                lit = true;
                if lv == MAX_LIGHT {
                    floor[i] = y;
                }
            }
            if !lit {
                break;
            }
        }

        // Only cells next to a column that is shaded at the same height can spread light.
        for z in 0..W {
            for x in 0..W {
                let own = floor[(z * W + x) as usize];
                let mut highest = own;
                for (nx, nz) in [(x - 1, z), (x + 1, z), (x, z - 1), (x, z + 1)] {
                    if (0..W).contains(&nx) && (0..W).contains(&nz) {
                        highest = highest.max(floor[(nz * W + nx) as usize]);
                    }
                }
                for y in own..highest.min(H) {
                    queue.push(index(x, y, z) as u32);
                }
            }
        }
    }

    /// Breadth-first propagation of the nibble at `shift` from every queued cell.
    fn flood(&mut self, attenuation: &[u8], queue: &mut Vec<u32>, shift: u8) {
        let mut head = 0;
        while head < queue.len() {
            let i = queue[head] as usize;
            head += 1;
            let level = (self.light[i] >> shift) & 0xF;
            if level <= 1 {
                continue;
            }
            let x = (i % W as usize) as i32;
            let z = ((i / W as usize) % W as usize) as i32;
            let y = (i / PLANE) as i32;
            let neighbours = [
                (x > 0, i.wrapping_sub(1)),
                (x < W - 1, i + 1),
                (z > 0, i.wrapping_sub(W as usize)),
                (z < W - 1, i + W as usize),
                (y > 0, i.wrapping_sub(PLANE)),
                (y < H - 1, i + PLANE),
            ];
            for (inside, n) in neighbours {
                if !inside {
                    continue;
                }
                let new = level.saturating_sub(attenuation[n]);
                if new > (self.light[n] >> shift) & 0xF {
                    self.light[n] = (self.light[n] & !(0xF << shift)) | (new << shift);
                    queue.push(n as u32);
                }
            }
        }
        queue.clear();
    }
}

/// A chunk being copied into a region: its palette's blocks with their attenuation and
/// emission, and whether any emits light.
#[derive(Default)]
struct Source<'a> {
    chunk: Option<&'a Chunk>,
    looks: Vec<(BlockId, u8, u8)>,
    /// The chunk's one block, when it holds no other (`looks[0]`).
    uniform: Option<(BlockId, u8, u8)>,
    emits: bool,
}

impl<'a> Source<'a> {
    fn read(&mut self, registry: &BlockRegistry, chunk: &'a Chunk) {
        self.chunk = Some(chunk);
        self.looks.clear();
        self.looks.extend(chunk.palette().iter().map(|&block| (block, registry.info(block).attenuation, registry.info(block).emission)));
        self.uniform = chunk.as_uniform().map(|_| self.looks[0]);
        self.emits = self.looks.iter().any(|&(_, _, emission)| emission > 0);
    }

    fn chunk_indices(&self, start: usize, out: &mut [u16]) {
        self.chunk.expect("a chunk read").indices(start, out);
    }
}

/// Neighbour-local x (or z) range that falls inside the padded region.
fn local_overlap(d: i32) -> std::ops::Range<i32> {
    match d {
        -1 => CHUNK_SIZE - LIGHT_PAD..CHUNK_SIZE,
        0 => 0..CHUNK_SIZE,
        _ => 0..LIGHT_PAD,
    }
}

const _: () = assert!(LIGHT_PAD < CHUNK_SIZE && COLUMN_CHUNKS > 0);

#[cfg(test)]
mod tests {
    use super::*;
    use crate::block::{BlockDef, RenderKind, Textures};

    fn registry() -> BlockRegistry {
        BlockRegistry::new(vec![
            BlockDef { name: "test:stone".into(), textures: Textures::All("stone".into()), ..Default::default() },
            BlockDef { name: "test:torch".into(), render: RenderKind::Cutout, light: 14, ..Default::default() },
        ])
        .unwrap()
    }

    fn neighborhood(column: Column) -> Neighborhood {
        let column = Arc::new(column);
        std::array::from_fn(|_| column.clone())
    }

    #[test]
    fn open_sky_is_full_and_caves_are_dark() {
        let reg = registry();
        let mut column = Column::default();
        for y in 0..64 {
            for z in 0..32 {
                for x in 0..32 {
                    column.set_block(IVec3::new(x, y, z), reg.expect("test:stone"));
                }
            }
        }
        column.set_block(IVec3::new(5, 30, 5), BlockId::AIR);
        let region = LitRegion::compute(&reg, &neighborhood(column));
        assert_eq!(region.light(IVec3::new(5, 100, 5)) >> 4, 15);
        assert_eq!(region.light(IVec3::new(5, 30, 5)), 0);
    }

    #[test]
    fn block_light_falls_off_one_per_block() {
        let reg = registry();
        let mut column = Column::default();
        column.set_block(IVec3::new(16, 100, 16), reg.expect("test:torch"));
        let region = LitRegion::compute(&reg, &neighborhood(column));
        assert_eq!(region.light(IVec3::new(16, 100, 16)) & 0xF, 14);
        assert_eq!(region.light(IVec3::new(20, 100, 16)) & 0xF, 10);
        // Light crosses into the neighbouring column's border.
        assert_eq!(region.light(IVec3::new(32, 100, 16)) & 0xF, 0);
        assert_eq!(region.light(IVec3::new(16, 100, 29)) & 0xF, 1);
    }

    /// The game's windows let light into a room walled in stone: daylight down a shaft
    /// outside the window and a torch set before it both reach the room through a lattice,
    /// a shuttered lattice left open, an arrow slit or an empty frame. Stone, or the shutters
    /// shut, keep the room dark.
    #[test]
    fn daylight_and_torchlight_come_in_through_a_window() {
        let content = crate::content::Content::load(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/content")).expect("the game's content loads");
        let reg = &content.blocks;
        let (stone, torch) = (reg.expect("base:stone"), reg.expect("base:torch"));
        // Stone to y 120; a three-block room behind a wall at x 11, the window in it, and
        // outside a cell at x 12 open up a shaft to the sky.
        let (window, outside, room) = (IVec3::new(11, 101, 9), IVec3::new(12, 101, 9), IVec3::new(10, 101, 9));
        let mut column = Column::default();
        for y in 0..120 {
            for z in 0..32 {
                for x in 0..32 {
                    column.set_block(IVec3::new(x, y, z), stone);
                }
            }
        }
        for x in 8..=10 {
            column.set_block(IVec3::new(x, 101, 9), BlockId::AIR);
        }
        for y in 101..120 {
            column.set_block(outside.with_y(y), BlockId::AIR);
        }
        let lit = |column: &Column, at: IVec3| LitRegion::compute(reg, &neighborhood(column.clone())).light(at);
        let emission = reg.info(torch).emission;
        for name in ["base:oak_lattice_window", "base:oak_shuttered_window", "base:stone_arrow_slit", "base:oak_window_frame", "base:stone", "base:oak_shuttered_window_shut"] {
            let through = !matches!(name, "base:stone" | "base:oak_shuttered_window_shut");
            let mut column = column.clone();
            column.set_block(window, reg.expect(name));
            let day = lit(&column, room) >> 4;
            column.set_block(outside.with_y(102), stone);
            column.set_block(outside, torch);
            let night = lit(&column, room);
            assert_eq!(night >> 4, 0, "{name}: the shaft is capped, no daylight left");
            match through {
                true => {
                    assert_eq!(day, 13, "{name}: daylight through the window, one less a cell");
                    assert_eq!(night & 0xF, emission - 2, "{name}: torchlight through the window");
                }
                false => assert_eq!((day, night & 0xF), (0, 0), "{name} let light into the room"),
            }
        }
    }
}
