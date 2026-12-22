//! Nested square grids round the cat, each twice as coarse as the one inside it.
//!
//! One index buffer serves every level. The vertex shader turns an index into a
//! position, and near a level's outer edge slides odd vertices onto their even
//! neighbours, so each level meets the next with no gaps and no popping.

use crate::terrain::Terrain;

/// Cells along one side of a level.
pub const CELLS: usize = 192;
/// Vertices along one side.
pub const SIDE: usize = CELLS + 1;
/// Metres per cell at the finest level.
pub const FINEST: f32 = 0.125;
/// The coarsest level reaches 49 km, past any edge of the map.
pub const LEVELS: usize = 13;

const BLOCK: usize = 24;
const BLOCKS: usize = CELLS / BLOCK;
/// Map samples along one side of a height-range tile.
const TILE: usize = 16;

#[derive(Clone, Copy, Debug)]
pub struct Level {
    pub centre: [f32; 2],
    pub cell: f32,
    /// Which of the index sets to draw.
    set: usize,
}

/// Levels from finest to coarsest, centred as near to `focus` as the grids allow.
pub fn levels(focus: [f32; 2]) -> [Level; LEVELS] {
    let mut out = [Level { centre: [0.0; 2], cell: 0.0, set: 0 }; LEVELS];
    for k in 0..LEVELS {
        let cell = FINEST * (1u32 << k) as f32;
        let centre = focus.map(|v| (v / (2.0 * cell)).floor() * 2.0 * cell);
        // The level inside sits on our centre, or one of our cells further along.
        let set = if k == 0 {
            0
        } else {
            let inner = out[k - 1].centre;
            let shift = |a: usize| usize::from(inner[a] - centre[a] > 0.5 * cell);
            1 + shift(0) + 2 * shift(1)
        };
        out[k] = Level { centre, cell, set };
    }
    out
}

/// A run of indices to draw for one level.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Draw {
    pub level: u32,
    pub start: u32,
    pub end: u32,
}

pub struct Clipmap {
    pub indices: Vec<u16>,
    /// Index ranges by set, then block.
    blocks: Vec<[(u32, u32); BLOCKS * BLOCKS]>,
    tiles: Vec<[f32; 2]>,
    tiles_wide: usize,
    tile_size: f32,
    half: [f32; 2],
    range: [f32; 2],
}

impl Clipmap {
    pub fn new(terrain: &Terrain) -> Self {
        let mut indices = Vec::new();
        let mut blocks = Vec::new();
        for set in 0..5 {
            let mut ranges = [(0, 0); BLOCKS * BLOCKS];
            for (b, range) in ranges.iter_mut().enumerate() {
                let start = indices.len() as u32;
                for z in (b / BLOCKS) * BLOCK..(b / BLOCKS + 1) * BLOCK {
                    for x in (b % BLOCKS) * BLOCK..(b % BLOCKS + 1) * BLOCK {
                        if set > 0 && in_hole(x, (set - 1) & 1) && in_hole(z, (set - 1) >> 1) {
                            continue;
                        }
                        let a = z * SIDE + x;
                        let (b, c, d) = (a + SIDE, a + 1, a + SIDE + 1);
                        indices.extend([a, b, c, c, b, d].map(|i| i as u16));
                    }
                }
                *range = (start, indices.len() as u32);
            }
            blocks.push(ranges);
        }

        let tiles_wide = terrain.width.div_ceil(TILE);
        let tiles_high = terrain.height.div_ceil(TILE);
        let mut tiles = vec![[f32::MAX, f32::MIN]; tiles_wide * tiles_high];
        for (i, sample) in terrain.samples.iter().enumerate() {
            let tile = &mut tiles[i / terrain.width / TILE * tiles_wide + i % terrain.width / TILE];
            let height = *sample as f32 * terrain.step;
            *tile = [tile[0].min(height), tile[1].max(height)];
        }
        let range = tiles.iter().fold([f32::MAX, f32::MIN], join);
        Self {
            indices,
            blocks,
            tiles,
            tiles_wide,
            tile_size: TILE as f32 * terrain.cell,
            half: [
                terrain.width as f32 * terrain.cell * 0.5,
                terrain.height as f32 * terrain.cell * 0.5,
            ],
            range,
        }
    }

    /// The parts of every level that can be seen. A plane `[a, b, c, d]` keeps
    /// points where `a x + b y + c z + d >= 0`, in world space.
    pub fn visible(&self, levels: &[Level; LEVELS], planes: &[[f32; 4]]) -> Vec<Draw> {
        let mut draws: Vec<Draw> = Vec::new();
        for (k, level) in levels.iter().enumerate() {
            let size = BLOCK as f32 * level.cell;
            let corner = level.centre.map(|c| c - CELLS as f32 * 0.5 * level.cell);
            for (b, &(start, end)) in self.blocks[level.set].iter().enumerate() {
                if start == end {
                    continue;
                }
                let x = corner[0] + (b % BLOCKS) as f32 * size;
                let z = corner[1] + (b / BLOCKS) as f32 * size;
                let [low, high] = self.height_range(x, z, size);
                // Drifts, prints and the curve between samples stray outside the data.
                let (min, max) = ([x, low - 12.0, z], [x + size, high + 12.0, z + size]);
                let hidden = planes.iter().any(|p| {
                    let far = |i: usize| p[i] * if p[i] > 0.0 { max[i] } else { min[i] };
                    far(0) + far(1) + far(2) + p[3] < 0.0
                });
                if hidden {
                    continue;
                }
                match draws.last_mut() {
                    Some(last) if last.level == k as u32 && last.end == start => last.end = end,
                    _ => draws.push(Draw { level: k as u32, start, end }),
                }
            }
        }
        draws
    }

    fn height_range(&self, x: f32, z: f32, size: f32) -> [f32; 2] {
        if size > self.tile_size * 6.0 {
            return self.range;
        }
        let tiles_high = self.tiles.len() / self.tiles_wide;
        // One extra sample each way, because the curve reaches that far.
        let tile = |v: f32, half: f32, count: usize| {
            ((v + half) / self.tile_size).floor().clamp(0.0, count as f32 - 1.0) as usize
        };
        let pad = self.tile_size / TILE as f32 * 2.0;
        let (x0, x1) = (x - pad, x + size + pad);
        let (z0, z1) = (z - pad, z + size + pad);
        let mut range = [f32::MAX, f32::MIN];
        for row in tile(z0, self.half[1], tiles_high)..=tile(z1, self.half[1], tiles_high) {
            for col in tile(x0, self.half[0], self.tiles_wide)..=tile(x1, self.half[0], self.tiles_wide) {
                range = join(range, &self.tiles[row * self.tiles_wide + col]);
            }
        }
        range
    }
}

fn join(a: [f32; 2], b: &[f32; 2]) -> [f32; 2] {
    [a[0].min(b[0]), a[1].max(b[1])]
}

fn in_hole(cell: usize, shift: usize) -> bool {
    (CELLS / 4 + shift..CELLS * 3 / 4 + shift).contains(&cell)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hill() -> Terrain {
        let samples = (0..512 * 512).map(|i| ((i % 512) * 40) as u16).collect();
        Terrain { width: 512, height: 512, cell: 20.0, step: 0.025, samples, buildings: Default::default() }
    }

    fn area(clipmap: &Clipmap, set: usize) -> usize {
        clipmap.blocks[set].iter().map(|(a, b)| (b - a) as usize / 6).sum()
    }

    #[test]
    fn each_level_fills_exactly_the_hole_in_the_next() {
        for focus in [[0.0, 0.0], [-1234.56, 777.7], [8000.1, -0.01], [31.9, 63.99]] {
            let levels = levels(focus);
            for pair in levels.windows(2) {
                let (inner, outer) = (pair[0], pair[1]);
                for axis in 0..2 {
                    let shift = (outer.set - 1) >> axis & 1;
                    let hole = outer.centre[axis]
                        + ((CELLS / 4 + shift) as f32 - CELLS as f32 * 0.5) * outer.cell;
                    let edge = inner.centre[axis] - CELLS as f32 * 0.5 * inner.cell;
                    assert_eq!(hole, edge);
                }
            }
        }
    }

    #[test]
    fn index_sets_cover_the_right_cells() {
        let clipmap = Clipmap::new(&hill());
        assert_eq!(area(&clipmap, 0), CELLS * CELLS);
        for set in 1..5 {
            assert_eq!(area(&clipmap, set), CELLS * CELLS - CELLS * CELLS / 4);
        }
        assert!(SIDE * SIDE <= u16::MAX as usize);
    }

    #[test]
    fn culling_keeps_what_is_in_front_and_drops_the_rest() {
        let clipmap = Clipmap::new(&hill());
        let levels = levels([0.0, 0.0]);
        let count = |d: &[Draw]| d.iter().map(|d| (d.end - d.start) as usize).sum::<usize>();
        let all = count(&clipmap.visible(&levels, &[]));
        let north = count(&clipmap.visible(&levels, &[[0.0, 0.0, -1.0, 0.0]]));
        assert!(north > all * 49 / 100 && north < all * 70 / 100, "{north} of {all}");
        assert_eq!(count(&clipmap.visible(&levels, &[[0.0, 1.0, 0.0, -9000.0]])), 0);
    }
}
