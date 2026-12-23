//! The house, the room and everyone in it, built afresh each frame from a few plain
//! shapes. Like a puppet theatre, it is only ever seen through the window or from
//! the one place in the room where the camera sits.
//!
//! Everything is in the room's axes: x right looking out of the window, y up from
//! the floor, z in from the outer wall.

use std::f32::consts::{PI, TAU};

use glam::{Affine3A, Mat3A, Quat, Vec2, Vec3, Vec3A, vec2, vec3};

use crate::buildings::Kind;
use crate::night::SETTLE;
use crate::scare::{Act, Child, Clothes, Household, PLINTH, Room, SEATS, SILL, View, Voice, WINDOW, payoff};
use crate::trail::{PANEL, SWING, Thing};
use crate::{lerp, smoothstep};

/// Each one fits a cube from -1 to 1.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    Ball,
    Box,
    /// Along y.
    Tube,
    /// Base down.
    Cone,
    /// A roof: the ridge runs along x.
    Wedge,
}

pub const SHAPES: [Shape; 5] = [Shape::Ball, Shape::Box, Shape::Tube, Shape::Cone, Shape::Wedge];

/// How a surface is painted. The numbers are also in `props.wgsl`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Paint {
    Plain = 0,
    /// Grey cloth with sewn-on patches.
    Patched = 1,
    /// Bands along y, the second colour in `extra`.
    Stripes = 2,
    Planks = 3,
    /// Shines by itself.
    Glow = 4,
    /// The cat's: `extra` is where it looks, right and up, the pupil and the lids.
    CatEye = 5,
    Fur = 6,
    /// Wound yarn.
    Wool = 7,
    Snow = 8,
    /// A child's: `extra` is where it looks, right and up, and the size of the pupil.
    Eye = 9,
    Wicker = 10,
}

#[derive(Clone, Copy, Debug)]
pub struct Prop {
    pub shape: Shape,
    pub at: Affine3A,
    pub colour: [f32; 3],
    pub paint: Paint,
    pub extra: [f32; 4],
    /// Lit by the moon and not by the lamp.
    pub outdoors: bool,
}

pub const LAMP: Vec3 = vec3(-1.25, 2.12, 1.9);
/// The middle of the window.
pub const PANE: Vec3 = vec3(0.0, SILL + WINDOW[1] * 0.5, 0.0);
/// Half the width of the room, its depth and its height.
const ROOM: [f32; 3] = [3.1, 5.6, 2.75];

const TAR: [f32; 3] = [0.105, 0.075, 0.066];
const TRIM: [f32; 3] = [0.5, 0.48, 0.44];
const BOARDS: [f32; 3] = [0.4, 0.235, 0.125];
const FLOOR: [f32; 3] = [0.3, 0.17, 0.09];
const OAK: [f32; 3] = [0.23, 0.12, 0.06];
const SKIN: [f32; 3] = [0.86, 0.55, 0.4];
const GREY: [f32; 3] = [0.2, 0.2, 0.215];
const CREAM: [f32; 3] = [0.8, 0.72, 0.56];
const RED: [f32; 3] = [0.78, 0.045, 0.04];
const GOLD: [f32; 3] = [0.95, 0.6, 0.06];
const TEAL: [f32; 3] = [0.03, 0.4, 0.42];
const WHITE: [f32; 3] = [0.85, 0.82, 0.76];
const DARK: [f32; 3] = [0.1, 0.012, 0.012];
const FUR: [f32; 3] = [0.03, 0.028, 0.034];

#[derive(Default)]
struct Stage {
    props: Vec<Prop>,
    outdoors: bool,
}

impl Stage {
    fn add(&mut self, shape: Shape, at: Affine3A, colour: [f32; 3], paint: Paint) -> &mut Prop {
        let outdoors = self.outdoors;
        self.props.push(Prop { shape, at, colour, paint, extra: [0.0; 4], outdoors });
        self.props.last_mut().unwrap()
    }

    fn ball(&mut self, on: Affine3A, at: Vec3, size: Vec3, colour: [f32; 3]) -> &mut Prop {
        let at = on * Affine3A::from_scale_rotation_translation(size, Quat::IDENTITY, at);
        self.add(Shape::Ball, at, colour, Paint::Plain)
    }

    /// From one corner to the opposite one.
    fn block(&mut self, on: Affine3A, from: Vec3, to: Vec3, colour: [f32; 3], paint: Paint) -> &mut Prop {
        let half = ((to - from) * 0.5).abs();
        let at = on * Affine3A::from_scale_rotation_translation(half, Quat::IDENTITY, (from + to) * 0.5);
        self.add(Shape::Box, at, colour, paint)
    }

    /// A tube or a cone between two points.
    fn rod(&mut self, shape: Shape, on: Affine3A, from: Vec3, to: Vec3, r: f32, colour: [f32; 3]) -> &mut Prop {
        let along = to - from;
        let turn = Quat::from_rotation_arc(Vec3::Y, along.normalize_or(Vec3::Y));
        let size = vec3(r, (along.length() * 0.5).max(1e-3), r);
        let at = on * Affine3A::from_scale_rotation_translation(size, turn, (from + to) * 0.5);
        self.add(shape, at, colour, Paint::Plain)
    }

    /// A round-ended arm or leg that bends at `elbow`.
    fn limb(&mut self, on: Affine3A, [from, elbow, to]: [Vec3; 3], r: f32, colour: [f32; 3], paint: Paint) {
        self.rod(Shape::Tube, on, from, elbow, r, colour).paint = paint;
        self.rod(Shape::Tube, on, elbow, to, r, colour).paint = paint;
        self.ball(on, elbow, Vec3::splat(r), colour).paint = paint;
        self.ball(on, from, Vec3::splat(r), colour).paint = paint;
    }

    fn sock(&mut self, on: Affine3A, size: f32) {
        let on = on * Affine3A::from_scale(Vec3::splat(size));
        for (from, to, r) in [
            (vec3(0.0, 0.0, 0.0), vec3(0.0, -0.36, 0.0), 0.1),
            (vec3(0.0, -0.36, 0.0), vec3(0.2, -0.42, 0.0), 0.095),
        ] {
            let leg = self.rod(Shape::Tube, on, from, to, r, RED);
            leg.paint = Paint::Stripes;
            leg.extra = [WHITE[0], WHITE[1], WHITE[2], 14.0];
        }
        self.ball(on, vec3(0.0, -0.37, 0.0), Vec3::splat(0.1), WHITE);
        self.ball(on, vec3(0.21, -0.42, 0.0), Vec3::splat(0.095), WHITE);
        self.rod(Shape::Tube, on, vec3(0.0, -0.05, 0.0), vec3(0.0, 0.03, 0.0), 0.115, WHITE);
    }
}

/// Everything to draw for the house now. `near` also fills the room.
pub fn build(home: &Household, now: f64, near: bool) -> Vec<Prop> {
    let now = (now % 3600.0) as f32;
    let mut stage = Stage { outdoors: true, ..Stage::default() };
    house(&mut stage, home.room, near);
    stage.outdoors = false;
    room(&mut stage, home, now, near);
    if near {
        for (i, child) in home.children.iter().enumerate() {
            person(&mut stage, home, i, child, now);
        }
        grown_up(&mut stage, home);
    }
    if home.inside() {
        stage.outdoors = true;
        cat_at_the_glass(&mut stage, home, now);
    }
    // No house here stands quite straight.
    let lean = Affine3A::from_mat3(glam::Mat3::from_cols(Vec3::X, vec3(0.035, 1.0, 0.02), Vec3::Z));
    for prop in &mut stage.props {
        prop.at = lean * prop.at;
    }
    stage.props
}

/// A far window as the cat sees it: a point of orange above the house, and twice
/// as large in the village it is on its way to.
pub fn beacon(window: Vec3, away: f32, show: f32, goal: bool) -> Prop {
    let mut stage = Stage { outdoors: true, ..Stage::default() };
    // Grows with distance, so that it stays a few pixels across.
    let size = (away * if goal { 0.0075 } else { 0.0038 } * show).max(0.05);
    let at = window + Vec3::Y * (3.0 + size);
    stage.ball(Affine3A::IDENTITY, at, Vec3::splat(size), [2.6, 0.62, 0.05]).paint = Paint::Glow;
    stage.props[0]
}

/// The gold mark over a window that a roar has reached, bobbing, and shrinking
/// away as `show` falls from 1 to 0.
pub fn mark(window: Vec3, away: f32, show: f32, now: f64) -> Prop {
    let mut stage = Stage { outdoors: true, ..Stage::default() };
    let size = (away * 0.008).max(0.8) * (show * 3.0).min(1.0);
    let bob = (now * 5.0).sin() as f32 * 0.2;
    let at = window + Vec3::Y * (7.0 + size + bob);
    stage.ball(Affine3A::IDENTITY, at, vec3(size * 0.6, size, size * 0.6), [3.0, 1.9, 0.2]).paint = Paint::Glow;
    stage.props[0]
}

/// A milk pail on the snow at `at`, rocking for a while after a knock `since`
/// seconds ago. It stands in the world, not in a house's own coordinates.
pub fn pail(at: [f32; 3], since: f32) -> Vec<Prop> {
    let mut stage = Stage { outdoors: true, ..Stage::default() };
    let rock = if since < SETTLE { (since * 13.0).sin() * 0.45 * (-since * 0.8).exp() } else { 0.0 };
    let on = Affine3A::from_translation(Vec3::from(at)) * Affine3A::from_rotation_z(rock);
    let [tin, rim] = [[0.30, 0.33, 0.36], [0.55, 0.57, 0.60]];
    stage.rod(Shape::Tube, on, Vec3::ZERO, vec3(0.0, 0.72, 0.0), 0.30, tin);
    for high in [0.08, 0.70] {
        stage.rod(Shape::Tube, on, vec3(0.0, high - 0.04, 0.0), vec3(0.0, high + 0.04, 0.0), 0.33, rim);
    }
    // The milk, and the handle standing up over it.
    stage.ball(on, vec3(0.0, 0.73, 0.0), vec3(0.27, 0.04, 0.27), [0.80, 0.80, 0.76]);
    for side in [-1.0, 1.0] {
        stage.rod(Shape::Tube, on, vec3(side * 0.30, 0.70, 0.0), vec3(side * 0.14, 1.05, 0.0), 0.025, rim);
    }
    stage.rod(Shape::Tube, on, vec3(-0.14, 1.05, 0.0), vec3(0.14, 1.05, 0.0), 0.035, rim);
    stage.props
}

/// What stands or slides ahead of the cat between villages. A lantern on each, so
/// that it shows from far enough off to do something about it.
pub fn trail(thing: &Thing, eye: Vec3, now: f64) -> Vec<Prop> {
    let mut stage = Stage { outdoors: true, ..Stage::default() };
    let now = (now % 3600.0) as f32;
    let lantern = |stage: &mut Stage, on: Affine3A, at: Vec3| {
        let away = on.transform_point3(at).distance(eye);
        stage.ball(on, at, Vec3::splat((away * 0.0035).max(0.28)), [2.6, 0.75, 0.08]).paint = Paint::Glow;
    };
    let drift = |[x, y, z]: [f32; 3], yaw: f32| Affine3A::from_rotation_translation(Quat::from_rotation_y(yaw), vec3(x, y, z));
    match thing {
        Thing::Racks { pieces, yaw } => {
            for (i, piece) in pieces.iter().enumerate() {
                // Knocked flat, away from the cat.
                let fall = piece.broken.map_or(0.0, |t| (t * 5.0).min(1.0));
                let on = drift(piece.at, *yaw) * Affine3A::from_rotation_x(-1.45 * fall * fall);
                let half = PANEL * 0.5;
                for side in [-1.0, 1.0] {
                    let top = vec3(side * (half - 0.4), 3.3, 0.0);
                    for back in [-0.9, 0.9] {
                        stage.rod(Shape::Tube, on, vec3(top.x, -0.6, back), top, 0.13, OAK);
                    }
                }
                stage.rod(Shape::Tube, on, vec3(-half, 3.1, 0.0), vec3(half, 3.1, 0.0), 0.11, OAK);
                for k in 0..5 {
                    let x = (k as f32 - 2.0) * 1.7;
                    let sway = (now * 1.7 + x + i as f32).sin() * 0.12;
                    stage.rod(Shape::Cone, on, vec3(x + sway, 1.3, 0.0), vec3(x, 3.0, 0.0), 0.3, CREAM);
                }
                if i % 2 == 0 {
                    lantern(&mut stage, on, vec3(0.0, 3.7, 0.0));
                }
            }
        }
        Thing::Cairns { pieces, yaw } => {
            for piece in pieces {
                let on = drift(piece.at, *yaw);
                let since = piece.broken.unwrap_or(0.0);
                for k in 0..5 {
                    let k = k as f32;
                    // The stones go on over one another the way the cat was going.
                    let fly = since.min(1.0) * vec3((k * 2.4).sin() * 5.0, 0.0, -4.0 - k * 2.5);
                    let lift = if since > 0.0 { (since * 6.0 - since * since * 9.0).max(-1.15 * k) } else { 0.0 };
                    let at = vec3((k * 1.9).sin() * 0.25, 0.6 + k * 1.15, 0.0) + fly + Vec3::Y * lift;
                    let r = 2.3 - k * 0.38;
                    stage.ball(on, at, vec3(r, 0.75, r * 0.9), [0.10, 0.11, 0.14]);
                    stage.ball(on, at + Vec3::Y * 0.38, vec3(r * 0.8, 0.45, r * 0.72), WHITE).paint = Paint::Snow;
                }
                if since == 0.0 {
                    lantern(&mut stage, on, vec3(0.0, 6.5, 0.0));
                }
            }
        }
        Thing::Lad { at, yaw, time, caught, .. } => {
            let t = caught.unwrap_or(0.0);
            let on = drift(*at, *yaw + SWING * (time * 0.9).sin()) * Affine3A::from_scale(Vec3::splat(1.7));
            // The sled stops where it was; he goes up, over, and head first into a drift.
            let sled = on * Affine3A::from_rotation_z((t * 6.0).min(2.6));
            for side in [-0.5, 0.5] {
                stage.rod(Shape::Tube, sled, vec3(side, 0.12, 1.2), vec3(side, 0.12, -1.3), 0.07, OAK);
                stage.rod(Shape::Tube, sled, vec3(side, 0.12, -1.3), vec3(side, 0.55, -1.7), 0.07, OAK);
            }
            stage.block(sled, vec3(-0.65, 0.3, -1.2), vec3(0.65, 0.42, 1.2), BOARDS, Paint::Planks);
            stage.ball(sled, vec3(0.0, 0.95, 0.75), vec3(0.6, 0.65, 0.55), CREAM).paint = Paint::Patched;
            let up = (7.0 * t - 7.0 * t * t).max(if t > 0.0 { -0.5 } else { 0.0 });
            let over = (t * 3.0 * PI).min(3.0 * PI);
            let kick = (now * 14.0).sin() * if t > 0.0 { 0.35 } else { 0.05 };
            let lad = on
                * Affine3A::from_translation(vec3(0.0, 1.0 + up, -0.3 - 4.0 * t.min(1.0)))
                * Affine3A::from_rotation_x(-over);
            stage.ball(lad, Vec3::ZERO, vec3(0.42, 0.6, 0.4), RED);
            stage.ball(lad, vec3(0.0, 0.78, 0.0), Vec3::splat(0.3), SKIN);
            stage.ball(lad, vec3(0.0, 0.62, -0.18), vec3(0.24, 0.3, 0.18), WHITE);
            stage.rod(Shape::Cone, lad, vec3(0.0, 0.92, 0.0), vec3(0.0, 1.7, 0.18), 0.32, RED);
            stage.ball(lad, vec3(0.0, 1.7, 0.18), Vec3::splat(0.1), WHITE);
            for side in [-1.0, 1.0] {
                let foot = vec3(side * 0.3, -0.75, -0.55 + side * kick);
                stage.limb(lad, [vec3(side * 0.2, -0.4, 0.0), vec3(side * 0.28, -0.45, -0.4), foot], 0.13, GREY, Paint::Plain);
                let hand = vec3(side * 0.7, 0.35 + kick * side, -0.35);
                stage.limb(lad, [vec3(side * 0.36, 0.3, 0.0), vec3(side * 0.6, 0.15, -0.1), hand], 0.11, RED, Paint::Plain);
            }
            if t == 0.0 {
                lantern(&mut stage, on, vec3(0.0, 3.1, 0.2));
            }
        }
    }
    stage.props
}

/// The paint of one set: the outside walls, the room's boards and its floor.
fn paints(room: Room) -> [[f32; 3]; 3] {
    match room {
        Room::Parlour => [TAR, BOARDS, FLOOR],
        Room::Badstofa => [[0.085, 0.08, 0.04], [0.31, 0.22, 0.14], [0.17, 0.11, 0.07]],
        Room::Hut => [[0.13, 0.125, 0.12], [0.25, 0.23, 0.2], [0.2, 0.15, 0.1]],
        Room::Kitchen => [[0.2, 0.04, 0.03], [0.14, 0.25, 0.24], [0.27, 0.13, 0.07]],
    }
}

/// What stands against the front wall outside, well clear of the window.
fn yard(stage: &mut Stage, room: Room) {
    let on = Affine3A::IDENTITY;
    let low = -PLINTH;
    let wood = [0.19, 0.14, 0.1];
    let turf = [0.085, 0.08, 0.04];
    let snow = [0.8, 0.86, 1.0];
    match room {
        Room::Parlour => {
            // Barrels by the door, as a merchant has.
            for x in [-5.0, -4.2] {
                stage.rod(Shape::Tube, on, vec3(x, low, -0.45), vec3(x, low + 0.95, -0.45), 0.36, OAK).paint =
                    Paint::Planks;
                stage.ball(on, vec3(x, low + 0.95, -0.45), vec3(0.34, 0.08, 0.34), snow).paint = Paint::Snow;
            }
        }
        Room::Badstofa => {
            // Thick turf banked against the foot of the wall, and snow on it.
            for x in [-4.9, -3.5, 2.9, 5.2] {
                stage.ball(on, vec3(x, low, 0.0), vec3(0.95, 1.25, 0.55), turf);
                stage.ball(on, vec3(x, low + 1.15, -0.1), vec3(0.6, 0.16, 0.4), snow).paint = Paint::Snow;
            }
        }
        Room::Hut => {
            // A drying rack with the last of the cod.
            for x in [-5.4, -3.2] {
                stage.rod(Shape::Tube, on, vec3(x, low, -0.75), vec3(x, 1.5, -0.75), 0.05, wood);
            }
            stage.rod(Shape::Tube, on, vec3(-5.55, 1.45, -0.75), vec3(-3.05, 1.45, -0.75), 0.045, wood);
            for i in 0..7 {
                let x = -5.15 + 0.31 * i as f32;
                stage.ball(on, vec3(x, 1.1, -0.75), vec3(0.07, 0.33, 0.035), [0.45, 0.4, 0.3]);
            }
        }
        Room::Kitchen => {
            // Split logs under a board.
            for row in 0..3 {
                for i in 0..6 - row {
                    let x = -5.3 + 0.3 * i as f32 + 0.15 * row as f32;
                    let y = low + 0.15 + 0.24 * row as f32;
                    stage.rod(Shape::Tube, on, vec3(x, y, -0.55), vec3(x, y, -0.05), 0.14, wood);
                }
            }
            stage.block(on, vec3(-5.5, low + 0.82, -0.66), vec3(-3.55, low + 0.9, 0.0), snow, Paint::Snow);
        }
    }
}

/// Height of the eaves and the ridge of a lit house, from the snow: a merchant's
/// two floors, a farm's kitchen wing, or a cottage low under a steep roof.
fn storeys(room: Room) -> [f32; 2] {
    let [_, _, wall, ridge] = Kind::House.size();
    match room {
        Room::Parlour => [wall, ridge],
        Room::Kitchen => [3.8, 8.0],
        Room::Badstofa | Room::Hut => [3.6, 7.2],
    }
}

/// A window with nobody at it, `half` wide and high about `at` on a wall that
/// faces -z of `on`: glass, six panes and a white frame. From far off the glass
/// alone.
fn dark_window(stage: &mut Stage, on: Affine3A, at: Vec2, half: Vec2, near: bool) {
    let (x, y, w, h) = (at.x, at.y, half.x, half.y);
    let glass = [0.012, 0.02, 0.04];
    if !near {
        stage.block(on, vec3(x - w, y - h, -0.05), vec3(x + w, y + h, 0.0), glass, Paint::Plain);
        return;
    }
    stage.block(on, vec3(x - w - 0.09, y - h - 0.09, -0.05), vec3(x + w + 0.09, y + h + 0.09, 0.0), TRIM, Paint::Plain);
    stage.block(on, vec3(x - w, y - h, -0.07), vec3(x + w, y + h, -0.04), glass, Paint::Plain);
    stage.block(on, vec3(x - 0.02, y - h, -0.085), vec3(x + 0.02, y + h, -0.06), TRIM, Paint::Plain);
    for bar in [-h / 3.0, h / 3.0] {
        stage.block(on, vec3(x - w, y + bar - 0.02, -0.085), vec3(x + w, y + bar + 0.02, -0.06), TRIM, Paint::Plain);
    }
}

fn house(stage: &mut Stage, room: Room, near: bool) {
    let on = Affine3A::IDENTITY;
    let [deep, long, ..] = Kind::House.size();
    let [wall, ridge] = storeys(room);
    let (half, top, ridge) = (long * 0.5, wall - PLINTH, ridge - PLINTH);
    let foot = -PLINTH - 1.0;
    let [w, h] = [WINDOW[0] * 0.5, WINDOW[1]];
    let thick = 0.16;
    // The front, round the window, and then the other three sides.
    for (from, to) in [
        (vec3(-half, 0.0, 0.0), vec3(-w, top, thick)),
        (vec3(w, 0.0, 0.0), vec3(half, top, thick)),
        (vec3(-w, 0.0, 0.0), vec3(w, SILL, thick)),
        (vec3(-w, SILL + h, 0.0), vec3(w, top, thick)),
        (vec3(-half, 0.0, deep - thick), vec3(half, top, deep)),
        (vec3(-half, 0.0, thick), vec3(-half + thick, top, deep - thick)),
        (vec3(half - thick, 0.0, thick), vec3(half, top, deep - thick)),
    ] {
        stage.block(on, from, to, paints(room)[0], Paint::Planks);
    }
    yard(stage, room);
    let stone = [0.16, 0.16, 0.18];
    stage.block(on, vec3(-half - 0.08, foot, -0.08), vec3(half + 0.08, -0.02, deep + 0.08), stone, Paint::Plain);
    // Corner posts, and the frame of the window.
    for x in [-half, half] {
        stage.block(on, vec3(x - 0.12, 0.0, -0.06), vec3(x + 0.12, top, 0.1), TRIM, Paint::Plain);
    }
    let (low, high) = (SILL, SILL + h);
    for (from, to) in [
        (vec3(-w - 0.2, high, -0.09), vec3(w + 0.2, high + 0.2, 0.2)),
        // The sill stands proud of the wall inside and out, so that neither its
        // face nor its top lies in the same plane as the wall's.
        (vec3(-w - 0.28, low - 0.14, -0.2), vec3(w + 0.28, low + 0.015, 0.3)),
        (vec3(-w - 0.16, low, -0.07), vec3(-w, high, 0.2)),
        (vec3(w, low, -0.07), vec3(w + 0.16, high, 0.2)),
        // Glazing bars, thin so as not to spoil the view.
        (vec3(-0.022, low, 0.06), vec3(0.022, high, 0.11)),
        (vec3(-w, low + h * 0.62, 0.06), vec3(w, low + h * 0.62 + 0.04, 0.11)),
    ] {
        stage.block(on, from, to, TRIM, Paint::Plain);
    }
    let snow = [0.8, 0.86, 1.0];
    stage.ball(on, vec3(0.0, high + 0.2, -0.04), vec3(w + 0.22, 0.1, 0.12), snow).paint = Paint::Snow;
    stage.ball(on, vec3(-0.55, low, -0.14), vec3(0.62, 0.07, 0.09), snow).paint = Paint::Snow;
    // The other windows of the house, dark: a row under the peeked one's level on
    // each side of it, a row upstairs where there is an upstairs, and the gables.
    let ground: &[f32] = match room {
        Room::Parlour | Room::Kitchen => &[-4.5, -2.95, 2.95],
        Room::Badstofa | Room::Hut => &[-3.6],
    };
    for &x in ground {
        dark_window(stage, on, vec2(x, SILL + 0.65), vec2(0.42, 0.65), near);
    }
    if top > 3.0 {
        for x in [-4.6, -2.3, 0.0, 2.3, 4.6] {
            dark_window(stage, on, vec2(x, 2.95), vec2(0.4, 0.42), near);
        }
    }
    // Gable ends: the walls at either end, facing out, and a light in the loft.
    for side in [-1.0, 1.0] {
        if !near {
            break;
        }
        let turn = Affine3A::from_rotation_translation(
            Quat::from_rotation_y(-side * PI * 0.5),
            vec3(side * half, 0.0, deep * 0.5),
        );
        for z in [-1.9, 1.9] {
            dark_window(stage, turn, vec2(z, SILL + 0.65), vec2(0.42, 0.65), near);
        }
        dark_window(stage, turn, vec2(0.0, top + 0.95), vec2(0.34, 0.4), near);
    }
    // Shutters folded back, and a door along the wall.
    for side in [-1.0, 1.0] {
        let x = side * (w + 0.66);
        stage.block(on, vec3(x - 0.42, low, -0.07), vec3(x + 0.42, high, 0.0), [0.02, 0.1, 0.11], Paint::Planks);
    }
    stage.block(on, vec3(4.1, -0.1, -0.07), vec3(5.15, 2.1, 0.02), [0.02, 0.1, 0.11], Paint::Planks);
    stage.block(on, vec3(3.96, -0.1, -0.05), vec3(5.29, 2.24, 0.01), TRIM, Paint::Plain);
    stage.block(on, vec3(3.9, foot, -0.9), vec3(5.35, -0.12, 0.0), stone, Paint::Plain);
    stage.ball(on, vec3(4.62, -0.12, -0.45), vec3(0.78, 0.09, 0.48), snow).paint = Paint::Snow;

    // The loft, then the roof over it, and the snow on that.
    let middle = deep * 0.5;
    let rise = (ridge - top) * 0.5;
    let loft = Affine3A::from_scale_rotation_translation(
        vec3(half, rise, middle),
        Quat::IDENTITY,
        vec3(0.0, top + rise, middle),
    );
    stage.add(Shape::Wedge, loft, paints(room)[0], Paint::Planks);
    let slope = (ridge - top).atan2(middle);
    let length = (ridge - top).hypot(middle) + 0.55;
    for side in [-1.0, 1.0] {
        let turn = Quat::from_rotation_x(side * slope);
        let down = turn * vec3(0.0, 0.0, side);
        let up = turn * Vec3::Y;
        let centre = vec3(0.0, ridge, middle) + down * length * 0.5;
        let mut slab = |lift: f32, size: Vec3, colour, paint| {
            let at = Affine3A::from_scale_rotation_translation(size, turn, centre + up * lift);
            stage.add(Shape::Box, at, colour, paint);
        };
        let roof = if room == Room::Badstofa { paints(room)[0] } else { OAK };
        slab(0.06, vec3(half + 0.35, 0.07, length * 0.5), roof, Paint::Planks);
        slab(0.26, vec3(half + 0.28, 0.16, length * 0.5 - 0.06), snow, Paint::Snow);
        let eave = centre + down * (length * 0.5 - 0.08) + up * 0.23;
        let lip = stage.rod(Shape::Tube, on, eave - Vec3::X * (half + 0.28), eave + Vec3::X * (half + 0.28), 0.19, snow);
        lip.paint = Paint::Snow;
    }
    let cap = vec3(0.0, ridge + 0.27, middle);
    let cap = stage.rod(Shape::Tube, on, cap - Vec3::X * (half + 0.28), cap + Vec3::X * (half + 0.28), 0.24, snow);
    cap.paint = Paint::Snow;
    let pot = vec3(-3.4, ridge, middle);
    stage.block(on, pot - vec3(0.45, 1.0, 0.45), pot + vec3(0.45, 1.05, 0.45), stone, Paint::Plain);
    stage.ball(on, pot + Vec3::Y * 1.05, vec3(0.5, 0.14, 0.5), snow).paint = Paint::Snow;
}

fn room(stage: &mut Stage, home: &Household, now: f32, near: bool) {
    let on = Affine3A::IDENTITY;
    let [w, deep, high] = ROOM;
    let front = 0.17;
    let (side, sill, top) = (WINDOW[0] * 0.5, SILL, SILL + WINDOW[1]);
    let [_, boards, ground] = paints(home.room);
    for (from, to, colour) in [
        (vec3(-w, 0.0, front), vec3(-side, high, 0.24), boards),
        (vec3(side, 0.0, front), vec3(w, high, 0.24), boards),
        (vec3(-side, 0.0, front), vec3(side, sill, 0.24), boards),
        (vec3(-side, top, front), vec3(side, high, 0.24), boards),
        (vec3(-w - 0.1, 0.0, front), vec3(-w, high, deep), boards),
        (vec3(w, 0.0, front), vec3(w + 0.1, high, deep), boards),
        (vec3(-w, 0.0, deep), vec3(w, high, deep + 0.1), boards),
        (vec3(-w, -0.1, front), vec3(w, 0.0, deep), ground),
        (vec3(-w, high, front), vec3(w, high + 0.1, deep), OAK),
    ] {
        stage.block(on, from, to, colour, Paint::Planks);
    }
    // The oil lamp swings when the cat roars.
    let shake = home.voice.map_or(0.0, |(v, t)| match v {
        Voice::Roar => 0.45 * (-t * 0.9).exp(),
        Voice::Hiss => 0.08 * (-t * 2.0).exp(),
        Voice::Tap | Voice::Meow => 0.0,
    });
    let hook = vec3(LAMP.x, high, LAMP.z);
    let swing = Quat::from_euler(glam::EulerRot::XYZ, shake * (now * 5.3).cos(), 0.0, 0.02 * now.sin() + shake * (now * 5.0).sin());
    let lamp = Affine3A::from_rotation_translation(swing, hook);
    let drop = LAMP.y - high;
    stage.rod(Shape::Tube, lamp, Vec3::ZERO, vec3(0.0, drop + 0.2, 0.0), 0.012, OAK);
    stage.rod(Shape::Cone, lamp, vec3(0.0, drop + 0.1, 0.0), vec3(0.0, drop + 0.3, 0.0), 0.2, [0.35, 0.2, 0.06]);
    stage.rod(Shape::Tube, lamp, vec3(0.0, drop - 0.2, 0.0), vec3(0.0, drop - 0.11, 0.0), 0.12, [0.35, 0.2, 0.06]);
    let shine = (1.0 + 0.1 * (now * 9.1).sin()) * home.lamp.min(1.3);
    let flame = stage.ball(lamp, vec3(0.0, drop, 0.0), vec3(0.085, 0.125, 0.085), [5.0 * shine, 2.1 * shine, 0.5 * shine]);
    flame.paint = Paint::Glow;
    if !near {
        return;
    }
    // A shelf, a rug, the set's own things, and a line over the window for socks.
    stage.block(on, vec3(-2.95, 1.95, 0.24), vec3(-1.55, 2.0, 0.5), OAK, Paint::Planks);
    for (x, r, c) in [(-2.7, 0.1, TEAL), (-2.4, 0.075, CREAM), (-2.1, 0.09, [0.3, 0.1, 0.06])] {
        stage.rod(Shape::Tube, on, vec3(x, 2.0, 0.37), vec3(x, 2.0 + 2.2 * r, 0.37), r, c);
    }
    let cloth = match home.room {
        Room::Parlour => [0.2, 0.05, 0.05],
        Room::Badstofa => [0.24, 0.2, 0.12],
        Room::Hut => [0.1, 0.11, 0.13],
        Room::Kitchen => [0.3, 0.19, 0.05],
    };
    let rug = stage.rod(Shape::Tube, on, vec3(0.0, 0.0, 2.3), vec3(0.0, 0.02, 2.3), 1.0, cloth);
    rug.at = Affine3A::from_scale_rotation_translation(vec3(1.7, 0.012, 1.0), Quat::IDENTITY, vec3(0.0, 0.008, 2.3));
    furniture(stage, home.room, now);
    let line = |x: f32| vec3(x, top + 0.13 - 0.05 * (1.0 - x * x), 0.33);
    for i in 0..6 {
        let x = |i: i32| -1.02 + 2.04 * i as f32 / 6.0;
        stage.rod(Shape::Tube, on, line(x(i)), line(x(i + 1)), 0.008, CREAM);
    }
    // The newest is still in the child's hand until it goes up.
    for i in 0..home.done.len().min(5) {
        let sway = 0.06 * (now * 1.7 + i as f32).sin();
        let fresh = i + 1 == home.done.len().min(5) && home.paid();
        let since = if fresh { home.children[0].time - payoff::SLAP } else { 9.0 };
        let bounce = 0.7 * (-since * 2.5).exp() * (since * 17.0).cos();
        let at = line(-0.72 + 0.36 * i as f32);
        stage.sock(
            Affine3A::from_rotation_translation(Quat::from_rotation_z(sway + bounce), at),
            1.0 + 0.4 * (-since * 6.0).exp(),
        );
    }
}

/// What tells one set from another. It all stands against the window wall, where
/// the children leave it in view: between the left one and the window, under the
/// sill, and over the heads on the right. A scared child stands at x = ±0.98 to
/// hang up a sock, so whatever is low and near there keeps close to the wall.
fn furniture(stage: &mut Stage, room: Room, now: f32) {
    let on = Affine3A::IDENTITY;
    let [w, _, high] = ROOM;
    let iron = [0.03, 0.03, 0.035];
    let brass = [0.6, 0.4, 0.09];
    match room {
        Room::Parlour => {
            // Likenesses of the relations, and a clock with a swinging weight.
            for (x, y) in [(1.38, 2.2), (1.95, 2.28)] {
                stage.block(on, vec3(x - 0.19, y - 0.24, 0.23), vec3(x + 0.19, y + 0.24, 0.27), brass, Paint::Plain);
                stage.block(on, vec3(x - 0.14, y - 0.19, 0.25), vec3(x + 0.14, y + 0.19, 0.29), OAK, Paint::Plain);
                stage.ball(on, vec3(x, y, 0.29), vec3(0.08, 0.11, 0.02), SKIN);
            }
            let x = -1.43;
            stage.block(on, vec3(x - 0.19, 1.12, 0.24), vec3(x + 0.19, 1.92, 0.42), OAK, Paint::Planks);
            stage.ball(on, vec3(x, 1.72, 0.43), vec3(0.13, 0.13, 0.02), WHITE);
            let swing = 0.12 * (now * PI).sin();
            stage.rod(Shape::Tube, on, vec3(x, 1.12, 0.36), vec3(x + swing, 0.62, 0.36), 0.012, brass);
            stage.ball(on, vec3(x + swing, 0.6, 0.36), Vec3::splat(0.07), brass);
        }
        Room::Badstofa => {
            // Rafters, a box bed with a woven cover, and a spinning wheel.
            for z in [0.9, 2.1, 3.3] {
                stage.block(on, vec3(-w, high - 0.17, z - 0.07), vec3(w, high - 0.03, z + 0.07), OAK, Paint::Planks);
            }
            stage.block(on, vec3(-0.6, 0.0, 0.24), vec3(0.6, 0.36, 0.52), OAK, Paint::Planks);
            for x in [-0.6, 0.6] {
                stage.block(on, vec3(x - 0.05, 0.0, 0.24), vec3(x + 0.05, 0.68, 0.54), OAK, Paint::Planks);
            }
            let cover = stage.ball(on, vec3(0.08, 0.39, 0.37), vec3(0.52, 0.13, 0.16), RED);
            cover.paint = Paint::Stripes;
            cover.extra = [CREAM[0], CREAM[1], CREAM[2], 7.0];
            stage.ball(on, vec3(-0.39, 0.5, 0.37), vec3(0.18, 0.11, 0.13), CREAM);
            let hub = vec3(-1.5, 0.72, 0.31);
            for i in 0..8 {
                let (s, c) = (i as f32 * TAU / 8.0).sin_cos();
                let (s1, c1) = ((i + 1) as f32 * TAU / 8.0).sin_cos();
                let rim = hub + vec3(c, s, 0.0) * 0.37;
                stage.rod(Shape::Tube, on, hub, rim, 0.014, OAK);
                stage.rod(Shape::Tube, on, rim, hub + vec3(c1, s1, 0.0) * 0.37, 0.028, OAK);
            }
            for x in [-1.74, -1.26] {
                stage.rod(Shape::Tube, on, vec3(x, 0.0, 0.34), hub + Vec3::Z * 0.08, 0.03, OAK);
            }
        }
        Room::Hut => {
            // A net on the wall, fish strung up to dry, a barrel and an oar.
            let twine = [0.22, 0.17, 0.09];
            for i in 0..6 {
                let t = 0.16 * i as f32;
                stage.rod(Shape::Tube, on, vec3(-1.8, 0.65 + t, 0.27), vec3(-1.08, 0.85 + t, 0.27), 0.008, twine);
                let x = -1.8 + 0.12 * i as f32;
                stage.rod(Shape::Tube, on, vec3(x, 0.65, 0.27), vec3(x + 0.12, 1.85, 0.27), 0.008, twine);
            }
            stage.rod(Shape::Tube, on, vec3(1.08, 2.45, 0.32), vec3(2.3, 2.45, 0.32), 0.015, twine);
            for i in 0..5 {
                let x = 1.18 + 0.25 * i as f32;
                let sway = 0.02 * (now * 1.3 + i as f32).sin();
                stage.ball(on, vec3(x + sway, 2.23, 0.32), vec3(0.055, 0.2, 0.025), [0.45, 0.4, 0.3]);
            }
            stage.rod(Shape::Tube, on, vec3(-0.34, 0.0, 0.54), vec3(-0.34, 0.6, 0.54), 0.26, OAK).paint = Paint::Planks;
            stage.rod(Shape::Tube, on, vec3(0.02, 0.52, 0.3), vec3(0.82, 0.62, 0.3), 0.03, BOARDS);
            stage.ball(on, vec3(0.68, 0.6, 0.3), vec3(0.26, 0.09, 0.03), BOARDS);
        }
        Room::Kitchen => {
            // An iron stove with its door aglow, and pots on hooks.
            stage.block(on, vec3(-1.88, 0.18, 0.24), vec3(-1.26, 0.95, 0.5), iron, Paint::Plain);
            for x in [-1.82, -1.32] {
                stage.rod(Shape::Tube, on, vec3(x, 0.0, 0.45), vec3(x, 0.2, 0.45), 0.04, iron);
            }
            let ember = 1.0 + 0.2 * (now * 11.0).sin() * (now * 7.3).sin();
            stage.block(on, vec3(-1.7, 0.38, 0.48), vec3(-1.36, 0.66, 0.52), [3.0 * ember, 0.8 * ember, 0.1], Paint::Glow);
            stage.rod(Shape::Tube, on, vec3(-1.36, 0.95, 0.34), vec3(-1.36, high, 0.34), 0.08, iron);
            stage.rod(Shape::Tube, on, vec3(-1.68, 0.95, 0.38), vec3(-1.68, 1.22, 0.38), 0.17, brass);
            stage.rod(Shape::Tube, on, vec3(1.08, 2.45, 0.33), vec3(2.3, 2.45, 0.33), 0.02, iron);
            for (x, r) in [(1.28, 0.16), (1.68, 0.12), (2.08, 0.14)] {
                stage.rod(Shape::Tube, on, vec3(x, 2.45, 0.35), vec3(x, 2.45 - r, 0.35), 0.008, iron);
                stage.ball(on, vec3(x, 2.45 - 2.0 * r, 0.36), vec3(r, r, 0.07), iron);
            }
        }
    }
}

/// How one child is held.
struct Pose {
    /// Under the hips, at the floor.
    at: Vec3,
    /// 0 faces into the room, towards the camera.
    turn: f32,
    /// Head over heels.
    tumble: f32,
    /// Taller and thinner than 1, or shorter and fatter.
    stretch: f32,
    head: [f32; 2],
    eyes: [f32; 2],
    wide: f32,
    pupil: f32,
    /// How far open, and how wide.
    mouth: [f32; 2],
    /// -1 worried, 1 cross.
    brow: f32,
    hands: [Vec3; 2],
    feet: [Vec3; 2],
    hair: f32,
}

const HIPS: f32 = 0.5;

fn sitting() -> [Vec3; 2] {
    [vec3(-0.16, 0.12, 0.42), vec3(0.16, 0.12, 0.42)]
}

fn standing() -> [Vec3; 2] {
    [vec3(-0.13, 0.07, 0.06), vec3(0.13, 0.07, 0.06)]
}

/// Where the untouched basket is, for a child in this seat.
fn basket(seat: usize) -> Vec3 {
    let [x, z] = SEATS[seat];
    vec3(x * 0.7, 0.0, z + 0.7)
}

/// Where in the payoff the child is at the window with the sock.
fn by_window(seat: usize) -> Vec3 {
    vec3(SEATS[seat][0].signum() * 0.98, 0.0, 0.62)
}

fn pose(home: &Household, child: &Child, now: f32) -> Pose {
    let [x, z] = SEATS[child.seat];
    let seat = vec3(x, 0.0, z);
    let t = child.time;
    let side = x.signum();
    let seed = child.seat as f32 * 1.7;
    let dodger = child.clothes == Clothes::Patched;
    // Turned a little in towards the middle of the room.
    let mut pose = Pose {
        at: seat,
        turn: -side * 0.3,
        tumble: 0.0,
        stretch: 1.0 + 0.012 * (now * 2.3 + seed).sin(),
        head: [0.0, 0.0],
        eyes: [0.0, -0.3],
        wide: 1.0,
        pupil: 0.45,
        mouth: [0.12, 0.8],
        brow: 0.0,
        hands: [vec3(-0.17, 0.66, 0.34), vec3(0.17, 0.66, 0.34)],
        feet: sitting(),
        hair: 0.0,
    };
    // Turning to the window, a child still shows the room most of its face.
    let to_window = -side * 1.15;
    match child.act {
        Act::Busy if dodger => {
            // Idle: swinging a leg, twiddling thumbs, whistling at the ceiling.
            let bored = (now * 0.5 + seed).sin();
            pose.head = [0.4 * bored, 0.16 + 0.1 * (now * 0.9).sin()];
            pose.eyes = [0.6 * bored, 0.55];
            pose.mouth = [0.3, 0.32];
            let spin = now * 5.0;
            pose.hands[0] += vec3(0.1, 0.05 * spin.sin(), 0.05 * spin.cos());
            pose.hands[1] -= vec3(0.1, 0.05 * spin.sin(), 0.05 * spin.cos());
            pose.feet[1].z += 0.16 * (now * 3.4).sin();
            pose.feet[1].y += 0.06 + 0.05 * (now * 3.4).cos();
        }
        Act::Busy => {
            // Pleased with the new thing.
            let pat = (now * 2.2 + seed).sin();
            pose.head = [0.18 * (now * 0.8 + seed).sin(), -0.12];
            pose.mouth = [0.1, 1.25];
            match child.clothes {
                Clothes::Mittens => {
                    pose.hands = [vec3(-0.2, 0.95 + 0.05 * pat, 0.42), vec3(0.2, 0.95 - 0.05 * pat, 0.42)];
                    pose.eyes = [0.35 * pat, -0.35];
                }
                Clothes::Scarf => {
                    pose.hands[1] = vec3(0.14, 0.86 + 0.09 * pat, 0.36);
                    pose.eyes = [0.2, -0.6];
                }
                _ => {
                    pose.hands[1] = vec3(0.33, 1.45 + 0.04 * pat, 0.08);
                    pose.eyes = [0.2, 0.5];
                }
            }
        }
        Act::Look => {
            let turned = smoothstep(0.0, 0.22, t);
            let dawning = smoothstep(0.25, 1.3, t);
            pose.head = [(to_window - pose.turn) * turned, 0.12 * turned];
            pose.eyes = [-side * 0.75 * turned, 0.12 * turned];
            pose.wide = 1.0 + 0.55 * dawning;
            pose.pupil = lerp(0.45, 0.24, dawning);
            pose.stretch += 0.07 * dawning;
            if dodger {
                // It knows. A look at the basket, a gulp, and a foot in front of it.
                let guilty = smoothstep(0.75, 0.85, t) * (1.0 - smoothstep(1.1, 1.2, t));
                pose.eyes = [lerp(pose.eyes[0], side * 0.1, guilty), lerp(pose.eyes[1], -0.9, guilty)];
                pose.mouth = [lerp(0.15, 0.4, dawning), 0.6];
                pose.brow = -dawning;
                pose.hands = [vec3(-0.12, 0.92, 0.36), vec3(0.12, 0.92, 0.36)];
                pose.feet[0] += vec3(-side * 0.12, 0.05, 0.14) * dawning;
            } else {
                // Nothing to fear: it holds up the proof.
                pose.brow = -0.4 * dawning;
                pose.mouth = [0.22, 1.2];
                let wave = 0.05 * (t * 11.0).sin();
                match child.clothes {
                    Clothes::Mittens => {
                        pose.hands = [vec3(-0.36, 1.2 + wave, 0.32), vec3(0.36, 1.2 - wave, 0.32)];
                    }
                    Clothes::Scarf => pose.hands[1] = vec3(-side * 0.42, 1.05 + wave, 0.36),
                    _ => pose.hands = [vec3(-0.34, 1.5 + wave, 0.1), vec3(0.34, 1.5 + wave, 0.1)],
                }
            }
        }
        Act::Startle => {
            let up = (PI * (t / 0.35).min(1.0)).sin();
            pose.at.y = 0.2 * up;
            pose.wide = 1.45;
            pose.pupil = 0.28;
            pose.mouth = [0.5, 0.7];
            pose.brow = -1.0;
            pose.eyes = [(t * 16.0).sin(), 0.1];
            pose.hands = [vec3(-0.4, 0.85 + 0.2 * up, 0.25), vec3(0.4, 0.85 + 0.2 * up, 0.25)];
            pose.hair = up;
        }
        Act::Hide => {
            pose.stretch = lerp(1.0, 0.72, smoothstep(0.0, 0.25, t));
            pose.wide = 1.3;
            pose.pupil = 0.3;
        }
        Act::Cry => {
            let sob = (t * 9.0).sin() * (1.0 - smoothstep(4.0, 5.0, t));
            let start = smoothstep(0.0, 0.25, t);
            pose.head = [0.1 * (t * 2.0).sin(), 0.38 * start];
            pose.mouth = [0.95 + 0.15 * sob, 1.25];
            pose.wide = 0.5;
            pose.brow = -1.0;
            pose.stretch = 1.0 + 0.03 * sob;
            pose.hands = [vec3(-0.42, 0.75 + 0.06 * sob, 0.2), vec3(0.42, 0.75 - 0.06 * sob, 0.2)];
            if child.clothes == Clothes::Mittens {
                pose.hands = [vec3(-0.4, 1.2 + 0.05 * sob, 0.25), vec3(0.4, 1.2 - 0.05 * sob, 0.25)];
            }
        }
        Act::Payoff => scared(&mut pose, home, child, now),
    }
    pose
}

/// The payoff, beat by beat. See [`payoff`].
fn scared(pose: &mut Pose, home: &Household, child: &Child, now: f32) {
    use payoff::*;
    let t = child.time;
    let seat = pose.at;
    let side = seat.x.signum();
    let heap = basket(child.seat);
    let window = by_window(child.seat);
    let share = |from: f32, to: f32| ((t - from) / (to - from)).clamp(0.0, 1.0);
    pose.wide = 1.8;
    pose.pupil = 0.16;
    pose.brow = -1.0;
    pose.eyes = [0.0, 0.0];
    pose.hair = 1.0;
    if t < STRIKE {
        // It has seen, and cannot look away. The breath goes in and stays there.
        let dread = smoothstep(0.0, STRIKE, t);
        pose.wide = lerp(1.3, 1.9, dread);
        pose.pupil = lerp(0.3, 0.13, dread);
        pose.hair = 0.5 * dread;
        pose.head = [-side * 0.7, 0.12];
        pose.eyes = [-side * 0.75, 0.12 + 0.15 * dread];
        pose.mouth = [lerp(0.25, 0.08, dread), 0.6];
        pose.stretch = 1.0 + 0.1 * dread;
        pose.at.x += 0.006 * dread * (t * 90.0).sin();
        pose.hands = [vec3(-0.12, 0.98, 0.36), vec3(0.12, 0.98, 0.36)];
    } else if child.reaction != 0 && (LAND..KNIT).contains(&t) {
        fright(pose, child, seat, now);
    } else if t < FREEZE {
        // Everything stops, stretched tall.
        pose.stretch = 1.16;
        pose.mouth = [0.1, 0.5];
        pose.head = [-side * 0.7, 0.1];
        pose.eyes = [-side * 0.5, 0.1];
    } else if t < LAND {
        let u = share(FREEZE, LAND);
        let flail = (t * 42.0).sin() * 0.14;
        pose.at.y = 4.0 * 0.8 * u * (1.0 - u);
        pose.stretch = 1.0 + 0.22 * (PI * u).cos().max(-0.5);
        pose.turn = 0.0;
        pose.mouth = [1.35, 1.1];
        pose.hands = [vec3(-0.52, 1.25 + flail, 0.1), vec3(0.52, 1.25 - flail, 0.1)];
        pose.feet = [vec3(-0.36, 0.22 - flail, 0.16), vec3(0.36, 0.22 + flail, 0.16)];
    } else if t < DIVE {
        let u = share(LAND, DIVE);
        pose.at = seat.lerp(heap, u);
        pose.at.y = 4.0 * 0.62 * u * (1.0 - u);
        pose.turn = side * -0.5;
        pose.tumble = PI * smoothstep(0.1, 1.0, u);
        pose.hands = [vec3(-0.12, 1.75, 0.1), vec3(0.12, 1.75, 0.1)];
        pose.feet = [vec3(-0.14, 0.02, -0.05), vec3(0.14, 0.02, -0.05)];
        pose.mouth = [0.9, 0.9];
    } else if t < BURROW {
        // Only the legs show, going like a drum.
        let kick = (t * 34.0).sin();
        pose.at = heap + Vec3::Y * (-0.35 + 0.05 * (t * 21.0).sin());
        pose.tumble = PI + 0.12 * (t * 17.0).sin();
        pose.hands = [vec3(-0.2, 1.3, 0.1), vec3(0.2, 1.3, 0.1)];
        pose.feet = [vec3(-0.17, 0.05, 0.2 * kick), vec3(0.17, 0.05, -0.2 * kick)];
    } else if t < KNIT {
        let up = smoothstep(BURROW, BURROW + 0.2, t);
        let rush = now * 46.0;
        pose.at = heap + vec3(-side * 0.1, lerp(-0.3, -0.27, up), -0.28);
        pose.at.x += 0.012 * (now * 61.0).sin();
        pose.turn = 0.0;
        pose.stretch = 0.96 + 0.05 * (now * 37.0).sin();
        pose.head = [0.05 * (now * 29.0).sin(), -0.1];
        pose.eyes = [0.15 * rush.sin(), -0.45];
        pose.mouth = [0.2, 1.5];
        pose.brow = 0.8;
        pose.hands = [
            vec3(-0.13 + 0.07 * rush.sin(), 0.92 + 0.07 * rush.cos(), 0.42),
            vec3(0.13 + 0.07 * (rush * 1.1).cos(), 0.92 + 0.07 * (rush * 1.1).sin(), 0.42),
        ];
    } else if t < RUN {
        let u = share(KNIT, RUN);
        let stride = (t * 38.0).sin();
        pose.at = (heap - vec3(side * 0.1, 0.0, 0.28)).lerp(window, u);
        pose.at.y = 0.07 * (t * 38.0).cos().abs();
        let way = window - heap;
        pose.turn = way.x.atan2(way.z) * 0.6;
        pose.hands = [vec3(-0.3, 1.3, 0.3), vec3(0.3, 1.3, 0.3)];
        pose.feet = [vec3(-0.12, 0.14, 0.3 * stride), vec3(0.12, 0.14, -0.3 * stride)];
        pose.mouth = [0.6, 1.0];
    } else {
        // Up it goes. Then a hopeful look at the eye, and a nervous grin.
        let calm = smoothstep(SLAP + 0.4, SLAP + 1.2, t);
        let done = if home.inside() { 1.0 } else { 0.0 };
        let reach = smoothstep(RUN, SLAP - 0.05, t) * (1.0 - smoothstep(SLAP + 0.5, SLAP + 0.9, t));
        pose.at = window + Vec3::Y * 0.3 * reach;
        pose.turn = lerp(side * 0.6, -side * 0.1, calm);
        pose.head = [-side * 0.55 * calm * done, 0.3 * reach];
        pose.eyes = [-side * 0.75 * done, 0.2];
        pose.wide = lerp(1.8, 1.2, calm);
        pose.pupil = lerp(0.16, 0.4, calm);
        pose.brow = lerp(0.5, -0.4, calm);
        pose.mouth = [0.2, lerp(1.0, 1.7, calm)];
        pose.hair = 1.0 - 0.6 * calm;
        let high = vec3(-side * 0.5, 1.95, -0.05);
        let low = vec3(-side * 0.16, 0.8, 0.33);
        let free = vec3(side * 0.2, 0.8, 0.32);
        let (near, off) = (low.lerp(high, reach), free);
        pose.hands = if side > 0.0 { [near, off] } else { [off, near] };
        pose.feet = standing();
    }
    if !(LAND..DIVE).contains(&t) && (FREEZE..LAND).contains(&t) {
        pose.head = [0.0, 0.12];
    }
}

/// The other two ways to take a proper scare, from landing to the needles: flat
/// behind the basket with only the legs waving, or spinning like a top.
fn fright(pose: &mut Pose, child: &Child, seat: Vec3, now: f32) {
    use payoff::*;
    let t = child.time;
    let side = seat.x.signum();
    let knitting = basket(child.seat) + vec3(-side * 0.1, -0.27, -0.28);
    let share = |from: f32, to: f32| smoothstep(from, to, t);
    let (stride, rush) = ((t * 34.0).sin(), now * 46.0);
    if t < BURROW && child.reaction == 1 {
        // Over backwards off the stool, legs pedalling the air.
        let over = share(LAND, LAND + 0.3);
        pose.at = seat.lerp(vec3(seat.x, -0.25, seat.z + 0.45), over);
        pose.tumble = -1.45 * over;
        pose.mouth = [1.2, 0.9];
        pose.hands = [vec3(-0.55, 1.1, 0.2), vec3(0.55, 1.1, 0.2)];
        pose.feet = [
            vec3(-0.18, 0.3 + 0.2 * stride, 0.45 + 0.2 * (t * 34.0).cos()),
            vec3(0.18, 0.3 - 0.2 * stride, 0.45 - 0.2 * (t * 34.0).cos()),
        ];
    } else if t < BURROW {
        // Up on the toes and round and round, hair and arms flying out.
        pose.at = seat + Vec3::Y * (0.18 + 0.06 * (t * 19.0).sin());
        pose.turn = TAU * 3.0 * share(LAND, BURROW);
        pose.stretch = 1.14;
        pose.mouth = [0.7, 1.3];
        pose.hands = [vec3(-0.62, 0.95, 0.0), vec3(0.62, 0.95, 0.0)];
        pose.feet = standing();
    } else {
        // Grab the wool and knit for dear life, wherever that leaves you.
        let settle = share(BURROW, BURROW + 0.25);
        let from = if child.reaction == 1 { vec3(seat.x, -0.25, seat.z + 0.45) } else { seat };
        pose.at = from.lerp(knitting, settle);
        pose.at.x += 0.012 * (now * 61.0).sin();
        pose.tumble = if child.reaction == 1 { -1.45 * (1.0 - settle) } else { 0.0 };
        pose.turn = 0.0;
        pose.stretch = 0.96 + 0.05 * (now * 37.0).sin();
        pose.head = [0.05 * (now * 29.0).sin(), -0.1];
        pose.eyes = [0.15 * rush.sin(), -0.45];
        pose.mouth = [0.2, 1.5];
        pose.brow = 0.8;
        pose.hands = [
            vec3(-0.13 + 0.07 * rush.sin(), 0.92 + 0.07 * rush.cos(), 0.42),
            vec3(0.13 + 0.07 * (rush * 1.1).cos(), 0.92 + 0.07 * (rush * 1.1).sin(), 0.42),
        ];
    }
}

fn person(stage: &mut Stage, home: &Household, index: usize, child: &Child, now: f32) {
    let pose = pose(home, child, now);
    let dodger = child.clothes == Clothes::Patched;
    let [x, z] = SEATS[child.seat];
    let side = x.signum();
    let floor = Affine3A::IDENTITY;
    // The stool, and for one of them the wool that nobody has touched.
    stage.rod(Shape::Tube, floor, vec3(x, 0.34, z), vec3(x, 0.4, z), 0.29, OAK).paint = Paint::Planks;
    for i in 0..3 {
        let (sin, cos) = (i as f32 * TAU / 3.0 + 0.4).sin_cos();
        let foot = vec3(x + 0.24 * cos, 0.0, z + 0.24 * sin);
        stage.rod(Shape::Tube, floor, foot, vec3(x + 0.14 * cos, 0.35, z + 0.14 * sin), 0.035, OAK);
    }
    if dodger {
        wool(stage, child, now);
    }

    let middle = Vec3::Y * 0.78;
    let thin = 1.0 / pose.stretch.sqrt();
    let on = Affine3A::from_translation(pose.at + middle)
        * Affine3A::from_rotation_y(pose.turn)
        * Affine3A::from_rotation_x(pose.tumble)
        * Affine3A::from_scale(vec3(thin, pose.stretch, thin))
        * Affine3A::from_translation(-middle);
    // Some are small for their age and some are not.
    let size = [1.0, 0.93, 1.06, 0.97, 1.04, 0.91][usize::from(child.design)];
    let hips = vec3(pose.at.x, HIPS, pose.at.z);
    let on = Affine3A::from_translation(hips)
        * Affine3A::from_scale(Vec3::splat(size))
        * Affine3A::from_translation(-hips)
        * on;

    if child.act == Act::Hide && child.time > 0.12 {
        // A blanket with someone in it. Now and then two eyes look out.
        let shiver = 0.012 * (now * 47.0 + x).sin();
        let on = Affine3A::from_translation(vec3(x + shiver, 0.0, z));
        let drop = lerp(0.35, 0.0, smoothstep(0.12, 0.3, child.time));
        let cloth = [TEAL, [0.32, 0.05, 0.13], [0.28, 0.17, 0.05]][index];
        let mut lump = |at: Vec3, size: Vec3| {
            let blanket = stage.ball(on, at + Vec3::Y * drop, size, cloth);
            blanket.paint = Paint::Stripes;
            blanket.extra = [CREAM[0] * 0.6, CREAM[1] * 0.6, CREAM[2] * 0.6, 3.5];
        };
        lump(vec3(0.0, 0.45, 0.05), vec3(0.5, 0.52, 0.46));
        lump(vec3(0.0, 0.92, 0.05), vec3(0.36, 0.34, 0.35));
        let peeping = smoothstep(3.0, 3.3, child.time) * (1.0 - smoothstep(18.5, 19.0, child.time));
        let blink = (now * 0.9 + x).sin() > 0.93;
        if peeping > 0.1 && !blink {
            stage.ball(on, vec3(0.0, 0.93, 0.33), vec3(0.19, 0.085 * peeping, 0.09), [0.01, 0.008, 0.01]);
            for i in [-1.0, 1.0] {
                let eye = stage.ball(on, vec3(0.075 * i, 0.93, 0.39), vec3(0.055, 0.06 * peeping, 0.04), WHITE);
                eye.paint = Paint::Eye;
                eye.extra = [-side * 0.7, 0.1, 0.35, 0.0];
            }
        }
        return;
    }

    let coat = match child.clothes {
        Clothes::Patched => GREY,
        Clothes::Mittens => [0.09, 0.13, 0.24],
        Clothes::Scarf => [0.12, 0.16, 0.1],
        Clothes::Hat => [0.22, 0.1, 0.05],
    };
    let cloth = if dodger { Paint::Patched } else { Paint::Plain };
    let hands = if child.clothes == Clothes::Mittens { RED } else { SKIN };

    stage.ball(on, vec3(0.0, 0.76, 0.0), vec3(0.29, 0.35, 0.26), coat).paint = cloth;
    stage.ball(on, vec3(0.0, 0.55, 0.02), vec3(0.31, 0.2, 0.28), coat).paint = cloth;
    for (i, s) in [(0, -1.0), (1, 1.0)] {
        let hip = vec3(0.13 * s, HIPS - 0.02, 0.06);
        let foot = pose.feet[i];
        let knee = (hip + foot) * 0.5 + vec3(0.02 * s, 0.1, 0.07);
        stage.limb(on, [hip, knee, foot], 0.085, if dodger { GREY } else { [0.1, 0.08, 0.08] }, cloth);
        if dodger {
            // Worn through at the toes.
            stage.ball(on, foot + vec3(0.0, 0.0, 0.04), vec3(0.085, 0.075, 0.12), [0.3, 0.29, 0.28]).paint = cloth;
            stage.ball(on, foot + vec3(-0.02 * s, 0.015, 0.155), Vec3::splat(0.05), SKIN);
        } else {
            stage.ball(on, foot + vec3(0.0, 0.0, 0.06), vec3(0.09, 0.08, 0.14), [0.09, 0.045, 0.025]);
        }
        let shoulder = vec3(0.24 * s, 0.98, 0.02);
        let hand = pose.hands[i];
        let elbow = (shoulder + hand) * 0.5 + vec3(0.09 * s, -0.08, -0.04);
        stage.limb(on, [shoulder, elbow, hand], 0.075, coat, cloth);
        if child.clothes == Clothes::Mittens {
            stage.ball(on, hand, vec3(0.115, 0.125, 0.1), hands).paint = Paint::Wool;
            stage.ball(on, hand + vec3(-0.09 * s, 0.03, 0.03), vec3(0.05, 0.06, 0.05), hands).paint = Paint::Wool;
            let cuff = hand.lerp(elbow, 0.3);
            stage.rod(Shape::Tube, on, cuff, hand.lerp(elbow, 0.55), 0.1, WHITE);
        } else {
            stage.ball(on, hand, Vec3::splat(0.085), hands);
        }
    }

    face(stage, on, child, &pose, now);
    if child.act == Act::Payoff {
        busy_wool(stage, on, child, &pose, now);
    }
}

/// What sets one head apart from another, behind the face. `up` is how far it
/// stands on end.
fn hair(stage: &mut Stage, on: Affine3A, design: u8, colour: [f32; 3], up: f32) {
    let r = 0.33;
    match design {
        // Cropped short, with ears that stick out.
        0 => {
            for s in [-1.0, 1.0] {
                stage.ball(on, vec3(0.36 * s, 0.02, 0.0), vec3(0.05, 0.11, 0.08), SKIN);
            }
        }
        // A mop of curls.
        1 => {
            for i in 0..9 {
                let a = i as f32 / 8.0 * PI * 1.5 + PI * 0.25;
                let at = vec3(a.sin() * r, 0.16 + 0.1 * (i % 2) as f32 + 0.06 * up, a.cos() * r * 0.75);
                stage.ball(on, at, Vec3::splat(0.12), colour);
            }
        }
        // A cowlick that will not lie down.
        2 => {
            let tip = vec3(0.14 - 0.1 * up, 0.55 + 0.14 * up, -0.05);
            stage.rod(Shape::Cone, on, vec3(0.02, 0.26, -0.02), tip, 0.1, colour);
        }
        // Two braids tied with red, which fly up in a fright.
        3 => {
            for s in [-1.0, 1.0] {
                let from = vec3(0.3 * s, -0.02, -0.04);
                let to = from + vec3(s * (0.08 + 0.3 * up), -0.42 + 0.62 * up, 0.04);
                stage.rod(Shape::Tube, on, from, to, 0.065, colour);
                stage.ball(on, to, Vec3::splat(0.07), RED);
            }
        }
        // A bob to the jaw.
        4 => {
            for s in [-1.0, 1.0] {
                stage.ball(on, vec3(0.3 * s, -0.08, -0.05), vec3(0.12, 0.25, 0.2), colour);
            }
            stage.ball(on, vec3(0.0, -0.05, -0.2), vec3(0.3, 0.27, 0.2), colour);
        }
        // Wound up on top.
        _ => {
            stage.ball(on, vec3(0.0, 0.4 + 0.08 * up, -0.08), vec3(0.15, 0.13, 0.15), colour);
            stage.rod(Shape::Tube, on, vec3(0.0, 0.3, -0.07), vec3(0.0, 0.34, -0.07), 0.12, GOLD);
        }
    }
}

fn face(stage: &mut Stage, on: Affine3A, child: &Child, pose: &Pose, now: f32) {
    let [turn, up] = pose.head;
    let on = on
        * Affine3A::from_translation(vec3(0.0, 1.36, 0.02))
        * Affine3A::from_quat(Quat::from_rotation_y(turn) * Quat::from_rotation_x(-up));
    let r = 0.33;
    stage.ball(on, Vec3::ZERO, vec3(r * 1.06, r, r), SKIN);
    let brown = [
        [0.5, 0.27, 0.07],
        [0.2, 0.075, 0.03],
        [0.5, 0.13, 0.03],
        [0.72, 0.5, 0.18],
        [0.09, 0.045, 0.025],
        [0.55, 0.2, 0.05],
    ][usize::from(child.design)];
    stage.ball(on, vec3(0.0, 0.07, -0.05), vec3(r * 1.1, r * 0.98, r), brown);
    let messy = child.clothes == Clothes::Patched;
    let tufts = if messy { 11 } else { 5 };
    for i in 0..tufts {
        // A fringe for the tidy ones; a haystack for the other.
        let a = i as f32 * 2.4;
        let (from, to) = if messy {
            let out = vec3(a.sin() * 0.8, 0.75 + 0.25 * (a * 1.7).cos(), a.cos() * 0.55).normalize();
            let wild = vec3((a * 3.1).sin(), 0.4, (a * 2.3).cos()) * 0.07;
            let long = 0.45 + 0.17 * pose.hair;
            let tip = (out * long + wild).lerp(vec3(out.x * 0.3, 0.7, out.z * 0.3), 0.7 * pose.hair);
            (out * r * 0.8, tip)
        } else {
            let x = (i as f32 - 2.0) * 0.1;
            (vec3(x, 0.27, 0.16), vec3(x * 1.35, 0.13 - 0.02 * pose.hair, 0.325))
        };
        stage.rod(Shape::Cone, on, from, to, if messy { 0.1 } else { 0.085 }, brown);
    }
    hair(stage, on, child.design, brown, pose.hair);
    for s in [-1.0, 1.0] {
        let eye = stage.ball(
            on,
            vec3(0.125 * s, 0.04 + 0.02 * pose.wide, 0.245),
            vec3(0.078 * pose.wide.sqrt(), 0.088 * pose.wide, 0.095),
            WHITE,
        );
        eye.paint = Paint::Eye;
        eye.extra = [pose.eyes[0], pose.eyes[1], pose.pupil, 0.0];
        let blink = ((now + child.seat as f32 * 1.3) % 3.7) < 0.12 && pose.wide < 1.1;
        if blink || pose.wide < 0.6 {
            stage.ball(on, vec3(0.125 * s, 0.05, 0.26), vec3(0.09, 0.09, 0.09), SKIN);
        }
        let brow = 0.15 + 0.07 * pose.wide;
        let (inner, outer) = (vec3(0.06 * s, brow - 0.045 * pose.brow, 0.315), vec3(0.2 * s, brow + 0.03 * pose.brow, 0.27));
        stage.rod(Shape::Tube, on, inner, outer, 0.018, brown.map(|c| c * 0.5));
        stage.ball(on, vec3(0.2 * s, -0.07, 0.22), vec3(0.075, 0.055, 0.05), [0.88, 0.3, 0.22]);
        stage.ball(on, vec3(0.34 * s, 0.0, 0.0), vec3(0.05, 0.08, 0.06), SKIN);
    }
    stage.ball(on, vec3(0.0, -0.03, 0.335), vec3(0.05, 0.045, 0.05), [0.9, 0.42, 0.3]);
    let [open, broad] = pose.mouth;
    let depth = vec3(0.0, -0.15 - 0.03 * open, 0.262);
    stage.ball(on, depth, vec3(0.085 * broad, 0.11 * open + 0.008, 0.055), DARK);
    if open > 0.8 {
        stage.ball(on, depth + vec3(0.0, -0.05 * open, 0.02), vec3(0.055 * broad, 0.045 * open, 0.045), [0.75, 0.16, 0.16]);
        stage.block(on, depth + vec3(-0.035, 0.055 * open, 0.03), depth + vec3(0.035, 0.1 * open, 0.05), WHITE, Paint::Plain);
    } else if broad > 1.05 {
        // Teeth in a grin.
        stage.ball(on, depth + vec3(0.0, 0.004, 0.012), vec3(0.07 * broad, 0.075 * open, 0.05), WHITE);
    }
    match child.clothes {
        Clothes::Hat => {
            let hat = stage.ball(on, vec3(0.0, 0.17, -0.02), vec3(0.375, 0.33, 0.365), TEAL);
            hat.paint = Paint::Stripes;
            hat.extra = [GOLD[0], GOLD[1], GOLD[2], 9.0];
            stage.rod(Shape::Tube, on, vec3(0.0, 0.13, -0.02), vec3(0.0, 0.22, -0.02), 0.385, GOLD).paint = Paint::Wool;
            stage.ball(on, vec3(0.0, 0.55, -0.03), Vec3::splat(0.12), RED).paint = Paint::Wool;
        }
        Clothes::Scarf => {
            let scarf = |stage: &mut Stage, from, to, r| {
                let wool = stage.rod(Shape::Tube, on, from, to, r, GOLD);
                wool.paint = Paint::Stripes;
                wool.extra = [RED[0], RED[1], RED[2], 11.0];
            };
            for (y, r) in [(-0.27, 0.29), (-0.35, 0.31)] {
                scarf(stage, vec3(0.0, y - 0.05, -0.01), vec3(0.0, y + 0.05, -0.01), r);
            }
            let sway = 0.03 * (now * 2.0).sin();
            scarf(stage, vec3(0.13, -0.36, 0.27), vec3(0.17 + sway, -0.82, 0.32), 0.085);
        }
        _ => {}
    }
    if child.act == Act::Cry {
        // Two fountains.
        for i in 0..14 {
            let side = if i % 2 == 0 { -1.0 } else { 1.0 };
            let u = (now * 1.9 + i as f32 * 0.143).fract();
            let at = vec3(side * (0.15 + 0.5 * u), 0.06 + 1.1 * u - 2.4 * u * u, 0.3 + 0.12 * u);
            let size = lerp(0.001, 0.036, smoothstep(0.0, 0.2, child.time));
            stage.ball(on, at, vec3(size, size * 1.3, size), [0.35, 0.62, 0.9]);
        }
    }
}

/// The dodger's basket.
fn wool(stage: &mut Stage, child: &Child, now: f32) {
    use payoff::*;
    let at = basket(child.seat);
    let side = SEATS[child.seat][0].signum();
    let t = if child.act == Act::Payoff { child.time } else { 0.0 };
    let jolt = if (DIVE..BURROW).contains(&t) { 0.1 * (t * 31.0).sin() } else { 0.0 };
    let on = Affine3A::from_rotation_translation(Quat::from_rotation_z(jolt), at);
    stage.rod(Shape::Tube, on, Vec3::ZERO, vec3(0.0, 0.3, 0.0), 0.33, [0.42, 0.24, 0.1]).paint = Paint::Wicker;
    stage.rod(Shape::Tube, on, vec3(0.0, 0.27, 0.0), vec3(0.0, 0.32, 0.0), 0.36, [0.3, 0.16, 0.06]).paint = Paint::Wicker;
    // Emptied by the time the sock is done.
    let left = 1.0 - smoothstep(BURROW, KNIT, t);
    for (x, z, r, c) in [(-0.14, 0.04, 0.17, CREAM), (0.14, 0.08, 0.16, RED), (0.02, -0.13, 0.17, WHITE)] {
        let ball = stage.ball(on, vec3(x, 0.17 + 0.18 * left, z), Vec3::splat(r), c);
        ball.paint = Paint::Wool;
    }
    if t < DIVE {
        for (x, tip) in [(0.05, -0.16), (0.12, 0.3)] {
            let (from, to) = (vec3(x, 0.36, 0.05), vec3(x + tip, 0.82, 0.1));
            stage.rod(Shape::Tube, on, from, to, 0.014, TRIM);
            stage.ball(on, to, Vec3::splat(0.035), OAK);
        }
    }
    // One ball has rolled out and trailed its yarn. Nobody has picked it up.
    let away = vec3(side * -0.55, 0.11, 0.18);
    if t < BURROW {
        stage.ball(on, away, Vec3::splat(0.115), CREAM).paint = Paint::Wool;
        stage.rod(Shape::Tube, on, vec3(side * -0.33, 0.012, 0.1), away - Vec3::Y * 0.1, 0.012, CREAM);
    }
    if (DIVE..KNIT).contains(&t) {
        // Wool everywhere.
        let digging = 1.0 - smoothstep(BURROW, BURROW + 0.5, t);
        for i in 0..12 {
            let a = i as f32 * 2.4;
            let u = (now * 1.7 + i as f32 * 0.083).fract();
            let out = 0.2 + 0.75 * u;
            let at = vec3(a.sin() * out, 0.3 + 2.6 * u - 3.0 * u * u, a.cos() * out * 0.6);
            let r = (if i % 3 == 0 { 0.08 } else { 0.045 }) * digging.max(0.45);
            stage.ball(on, at, Vec3::splat(r), [CREAM, RED, WHITE][i % 3]).paint = Paint::Wool;
        }
    }
}

/// Needles and the growing sock, in or out of the child's hands.
fn busy_wool(stage: &mut Stage, on: Affine3A, child: &Child, pose: &Pose, now: f32) {
    use payoff::*;
    let t = child.time;
    let side = SEATS[child.seat][0].signum();
    if (BURROW..KNIT).contains(&t) {
        let size = smoothstep(BURROW + 0.1, KNIT, t);
        let middle = (pose.hands[0] + pose.hands[1]) * 0.5;
        for (i, s) in [(0, 1.0), (1, -1.0)] {
            let hand = pose.hands[i];
            stage.rod(Shape::Tube, on, hand - vec3(0.12 * s, 0.05, 0.0), hand + vec3(0.32 * s, 0.17, 0.08), 0.014, TRIM);
        }
        // So fast that there seem to be more arms than two.
        for i in 0..4 {
            let a = now * 46.0 + (i as f32 + 0.5) * TAU / 4.0;
            let s = if i % 2 == 0 { -1.0 } else { 1.0 };
            let hand = vec3(0.17 * s + 0.12 * a.sin(), 0.93 + 0.12 * a.cos(), 0.4);
            let shoulder = vec3(0.24 * s, 0.98, 0.02);
            stage.limb(on, [shoulder, (shoulder + hand) * 0.5 + vec3(0.12 * s, -0.06, 0.0), hand], 0.055, GREY, Paint::Patched);
            stage.ball(on, hand, Vec3::splat(0.07), SKIN);
        }
        let at = middle + vec3(0.0, 0.02, 0.1);
        stage.sock(on * Affine3A::from_rotation_translation(Quat::from_rotation_z(0.2 * (now * 40.0).sin()), at), 0.25 + 0.95 * size);
    } else if (KNIT..SLAP).contains(&t) {
        let hand = pose.hands[usize::from(side < 0.0)];
        let flap = Quat::from_rotation_z(0.5 * (now * 30.0).sin());
        stage.sock(on * Affine3A::from_rotation_translation(flap, hand + Vec3::Y * 0.05), 1.2);
    }
}

/// When a dressed child cries, an arm comes round the door with another lamp.
fn grown_up(stage: &mut Stage, home: &Household) {
    let Some(t) = home.children.iter().filter(|c| c.act == Act::Cry).map(|c| c.time).reduce(f32::min) else {
        return;
    };
    let out = smoothstep(0.4, 0.75, t) * (1.0 - smoothstep(4.3, 4.9, t));
    if out < 0.01 {
        return;
    }
    let on = Affine3A::from_translation(vec3(lerp(-1.5, 0.0, out), 0.02 * (t * 7.0).sin(), 0.0));
    let hand = vec3(-1.75, 1.8, 2.4);
    stage.limb(on, [vec3(-3.6, 1.5, 2.5), vec3(-2.6, 1.42, 2.5), hand], 0.13, [0.1, 0.12, 0.2], Paint::Plain);
    stage.ball(on, hand, Vec3::splat(0.12), SKIN);
    stage.rod(Shape::Tube, on, hand - Vec3::Y * 0.1, hand - Vec3::Y * 0.42, 0.01, OAK);
    let glass = hand - Vec3::Y * 0.42;
    stage.rod(Shape::Cone, on, glass - Vec3::Y * 0.02, glass + Vec3::Y * 0.1, 0.13, OAK);
    stage.rod(Shape::Tube, on, glass - Vec3::Y * 0.3, glass - Vec3::Y * 0.25, 0.12, OAK);
    stage.ball(on, glass - Vec3::Y * 0.13, vec3(0.08, 0.11, 0.08), [6.0, 2.8, 0.8]).paint = Paint::Glow;
}

/// Seconds a meow lasts.
const MEW: f32 = 0.9;

/// The Yule Cat, seen from inside: one eye fills the window, or a mouth does.
fn cat_at_the_glass(stage: &mut Stage, home: &Household, now: f32) {
    let View::Inside { time } = home.view else {
        return;
    };
    let on = Affine3A::IDENTITY;
    // It comes up from below the sill, after the camera is in.
    let rise = -2.6 * (1.0 - smoothstep(0.1, 0.75, time));
    let [gx, gy] = home.paws.gaze;
    let centre = vec3(0.05 * gx, PANE.y + rise, -1.36);
    stage.block(on, vec3(-4.0, -1.0, -2.3), vec3(4.0, 4.5 + rise, -2.0), FUR, Paint::Fur);

    let (voice, t) = home.voice.unwrap_or((Voice::Tap, 9.0));
    let length = match voice {
        Voice::Hiss => 0.55,
        Voice::Roar => 1.5,
        Voice::Tap => 0.0,
        Voice::Meow => MEW,
    };
    let scaring = home.children[0].act == Act::Payoff && home.children[0].time < payoff::KNIT;
    let jaws = smoothstep(0.0, 0.07, t) * (1.0 - smoothstep(length - 0.15, length, t));
    // A meow keeps the eye at the glass: no teeth, only a sorry look.
    if voice != Voice::Meow && jaws > 0.02 && t < length {
        // A proper scare is thrown at the glass from the dark, and squashes on it.
        let wide = if voice == Voice::Roar { 1.0 } else { 0.66 };
        let hit = 1.0 + 0.9 * (-t * 11.0).exp() * (t * 26.0).cos();
        mouth(stage, jaws, if scaring { 1.15 * hit.max(0.7) } else { wide }, now);
    } else {
        let content = home.paid();
        let look = vec3(gx, gy, 1.1) - centre;
        let hunting = smoothstep(0.3, 1.2, home.children[home.target()].nerve + 0.35);
        // How far open the lids are. A slow blink says it is pleased.
        let beat = if content { (now * 1.5).sin() * 0.5 + 0.5 } else { ((now % 4.7) / 0.14 - 1.0).abs().min(1.0) };
        // Huge dark pupils and heavy lids, for as long as the meow lasts.
        let sorry = if voice == Voice::Meow { jaws } else { 0.0 };
        let lids = if content { 0.15 + 0.45 * beat } else { beat * (0.92 + 0.08 * hunting) };
        let lids = lids * (1.0 - 0.3 * sorry);
        let after = if matches!(voice, Voice::Hiss | Voice::Roar) { (1.0 - (t - length) * 1.5).clamp(0.0, 1.0) } else { 0.0 };
        let pupil = lerp(lerp(0.3, 0.75, hunting.max(after)), 0.9, sorry) + 0.03 * (now * 1.3).sin();
        // Just before it strikes the pupil opens until there is hardly any gold,
        // and it does not blink. It turns in from the child to stare into the room,
        // or half of that would be behind the window frame.
        let t = home.children[0].time;
        let coming = scaring && t < payoff::STRIKE;
        let swell = if coming { smoothstep(0.0, 0.6, t) } else { 0.0 };
        let pupil = lerp(pupil, 1.0, swell);
        let lids = if coming { 1.0 } else { lids };
        let eye = stage.ball(on, centre, Vec3::splat(1.33), GOLD);
        eye.paint = Paint::CatEye;
        eye.extra = [look.x / look.z * lerp(1.0, 0.25, swell), look.y / look.z, pupil, lids];
    }
    if voice == Voice::Tap && t < 0.75 {
        claw(stage, t, gx);
    }
}

fn mouth(stage: &mut Stage, open: f32, size: f32, now: f32) {
    let shake = 0.018 * open;
    let middle = PANE + vec3(shake * (now * 91.0).sin(), shake * (now * 77.0).cos(), -0.75);
    let on = Affine3A::from_translation(middle) * Affine3A::from_scale(vec3(1.1 * size.sqrt(), 0.98 * size * open, 1.0));
    stage.ball(on, vec3(0.0, 0.0, -0.5), vec3(1.25, 1.1, 0.7), FUR).paint = Paint::Fur;
    stage.ball(on, vec3(0.0, 0.0, -0.18), vec3(0.98, 0.86, 0.5), [0.24, 0.015, 0.025]);
    stage.ball(on, vec3(0.0, -0.08, 0.2), vec3(0.5, 0.42, 0.16), [0.035, 0.0, 0.004]);
    stage.ball(on, vec3(0.0, -0.52, 0.24), vec3(0.42, 0.24, 0.3), [0.75, 0.13, 0.17]);
    let tooth = [0.92, 0.88, 0.74];
    for s in [-1.0, 1.0] {
        stage.rod(Shape::Cone, on, vec3(0.52 * s, 0.74, 0.3), vec3(0.45 * s, 0.05, 0.46), 0.125, tooth);
        stage.rod(Shape::Cone, on, vec3(0.46 * s, -0.74, 0.3), vec3(0.42 * s, -0.24, 0.44), 0.105, tooth);
        for i in 0..3 {
            let x = (0.07 + 0.12 * i as f32) * s;
            stage.rod(Shape::Cone, on, vec3(x, 0.78, 0.3), vec3(x, 0.57, 0.36), 0.05, tooth);
            stage.rod(Shape::Cone, on, vec3(x, -0.78, 0.3), vec3(x, -0.6, 0.36), 0.045, tooth);
        }
    }
}

/// A paw at the corner of the window, and one claw on the glass: tick, tick.
fn claw(stage: &mut Stage, t: f32, gaze: f32) {
    let side = if gaze < 0.0 { -1.0 } else { 1.0 };
    let come = smoothstep(0.0, 0.1, t) * (1.0 - smoothstep(0.6, 0.75, t));
    let tick = ((t - 0.08) * TAU / 0.24).cos().max(0.0) * come;
    let at = vec3(side * 0.72, lerp(0.2, 1.16, come), -0.32);
    let on = Affine3A::from_rotation_translation(Quat::from_rotation_x(0.35 * tick), at);
    stage.ball(on, Vec3::ZERO, vec3(0.3, 0.26, 0.24), [0.06, 0.055, 0.065]).paint = Paint::Fur;
    for i in 0..4 {
        let x = (i as f32 - 1.5) * 0.14;
        stage.ball(on, vec3(x, 0.17, 0.06), vec3(0.085, 0.13, 0.12), [0.06, 0.055, 0.065]).paint = Paint::Fur;
        let long = if i == 1 { 0.3 } else { 0.1 };
        stage.rod(Shape::Cone, on, vec3(x, 0.24, 0.1), vec3(x, 0.26 + long, 0.24), 0.04, [0.85, 0.8, 0.66]);
    }
}

/// Turns a prop's axes to the world's: where the room's corner is, and its turn.
pub fn place(home: &Household) -> Affine3A {
    let [x, y, z] = home.window.at;
    Affine3A {
        matrix3: Mat3A::from_rotation_y(home.window.yaw),
        translation: Vec3A::new(x, y + PLINTH, z),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scare::{Event, Paws};
    use crate::terrain::Terrain;

    fn home() -> Household {
        Household::new(&Terrain::real().buildings, 3).unwrap()
    }

    #[test]
    fn the_roof_falls_away_from_the_ridge_on_both_sides() {
        let mut stage = Stage::default();
        house(&mut stage, Room::Parlour, true);
        let ([deep, ..], [_, ridge]) = (Kind::House.size(), storeys(Room::Parlour));
        let slabs: Vec<_> = stage.props.iter().filter(|prop| prop.shape == Shape::Box && prop.colour == OAK && prop.at.translation.y > 4.0).collect();
        assert_eq!(slabs.len(), 2);
        for slab in slabs {
            let side = (slab.at.translation.z - deep * 0.5).signum();
            let eave = slab.at.transform_point3(vec3(0.0, 0.0, side));
            let peak = slab.at.transform_point3(vec3(0.0, 0.0, -side));
            assert!((peak.y - (ridge - PLINTH)).abs() < 0.2, "{peak}");
            assert!(eave.y < peak.y - 1.0, "{eave} {peak}");
        }
    }

    #[test]
    fn everything_has_a_place_at_every_moment() {
        let mut home = home();
        for act in [Act::Busy, Act::Look, Act::Startle, Act::Hide, Act::Cry, Act::Payoff] {
            for tick in 0..200 {
                let time = tick as f32 * 0.05;
                home.view = View::Inside { time };
                home.voice = Some((Voice::Roar, time));
                for child in &mut home.children {
                    (child.act, child.time) = (act, time);
                }
                let props = build(&home, time as f64, true);
                assert!(props.len() < 700, "{} props", props.len());
                for prop in props {
                    assert!(prop.at.is_finite(), "{act:?} at {time}: {prop:?}");
                    let volume = prop.at.matrix3.determinant();
                    assert!(volume > 0.0, "{act:?} at {time} is inside out: {prop:?}");
                }
            }
        }
    }

    #[test]
    fn the_eye_stares_wide_open_until_the_jaws_come() {
        let mut home = home();
        home.voice = None;
        home.paws.gaze = [-2.0, 1.0];
        for tick in 0..((payoff::STRIKE / 0.05) as usize) {
            let time = tick as f32 * 0.05;
            home.view = View::Inside { time: 5.0 + time };
            (home.children[0].act, home.children[0].time) = (Act::Payoff, time);
            // Every moment of the clock, so that a blink would be caught.
            for now in 0..50 {
                let props = build(&home, now as f64 * 0.1, true);
                let eye = props.iter().find(|prop| prop.paint == Paint::CatEye).expect("an eye at the glass");
                let [across, _, pupil, open] = eye.extra;
                assert_eq!(open, 1.0, "at {time}");
                assert!(time < 0.6 || pupil > 0.95, "{pupil} at {time}");
                assert!(time < 0.6 || across.abs() < 0.25, "{across} at {time}");
            }
        }
    }

    #[test]
    fn the_flame_stays_warm_as_it_gutters() {
        let mut home = home();
        for lamp in [0.1, 0.3, 1.0, 1.7] {
            home.lamp = lamp;
            for flame in build(&home, 0.0, true).iter().filter(|prop| prop.paint == Paint::Glow) {
                let [red, green, blue] = flame.colour;
                assert!(red > green && green > blue, "{:?} with the lamp at {lamp}", flame.colour);
            }
        }
    }

    #[test]
    fn a_scared_child_never_jumps_from_place_to_place() {
        let home = home();
        let mut child = home.children[0];
        child.act = Act::Payoff;
        let mut last: Option<Vec3> = None;
        for tick in 0..960 {
            child.time = tick as f32 / 120.0;
            let now = pose(&home, &child, child.time).at;
            if let Some(last) = last {
                assert!(now.distance(last) < 0.45, "at {}: {last} to {now}", child.time);
            }
            last = Some(now);
        }
    }

    #[test]
    fn the_window_faces_out_of_the_wall() {
        let home = home();
        let place = place(&home);
        let out = place.transform_vector3(Vec3::NEG_Z);
        assert!((out.x - home.window.out[0]).abs() < 1e-5 && (out.z - home.window.out[1]).abs() < 1e-5);
        // Looking out, the right hand is on the right.
        assert!(out.cross(Vec3::Y).distance(place.transform_vector3(Vec3::X)) < 1e-5);
    }

    #[test]
    fn a_far_house_costs_little() {
        let home = home();
        assert!(build(&home, 0.0, false).len() < 70);
        assert!(home.events.is_empty() || home.events[0] != Event::Peek);
        assert_eq!(Paws::default().gaze, [0.0, 0.0]);
    }
}
