//! Villages and farms: where the buildings stand, and how far away they are.
//!
//! The cat never touches a building. Everything it needs to manage that is here:
//! the distance and direction to the nearest wall from any point, the buildings
//! along a leap, and how fast it may go on its way into a village.

use std::collections::HashMap;

use crate::night::HOUSES;
use crate::terrain::Terrain;

/// Distances are exact out to this many metres from a wall, and unknown past it.
pub const NEAR: f32 = 20.0;
/// Side of a cell of the lookup grid.
const CELL: f32 = 64.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// One gable of a turf farm. A farm is several side by side.
    Turf,
    /// A merchant's timber house, two floors and a loft.
    House,
    /// A fisherman's hut or a shed.
    Hut,
    Church,
    /// A family's small timber house: one floor and a steep loft.
    Cottage,
}

impl Kind {
    fn named(name: &str) -> Option<Self> {
        Some(match name {
            "turf" => Self::Turf,
            "house" => Self::House,
            "hut" => Self::Hut,
            "church" => Self::Church,
            "cottage" => Self::Cottage,
            _ => return None,
        })
    }

    /// Width, length, height of the walls and height of the ridge, in metres.
    /// The first two are also in `tools/place_buildings.py`.
    pub fn size(self) -> [f32; 4] {
        match self {
            // Roofs pitch at 40 to 50 degrees, to shed snow.
            Self::Turf => [5.0, 9.0, 2.0, 4.5],
            Self::House => [8.0, 12.0, 4.6, 9.0],
            Self::Hut => [4.5, 6.5, 2.0, 4.0],
            Self::Church => [8.0, 15.0, 4.6, 9.2],
            Self::Cottage => [4.6, 7.0, 2.4, 4.9],
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Building {
    pub kind: Kind,
    pub x: f32,
    pub z: f32,
    /// The ridge runs along this heading, measured like the cat's.
    pub yaw: f32,
    /// Lowest and highest snow against the walls.
    pub foot: f32,
    pub floor: f32,
}

impl Building {
    pub fn new(kind: Kind, x: f32, z: f32, yaw: f32, terrain: &Terrain) -> Self {
        Self::on(kind, x, z, yaw, |x, z| terrain.height(x, z))
    }

    fn on(kind: Kind, x: f32, z: f32, yaw: f32, snow: impl Fn(f32, f32) -> f32) -> Self {
        let mut it = Self { kind, x, z, yaw, foot: f32::MAX, floor: f32::MIN };
        let [w, l, ..] = kind.size();
        // Close enough together that no drift crests unseen between two of them.
        let (across, along) = ((w / 1.5).ceil() as i32, (l / 1.5).ceil() as i32);
        for i in 0..=across {
            for j in 0..=along {
                let [x, z] =
                    it.corner((i as f32 / across as f32 - 0.5) * w, (j as f32 / along as f32 - 0.5) * l);
                let h = snow(x, z);
                it.foot = it.foot.min(h);
                it.floor = it.floor.max(h);
            }
        }
        it
    }

    /// Height of the ridge above the sea.
    pub fn top(&self) -> f32 {
        self.floor + self.kind.size()[3]
    }

    pub fn corner(&self, right: f32, back: f32) -> [f32; 2] {
        let (sin, cos) = self.yaw.sin_cos();
        [self.x + right * cos + back * sin, self.z - right * sin + back * cos]
    }

    /// Metres to the nearest wall, negative inside, and the way straight out.
    pub fn away(&self, x: f32, z: f32) -> (f32, [f32; 2]) {
        let [w, l, ..] = self.kind.size();
        let (sin, cos) = self.yaw.sin_cos();
        let (dx, dz) = (x - self.x, z - self.z);
        let (right, back) = (dx * cos - dz * sin, dx * sin + dz * cos);
        let (over_x, over_z) = (right.abs() - w * 0.5, back.abs() - l * 0.5);
        let (distance, nx, nz) = if over_x > 0.0 && over_z > 0.0 {
            let d = over_x.hypot(over_z);
            (d, over_x / d * right.signum(), over_z / d * back.signum())
        } else if over_x > over_z {
            (over_x, right.signum(), 0.0)
        } else {
            (over_z, 0.0, back.signum())
        };
        (distance, [nx * cos + nz * sin, nz * cos - nx * sin])
    }
}

/// Snow shovelled away round a lit house, whose room and window sit too low for
/// the bank a slope would leave against them.
#[derive(Clone, Copy, Debug)]
pub struct Dug {
    pub x: f32,
    pub z: f32,
    /// No snow stands above this within [`DUG`]`[0]` metres.
    pub y: f32,
}

/// Metres from the middle of the house: dug right out to the first, untouched from
/// the second. The first takes in the corners and the ground before the window.
pub const DUG: [f32; 2] = [10.0, 20.0];

/// Snow `h` metres up, once the digging is done. `terrain.wgsl` does the same.
pub fn dig(dug: &[Dug], x: f32, z: f32, h: f32) -> f32 {
    dug.iter().fold(h, |h, d| {
        let left = crate::smoothstep(DUG[0], DUG[1], (x - d.x).hypot(z - d.z));
        h - (h - d.y).max(0.0) * (1.0 - left)
    })
}

#[derive(Clone, Debug)]
pub struct Village {
    pub name: String,
    pub x: f32,
    pub z: f32,
    /// Every building is well inside this.
    pub radius: f32,
}

#[derive(Debug, PartialEq, Eq)]
pub struct BadLine(pub usize);

impl std::fmt::Display for BadLine {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "line {} of the buildings file makes no sense", self.0)
    }
}

impl std::error::Error for BadLine {}

#[derive(Default)]
pub struct Buildings {
    pub all: Vec<Building>,
    pub villages: Vec<Village>,
    /// One for each lit house.
    pub dug: Vec<Dug>,
    grid: HashMap<[i32; 2], Vec<u32>>,
}

impl Buildings {
    /// Reads the file written by `tools/place_buildings.py`.
    pub fn parse(text: &str, terrain: &Terrain) -> Result<Self, BadLine> {
        let mut villages = Vec::new();
        let mut all = Vec::new();
        for (i, line) in text.lines().enumerate() {
            let words: Vec<&str> = line.split_whitespace().collect();
            let number = |i: usize| words.get(i).and_then(|w| w.parse::<f32>().ok());
            let read = || match *words.first()? {
                "village" => Some(Err(Village {
                    name: words.get(1)?.to_string(),
                    x: number(2)?,
                    z: number(3)?,
                    radius: number(4)?,
                })),
                kind => {
                    let kind = Kind::named(kind)?;
                    Some(Ok(Building::new(kind, number(1)?, number(2)?, number(3)?, terrain)))
                }
            };
            if words.is_empty() || line.starts_with('#') || line == "farms" {
                continue;
            }
            match read().ok_or(BadLine(i + 1))? {
                Ok(building) => all.push(building),
                Err(village) => villages.push(village),
            }
        }
        let lit = |b: &Building| HOUSES.iter().any(|h| (b.x - h.at[0]).hypot(b.z - h.at[1]) < 0.5);
        let dug: Vec<Dug> =
            all.iter().filter(|b| lit(b)).map(|b| Dug { x: b.x, z: b.z, y: b.foot }).collect();
        // Neighbours may stand on the edge of the digging.
        for b in &mut all {
            let [w, l, ..] = b.kind.size();
            let reach = DUG[1] + w.hypot(l) * 0.5;
            if dug.iter().any(|d| (b.x - d.x).hypot(b.z - d.z) < reach) {
                *b = Building::on(b.kind, b.x, b.z, b.yaw, |x, z| dig(&dug, x, z, terrain.height(x, z)));
            }
        }
        Ok(Self { dug, ..Self::new(all, villages) })
    }

    pub fn new(all: Vec<Building>, villages: Vec<Village>) -> Self {
        let mut grid: HashMap<[i32; 2], Vec<u32>> = HashMap::new();
        for (i, b) in all.iter().enumerate() {
            let [w, l, ..] = b.kind.size();
            let reach = w.hypot(l) * 0.5 + NEAR;
            let [x0, z0] = cell(b.x - reach, b.z - reach);
            let [x1, z1] = cell(b.x + reach, b.z + reach);
            for x in x0..=x1 {
                for z in z0..=z1 {
                    grid.entry([x, z]).or_default().push(i as u32);
                }
            }
        }
        Self { all, villages, dug: Vec::new(), grid }
    }

    fn around(&self, x: f32, z: f32) -> impl Iterator<Item = &Building> {
        self.grid.get(&cell(x, z)).into_iter().flatten().map(|i| &self.all[*i as usize])
    }

    /// Metres to the nearest wall and the way straight out from it, if within [`NEAR`].
    pub fn nearest(&self, x: f32, z: f32) -> Option<(f32, [f32; 2])> {
        self.around(x, z)
            .map(|b| b.away(x, z))
            .filter(|(d, _)| *d < NEAR)
            .min_by(|a, b| a.0.total_cmp(&b.0))
    }

    /// Metres to the nearest wall, or [`NEAR`] if there is none about.
    pub fn clearance(&self, x: f32, z: f32) -> f32 {
        self.nearest(x, z).map_or(NEAR, |(d, _)| d)
    }

    /// The highest roof within `margin` metres of a point.
    pub fn roof(&self, x: f32, z: f32, margin: f32) -> Option<f32> {
        self.around(x, z)
            .filter(|b| b.away(x, z).0 < margin)
            .map(Building::top)
            .reduce(f32::max)
    }

    /// The nearest point that is at least `margin` metres clear of every wall.
    pub fn clear_of(&self, mut at: [f32; 2], margin: f32) -> [f32; 2] {
        // In the corner between two walls, stepping off one can meet the other.
        for _ in 0..6 {
            match self.nearest(at[0], at[1]) {
                Some((d, [nx, nz])) if d < margin => {
                    let out = margin - d + 1e-3;
                    at = [at[0] + nx * out, at[1] + nz * out];
                }
                _ => break,
            }
        }
        at
    }

    /// Everything within reach of a straight line, for looking before leaping.
    pub fn beside(&self, [x, z]: [f32; 2], [fx, fz]: [f32; 2], range: f32) -> Vec<Building> {
        let mut found: Vec<u32> = Vec::new();
        for i in 0..=(range / 16.0).ceil() as usize {
            let d = i as f32 * 16.0;
            if let Some(here) = self.grid.get(&cell(x + fx * d, z + fz * d)) {
                for i in here {
                    if !found.contains(i) {
                        found.push(*i);
                    }
                }
            }
        }
        found.iter().map(|i| self.all[*i as usize]).collect()
    }

    /// Metres to go until the edge of a village, for something heading along
    /// `forward`: 0 inside one, `None` when it will pass well clear.
    pub fn village_ahead(&self, x: f32, z: f32, [fx, fz]: [f32; 2]) -> Option<f32> {
        self.villages
            .iter()
            .filter_map(|v| {
                let (dx, dz) = (v.x - x, v.z - z);
                if dx.hypot(dz) < v.radius {
                    return Some(0.0);
                }
                let along = dx * fx + dz * fz;
                let aside = (dx * fz - dz * fx).abs();
                // A little wider with distance, because the cat can still turn in.
                if along <= 0.0 || aside > v.radius + 0.12 * along {
                    return None;
                }
                let aside = aside.min(v.radius);
                Some((along - (v.radius * v.radius - aside * aside).sqrt()).max(0.0))
            })
            .reduce(f32::min)
    }
}

fn cell(x: f32, z: f32) -> [i32; 2] {
    [(x / CELL).floor() as i32, (z / CELL).floor() as i32]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn real() -> Terrain {
        Terrain::real()
    }

    #[test]
    fn distance_to_a_wall_is_right_all_the_way_round() {
        let land = Terrain::flat(100.0);
        let b = Building::new(Kind::House, 10.0, -20.0, 0.6, &land);
        for (right, back, distance) in
            [(5.0, 0.0, 1.0), (-7.0, 2.0, 3.0), (0.0, 8.0, 2.0), (7.0, 10.0, 5.0), (3.0, 0.0, -1.0)]
        {
            let [x, z] = b.corner(right, back);
            let (d, [nx, nz]) = b.away(x, z);
            assert!((d - distance).abs() < 1e-3, "{right} {back}: {d}");
            // Stepping along the way out gains exactly that much distance.
            assert!((b.away(x + nx, z + nz).0 - d - 1.0).abs() < 1e-3);
        }
    }

    #[test]
    fn six_villages_stand_on_dry_and_level_ground() {
        let land = real();
        let names: Vec<&str> = land.buildings.villages.iter().map(|v| v.name.as_str()).collect();
        assert_eq!(
            names,
            ["Olafsvik", "Hellissandur", "Arnarstapi", "Hellnar", "Budir", "Grundarfjordur"]
        );
        for b in &land.buildings.all {
            assert!(b.foot > 1.0, "wet: {b:?}");
            assert!(b.floor - b.foot < 5.0, "steep: {b:?}");
        }
        assert!(land.buildings.all.len() > 1000);
    }

    /// The most that snow stands above `level` anywhere under a building.
    fn bank(land: &Terrain, b: &Building, level: f32) -> f32 {
        let [w, l, ..] = b.kind.size();
        let mut most = f32::MIN;
        for i in -20..=20 {
            for j in -20..=20 {
                let [x, z] = b.corner(i as f32 / 40.0 * w, j as f32 / 40.0 * l);
                most = most.max(land.height(x, z) - level);
            }
        }
        most
    }

    #[test]
    fn no_snow_bank_rises_through_a_floor() {
        let land = real();
        for b in &land.buildings.all {
            let over = bank(&land, b, b.floor);
            assert!(over < 0.05, "{over} m over the floor of {b:?}");
        }
    }

    #[test]
    fn lit_houses_are_dug_out() {
        let land = real();
        assert_eq!(land.buildings.dug.len(), HOUSES.len());
        let night = crate::night::Night::new(&land, 1, 720.0);
        for home in &night.homes {
            let b = &land.buildings.all[home.house];
            let room = home.window.at[1] + crate::scare::PLINTH;
            let over = bank(&land, b, room);
            assert!(over < -0.7, "{over} m over the floor of {b:?}");
            // Nor does any hide the window from in front.
            for out in 0..=5 {
                for along in -2..=2 {
                    let [x, z] = home.window.beside(out as f32, along as f32);
                    assert!(land.height(x, z) < room, "{out} m before {b:?}");
                }
            }
        }
    }

    #[test]
    fn buildings_touch_or_leave_room_for_the_cat() {
        let land = real();
        let all = &land.buildings.all;
        for (i, a) in all.iter().enumerate() {
            let [w, l, ..] = a.kind.size();
            for b in &all[i + 1..] {
                if (a.x - b.x).hypot(a.z - b.z) > 40.0 {
                    continue;
                }
                let (mut gap, mut middle) = (f32::MAX, [0.0; 2]);
                for k in -10..=10 {
                    let t = k as f32 / 20.0;
                    for (right, back) in [(t * w, l / 2.0), (t * w, -l / 2.0), (w / 2.0, t * l), (-w / 2.0, t * l)] {
                        let [x, z] = a.corner(right, back);
                        let (d, [nx, nz]) = b.away(x, z);
                        if d < gap {
                            (gap, middle) = (d, [x - nx * d * 0.5, z - nz * d * 0.5]);
                        }
                    }
                }
                // Or another gable of the same farm fills it.
                let filled = land.buildings.clearance(middle[0], middle[1]) < 0.1;
                assert!(gap < 0.1 || gap > 6.0 || filled, "{gap} m between {a:?} and {b:?}");
            }
        }
    }

    #[test]
    fn villages_hold_their_buildings_and_farms_keep_away() {
        let land = real();
        for b in &land.buildings.all {
            for v in &land.buildings.villages {
                let d = (b.x - v.x).hypot(b.z - v.z);
                assert!(d < v.radius - 10.0 || d > v.radius + 500.0, "{b:?} and {}", v.name);
            }
        }
    }

    #[test]
    fn a_village_is_seen_coming_but_not_from_the_side() {
        let v = Village { name: "V".into(), x: 0.0, z: 0.0, radius: 100.0 };
        let towns = Buildings::new(vec![], vec![v]);
        assert_eq!(towns.village_ahead(0.0, 600.0, [0.0, -1.0]), Some(500.0));
        assert_eq!(towns.village_ahead(0.0, 600.0, [0.0, 1.0]), None);
        assert_eq!(towns.village_ahead(400.0, 600.0, [0.0, -1.0]), None);
        assert_eq!(towns.village_ahead(20.0, 30.0, [0.0, 1.0]), Some(0.0));
    }

    #[test]
    fn nonsense_is_refused_by_line() {
        let land = Terrain::flat(100.0);
        assert_eq!(Buildings::parse("# ok\nturf 1 2 3\ncastle 1 2 3", &land).err(), Some(BadLine(3)));
        assert_eq!(Buildings::parse("turf 1 2", &land).err(), Some(BadLine(1)));
    }
}
