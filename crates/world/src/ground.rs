//! What lies on the ground in a village: the paths trodden into the snow from
//! door to door and down to the water; by the water the boats hauled up for the
//! winter and the racks that fish are dried on; among the houses a well, walled
//! garden plots, stacks of peat and sledges. Out in the country, the wall round
//! each farm's home field.
//!
//! All of it is worked out once from the buildings and the land.

use std::cmp::Reverse;
use std::collections::BinaryHeap;

use glam::{Affine3A, Quat, Vec3, vec3};

use crate::buildings::{Building, Kind, Village};
use crate::stage::{Paint, Prop, Shape};
use crate::terrain::Terrain;

/// Texels along a side of a village's map of paths, and metres in one.
pub const TILE: usize = 768;
pub const TEXEL: f32 = 1.0;
/// The map holds how near each texel is to the middle of a path, out to this far:
/// 255 on it, 0 this many metres away or more.
pub const SPREAD: f32 = 2.4;

/// Side of a square that a path is found across.
const STEP: f32 = 1.5;
/// Things on the ground are drawn out to this far from the cat.
const SEEN: f32 = 320.0;
/// Paths and the shore stay this far from the middle of a village, inside its map.
const REACH: f32 = 376.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Item {
    /// Turned keel up for the winter.
    Boat,
    /// Poles with split fish hung over them.
    Rack,
    /// A stretch of the low wall round a garden plot.
    Garden,
    /// A stretch of the turf wall round a farm's home field.
    Dyke,
    Well,
    /// Cut peat, dried and stacked for the fire.
    Peat,
    Sledge,
}

impl Item {
    /// Half the width and half the length of the ground it takes up.
    pub fn half(self) -> [f32; 2] {
        match self {
            Self::Boat => [1.1, 3.4],
            Self::Rack => [0.9, 2.8],
            Self::Garden => [0.3, 1.3],
            Self::Dyke => [0.55, 1.4],
            Self::Well => [1.3, 1.3],
            Self::Peat => [0.8, 1.5],
            Self::Sledge => [0.6, 1.2],
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Thing {
    pub item: Item,
    pub x: f32,
    pub z: f32,
    /// Its length runs along this heading, measured like the cat's.
    pub yaw: f32,
}

impl Thing {
    /// The shapes it is made of, lying as the ground lies along its length.
    pub fn props(&self, terrain: &Terrain) -> Vec<Prop> {
        let l = self.item.half()[1];
        let (sin, cos) = self.yaw.sin_cos();
        let height = |back: f32| terrain.height(self.x + back * sin, self.z + back * cos);
        let [front, back] = [height(-l), height(l)];
        let on = Affine3A::from_translation(vec3(self.x, (front + back) * 0.5, self.z))
            * Affine3A::from_rotation_y(self.yaw)
            * Affine3A::from_rotation_x(-((back - front) / (2.0 * l)).atan());
        let mut out = Vec::new();
        match self.item {
            Item::Boat => boat(&mut out, on),
            Item::Rack => rack(&mut out, on),
            Item::Garden => wall(&mut out, on, 0.3, 0.65, self.item),
            Item::Dyke => wall(&mut out, on, 0.55, 1.05, self.item),
            Item::Well => well(&mut out, on),
            Item::Peat => peat(&mut out, on),
            Item::Sledge => sledge(&mut out, on),
        }
        out
    }

    /// Whether a point is on it, or within `margin` metres of its sides.
    fn covers(&self, x: f32, z: f32, margin: f32) -> bool {
        let [w, l] = self.item.half();
        let (sin, cos) = self.yaw.sin_cos();
        let (dx, dz) = (x - self.x, z - self.z);
        (dx * cos - dz * sin).abs() < w + margin && (dx * sin + dz * cos).abs() < l + margin
    }
}

fn put(out: &mut Vec<Prop>, on: Affine3A, shape: Shape, at: Vec3, turn: Quat, size: Vec3, colour: [f32; 3], paint: Paint) {
    let at = on * Affine3A::from_scale_rotation_translation(size, turn, at);
    out.push(Prop { shape, at, colour, paint, extra: [0.0; 4], outdoors: true });
}

fn pole(out: &mut Vec<Prop>, on: Affine3A, from: Vec3, to: Vec3, r: f32, colour: [f32; 3]) {
    let along = to - from;
    let turn = Quat::from_rotation_arc(Vec3::Y, along.normalize_or(Vec3::Y));
    let size = vec3(r, along.length() * 0.5, r);
    put(out, on, Shape::Tube, (from + to) * 0.5, turn, size, colour, Paint::Plain);
}

/// A six-oared boat, keel up, its planks showing and old snow caught on it.
fn boat(out: &mut Vec<Prop>, on: Affine3A) {
    let tar = [0.085, 0.06, 0.052];
    let [wide, up, high, long] = [0.95, 0.15, 0.98, 3.2];
    // Its gunwales are down in the snow.
    put(out, on, Shape::Ball, vec3(0.0, up, 0.0), Quat::IDENTITY, vec3(wide, high, long), tar, Paint::Plain);
    // A line along the hull, `round` radians up from one gunwale to the other,
    // standing a little proud of it.
    let mut line = |round: f32, r: f32, proud: f32, colour: [f32; 3]| {
        let (rise, side) = round.sin_cos();
        let at = |i: i32| {
            let (sin, cos) = (i as f32 / 10.0 * std::f32::consts::PI).sin_cos();
            vec3(side * sin * (wide + proud), up + rise * sin * (high + proud), cos * (long + proud))
        };
        for i in 0..10 {
            pole(out, on, at(i), at(i + 1), r, colour);
        }
    };
    let quarter = std::f32::consts::FRAC_PI_2;
    line(quarter, 0.09, 0.08, [0.3, 0.2, 0.11]);
    // Where one plank laps the next.
    for round in [0.45, 0.95] {
        for side in [round, 2.0 * quarter - round] {
            line(side, 0.028, 0.01, [0.24, 0.17, 0.1]);
        }
    }
    // The stems.
    let snow = [0.55, 0.58, 0.63];
    for end in [-1.0, 1.0] {
        pole(out, on, vec3(0.0, 0.0, end * (long + 0.35)), vec3(0.0, up + 0.55, end * (long - 0.15)), 0.09, [0.3, 0.2, 0.11]);
    }
    for (x, z, long) in [(0.2, 1.2, 0.7), (-0.22, -0.9, 1.0)] {
        put(out, on, Shape::Ball, vec3(x, up + high - 0.07, z), Quat::IDENTITY, vec3(0.3, 0.09, long), snow, Paint::Plain);
    }
}

/// Poles leaning together in pairs, rails between them, and split fish hung by
/// the tail in rows.
fn rack(out: &mut Vec<Prop>, on: Affine3A) {
    let wood = [0.24, 0.17, 0.11];
    for z in [-2.6, 0.0, 2.6] {
        for x in [-0.85, 0.85] {
            pole(out, on, vec3(x, -0.4, z), vec3(-x * 0.12, 2.3, z), 0.07, wood);
        }
    }
    for (x, y) in [(0.0, 2.08), (-0.45, 1.2), (0.45, 1.2)] {
        pole(out, on, vec3(x, y, -2.8), vec3(x, y, 2.8), 0.05, wood);
        for i in 0..14 {
            let z = -2.4 + i as f32 * 0.37 + if x < 0.0 { 0.12 } else { 0.0 };
            let long = 0.27 + 0.06 * ((i as f32 + x * 9.0) * 0.618).fract().abs();
            let size = vec3(0.12, long, 0.04);
            put(out, on, Shape::Cone, vec3(x, y - long, z), Quat::IDENTITY, size, [0.62, 0.52, 0.34], Paint::Plain);
        }
    }
}

const SNOW: [f32; 3] = [0.55, 0.58, 0.63];
const TIMBER: [f32; 3] = [0.24, 0.17, 0.11];

fn block(out: &mut Vec<Prop>, on: Affine3A, at: Vec3, half: Vec3, colour: [f32; 3]) {
    put(out, on, Shape::Box, at, Quat::IDENTITY, half, colour, Paint::Plain);
}

fn cap(out: &mut Vec<Prop>, on: Affine3A, at: Vec3, half: Vec3) {
    put(out, on, Shape::Ball, at, Quat::IDENTITY, half, SNOW, Paint::Plain);
}

/// Turf and stone, with snow lying along the top.
fn wall(out: &mut Vec<Prop>, on: Affine3A, wide: f32, high: f32, item: Item) {
    let long = item.half()[1] + 0.12;
    // Down into the snow, so that no gap shows under it on rough ground.
    block(out, on, vec3(0.0, high * 0.5 - 0.3, 0.0), vec3(wide, high * 0.5 + 0.3, long), [0.13, 0.105, 0.075]);
    // A tube laid on its side, so that one stretch runs on into the next.
    let lie = Quat::from_rotation_x(std::f32::consts::FRAC_PI_2);
    put(out, on, Shape::Tube, vec3(0.0, high, 0.0), lie, vec3(wide * 1.1, long, 0.15), SNOW, Paint::Plain);
}

/// A ring of stones, and a windlass over it under a plank lid.
fn well(out: &mut Vec<Prop>, on: Affine3A) {
    for i in 0..10 {
        let turn = i as f32 / 10.0 * std::f32::consts::TAU;
        let (sin, cos) = turn.sin_cos();
        let shade = 0.17 + 0.05 * (i as f32 * 0.618).fract();
        let size = vec3(0.3, 0.45, 0.16);
        put(out, on, Shape::Box, vec3(sin * 0.85, 0.3, cos * 0.85), Quat::from_rotation_y(turn), size, [shade; 3], Paint::Plain);
        put(out, on, Shape::Ball, vec3(sin * 0.85, 0.77, cos * 0.85), Quat::from_rotation_y(turn), vec3(0.3, 0.09, 0.19), SNOW, Paint::Plain);
    }
    for x in [-1.05, 1.05] {
        pole(out, on, vec3(x, -0.3, 0.0), vec3(x, 1.9, 0.0), 0.09, TIMBER);
    }
    pole(out, on, vec3(-1.15, 1.6, 0.0), vec3(1.15, 1.6, 0.0), 0.07, TIMBER);
    pole(out, on, vec3(0.0, 1.6, 0.0), vec3(0.0, 1.05, 0.0), 0.015, [0.4, 0.34, 0.22]);
    put(out, on, Shape::Tube, vec3(0.0, 0.92, 0.0), Quat::IDENTITY, vec3(0.18, 0.16, 0.18), TIMBER, Paint::Plain);
    put(out, on, Shape::Wedge, vec3(0.0, 2.15, 0.0), Quat::IDENTITY, vec3(1.3, 0.28, 0.6), TIMBER, Paint::Planks);
}

/// Peats laid like bricks, narrower at each course.
fn peat(out: &mut Vec<Prop>, on: Affine3A) {
    for course in 0..4 {
        let count = 6 - course;
        for i in 0..count {
            let z = (i as f32 - (count - 1) as f32 * 0.5) * 0.45;
            for x in [-0.3, 0.3] {
                let shade = 0.8 + 0.4 * ((i * 7 + course * 3) as f32 * 0.618 + x).fract().abs();
                let at = vec3(x * (1.0 - course as f32 * 0.15), 0.12 + course as f32 * 0.24, z);
                block(out, on, at, vec3(0.26, 0.11, 0.2), [0.11 * shade, 0.07 * shade, 0.045 * shade]);
            }
        }
    }
    cap(out, on, vec3(0.0, 0.98, 0.0), vec3(0.42, 0.14, 0.75));
}

/// Two runners turned up at the front, and boards across them.
fn sledge(out: &mut Vec<Prop>, on: Affine3A) {
    for x in [-0.45, 0.45] {
        pole(out, on, vec3(x, 0.08, 1.0), vec3(x, 0.08, -0.8), 0.06, TIMBER);
        pole(out, on, vec3(x, 0.08, -0.8), vec3(x, 0.55, -1.2), 0.06, TIMBER);
        for z in [-0.55, 0.65] {
            pole(out, on, vec3(x, 0.08, z), vec3(x, 0.4, z), 0.05, TIMBER);
        }
    }
    for i in 0..6 {
        block(out, on, vec3(0.0, 0.43, -0.6 + i as f32 * 0.27), vec3(0.55, 0.035, 0.11), [0.3, 0.21, 0.13]);
    }
}

/// Everything that has been laid out.
pub struct Laid {
    /// One for each village, in the order of the villages.
    pub villages: Vec<Grounds>,
    /// The walls round the farms in open country.
    pub dykes: Vec<Thing>,
}

pub struct Grounds {
    pub x: f32,
    pub z: f32,
    pub things: Vec<Thing>,
    /// [`TILE`] rows of [`TILE`], from the north-west corner.
    pub trod: Vec<u8>,
}

/// Everything that is near enough to see from here.
pub fn props(laid: &Laid, terrain: &Terrain, x: f32, z: f32) -> Vec<Prop> {
    laid.villages
        .iter()
        .flat_map(|g| &g.things)
        .chain(&laid.dykes)
        .filter(|t| (t.x - x).hypot(t.z - z) < SEEN)
        .flat_map(|t| t.props(terrain))
        .collect()
}

pub fn lay(terrain: &Terrain) -> Laid {
    Laid {
        villages: terrain.buildings.villages.iter().map(|v| village(terrain, v)).collect(),
        dykes: dykes(terrain),
    }
}

/// Where the door is, a step out from the wall. The walls it is in are the same
/// as those painted by `building.wgsl`.
pub fn doorstep(b: &Building) -> [f32; 2] {
    let [w, l, ..] = b.kind.size();
    match b.kind {
        Kind::Cottage => b.corner(w * 0.5 + 1.2, 0.0),
        _ => b.corner(0.0, -l * 0.5 - 1.2),
    }
}

fn village(terrain: &Terrain, v: &Village) -> Grounds {
    let homes: Vec<&Building> = terrain
        .buildings
        .all
        .iter()
        .filter(|b| (b.x - v.x).hypot(b.z - v.z) < v.radius)
        .collect();
    let mut things = shore(terrain, v);
    yards(terrain, v, &homes, &mut things);

    // The church first, if there is one, or else the door nearest the middle: the
    // rest are joined to it one at a time, whichever is the shortest walk.
    let mut ends: Vec<[f32; 2]> = homes.iter().map(|b| doorstep(b)).collect();
    let rank = |i: usize| {
        let off = (ends[i][0] - v.x).hypot(ends[i][1] - v.z);
        if homes[i].kind == Kind::Church { off - 1e4 } else { off }
    };
    let first = (0..ends.len()).min_by(|a, b| rank(*a).total_cmp(&rank(*b)));
    // And down to the water, to the first boat.
    if let Some(boat) = things.iter().find(|t| t.item == Item::Boat) {
        let (sin, cos) = boat.yaw.sin_cos();
        ends.push([boat.x + cos * 2.4, boat.z - sin * 2.4]);
    }
    // And to the well.
    if let Some(well) = things.iter().find(|t| t.item == Item::Well) {
        ends.push([well.x + 2.4, well.z]);
    }

    let mut trod = vec![0u8; TILE * TILE];
    if let Some(first) = first {
        for path in walks(terrain, v, &things, &ends, first) {
            stamp(&mut trod, v, &path);
        }
    }
    Grounds { x: v.x, z: v.z, things, trod }
}

/// The well, the garden plots, the peat and the sledges, wherever there is room
/// between the houses.
fn yards(terrain: &Terrain, v: &Village, homes: &[&Building], things: &mut Vec<Thing>) {
    let doors: Vec<[f32; 2]> = homes.iter().map(|b| doorstep(b)).collect();
    // Room for something this big here, clear of doors and of all else laid out.
    let free = |things: &[Thing], x: f32, z: f32, radius: f32| {
        (x - v.x).hypot(z - v.z) < REACH - 8.0
            && doors.iter().all(|d| (d[0] - x).hypot(d[1] - z) > radius + 1.5)
            && things.iter().all(|t| (t.x - x).hypot(t.z - z) > radius + t.item.half()[1] + 1.0)
    };

    // The well, as near the middle as it will go.
    let well = (0..600).find_map(|i| {
        let (sin, cos) = (i as f32 * 2.4).sin_cos();
        let d = 6.0 + i as f32 * 0.15;
        let thing = Thing { item: Item::Well, x: v.x + cos * d, z: v.z + sin * d, yaw: 0.4 };
        (free(things, thing.x, thing.z, 2.0) && fits(terrain, &thing, 1.0)).then_some(thing)
    });
    things.extend(well);

    // Homes in a scattered order, so that what is put by them is spread about.
    let scattered: Vec<&Building> = (0..homes.len())
        .map(|i| homes[(i * 37 + 11) % homes.len()])
        .filter(|b| b.kind != Kind::Church)
        .collect();

    let mut gardens = 0;
    for b in &scattered {
        let [w, l, ..] = b.kind.size();
        let [wide, long] = [2.8, 3.4];
        let places = [
            (w * 0.5 + wide + 2.8, 0.0),
            (-(w * 0.5 + wide + 2.8), 0.0),
            (0.0, l * 0.5 + long + 2.8),
        ];
        let Some(plot) = places.iter().find_map(|&(right, back)| {
            let [x, z] = b.corner(right, back);
            let plot = plot(x, z, b.yaw, wide, long);
            (free(things, x, z, wide.hypot(long)) && plot.iter().all(|t| fits(terrain, t, 1.0))).then_some(plot)
        }) else {
            continue;
        };
        things.extend(plot);
        gardens += 1;
        if gardens == 8 {
            break;
        }
    }

    for (item, most, skip) in [(Item::Peat, 6, 1), (Item::Sledge, 2, 5)] {
        let mut count = 0;
        for b in scattered.iter().cycle().skip(skip).take(scattered.len()) {
            let [w, l, ..] = b.kind.size();
            let found = [(0.0, l * 0.5 + 4.6), (w * 0.5 + 3.8, l * 0.3), (-(w * 0.5 + 3.8), -l * 0.3)]
                .iter()
                .find_map(|&(right, back)| {
                    let [x, z] = b.corner(right, back);
                    let thing = Thing { item, x, z, yaw: b.yaw + if item == Item::Sledge { 0.5 } else { 0.0 } };
                    (free(things, x, z, item.half()[1]) && fits(terrain, &thing, 1.0)).then_some(thing)
                });
            if let Some(thing) = found {
                things.push(thing);
                count += 1;
                if count == most {
                    break;
                }
            }
        }
    }
}

/// The wall round a plot of garden, with a way in left in one side.
fn plot(x: f32, z: f32, yaw: f32, wide: f32, long: f32) -> Vec<Thing> {
    let (sin, cos) = yaw.sin_cos();
    let at = |right: f32, back: f32, turn: f32| Thing {
        item: Item::Garden,
        x: x + right * cos + back * sin,
        z: z - right * sin + back * cos,
        yaw: yaw + turn,
    };
    let piece = 2.0 * Item::Garden.half()[1];
    let quarter = std::f32::consts::FRAC_PI_2;
    let mut out = Vec::new();
    // The ends, two stretches each, and the sides, of which one has the gap.
    for right in [-wide + piece * 0.5, wide - piece * 0.5] {
        out.push(at(right, -long, quarter));
        out.push(at(right, long, quarter));
    }
    for i in [-1.0, 0.0, 1.0] {
        let back = i * (long - piece * 0.5);
        out.push(at(wide, back, 0.0));
        if i != 0.0 {
            out.push(at(-wide, back, 0.0));
        }
    }
    out
}

/// A turf wall round the home field of every farm in open country, open where
/// the doors face.
fn dykes(terrain: &Terrain) -> Vec<Thing> {
    let buildings = &terrain.buildings;
    let outlying: Vec<&Building> = buildings
        .all
        .iter()
        .filter(|b| buildings.villages.iter().all(|v| (b.x - v.x).hypot(b.z - v.z) > v.radius))
        .collect();
    let mut taken = vec![false; outlying.len()];
    let mut out = Vec::new();
    for i in 0..outlying.len() {
        if taken[i] {
            continue;
        }
        // The buildings of one farm stand close together.
        let farm: Vec<usize> = (i..outlying.len())
            .filter(|&j| !taken[j] && (outlying[j].x - outlying[i].x).hypot(outlying[j].z - outlying[i].z) < 60.0)
            .collect();
        for &j in &farm {
            taken[j] = true;
        }
        let count = farm.len() as f32;
        let x = farm.iter().map(|&j| outlying[j].x).sum::<f32>() / count;
        let z = farm.iter().map(|&j| outlying[j].z).sum::<f32>() / count;
        let Some(gable) = farm.iter().map(|&j| outlying[j]).find(|b| b.kind == Kind::Turf) else {
            continue;
        };
        let door = doorstep(gable);
        let gate = (door[1] - gable.z).atan2(door[0] - gable.x);
        // A rough round, never twice the same.
        let phase = x * 0.013 + z * 0.007;
        let at = |a: f32| {
            let r = 34.0 * (1.0 + 0.1 * (3.0 * a + phase).sin() + 0.07 * (5.0 * a - phase * 2.0).sin());
            [x + a.cos() * r, z + a.sin() * r]
        };
        let stretches = (std::f32::consts::TAU * 34.0 / (2.0 * Item::Dyke.half()[1])) as usize;
        let step = std::f32::consts::TAU / stretches as f32;
        for k in 0..stretches {
            let a = gate + (k as f32 + 0.5) * step;
            // The gate.
            if k == 0 || k == stretches - 1 {
                continue;
            }
            let [from, to] = [at(a - step * 0.5), at(a + step * 0.5)];
            let thing = Thing {
                item: Item::Dyke,
                x: (from[0] + to[0]) * 0.5,
                z: (from[1] + to[1]) * 0.5,
                yaw: (to[0] - from[0]).atan2(to[1] - from[1]),
            };
            if fits(terrain, &thing, 0.8) {
                out.push(thing);
            }
        }
    }
    out
}

/// Boats and racks along the water on the side of a village that has the sea.
fn shore(terrain: &Terrain, v: &Village) -> Vec<Thing> {
    // Where each way out from the middle first meets the sea.
    let mut waters: Vec<(f32, [f32; 2], [f32; 2])> = (0..180)
        .filter_map(|i| {
            let (sin, cos) = (i as f32 * std::f32::consts::TAU / 180.0).sin_cos();
            let at = |d: f32| [v.x + cos * d, v.z + sin * d];
            let mut d = 20.0;
            while d < REACH + 90.0 {
                let [x, z] = at(d);
                if terrain.height(x, z) < 0.3 {
                    return Some((d, at(d), [cos, sin]));
                }
                d += 2.0;
            }
            None
        })
        .collect();
    waters.sort_by(|a, b| a.0.total_cmp(&b.0));

    let mut found: Vec<Thing> = Vec::new();
    for (item, most, above, low, apart) in
        [(Item::Boat, 6, 4.0, 1.2, 5.5), (Item::Rack, 4, 16.0, 2.0, 9.0)]
    {
        let mut count = 0;
        'water: for (_, water, [ox, oz]) in &waters {
            // Back up the beach from the water until there is snow to lie on.
            let mut back = above;
            while back < above + 30.0 {
                let [x, z] = [water[0] - ox * back, water[1] - oz * back];
                // Boats point at the sea; racks stand side on to it.
                let yaw = (-ox).atan2(-oz);
                let thing = Thing { item, x, z, yaw };
                if (x - v.x).hypot(z - v.z) < REACH - 6.0 && fits(terrain, &thing, low) {
                    if found.iter().all(|o| (o.x - x).hypot(o.z - z) > apart) {
                        found.push(thing);
                        count += 1;
                        if count == most {
                            break 'water;
                        }
                    }
                    break;
                }
                back += 1.5;
            }
        }
    }
    found
}

/// Whether there is dry, fairly level ground for it, clear of every wall.
fn fits(terrain: &Terrain, t: &Thing, low: f32) -> bool {
    let [w, l] = t.item.half();
    let (sin, cos) = t.yaw.sin_cos();
    let heights: Vec<f32> = [(-w, -l), (-w, l), (w, -l), (w, l), (0.0, 0.0)]
        .iter()
        .map(|(r, b)| {
            let [x, z] = [t.x + r * cos + b * sin, t.z - r * sin + b * cos];
            if terrain.buildings.clearance(x, z) < 2.5 { f32::NAN } else { terrain.height(x, z) }
        })
        .collect();
    let lowest = heights.iter().copied().fold(f32::MAX, f32::min);
    let highest = heights.iter().copied().fold(f32::MIN, f32::max);
    // A stretch of wall can climb; the rest want fairly level ground.
    let rise = if t.item == Item::Dyke { 2.0 } else { 1.0 };
    heights.iter().all(|h| !h.is_nan()) && lowest > low && highest - lowest < rise
}

/// Walks that join every end to the first, going round walls and all that lies
/// about.
fn walks(terrain: &Terrain, v: &Village, things: &[Thing], ends: &[[f32; 2]], first: usize) -> Vec<Vec<[f32; 2]>> {
    let side = (2.0 * REACH / STEP) as usize;
    let cell = |p: [f32; 2]| {
        let at = |a: f32, c: f32| (((a - c + REACH) / STEP).max(0.0) as usize).min(side - 1);
        at(p[1], v.z) * side + at(p[0], v.x)
    };
    let middle = |i: usize| {
        let at = |n: usize, c: f32| c - REACH + (n as f32 + 0.5) * STEP;
        [at(i % side, v.x), at(i / side, v.z)]
    };
    // What a metre of walking costs in each square: more in some places than
    // others, so that no path runs as if ruled, and never through a wall.
    let mut ground: Vec<f32> = (0..side * side)
        .map(|i| {
            let [x, z] = middle(i);
            let wall = terrain.buildings.clearance(x, z);
            if wall < 0.8 || terrain.height(x, z) < 0.5 {
                f32::INFINITY
            } else {
                let wander = (x * 0.19 + (z * 0.11).sin() * 2.0).sin() * (z * 0.23 - x * 0.07).sin();
                1.0 + 0.3 * wander + if wall < 2.0 { 0.4 } else { 0.0 }
            }
        })
        .collect();
    // Nor through anything lying about. Only the squares near each are looked at.
    for t in things {
        let [w, l] = t.item.half();
        let reach = w.hypot(l) + 0.6;
        let [from, to] = [cell([t.x - reach, t.z - reach]), cell([t.x + reach, t.z + reach])];
        for row in from / side..=to / side {
            for i in row * side + from % side..=row * side + to % side {
                let [x, z] = middle(i);
                if t.covers(x, z, 0.4) {
                    ground[i] = f32::INFINITY;
                }
            }
        }
    }

    let mut walked = vec![cell(ends[first])];
    let mut left: Vec<usize> = (0..ends.len()).filter(|i| *i != first).map(|i| cell(ends[i])).collect();
    let mut paths = Vec::new();
    while !left.is_empty() {
        // Out from everything trodden so far until another door is reached.
        let mut cost = vec![f32::INFINITY; side * side];
        let mut from = vec![usize::MAX; side * side];
        let mut queue = BinaryHeap::new();
        for &i in &walked {
            cost[i] = 0.0;
            queue.push(Reverse((0u32, i)));
        }
        let mut reached = None;
        while let Some(Reverse((c, i))) = queue.pop() {
            if c > (cost[i] * 100.0) as u32 {
                continue;
            }
            if left.contains(&i) {
                reached = Some(i);
                break;
            }
            let (x, z) = ((i % side) as isize, (i / side) as isize);
            for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)] {
                let (nx, nz) = (x + dx, z + dz);
                if nx < 0 || nz < 0 || nx >= side as isize || nz >= side as isize {
                    continue;
                }
                let next = nz as usize * side + nx as usize;
                // A door itself can always be stepped on to.
                let under = if left.contains(&next) { 1.0 } else { ground[next] };
                let length = if dx != 0 && dz != 0 { std::f32::consts::SQRT_2 } else { 1.0 };
                let total = cost[i] + under * length * STEP;
                if total < cost[next] {
                    cost[next] = total;
                    from[next] = i;
                    queue.push(Reverse(((total * 100.0) as u32, next)));
                }
            }
        }
        // Whatever is left cannot be walked to.
        let Some(mut i) = reached else { break };
        left.retain(|d| *d != i);
        let mut path = vec![middle(i)];
        while from[i] != usize::MAX {
            i = from[i];
            walked.push(i);
            path.push(middle(i));
        }
        walked.push(cell(path[0]));
        // Rounded off, but with its ends left where they are.
        for _ in 0..3 {
            let was = path.clone();
            for n in 1..was.len().saturating_sub(1) {
                for a in 0..2 {
                    path[n][a] = (was[n - 1][a] + 2.0 * was[n][a] + was[n + 1][a]) * 0.25;
                }
            }
        }
        paths.push(path);
    }
    paths
}

fn stamp(trod: &mut [u8], v: &Village, path: &[[f32; 2]]) {
    let half = TILE as f32 * TEXEL * 0.5;
    for pair in path.windows(2) {
        let [a, b] = [pair[0], pair[1]];
        let along = [b[0] - a[0], b[1] - a[1]];
        let long = (along[0] * along[0] + along[1] * along[1]).max(1e-6);
        let texel = |p: f32, c: f32| (((p - c + half) / TEXEL).max(0.0) as usize).min(TILE - 1);
        let x = texel(a[0].min(b[0]) - SPREAD, v.x)..=texel(a[0].max(b[0]) + SPREAD, v.x);
        for j in texel(a[1].min(b[1]) - SPREAD, v.z)..=texel(a[1].max(b[1]) + SPREAD, v.z) {
            for i in x.clone() {
                let at = |n: usize, c: f32| c - half + (n as f32 + 0.5) * TEXEL;
                let off = [at(i, v.x) - a[0], at(j, v.z) - a[1]];
                let t = ((off[0] * along[0] + off[1] * along[1]) / long).clamp(0.0, 1.0);
                let away = (off[0] - along[0] * t).hypot(off[1] - along[1] * t);
                let near = ((1.0 - away / SPREAD).clamp(0.0, 1.0) * 255.0) as u8;
                trod[j * TILE + i] = trod[j * TILE + i].max(near);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_village_has_paths_to_its_doors_and_its_things_on_dry_land() {
        let land = Terrain::real();
        let half = TILE as f32 * TEXEL * 0.5;
        let laid = lay(&land);
        for (v, g) in land.buildings.villages.iter().zip(&laid.villages) {
            let mut doors = 0;
            let mut joined = 0;
            for b in &land.buildings.all {
                if (b.x - v.x).hypot(b.z - v.z) < v.radius {
                    let [x, z] = doorstep(b);
                    let at = |p: f32, c: f32| ((p - c + half) / TEXEL) as usize;
                    doors += 1;
                    joined += usize::from(g.trod[at(z, v.z) * TILE + at(x, v.x)] > 90);
                }
            }
            let count = |item| g.things.iter().filter(|t| t.item == item).count();
            let [boats, racks, wells, walls, peats, sledges] =
                [Item::Boat, Item::Rack, Item::Well, Item::Garden, Item::Peat, Item::Sledge].map(count);
            println!(
                "{}: {joined} of {doors} doors, {boats} boats, {racks} racks, {wells} wells, {walls} garden walls, {peats} peat, {sledges} sledges",
                v.name
            );
            assert_eq!(wells, 1, "{}", v.name);
            assert!(walls > 0 && peats > 0, "{}", v.name);
            assert!(joined * 10 >= doors * 9, "{}: {joined} of {doors}", v.name);
            for t in &g.things {
                assert!(land.height(t.x, t.z) > 1.0, "wet: {t:?}");
                assert!(land.buildings.clearance(t.x, t.z) > 2.0, "in a wall: {t:?}");
            }
        }
        println!("{} stretches of farm wall", laid.dykes.len());
        assert!(!laid.dykes.is_empty());
        // The game draws 4096 props at most, the cat's own and a room's among them.
        let most = laid
            .villages
            .iter()
            .flat_map(|g| &g.things)
            .chain(&laid.dykes)
            .step_by(7)
            .map(|t| props(&laid, &land, t.x, t.z).len())
            .max()
            .unwrap();
        println!("at most {most} props at once");
        assert!(most < 3000);
    }
}
