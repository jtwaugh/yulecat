//! What the cat meets between villages: fish racks to jump, cairns to weave through,
//! and a Yule Lad on his sled to run down. One at a time, laid ahead of it as it runs.

use crate::cat::{Cat, SPRINT, State, TROT};
use crate::terrain::Terrain;

/// Metres run between one thing and the next, least and most.
const APART: [f32; 2] = [800.0, 1600.0];
/// How far ahead racks and cairns stand, and the lad sets off. About three and a
/// half seconds at a full sprint.
const AHEAD: f32 = 800.0;
const LAD_AHEAD: f32 = 260.0;
/// Slower than this it is not travelling.
const TRAVELLING: f32 = TROT * 0.6;
/// Nothing stands this close to a listed house.
const HOMES: f32 = 900.0;
/// One panel of rack, and how many there are.
pub const PANEL: f32 = 10.0;
const PANELS: usize = 9;
/// How high the cat's feet must be over the snow to clear one.
const HIGH: f32 = 1.6;
const CAIRNS: usize = 5;
/// Metres from one cairn to the next, and how far off the line they stand.
const WEAVE: [f32; 2] = [260.0, 9.0];
/// Half the cat and half a cairn.
const BUMP: f32 = 4.6;
/// How near is caught: on the ground, and in the air with the claws out.
const CATCH: [f32; 2] = [13.0, 22.0];
/// How far he swings from side to side, in radians.
pub const SWING: f32 = 0.12;
/// Seconds the lad can keep it up.
const CHASE: f32 = 16.0;
/// Seconds what is broken or caught stays to be seen.
const AFTER: f32 = 4.0;

const LADS: [&str; 13] = [
    "Stekkjarstaur", "Giljagaur", "Stúfur", "Þvörusleikir", "Pottaskefill", "Askasleikir", "Hurðaskellir",
    "Skyrgámur", "Bjúgnakrækir", "Gluggagægir", "Gáttaþefur", "Ketkrókur", "Kertasníkir",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Met {
    /// Laid ahead, and not yet reached.
    Racks,
    Cairns,
    Lad(&'static str),
    Cleared,
    Crashed,
    Threaded,
    Toppled,
    Caught(&'static str),
    Escaped(&'static str),
}

impl Met {
    /// Grace won or lost.
    pub fn grace(self) -> i32 {
        match self {
            Met::Cleared => 1,
            Met::Threaded => 2,
            Met::Caught(_) => 4,
            Met::Crashed | Met::Toppled => -2,
            _ => 0,
        }
    }

    /// What it adds to the night's score.
    pub fn points(self) -> u32 {
        match self {
            Met::Cleared => 20,
            Met::Threaded => 40,
            Met::Caught(_) => 80,
            _ => 0,
        }
    }
}

/// A panel or a cairn: where it stands, and seconds since it was knocked down.
#[derive(Clone, Copy, Debug)]
pub struct Piece {
    pub at: [f32; 3],
    pub broken: Option<f32>,
}

#[derive(Clone, Debug)]
pub enum Thing {
    /// Panels side by side, square to `yaw`.
    Racks { pieces: Vec<Piece>, yaw: f32 },
    Cairns { pieces: Vec<Piece>, yaw: f32 },
    Lad { name: &'static str, at: [f32; 3], yaw: f32, speed: f32, time: f32, caught: Option<f32> },
}

pub struct Trail {
    pub thing: Option<Thing>,
    /// Since the page last listened.
    pub met: Vec<Met>,
    /// The thing has been passed, and is only waiting to be out of sight.
    done: bool,
    /// Metres still to run before the next.
    to_go: f32,
    last: Option<[f32; 2]>,
    dice: u32,
    laid: u32,
}

impl Trail {
    pub fn new(seed: u32) -> Self {
        Self { thing: None, met: Vec::new(), done: false, to_go: 500.0, last: None, dice: seed | 1, laid: seed }
    }

    /// Brings the first thing on at once, for a look at it: 0 racks, 1 cairns, 2 a lad.
    pub fn soon(&mut self, kind: u32) {
        self.to_go = 0.0;
        self.laid = kind;
    }

    fn roll(&mut self, lo: f32, hi: f32) -> f32 {
        self.dice ^= self.dice << 13;
        self.dice ^= self.dice >> 17;
        self.dice ^= self.dice << 5;
        lo + (hi - lo) * (self.dice >> 8) as f32 / (1u32 << 24) as f32
    }

    /// Call before the cat's own step. `homes` are the houses to keep clear of.
    pub fn step(&mut self, dt: f32, homes: &[[f32; 2]], cat: &mut Cat, land: &Terrain) {
        let now = [cat.at[0], cat.at[2]];
        let was = self.last.replace(now).unwrap_or(now);
        let gone = far(was, now);
        // Set down somewhere else: nothing was run through on the way.
        if gone > 60.0 {
            self.thing = None;
            return;
        }
        if self.thing.is_none() {
            if cat.speed > TRAVELLING {
                self.to_go -= gone;
            }
            if self.to_go <= 0.0 && cat.speed > TRAVELLING && cat.state == State::Ground {
                // If there is no room for it here, look again a little further on.
                self.to_go = 150.0;
                self.lay(homes, cat, land);
            }
            return;
        }
        let Some(mut thing) = self.thing.take() else { return };
        let keep = self.meet(dt, &mut thing, was, homes, cat, land);
        if keep {
            self.thing = Some(thing);
        } else {
            self.to_go = self.roll(APART[0], APART[1]);
        }
    }

    fn lay(&mut self, homes: &[[f32; 2]], cat: &Cat, land: &Terrain) {
        let [fx, fz] = cat.course();
        let yaw = (-fx).atan2(-fz);
        // Where it will be by then, if it goes on as it is.
        let place = |ahead: f32, right: f32| [cat.at[0] + fx * ahead - fz * right, cat.at[2] + fz * ahead + fx * right];
        let stand = |[x, z]: [f32; 2]| Piece { at: [x, land.height(x, z), z], broken: None };
        let thing = match self.laid % 3 {
            0 => {
                let off = (PANELS - 1) as f32 * 0.5;
                let pieces = (0..PANELS).map(|i| stand(place(AHEAD, (i as f32 - off) * PANEL))).collect();
                Thing::Racks { pieces, yaw }
            }
            1 => {
                let first = self.roll(-1.0, 1.0).signum();
                let pieces = (0..CAIRNS)
                    .map(|i| {
                        let side = if i % 2 == 0 { first } else { -first };
                        let off = side * self.roll(0.0, WEAVE[1]);
                        stand(place(AHEAD + i as f32 * WEAVE[0], off))
                    })
                    .collect();
                Thing::Cairns { pieces, yaw }
            }
            _ => {
                let name = LADS[self.roll(0.0, LADS.len() as f32) as usize % LADS.len()];
                let at = stand(place(LAD_AHEAD, 25.0)).at;
                Thing::Lad { name, at, yaw, speed: cat.speed * 0.8, time: 0.0, caught: None }
            }
        };
        let fits = match &thing {
            Thing::Racks { pieces, .. } | Thing::Cairns { pieces, .. } => {
                pieces.iter().all(|p| open([p.at[0], p.at[2]], homes, land))
            }
            Thing::Lad { at, .. } => open([at[0], at[2]], homes, land) && open(place(AHEAD * 1.5, 0.0), homes, land),
        };
        if fits {
            self.laid = self.laid.wrapping_add(1);
            self.met.push(match thing {
                Thing::Racks { .. } => Met::Racks,
                Thing::Cairns { .. } => Met::Cairns,
                Thing::Lad { name, .. } => Met::Lad(name),
            });
            self.done = false;
            self.thing = Some(thing);
        }
    }

    /// One step of the cat going by. False once there is nothing left to see.
    fn meet(&mut self, dt: f32, thing: &mut Thing, was: [f32; 2], homes: &[[f32; 2]], cat: &mut Cat, land: &Terrain) -> bool {
        let now = [cat.at[0], cat.at[2]];
        let airborne = matches!(cat.state, State::Air { .. });
        match thing {
            Thing::Racks { pieces, yaw } => {
                age(pieces, dt);
                let middle = pieces[pieces.len() / 2].at;
                let [a, b] = [was, now].map(|p| across(p, middle, *yaw));
                if !self.done && a[1] <= 0.0 && b[1] > 0.0 {
                    self.done = true;
                    let right = a[0] + (b[0] - a[0]) * a[1] / (a[1] - b[1]);
                    let i = (right / PANEL + pieces.len() as f32 * 0.5).floor();
                    if i >= 0.0 && (i as usize) < pieces.len() {
                        let piece = &mut pieces[i as usize];
                        if airborne && cat.at[1] - piece.at[1] > HIGH {
                            self.win(Met::Cleared, cat);
                        } else {
                            piece.broken = Some(0.0);
                            self.met.push(Met::Crashed);
                            cat.stumble(0.45, piece.at);
                        }
                    }
                }
                far(now, [middle[0], middle[2]]) < AHEAD * 1.6 && b[1] < 250.0
            }
            Thing::Cairns { pieces, yaw } => {
                age(pieces, dt);
                for i in 0..pieces.len() {
                    let at = pieces[i].at;
                    // Over the top is as good as round the side.
                    let over = airborne && cat.at[1] - at[1] > 3.6;
                    if pieces[i].broken.is_none() && !over && apart([at[0], at[2]], was, now) < BUMP {
                        pieces[i].broken = Some(0.0);
                        self.done = true;
                        self.met.push(Met::Toppled);
                        cat.stumble(0.4, at);
                    }
                }
                let last = pieces[pieces.len() - 1].at;
                let [right, past] = across(now, last, *yaw);
                if !self.done && past > 0.0 {
                    self.done = true;
                    // Going well wide of them is no feat.
                    if right.abs() < 45.0 {
                        self.win(Met::Threaded, cat);
                    }
                }
                far(now, [last[0], last[2]]) < (AHEAD + WEAVE[0] * CAIRNS as f32) * 1.3 && past < 250.0
            }
            Thing::Lad { name, at, yaw, speed, time, caught } => {
                *time += dt;
                if let Some(since) = caught {
                    *since += dt;
                    return *since < AFTER;
                }
                let from = [at[0] - now[0], at[2] - now[1]];
                let gap = from[0].hypot(from[1]);
                // A little slower than whatever is after him, or it would be no game.
                // He tires, too.
                let share = 0.86 - 0.015 * *time;
                let pace = (cat.speed * share).clamp(14.0, SPRINT * share);
                *speed += (pace - *speed) * (dt * 1.5).min(1.0);
                // On a sled he cannot dart aside, and with the cat on him he just holds on.
                let away = turn((-from[0]).atan2(-from[1]) - *yaw);
                if away.abs() < 1.0 && gap > 120.0 {
                    *yaw += away.clamp(-0.12, 0.12) * dt;
                }
                let mut course = *yaw + SWING * (*time * 0.9).sin();
                let on = |yaw: f32, by: f32| [at[0] - yaw.sin() * by, at[2] - yaw.cos() * by];
                // Round the sea and the houses, whichever way is open.
                let look = speed.max(30.0) * 1.5;
                if !open(on(course, look), homes, land) {
                    let way = [0.4, -0.4, 0.8, -0.8, 1.2, -1.2].into_iter().find(|by| open(on(course + by, look), homes, land));
                    match way {
                        Some(by) => {
                            *yaw += by * (dt * 3.0).min(1.0);
                            course += by * (dt * 3.0).min(1.0);
                        }
                        None => {
                            self.met.push(Met::Escaped(name));
                            return false;
                        }
                    }
                }
                let before = [at[0], at[2]];
                let [x, z] = on(course, *speed * dt);
                *at = [x, land.height(x, z), z];
                cat.kicks.push(crate::cat::Kick { at: *at, velocity: [0.0, 3.0, 0.0], amount: (*speed * dt * 0.12).min(0.6) });
                // Both of them moved: the cat's way, as he sees it.
                let seen = [was[0] + x - before[0], was[1] + z - before[1]];
                if apart([x, z], seen, now) < CATCH[usize::from(airborne)] {
                    *caught = Some(0.0);
                    let name = *name;
                    self.win(Met::Caught(name), cat);
                } else if *time > CHASE || gap > 700.0 {
                    self.met.push(Met::Escaped(name));
                    return false;
                }
                true
            }
        }
    }

    fn win(&mut self, met: Met, cat: &mut Cat) {
        self.met.push(met);
        cat.wind = 1.0;
    }
}

fn age(pieces: &mut [Piece], dt: f32) {
    for since in pieces.iter_mut().filter_map(|p| p.broken.as_mut()) {
        *since += dt;
    }
}

fn far(a: [f32; 2], b: [f32; 2]) -> f32 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

/// The short way round, -π to π.
fn turn(by: f32) -> f32 {
    (by + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI
}

/// Metres right of `from` and beyond it, for something facing `yaw`.
fn across(p: [f32; 2], from: [f32; 3], yaw: f32) -> [f32; 2] {
    let (sin, cos) = yaw.sin_cos();
    let (dx, dz) = (p[0] - from[0], p[1] - from[2]);
    [dx * cos - dz * sin, -dx * sin - dz * cos]
}

/// How near the way from `a` to `b` goes to `p`.
fn apart(p: [f32; 2], a: [f32; 2], b: [f32; 2]) -> f32 {
    let (dx, dz) = (b[0] - a[0], b[1] - a[1]);
    let t = (((p[0] - a[0]) * dx + (p[1] - a[1]) * dz) / (dx * dx + dz * dz).max(1e-6)).clamp(0.0, 1.0);
    far(p, [a[0] + dx * t, a[1] + dz * t])
}

/// Dry snow, well away from anybody's house.
fn open([x, z]: [f32; 2], homes: &[[f32; 2]], land: &Terrain) -> bool {
    !land.is_sea(x, z) && land.buildings.nearest(x, z).is_none() && homes.iter().all(|h| far(*h, [x, z]) > HOMES)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cat::Drive;
    use crate::prints::Prints;

    const DT: f32 = 1.0 / 60.0;
    const RUN: Drive = Drive { forward: 1.0, turn: 0.0, creep: false, sprint: true, pounce: false };

    /// Runs over flat snow until the first thing of `kind` is done with, steered by `play`.
    fn meet(kind: u32, seconds: f32, mut play: impl FnMut(&Cat, &Thing) -> Drive) -> (Vec<Met>, Cat) {
        let land = Terrain::flat(50.0);
        let mut cat = Cat::new(&land, 0.0, 0.0, 0.0);
        let mut trail = Trail::new(7);
        trail.laid = kind;
        let mut prints = Prints::default();
        for i in 0..(seconds / DT) as usize {
            let drive = trail.thing.as_ref().map_or(RUN, |thing| play(&cat, thing));
            trail.step(DT, &[], &mut cat, &land);
            cat.step(DT, i as f64 * f64::from(DT), drive, &land, &mut prints);
            if trail.met.len() > 1 {
                break;
            }
        }
        (trail.met, cat)
    }

    #[test]
    fn racks_are_jumped_or_run_into() {
        let (met, cat) = meet(0, 20.0, |_, _| RUN);
        assert_eq!(met, [Met::Racks, Met::Crashed]);
        assert!(cat.speed < SPRINT * 0.6, "{}", cat.speed);
        let (met, cat) = meet(0, 20.0, |cat, thing| {
            let Thing::Racks { pieces, .. } = thing else { panic!() };
            let gap = far([cat.at[0], cat.at[2]], [pieces[4].at[0], pieces[4].at[2]]);
            Drive { pounce: gap < 130.0, ..RUN }
        });
        assert_eq!(met, [Met::Racks, Met::Cleared]);
        assert!(cat.wind > 0.9);
    }

    #[test]
    fn a_lad_is_caught_by_running_after_him() {
        let (met, _) = meet(2, 40.0, |cat, thing| {
            let Thing::Lad { at, .. } = thing else { panic!() };
            let [right, ahead] = across([at[0], at[2]], cat.at, cat.yaw);
            Drive { turn: (right / ahead.max(20.0) * 6.0).clamp(-1.0, 1.0), ..RUN }
        });
        assert!(matches!(met[..], [Met::Lad(a), Met::Caught(b)] if a == b), "{met:?}");
    }

    #[test]
    fn a_lad_left_alone_gets_away() {
        let (met, _) = meet(2, 60.0, |_, _| Drive::default());
        assert!(matches!(met[..], [Met::Lad(_), Met::Escaped(_)]), "{met:?}");
    }

    #[test]
    fn cairns_can_be_threaded() {
        let (met, _) = meet(1, 30.0, |cat, thing| {
            let Thing::Cairns { pieces, .. } = thing else { panic!() };
            // Aim a little to the side of the next one, whichever is nearer.
            let next = pieces.iter().map(|p| across([p.at[0], p.at[2]], cat.at, cat.yaw)).find(|p| p[1] > 0.0);
            let turn = next.map_or(0.0, |[right, ahead]| {
                let want = if right > 0.0 { right - 9.0 } else { right + 9.0 };
                (want / ahead.max(40.0) * 6.0).clamp(-1.0, 1.0)
            });
            Drive { turn, ..RUN }
        });
        assert_eq!(met, [Met::Cairns, Met::Threaded]);
    }

    #[test]
    fn things_keep_off_the_sea_and_the_villages() {
        let land = Terrain::real();
        let homes: Vec<_> = crate::night::HOUSES.iter().map(|h| h.at).collect();
        let mut prints = Prints::default();
        let mut met = 0;
        for i in 0..8 {
            let mut cat = Cat::new(&land, -8880.0, 4580.0, i as f32 * 0.8);
            let mut trail = Trail::new(i * 31);
            for step in 0..60 * 60 {
                trail.step(DT, &homes, &mut cat, &land);
                cat.step(DT, f64::from(step) * f64::from(DT), RUN, &land, &mut prints);
                let spots: Vec<[f32; 3]> = match &trail.thing {
                    Some(Thing::Racks { pieces, .. } | Thing::Cairns { pieces, .. }) => pieces.iter().map(|p| p.at).collect(),
                    Some(Thing::Lad { at, .. }) => vec![*at],
                    None => vec![],
                };
                assert!(spots.iter().all(|p| !land.is_sea(p[0], p[2]) && land.buildings.nearest(p[0], p[2]).is_none()));
            }
            met += trail.met.len();
        }
        assert!(met > 20, "{met}");
    }
}
