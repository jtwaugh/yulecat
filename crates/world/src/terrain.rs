//! Height data for the whole map, and the same height function the terrain shader uses.
//!
//! `terrain_height` in `common.wgsl` must stay in step with [`Terrain::height`]:
//! the cat stands on this one and the player sees that one.

use crate::buildings::{Buildings, dig};
use crate::smoothstep;

const HEADER: usize = 24;

#[derive(Debug, PartialEq, Eq)]
pub enum MapError {
    NotAMap,
    Version(u32),
    Damaged,
}

impl std::fmt::Display for MapError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NotAMap => write!(f, "not a YCHM height map"),
            Self::Version(v) => write!(f, "YCHM version {v} is not supported"),
            Self::Damaged => write!(f, "the height map is damaged or cut short"),
        }
    }
}

impl std::error::Error for MapError {}

/// Row 0 is the north edge. World x points east and z points south, in metres
/// from the centre of the map.
pub struct Terrain {
    pub width: usize,
    pub height: usize,
    /// Metres between samples.
    pub cell: f32,
    /// Metres per stored unit.
    pub step: f32,
    pub samples: Vec<u16>,
    /// What stands on the ground. [`Terrain::decode`] leaves it empty.
    pub buildings: Buildings,
}

impl Terrain {
    /// Reads the file written by `tools/build_map.py`.
    pub fn decode(bytes: &[u8]) -> Result<Self, MapError> {
        if bytes.len() < HEADER || &bytes[..4] != b"YCHM" {
            return Err(MapError::NotAMap);
        }
        let word = |i: usize| <[u8; 4]>::try_from(&bytes[i..i + 4]).unwrap();
        let version = u32::from_le_bytes(word(4));
        if version != 1 {
            return Err(MapError::Version(version));
        }
        let width = u32::from_le_bytes(word(8)) as usize;
        let height = u32::from_le_bytes(word(12)) as usize;
        let count = width.checked_mul(height).ok_or(MapError::Damaged)?;
        let packed = miniz_oxide::inflate::decompress_to_vec_zlib_with_limit(
            &bytes[HEADER..],
            count.checked_mul(2).ok_or(MapError::Damaged)?,
        )
        .map_err(|_| MapError::Damaged)?;
        if width == 0 || packed.len() != count * 2 {
            return Err(MapError::Damaged);
        }

        let (low, high) = packed.split_at(count);
        let mut samples = vec![0u16; count];
        for (row, out) in samples.chunks_exact_mut(width).enumerate() {
            let mut value = 0u16;
            for (col, out) in out.iter_mut().enumerate() {
                let i = row * width + col;
                value = value.wrapping_add(u16::from_le_bytes([low[i], high[i]]));
                *out = value;
            }
        }
        Ok(Self {
            width,
            height,
            cell: f32::from_le_bytes(word(16)),
            step: f32::from_le_bytes(word(20)),
            samples,
            buildings: Buildings::default(),
        })
    }

    /// Level ground, for tests.
    #[cfg(test)]
    pub fn flat(height: f32) -> Self {
        let samples = vec![(height / 0.025) as u16; 512 * 2048];
        Self { width: 512, height: 2048, cell: 20.0, step: 0.025, samples, buildings: Buildings::default() }
    }

    /// The map that ships, buildings and all, for tests.
    #[cfg(test)]
    pub fn real() -> Self {
        let mut map = Self::decode(include_bytes!("../../../assets/map/snaefellsnes.ychm")).unwrap();
        map.buildings =
            Buildings::parse(include_str!("../../../assets/map/buildings.txt"), &map).unwrap();
        map
    }

    /// A stored sample in metres. Past the edge, the edge repeats.
    pub fn sample(&self, col: i32, row: i32) -> f32 {
        let col = col.clamp(0, self.width as i32 - 1) as usize;
        let row = row.clamp(0, self.height as i32 - 1) as usize;
        self.samples[row * self.width + col] as f32 * self.step
    }

    /// The surveyed land, curved smoothly between samples.
    pub fn base_height(&self, x: f32, z: f32) -> f32 {
        let u = x / self.cell + self.width as f32 * 0.5;
        let v = z / self.cell + self.height as f32 * 0.5;
        let (col, row) = (u.floor(), v.floor());
        let wx = catmull_rom(u - col);
        let wz = catmull_rom(v - row);
        let mut sum = 0.0;
        for (j, wz) in wz.iter().enumerate() {
            for (i, wx) in wx.iter().enumerate() {
                sum += wx * wz * self.sample(col as i32 + i as i32 - 1, row as i32 + j as i32 - 1);
            }
        }
        sum.max(0.0)
    }

    /// The snow surface: the land plus wind-blown drifts, dug out round the lit
    /// houses, and flat sea.
    pub fn height(&self, x: f32, z: f32) -> f32 {
        let base = self.base_height(x, z);
        dig(&self.buildings.dug, x, z, base + drift(x, z) * smoothstep(0.5, 4.0, base))
    }

    pub fn is_sea(&self, x: f32, z: f32) -> bool {
        self.base_height(x, z) < 0.1
    }
}

fn catmull_rom(t: f32) -> [f32; 4] {
    let (t2, t3) = (t * t, t * t * t);
    [
        -0.5 * t + t2 - 0.5 * t3,
        1.0 - 2.5 * t2 + 1.5 * t3,
        0.5 * t + 2.0 * t2 - 1.5 * t3,
        -0.5 * t2 + 0.5 * t3,
    ]
}

/// Long low ridges lying along the wind, because 20 m data has nothing smaller.
fn drift(x: f32, z: f32) -> f32 {
    let along = x * 0.8 + z * 0.6;
    let across = z * 0.8 - x * 0.6;
    (value_noise(along / 34.0, across / 13.0) - 0.5) * 1.5
        + (value_noise(along / 9.0, across / 4.0) - 0.5) * 0.35
}

fn value_noise(x: f32, y: f32) -> f32 {
    let (cx, cy) = (x.floor(), y.floor());
    let (fx, fy) = (x - cx, y - cy);
    let (sx, sy) = (fx * fx * (3.0 - 2.0 * fx), fy * fy * (3.0 - 2.0 * fy));
    let (cx, cy) = (cx as i32, cy as i32);
    let a = crate::lerp(hash(cx, cy), hash(cx + 1, cy), sx);
    let b = crate::lerp(hash(cx, cy + 1), hash(cx + 1, cy + 1), sx);
    crate::lerp(a, b, sy)
}

/// Integers only, so every GPU agrees with the CPU to the bit.
fn hash(x: i32, y: i32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x8da6_b343) ^ (y as u32).wrapping_mul(0xd816_3841);
    h ^= h >> 13;
    h = h.wrapping_mul(0x5bd1_e995);
    h ^= h >> 15;
    (h & 0xff_ffff) as f32 / 16_777_216.0
}

#[cfg(test)]
mod tests {
    use super::*;

    const MAP: &[u8] = include_bytes!("../../../assets/map/snaefellsnes.ychm");

    #[test]
    fn real_places_are_at_their_real_heights() {
        let map = Terrain::decode(MAP).unwrap();
        // The glacier's summit is 1,446 m; 20 m sampling shaves the peak.
        let top = map.samples.iter().max().unwrap();
        assert!((1400.0..1450.0).contains(&(*top as f32 * map.step)));
        // Heights are the survey's own at the sample just north-west of each harbour.
        for (name, x, z, height) in [
            ("Olafsvik", -4785.0, -5265.0, 19.45),
            ("Arnarstapi", -1939.0, 9030.0, 22.525),
            ("Grundarfjordur", 16509.0, -7104.0, 19.6),
        ] {
            let col = (x / map.cell + map.width as f32 * 0.5).floor();
            let row = (z / map.cell + map.height as f32 * 0.5).floor();
            let got = map.sample(col as i32, row as i32);
            assert!((got - height).abs() < 0.05, "{name}: {got}");
            assert!((map.base_height(x, z) - height).abs() < 3.0, "{name}");
        }
    }

    #[test]
    fn passes_through_the_samples() {
        let map = Terrain::decode(MAP).unwrap();
        for (col, row) in [(1100, 1200), (2000, 1100), (900, 1400)] {
            let x = (col as f32 - map.width as f32 * 0.5) * map.cell;
            let z = (row as f32 - map.height as f32 * 0.5) * map.cell;
            assert!((map.base_height(x, z) - map.sample(col, row)).abs() < 1e-3);
        }
    }

    #[test]
    fn has_no_steps() {
        let map = Terrain::decode(MAP).unwrap();
        let mut last = map.height(-8000.0, 4000.0);
        for i in 1..40_000 {
            let next = map.height(-8000.0 + i as f32 * 0.1, 4000.0);
            assert!((next - last).abs() < 0.4, "step at {i}: {last} to {next}");
            last = next;
        }
    }

    #[test]
    fn off_the_map_is_safe_and_flat() {
        let map = Terrain::decode(MAP).unwrap();
        assert!(map.height(1e6, -1e6).is_finite());
        assert!(map.is_sea(-29_000.0, 19_000.0));
        assert_eq!(map.height(-29_000.0, 19_000.0), 0.0);
    }

    #[test]
    fn rejects_bad_files() {
        assert_eq!(Terrain::decode(b"nope").err(), Some(MapError::NotAMap));
        assert_eq!(Terrain::decode(&MAP[..5000]).err(), Some(MapError::Damaged));
        let mut newer = MAP[..64].to_vec();
        newer[4] = 9;
        assert_eq!(Terrain::decode(&newer).err(), Some(MapError::Version(9)));
    }
}
