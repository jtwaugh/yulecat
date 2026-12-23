//! How the cat moves: running, coiling and pouncing, and what it does at water.
//!
//! The moves follow slow-motion footage of cats jumping. Before a leap the hips
//! sink until the hocks lie flat while the head stays up and still; then the hind
//! legs snap straight and the body follows in one long line. It lands forefeet
//! first, and the back rounds as the hind feet swing in underneath.

use std::f32::consts::{PI, TAU};

use glam::{Quat, Vec3, vec3};

use crate::prints::{Kind, Print, Prints};
use crate::rig::{self, Paw, Pose};
use crate::terrain::Terrain;
use crate::{lerp, smoothstep};

pub const MPH: f32 = 0.447_04;
pub const CREEP: f32 = 10.0 * MPH;
/// The everyday pace: twice a creep, and fast enough to swing the tail.
pub const WALK: f32 = 20.0 * MPH;
pub const TROT: f32 = 60.0 * MPH;
pub const SPRINT: f32 = 500.0 * MPH;

/// Heavier than the real thing, so a leap feels quick at this size.
const GRAVITY: f32 = 32.0;
/// Seconds of holding for the longest pounce, and the least a tap coils for.
const FULL_COIL: f32 = 0.8;
const LEAST_COIL: f32 = 0.16;
/// Seconds the hind legs take to launch a leap, and the share of that spent
/// gathering them under the belly before they drive.
const PUSH: f32 = 0.2;
const GATHER: f32 = 0.35;
/// Metres from hip to toes with the hind leg out straight.
const HIND_LEG: f32 = 4.3;
/// Metres from the water at which a skid ends, measured from under the body.
const SHY: f32 = 5.5;
/// Seconds of the backwards hop, and of the whole hiss.
const RECOIL: f32 = 0.36;
const HISS: f32 = 2.4;
/// Seconds of a roar.
pub const ROAR: f32 = 1.9;
/// Metres from a wall to under the body, with the nose right up against it.
pub const NOSE: f32 = 5.75;

/// Where each foot rests under the body: right (x) and back (z), in metres.
/// Order: front left, front right, back left, back right.
pub const FEET: [[f32; 2]; 4] = [[-0.7, -2.3], [0.7, -2.3], [-0.7, 2.2], [0.7, 2.2]];
/// Hind feet drawn in under the belly, ready to push.
const COILED: [[f32; 2]; 4] = [[-0.72, -2.35], [0.72, -2.35], [-0.85, 1.3], [0.85, 1.3]];
/// On tiptoe, all four feet together.
const ARCHED: [[f32; 2]; 4] = [[-0.5, -1.65], [0.5, -1.65], [-0.5, 1.45], [0.5, 1.45]];
/// Forelegs braced ahead, sitting back on the haunches.
const BRACED: [[f32; 2]; 4] = [[-0.95, -4.0], [0.95, -4.0], [-1.05, 0.9], [1.05, 0.9]];

/// Haunches down with the hind feet beside the belly, forelegs upright.
const SEATED: [[f32; 2]; 4] = [[-0.5, -2.0], [0.5, -2.0], [-0.95, 0.35], [0.95, 0.35]];

/// Moving faster than this, the cat jumps at once and does not stop to coil.
const RUNNING: f32 = WALK * 1.2;
/// The body, for keeping it out of buildings: circles this wide, this far back.
const GIRTH: f32 = 1.6;
const TRUNK: [f32; 4] = [2.0, 0.0, -2.0, -4.0];
/// Places along the body, metres back, that it can turn about by a wall: its
/// middle, its chest and its rump.
const PIVOTS: [f32; 3] = [-1.0, -4.0, 2.0];
/// Metres of air wanted over a roof, for legs that hang below the body.
const OVER: f32 = 2.5;
/// Faster than this, a building ahead is leapt over. Slower, the cat slides past.
const LEAPING: f32 = 16.0;
/// How fast it goes about in a village, in the open and beside a wall.
const VISITING: f32 = 20.0 * MPH;
/// How hard it brakes for a village: five times its own weight, and the most
/// it can do when it finds itself too close.
const BRAKE: f32 = 49.0;
const HARDEST: f32 = 110.0;
/// Cycles of the legs a second, creeping and flat out. A big animal takes long
/// strides and not quick ones.
const CADENCE: [f32; 2] = [CREEP / 3.2, SPRINT / 100.0];
/// The share of a bound, from its start, that the hind paws are driving.
const DRIVE_SHARE: f32 = 0.4;
/// Share of its speed a galloping cat loses each second to snow and air. Only
/// the hind legs make it up, so it slows between their pushes.
const DRAG: f32 = 0.25;
/// The most the hind legs add on top of that, m/s each second, over a whole bound.
const THRUST: f32 = 55.0;
/// How much a climb takes off the top speed, for each unit of slope.
const CLIMBING: f32 = 1.8;
/// Metres a paw may reach ahead of or behind its place, walking and bounding.
const REACH: [f32; 2] = [1.9, 2.3];

const WALK_PHASE: [f32; 4] = [0.25, 0.75, 0.0, 0.5];
/// Diagonal pairs.
const TROT_PHASE: [f32; 4] = [0.5, 1.0, 0.0, 0.5];
/// A rotary gallop, as in Muybridge's plate 720: one hind foot and then the
/// other, a long flight stretched out, then one forefoot and the other round the
/// same way. This is the order in a left turn, the left forefoot leading; to the
/// right it is mirrored.
const BOUND_PHASE: [f32; 4] = [0.32, 0.45, 0.0, -0.1];
/// Metres a second sideways at which the paws are fully sliding.
const SLIDING: f32 = 7.0;

#[derive(Clone, Copy, Debug, Default)]
pub struct Drive {
    /// 1 forward; -1 stops the cat and sits it down.
    pub forward: f32,
    /// -1 left, 1 right.
    pub turn: f32,
    pub creep: bool,
    pub sprint: bool,
    /// Standing, held to coil and let go to pounce. Running, a jump at once.
    pub pounce: bool,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Foot {
    /// World position now.
    pub at: [f32; 3],
    from: [f32; 3],
    phase: f32,
    /// While swinging forward: the phase it left the snow at, and where from,
    /// right, up and back of the cat.
    swing: Option<(f32, Vec3)>,
    /// Hanging curled at 1, toes up a little below 0.
    pub curl: f32,
    /// Progress of a step taken on the spot, 0 when planted.
    step: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum State {
    Ground,
    /// Seconds since take-off, and until landing.
    Air { time: f32, length: f32 },
    /// Braking for water, at so many m/s each second.
    Skid { brake: f32 },
    /// Braking for a village.
    Brake,
    /// Seconds since the cat decided it hates this.
    Hiss { time: f32 },
    /// Creeping up to a window to look in, until let go: the point to stand under
    /// the body, and the heading.
    Peek { at: [f32; 2], yaw: f32 },
}

/// Snow thrown up, for the renderer to turn into powder.
#[derive(Clone, Copy, Debug)]
pub struct Kick {
    pub at: [f32; 3],
    pub velocity: [f32; 3],
    /// 1 is a good stamp of a paw.
    pub amount: f32,
}

/// How the body is held, always easing towards what the moment calls for.
#[derive(Clone, Copy, Debug)]
struct Body {
    lift: f32,
    shift: f32,
    tilt: f32,
    slew: f32,
    arch: f32,
    tuck: f32,
    neck: f32,
    gaze: f32,
    jaw: f32,
    ears: f32,
    puff: f32,
    eyes: f32,
    lash: f32,
    /// How far the tail curls round the feet.
    wrap: f32,
    tail: [f32; 6],
}

impl Default for Body {
    fn default() -> Self {
        Self {
            lift: 0.0,
            shift: 0.0,
            tilt: 0.0,
            slew: 0.0,
            arch: 0.0,
            tuck: 0.0,
            neck: 0.0,
            gaze: 0.0,
            jaw: 0.0,
            ears: 0.0,
            puff: 0.0,
            eyes: 0.0,
            lash: 0.0,
            wrap: 0.0,
            tail: rig::tail_at_rest(),
        }
    }
}

impl Body {
    fn ease(&mut self, to: &Body, share: f32) {
        let pairs = [
            (&mut self.lift, to.lift),
            (&mut self.shift, to.shift),
            (&mut self.tilt, to.tilt),
            (&mut self.slew, to.slew),
            (&mut self.arch, to.arch),
            (&mut self.tuck, to.tuck),
            (&mut self.neck, to.neck),
            (&mut self.gaze, to.gaze),
            (&mut self.jaw, to.jaw),
            (&mut self.ears, to.ears),
            (&mut self.puff, to.puff),
            (&mut self.eyes, to.eyes),
            (&mut self.lash, to.lash),
            (&mut self.wrap, to.wrap),
        ];
        for (value, goal) in pairs {
            *value += (goal - *value) * share;
        }
        for (value, goal) in self.tail.iter_mut().zip(to.tail) {
            *value += (goal - *value) * share * 0.7;
        }
    }
}

#[derive(Clone)]
pub struct Cat {
    /// Under the body, at the height of its feet: in the air during a pounce.
    pub at: [f32; 3],
    /// Height of the snow under the body.
    pub ground: f32,
    /// Radians. 0 faces north (-z) and positive turns left.
    pub yaw: f32,
    /// Slope of the ground, radians, positive nose up.
    pub pitch: f32,
    /// m/s along the heading.
    pub speed: f32,
    /// Smoothed turn rate, for leaning and tail lag.
    pub sway: f32,
    /// Radians from the heading to the way it is really going: a running cat
    /// turns its body first and its momentum follows.
    pub slip: f32,
    /// 0 with the paws gripping, 1 sliding and scrabbling.
    pub skidding: f32,
    /// Which forefoot leads the gallop: 1 the left, -1 the right.
    lead: f32,
    /// The turn the player is asking for that the body has not yet made.
    eager: f32,
    /// 1 while it digs its paws in to stop, eased.
    braking: f32,
    pub feet: [Foot; 4],
    pub state: State,
    /// 0 to 1, how far the cat has coiled for a pounce.
    pub charge: f32,
    /// Snow thrown up since the renderer last took it.
    pub kicks: Vec<Kick>,
    /// Paws put down since whoever listens for them last looked.
    pub paws: u32,
    /// 1 when a feat on the way has put the wind at its back, dying away after.
    pub wind: f32,
    phase: f32,
    coil: f32,
    /// m/s upwards now, in a leap.
    rise: f32,
    /// This leap: m/s that go on following the slope, m/s the hind legs add to
    /// that, and how hard it is drawn back down, in m/s each second.
    climb: f32,
    spring: f32,
    pull: f32,
    run: f32,
    /// How far the gait is a bound and not a trot, eased.
    gallop: f32,
    /// How much the body moves with the legs: 1 on the ground, 0 in a pounce.
    rhythm: f32,
    /// m/s each second a sprint has built up to.
    surge: f32,
    sitting: bool,
    /// Seconds it has stood with the player pulling back.
    rested: f32,
    /// The pounce key was down last step.
    pressed: bool,
    /// A spring that takes the weight of a landing: metres, and m/s.
    squash: [f32; 2],
    /// 1 just after landing, falling to 0.
    landed: f32,
    /// The cat has already had its say about the water in front of it.
    wary: bool,
    side: f32,
    clock: f32,
    /// Seconds more to back out from between walls.
    backing: f32,
    /// How fast the player is turning it, in radians a second.
    turning: f32,
    /// Metres from under the body to the nearest wall.
    room: f32,
    /// Seconds since a roar began, if it is still going.
    roaring: Option<f32>,
    body: Body,
}

/// Something in the way of a leap: metres along the heading, and height of the roof.
struct Hurdle {
    from: f32,
    to: f32,
    top: f32,
}

impl Cat {
    pub fn new(terrain: &Terrain, x: f32, z: f32, yaw: f32) -> Self {
        let ground = terrain.height(x, z);
        let mut cat = Self {
            at: [x, ground, z],
            ground,
            yaw,
            pitch: 0.0,
            speed: 0.0,
            sway: 0.0,
            slip: 0.0,
            skidding: 0.0,
            lead: 1.0,
            braking: 0.0,
            eager: 0.0,
            feet: [Foot::default(); 4],
            state: State::Ground,
            charge: 0.0,
            kicks: Vec::new(),
            phase: 0.0,
            coil: 0.0,
            paws: 0,
            rise: 0.0,
            climb: 0.0,
            spring: 0.0,
            pull: GRAVITY,
            run: 0.0,
            gallop: 0.0,
            rhythm: 1.0,
            surge: 0.0,
            sitting: false,
            rested: 0.0,
            pressed: false,
            squash: [0.0; 2],
            landed: 0.0,
            wary: false,
            side: 1.0,
            clock: 0.0,
            backing: 0.0,
            wind: 0.0,
            turning: 0.0,
            room: terrain.buildings.clearance(x, z),
            roaring: None,
            body: Body::default(),
        };
        cat.pitch = cat.slope(terrain);
        for i in 0..4 {
            let [x, z] = cat.under(FEET[i][0], FEET[i][1]);
            let at = [x, terrain.height(x, z), z];
            cat.feet[i] = Foot { at, from: at, phase: WALK_PHASE[i], ..Foot::default() };
        }
        cat
    }

    /// Runs into something at `at` that gives way: it keeps `share` of its speed.
    pub fn stumble(&mut self, share: f32, at: [f32; 3]) {
        let hard = (self.speed / TROT).min(1.0);
        self.speed *= share;
        self.wind = 0.0;
        self.squash[1] -= 5.0 * hard;
        let [fx, fz] = self.forward();
        for i in 0..10 {
            let (sin, cos) = (i as f32 * std::f32::consts::TAU / 10.0).sin_cos();
            let velocity = [fx * self.speed * 0.5 + cos * 7.0, 8.0, fz * self.speed * 0.5 + sin * 7.0];
            self.kicks.push(Kick { at: [at[0], at[1] + 1.0, at[2]], velocity, amount: 2.0 * hard });
        }
    }

    pub fn forward(&self) -> [f32; 2] {
        [-self.yaw.sin(), -self.yaw.cos()]
    }

    /// The way it is going, which in a drift is not the way it faces.
    pub fn course(&self) -> [f32; 2] {
        let yaw = self.yaw + self.slip;
        [-yaw.sin(), -yaw.cos()]
    }

    /// World x and z of a point `right` and `back` of the cat.
    pub fn under(&self, right: f32, back: f32) -> [f32; 2] {
        let (sin, cos) = self.yaw.sin_cos();
        [
            self.at[0] + right * cos + back * sin,
            self.at[2] - right * sin + back * cos,
        ]
    }

    /// A world point as right, up and back of the cat.
    fn local(&self, at: [f32; 3]) -> Vec3 {
        let (sin, cos) = self.yaw.sin_cos();
        let (dx, dz) = (at[0] - self.at[0], at[2] - self.at[2]);
        vec3(dx * cos - dz * sin, at[1] - self.at[1], dx * sin + dz * cos)
    }

    fn world(&self, at: Vec3) -> [f32; 3] {
        let [x, z] = self.under(at.x, at.z);
        [x, self.at[1] + at.y, z]
    }

    /// 0 when all four feet walk, 1 at a full bounding sprint.
    pub fn bounding(&self) -> f32 {
        smoothstep(TROT * 1.1, TROT * 3.0, self.speed)
    }

    /// Fur on end, eyes wide, mouth open, and eyelids shut, each 0 to 1.
    pub fn mood(&self) -> [f32; 4] {
        // A slow blink now and then, but never while it hunts or hisses.
        let t = self.clock.rem_euclid(5.3);
        let blink = (1.0 - ((t - 5.0) / 0.13).abs()).max(0.0) * (1.0 - self.body.eyes);
        [self.body.puff, self.body.eyes, self.body.jaw, blink]
    }

    /// Opens its mouth and roars, if it is on its feet and not already roaring.
    pub fn roar(&mut self) -> bool {
        let able = matches!(self.state, State::Ground | State::Peek { .. });
        let free = able && self.coil == 0.0 && self.roaring.is_none();
        if free {
            self.roaring = Some(0.0);
        }
        free
    }

    /// How hard it is roaring, 0 to 1.
    pub fn roaring(&self) -> f32 {
        self.roaring.map_or(0.0, |t| smoothstep(0.0, 0.25, t) * (1.0 - smoothstep(ROAR - 0.5, ROAR, t)))
    }

    /// Creeps the last steps to `at` and stays there, until [`Cat::leave_window`].
    pub fn peek(&mut self, at: [f32; 2], yaw: f32) {
        self.state = State::Peek { at, yaw };
        self.coil = 0.0;
        self.charge = 0.0;
        self.sitting = false;
    }

    pub fn leave_window(&mut self) {
        if let State::Peek { .. } = self.state {
            self.state = State::Ground;
            self.speed = 0.0;
        }
    }

    /// Metres covered by one full cycle of the legs.
    fn stride(&self) -> f32 {
        let speed = self.speed.abs();
        if speed <= CREEP {
            return CREEP / CADENCE[0];
        }
        // A cat this big gallops slowly, in long strides, until it is flat out.
        let slow = lerp(1.0, 0.72, self.gallop * (1.0 - self.bounding()));
        speed / (lerp(CADENCE[0], CADENCE[1], smoothstep(CREEP, TROT * 0.5, speed)) * slow)
    }

    pub fn step(&mut self, dt: f32, now: f64, drive: Drive, terrain: &Terrain, prints: &mut Prints) {
        self.clock += dt;
        self.wind = (self.wind - dt / 5.0).max(0.0);
        self.landed = (self.landed - dt / 0.45).max(0.0);
        // The renderer may be hidden; do not hoard snow for it.
        if self.kicks.len() > 400 {
            self.kicks.clear();
        }
        match self.state {
            State::Ground => self.on_ground(dt, now, drive, terrain, prints),
            State::Air { time, length } => self.in_air(dt, time, length, now, drive, terrain, prints),
            State::Skid { brake } => self.skid(dt, brake, now, drive, terrain, prints),
            State::Brake => self.brake(dt, now, drive, terrain, prints),
            State::Hiss { time } => self.hiss(dt, time, now, drive, terrain, prints),
            State::Peek { at, yaw } => self.creep_to(dt, at, yaw, now, terrain, prints),
        }
        self.roaring = self.roaring.map(|t| t + dt).filter(|t| *t < ROAR);
        self.pressed = drive.pounce;
        if !matches!(self.state, State::Ground | State::Skid { .. } | State::Brake) {
            self.slip = 0.0;
        }
        let running = self.state == State::Ground && self.speed > RUNNING;
        let sideways = self.slip.sin().abs() * self.speed.abs();
        let slide = if running { (sideways / SLIDING).min(1.0).max(self.braking) } else { 0.0 };
        self.skidding += (slide - self.skidding) * ease(if slide > self.skidding { 14.0 } else { 5.0 }, dt);
        if self.sway.abs() > 0.15 {
            self.lead += (self.sway.signum() - self.lead) * ease(6.0, dt);
        }
        self.room = terrain.buildings.clearance(self.at[0], self.at[2]);
        if self.room < 15.0 {
            for i in 0..4 {
                self.feet[i].at = beside_walls(self.feet[i].at, terrain);
            }
        }
        let grounded = self.state == State::Ground;
        if !grounded {
            self.sitting = false;
            for foot in &mut self.feet {
                foot.swing = None;
            }
        }
        // A cat breaks into a gallop as soon as it runs at all; bounding flat out
        // with everything that goes with it comes much later.
        let galloping = smoothstep(TROT * 0.3, TROT * 0.47, self.speed);
        self.gallop += (galloping - self.gallop) * ease(5.0, dt);
        let rhythm = if grounded { 1.0 } else { 0.0 };
        self.rhythm += (rhythm - self.rhythm) * ease(9.0, dt);

        let [sink, fall] = self.squash;
        let fall = fall + (-90.0 * sink - 13.0 * fall) * dt;
        self.squash = [(sink + fall * dt).clamp(-1.9, 0.5), fall];

        let (mut goal, rate) = self.bearing(drive);
        let roar = self.roaring();
        goal.jaw = goal.jaw.max(0.95 * roar);
        goal.puff = goal.puff.max(0.9 * roar);
        goal.ears = goal.ears.max(0.85 * roar);
        goal.eyes = goal.eyes.max(roar);
        goal.neck += 0.2 * roar;
        goal.gaze += 0.18 * roar;
        self.body.ease(&goal, ease(rate, dt));
    }

    fn on_ground(&mut self, dt: f32, now: f64, drive: Drive, terrain: &Terrain, prints: &mut Prints) {
        let fresh = drive.pounce && !self.pressed;
        if fresh && self.speed > RUNNING {
            self.charge = lerp(0.2, 0.4, self.bounding());
            return self.pounce(terrain);
        }
        // Coil while held, and go when let go; a tap still coils for a moment.
        if fresh || self.coil > 0.0 {
            // A press counts even in a frame that took no time.
            self.coil = (self.coil + dt).max(f32::MIN_POSITIVE);
            let held = ((self.coil - LEAST_COIL) / (FULL_COIL - LEAST_COIL)).clamp(0.0, 1.0);
            self.charge = held;
            if !drive.pounce && self.coil >= LEAST_COIL {
                return self.pounce(terrain);
            }
        }
        let coiling = self.coil > 0.0;

        let top = if drive.sprint && drive.forward > 0.0 {
            SPRINT * (1.0 + 0.2 * self.wind)
        } else if drive.creep {
            CREEP
        } else {
            WALK
        };
        // Uphill the same legs sprint less fast, and downhill a little faster.
        // Taken over the next half second of running, so that bumps do not count.
        let reach = (self.speed * 0.5).max(10.0);
        let [fx, fz] = self.course();
        let rise = terrain.height(self.at[0] + fx * reach, self.at[2] + fz * reach)
            - terrain.height(self.at[0], self.at[2]);
        let slope = if drive.sprint { rise / reach } else { 0.0 };
        let hill = 1.0 / (1.0 + (CLIMBING * slope).max(-0.1));
        let top = (top * hill).min(self.manners(terrain));
        // Let go of the keys at a run and it digs in; pull back and it digs hard.
        let stopping = !coiling && drive.forward <= 0.0 && self.speed > WALK * 1.15;
        self.braking += (f32::from(u8::from(stopping)) - self.braking) * ease(9.0, dt);
        let (target, rate) = if coiling {
            (0.0, 45.0)
        } else {
            // Heavier to stop the faster it goes.
            // Stopping is a slide on locked legs, longer if the keys are only let go.
            let rate = if drive.forward > 0.0 {
                10.0 + self.speed.abs() * 0.6
            } else {
                (8.0 + self.speed.abs() * 0.5) * if drive.forward < 0.0 { 1.5 } else { 1.0 }
            };
            (drive.forward.max(0.0) * top, rate)
        };
        let rate = if target > TROT && target > self.speed {
            // Four seconds from standing to full speed, leaning into it at first.
            self.surge += (SPRINT / 3.8 - self.surge) * ease(4.0, dt);
            self.surge
        } else {
            self.surge = 10.0;
            rate
        };
        let eased = self.speed + (target - self.speed).clamp(-rate * dt, rate * dt);
        // At a gallop the speed comes from the bounds: a shove while the hind
        // paws are down, and coasting until they are down again.
        let thrust = (DRAG * (self.speed * 1.05).min(target) + ((target - self.speed) * 0.9).min(THRUST)).max(0.0);
        let bounded = self.speed + (thrust * push(self.phase) - DRAG * self.speed) * dt;
        // Slowing for something ahead is the forelegs' work, not left to drag.
        let bounded = bounded.min(eased.max(target * 1.1));
        let galloping = if drive.forward > 0.0 && !coiling { self.gallop } else { 0.0 };
        self.speed = lerp(eased, bounded, galloping).max(0.0);

        self.watch_for_water(terrain);
        if self.state == State::Ground {
            self.watch_for_village(terrain);
        }
        if self.state == State::Ground {
            self.watch_for_walls(dt, terrain);
        }
        if self.state != State::Ground {
            return;
        }
        self.steer(dt, drive, 1.0, terrain);
        self.travel(self.speed * dt, terrain);
        self.settle(dt, terrain);

        let still = self.speed.abs() <= 0.05;
        let idle = still && drive.turn == 0.0 && !coiling;
        let pulling = idle && drive.forward < 0.0;
        // Nose to a wall, pulling back walks it backwards.
        let backing = pulling && !self.sitting && self.wall_ahead(8.0, terrain).is_some();
        if backing {
            self.travel(-3.0 * dt, terrain);
        }
        // It stands a moment before it sits.
        self.rested = if pulling && !backing { self.rested + dt } else { 0.0 };
        self.sitting = self.rested > 0.8 || idle && self.sitting && drive.forward <= 0.0;
        if still {
            for foot in &mut self.feet {
                foot.swing = None;
            }
            let (homes, haste) = match (coiling, self.sitting) {
                (true, _) => (COILED, 2.0),
                (_, true) => (SEATED, 2.0),
                _ => (FEET, 1.0),
            };
            self.shuffle(dt, homes, haste, now, terrain, prints);
            return;
        }
        let stride = self.stride();
        let before = self.phase;
        self.phase += self.speed * dt / stride;
        let bounding = self.gallop;
        // A trot has two feet down at any moment, a walk more, a bound fewer.
        let trot = smoothstep(CREEP * 1.2, TROT * 0.42, self.speed);
        let duty = lerp(lerp(0.62, 0.5, trot), 0.3, bounding);
        if self.braking > 0.5 {
            // Forelegs out stiff, haunches down, a furrow behind every paw.
            self.brace(dt, 16.0, BRACED, terrain);
            for i in 0..4 {
                let at = self.feet[i].at;
                // A furrow, not dots.
                let gone = self.speed * dt;
                let along = self.at[0] * self.forward()[0] + self.at[2] * self.forward()[1];
                if (along / 0.7).floor() != ((along - gone) / 0.7).floor() {
                    prints.push(Print { x: at[0], z: at[2], yaw: self.yaw, time: now, kind: Kind::Paw });
                }
                self.feet[i].swing = None;
                let push = if i < 2 { 1.0 } else { 0.5 };
                self.throw(at, [0.55, 5.0], push * (self.speed / 25.0).min(1.6) * dt * 26.0);
            }
            return;
        }
        // Scrabbling for grip, the legs go round faster than the snow goes by.
        self.phase += self.skidding * 1.4 * dt;
        for i in 0..4 {
            self.step_foot(i, dt, stride, duty, now, terrain, prints);
        }
        if self.skidding > 0.25 {
            // Snow sprayed off the outside of the turn.
            let [fx, fz] = self.course();
            let fast = self.speed.min(30.0);
            for i in 0..4 {
                let at = self.feet[i].at;
                if at[1] < terrain.height(at[0], at[2]) + 0.15 {
                    let amount = self.skidding * dt * 22.0;
                    self.kicks.push(Kick { at, velocity: [fx * fast * 0.6, 5.0, fz * fast * 0.6], amount });
                }
            }
        }
        // Two craters a bound, where the back feet and then the front drive in.
        if self.bounding() > 0.4 && (before * 2.0).floor() != (self.phase * 2.0).floor() {
            let [x, z] = self.under(0.0, 0.0);
            prints.push(Print { x, z, yaw: self.yaw, time: now, kind: Kind::Crater });
            let at = [x, terrain.height(x, z), z];
            self.throw(at, [0.15, 9.0], 1.5 + 2.5 * bounding);
        }
    }

    fn steer(&mut self, dt: f32, drive: Drive, grip: f32, terrain: &Terrain) {
        // On the spot, the cat pivots with small steps. Pulling back at a run
        // throws the hindquarters round: a skidding hairpin.
        let speed = self.speed.abs();
        let hairpin = if drive.forward < 0.0 { 1.3 * smoothstep(CREEP * 2.0, TROT * 0.4, speed) } else { 0.0 };
        let turn = -drive.turn * (2.0 + hairpin) * grip / (1.0 + speed / 50.0)
            * lerp(0.6, 1.0, smoothstep(0.0, 1.5, speed));
        let was = self.place();
        let asked = -drive.turn * (1.0 - (self.sway.abs() / 1.0).min(1.0));
        self.eager += (asked - self.eager) * ease(12.0, dt);
        self.yaw += turn * dt;
        // The momentum comes round after: all at once at a walk or among houses,
        // and in a long slide at a run over open snow.
        let open = self.open(terrain);
        let loose = smoothstep(WALK * 1.1, TROT * 0.5, speed) * open;
        let hold = lerp(30.0, if drive.forward < 0.0 { 1.6 } else { 2.8 }, loose);
        self.slip = (self.slip - turn * dt * loose).clamp(-1.2, 1.2);
        self.slip -= self.slip * ease(hold, dt);
        self.turning = turn;
        if turn != 0.0 {
            self.pivot(was, terrain);
        }
        let pinned = self.squeeze(was, terrain).is_err();
        if turn == 0.0 {
            self.backing = 0.0;
        } else if pinned {
            self.backing = 1.2;
        }
        if self.backing > 0.0 {
            // No room to turn between these walls: back out until there is.
            self.backing -= dt;
            self.speed = 0.0;
            self.travel(-3.0 * dt, terrain);
        }
        self.sway += (turn - self.sway) * ease(4.0, dt);
    }

    /// Where turning on the spot would put part of the body into a wall, turns
    /// about whichever part of it clears the wall best, so that a house beside
    /// it does not shove it backwards.
    fn pivot(&mut self, was: [f32; 3], terrain: &Terrain) {
        let depth = |cat: &Cat| cat.stuck(terrain).map_or(0.0, |(depth, ..)| depth);
        let mut least = depth(self);
        if least == 0.0 {
            return;
        }
        let (sin, cos) = was[2].sin_cos();
        let (new_sin, new_cos) = self.yaw.sin_cos();
        let mut best = [self.at[0], self.at[2]];
        for back in PIVOTS {
            self.at[0] = was[0] + back * (sin - new_sin);
            self.at[2] = was[1] + back * (cos - new_cos);
            let here = depth(self);
            if here < least && !terrain.is_sea(self.at[0], self.at[2]) {
                (least, best) = (here, [self.at[0], self.at[2]]);
            }
        }
        [self.at[0], self.at[2]] = best;
    }

    /// 0 among houses, where it keeps its feet, and 1 out on open snow.
    fn open(&self, terrain: &Terrain) -> f32 {
        let village = terrain.buildings.village_ahead(self.at[0], self.at[2], self.forward());
        let near = village.map_or(1.0, |away| smoothstep(0.0, 30.0, away));
        near * smoothstep(8.0, 20.0, self.room)
    }

    fn place(&self) -> [f32; 3] {
        [self.at[0], self.at[2], self.yaw]
    }

    /// How deep the body is in a wall, the way out, and which part of it.
    fn stuck(&self, terrain: &Terrain) -> Option<(f32, [f32; 2], f32)> {
        TRUNK
            .iter()
            .filter_map(|back| {
                let [x, z] = self.under(0.0, *back);
                let (d, out) = terrain.buildings.nearest(x, z)?;
                (d < GIRTH).then_some((GIRTH - d, out, *back))
            })
            .max_by(|a, b| a.0.total_cmp(&b.0))
    }

    /// Pushes the body straight out of any wall it has moved into. If there is no
    /// room, it goes back where it `was`, so that it is never inside a building.
    /// Returns the wall its front met.
    fn squeeze(&mut self, was: [f32; 3], terrain: &Terrain) -> Result<Option<[f32; 2]>, ()> {
        let mut met = None;
        for _ in 0..12 {
            let Some((depth, out, back)) = self.stuck(terrain) else {
                if met.is_some() && terrain.is_sea(self.at[0], self.at[2]) {
                    break;
                }
                return Ok(met.filter(|(_, back)| *back < 0.0).map(|(out, _)| out));
            };
            self.at[0] += out[0] * (depth + 1e-3);
            self.at[2] += out[1] * (depth + 1e-3);
            met = Some((out, back));
        }
        [self.at[0], self.at[2], self.yaw] = was;
        Err(())
    }

    /// Moves along the heading, but never into the water. Cats do not swim.
    /// Buildings turn it aside, and it slides along the wall.
    fn travel(&mut self, distance: f32, terrain: &Terrain) {
        let near = terrain.buildings.nearest(self.at[0], self.at[2]).is_some();
        let count = if near { (distance.abs() / 0.8).ceil().max(1.0) } else { 1.0 };
        let part = distance / count;
        let mut gone = 0.0;
        for _ in 0..count as usize {
            let was = self.place();
            let [fx, fz] = self.course();
            let (x, z) = (self.at[0] + fx * part, self.at[2] + fz * part);
            if terrain.is_sea(x, z) {
                self.speed = 0.0;
                return;
            }
            self.at[0] = x;
            self.at[2] = z;
            if !near {
                return;
            }
            let Ok(met) = self.squeeze(was, terrain) else {
                break;
            };
            gone += (self.at[0] - was[0]) * fx + (self.at[2] - was[1]) * fz;
            if let Some([nx, nz]) = met {
                // Turn along the wall, unless it is square ahead or the player
                // is turning the other way.
                let turn = (nz * -fx + nx * fz) * 0.3 * part.abs();
                if turn * self.turning >= 0.0 {
                    let was = self.place();
                    self.yaw += turn;
                    let _ = self.squeeze(was, terrain);
                }
            }
        }
        if distance > 1e-4 {
            self.speed *= (gone / distance).clamp(0.0, 1.0);
        }
    }

    /// The first wall on the way it is heading, turning as it turns now: metres
    /// to it, the way out of it, and the height of its roof.
    fn wall_ahead(&self, range: f32, terrain: &Terrain) -> Option<(f32, [f32; 2], f32)> {
        let bend = self.sway / self.speed.max(4.0);
        let [mut x, mut z] = [self.at[0], self.at[2]];
        let (mut yaw, mut gone) = (self.yaw + self.slip, 0.0);
        while gone < range {
            let near = terrain.buildings.nearest(x, z);
            if let Some((d, out)) = near
                && d < GIRTH - 0.05
            {
                let top = terrain.buildings.roof(x, z, GIRTH)?;
                return Some((gone, out, top));
            }
            let pace = near.map_or(crate::buildings::NEAR, |(d, _)| d - GIRTH).clamp(0.15, 18.0);
            yaw += bend * pace;
            x -= yaw.sin() * pace;
            z -= yaw.cos() * pace;
            gone += pace;
        }
        None
    }

    /// The most speed that is polite here: slower near a village, slower still
    /// beside a wall in one.
    fn manners(&self, terrain: &Terrain) -> f32 {
        match terrain.buildings.village_ahead(self.at[0], self.at[2], self.forward()) {
            None => f32::MAX,
            Some(0.0) => lerp(CREEP, VISITING, smoothstep(2.5, 5.0, self.room)),
            Some(away) if self.speed > LEAPING => {
                (VISITING * VISITING + 2.0 * BRAKE * away).sqrt().max(LEAPING)
            }
            Some(away) => (VISITING * VISITING + 2.0 * 6.0 * away).sqrt(),
        }
    }

    /// Starts the long skid that ends at the edge of a village.
    fn watch_for_village(&mut self, terrain: &Terrain) {
        if self.speed > LEAPING && self.village_pull(terrain).is_some_and(|pull| pull >= BRAKE) {
            self.side = self.lean();
            self.coil = 0.0;
            self.charge = 0.0;
            self.state = State::Brake;
        }
    }

    /// How hard it must brake to be slow enough at the edge of the village ahead.
    fn village_pull(&self, terrain: &Terrain) -> Option<f32> {
        let away = terrain.buildings.village_ahead(self.at[0], self.at[2], self.forward())?;
        Some((self.speed * self.speed - VISITING * VISITING) / (2.0 * away.max(0.5)))
    }

    /// Leaps what is ahead at speed, and slows down for it otherwise.
    fn watch_for_walls(&mut self, dt: f32, terrain: &Terrain) {
        if self.speed < 0.5 {
            return;
        }
        let Some((away, [nx, nz], top)) = self.wall_ahead(self.speed * 0.8 + 14.0, terrain) else {
            return;
        };
        let nose = (away + TRUNK[3] - 0.3).max(0.0);
        if self.speed > LEAPING {
            // As late as an easy spring over that roof allows.
            let height = (top + OVER - self.at[1]).max(2.0);
            let spring = (2.0 * GRAVITY * (height + 1.5)).sqrt().max(26.0);
            let climb = PUSH + (spring - (spring * spring - 2.0 * GRAVITY * height).sqrt()) / GRAVITY;
            if nose > self.speed * (climb + 0.06) + 3.0 || self.vault(spring, terrain) {
                return;
            }
        }
        let [fx, fz] = self.forward();
        let square = (nx * fx + nz * fz).powi(2);
        // Turning away from a wall, it stops pushing at it and backs out.
        let slide = if self.turning != 0.0 && square > 0.2 { 0.0 } else { 8.0 * (1.0 - square) };
        let most = (2.0 * 25.0 * nose).sqrt() + slide;
        if self.speed > most {
            self.speed = (self.speed - 70.0 * dt).max(most);
        }
    }

    /// Leaps whatever is ahead of it, if there is a leap that clears it.
    fn vault(&mut self, spring: f32, terrain: &Terrain) -> bool {
        self.run = self.speed;
        let hurdles = self.hurdles(self.speed.max(50.0) * 4.0, terrain);
        let Some([speed, length]) = self.find_leap(spring, self.speed, &hurdles, terrain) else {
            return false;
        };
        self.charge = 0.4;
        self.leave(speed, length);
        true
    }

    /// Every building the body would pass over on a straight line ahead.
    fn hurdles(&self, range: f32, terrain: &Terrain) -> Vec<Hurdle> {
        let at = [self.at[0], self.at[2]];
        let [fx, fz] = self.forward();
        let mut found = Vec::new();
        for b in terrain.buildings.beside(at, [fx, fz], range) {
            let [w, l, ..] = b.kind.size();
            let reach = w.hypot(l) * 0.5 + GIRTH + 0.1;
            let (dx, dz) = (b.x - at[0], b.z - at[1]);
            let middle = dx * fx + dz * fz;
            if (dx * fz - dz * fx).abs() > reach || middle < -reach {
                continue;
            }
            let near = |d: &f32| b.away(at[0] + fx * d, at[1] + fz * d).0 < GIRTH + 0.02;
            let steps = (reach / 0.25).ceil() as i32;
            let mut along = (-steps..=steps).map(|i| middle + i as f32 * 0.25).filter(near);
            if let Some(from) = along.next() {
                let to = along.last().unwrap_or(from);
                if to > -TRUNK[0] {
                    found.push(Hurdle { from: from - 0.25, to: to + 0.25, top: b.top() });
                }
            }
        }
        found
    }

    /// Whether the leap that `take_off` just worked out is over every roof, and
    /// comes down on clear, dry snow with time to slow down for a village.
    fn safe(&self, speed: f32, length: f32, hurdles: &[Hurdle], terrain: &Terrain) -> bool {
        let ends = speed * length;
        let [fx, fz] = self.forward();
        let ahead = |d: f32| (self.at[0] + fx * d, self.at[2] + fz * d);
        let wet = [-2.0, 0.0, 4.0, 8.0 + speed * 0.05].iter().any(|past| {
            let (x, z) = ahead((ends + past).max(0.0));
            terrain.is_sea(x, z)
        });
        if wet {
            return false;
        }
        let (x, z) = ahead(ends);
        if speed > 50.0
            && let Some(away) = terrain.buildings.village_ahead(x, z, [fx, fz])
            && speed * speed > 2.0 * HARDEST * 0.8 * away
        {
            return false;
        }
        let height = |t: f32| {
            let free = (t - PUSH).max(0.0);
            let pushed = self.spring * PUSH / 3.0 * (t / PUSH).min(1.0).powi(3);
            self.at[1] + self.climb * t + pushed + (self.spring - 0.5 * self.pull * free) * free
        };
        hurdles.iter().all(|h| {
            // It may land a frame late.
            let under = h.to > ends - TRUNK[0] - 0.5 && h.from < ends - TRUNK[3] + speed * 0.05 + 0.5;
            if under || h.from > ends {
                return !under;
            }
            let on = (h.from - 5.5).max(0.0) / speed;
            let off = ((h.to + 4.0) / speed).min(length);
            height(on) > h.top + OVER && height(off) > h.top + OVER
        })
    }

    /// The nearest leap to the one asked for that is safe: its speed and length.
    /// One with room to run before the next building is better still.
    fn find_leap(
        &mut self,
        spring: f32,
        want: f32,
        hurdles: &[Hurdle],
        terrain: &Terrain,
    ) -> Option<[f32; 2]> {
        let mut second = None;
        for more in [1.0, 1.2, 1.45, 1.75, 2.1] {
            let spring = (spring * more).min(56.0);
            for share in [1.0, 1.15, 0.85, 1.4, 0.7, 1.8, 0.55, 2.3] {
                let want = (want * share).min(SPRINT * 1.15);
                if want < 6.0 {
                    continue;
                }
                let [speed, length] = self.take_off(spring, want, terrain);
                if !self.safe(speed, length, hurdles, terrain) {
                    continue;
                }
                let ends = speed * length;
                let roomy = hurdles.iter().all(|h| h.from < ends || h.from > ends + speed * 0.7 + 8.0);
                if roomy {
                    return Some([speed, length]);
                }
                second.get_or_insert((spring, want));
            }
        }
        second.map(|(spring, want)| self.take_off(spring, want, terrain))
    }

    /// The long skid into a village. It can be steered, and steered away from.
    fn brake(
        &mut self,
        dt: f32,
        now: f64,
        drive: Drive,
        terrain: &Terrain,
        prints: &mut Prints,
    ) {
        let pull = self.village_pull(terrain);
        self.watch_for_water(terrain);
        if self.state != State::Brake {
            return;
        }
        self.plough(dt, pull.unwrap_or(0.0).clamp(BRAKE * 0.6, HARDEST), 0.9, now, drive, terrain, prints);
        // Slow enough, or no longer going there.
        if pull.is_none() || self.speed <= VISITING * 1.05 {
            self.state = State::Ground;
        }
    }

    /// Which way to swing round in a skid: the way it is turning already.
    fn lean(&self) -> f32 {
        if self.sway.abs() > 0.1 {
            self.sway.signum()
        } else if self.at[0].sin() > 0.0 {
            1.0
        } else {
            -1.0
        }
    }

    fn settle(&mut self, dt: f32, terrain: &Terrain) {
        let front = self.under(0.0, FEET[0][1]);
        let back = self.under(0.0, FEET[2][1]);
        let ground = 0.5
            * (terrain.height(front[0], front[1]) + terrain.height(back[0], back[1]));
        // Settle over small bumps at a walk; hug the ground at speed.
        let settle = ease(12.0 + self.speed.abs(), dt);
        self.at[1] += (ground - self.at[1]) * settle;
        self.ground = self.at[1];
        self.pitch += (self.slope(terrain) - self.pitch) * settle;
    }

    /// Metres to the water straight ahead, if there is any within `range`.
    fn sea_ahead(&self, range: f32, terrain: &Terrain) -> Option<f32> {
        let [fx, fz] = self.course();
        let count = (range / 1.0).ceil().clamp(4.0, 60.0) as usize;
        (1..=count).map(|i| range * i as f32 / count as f32).find(|d| {
            terrain.is_sea(self.at[0] + fx * d, self.at[2] + fz * d)
        })
    }

    fn watch_for_water(&mut self, terrain: &Terrain) {
        if self.wary && self.sea_ahead(16.0, terrain).is_none() {
            self.wary = false;
        }
        if self.speed <= 0.05 {
            return;
        }
        let Some(away) = self.sea_ahead(self.speed * 0.55 + SHY + 1.0, terrain) else {
            return;
        };
        if self.wary {
            // It will go and look, with its nose just over the edge.
            self.speed = self.speed.min(((away - 4.6) * 1.5).max(0.0));
            return;
        }
        self.side = self.lean();
        self.coil = 0.0;
        self.charge = 0.0;
        self.state = if self.speed < CREEP * 1.2 {
            State::Hiss { time: 0.0 }
        } else {
            State::Skid { brake: self.speed * self.speed / (2.0 * (away - SHY).max(0.5)) }
        };
    }

    fn skid(
        &mut self,
        dt: f32,
        brake: f32,
        now: f64,
        drive: Drive,
        terrain: &Terrain,
        prints: &mut Prints,
    ) {
        self.plough(dt, brake, 0.6, now, drive, terrain, prints);
        let clear = self.sea_ahead(self.speed * 0.55 + SHY + 1.0, terrain).is_none();
        if self.speed < 0.6 {
            self.state = State::Hiss { time: 0.0 };
        } else if clear && drive.turn != 0.0 {
            self.state = State::Ground;
        }
    }

    /// Slows down with all four feet braced, ploughing up the snow.
    #[allow(clippy::too_many_arguments)]
    fn plough(
        &mut self,
        dt: f32,
        brake: f32,
        grip: f32,
        now: f64,
        drive: Drive,
        terrain: &Terrain,
        prints: &mut Prints,
    ) {
        self.steer(dt, drive, grip, terrain);
        let before = self.speed;
        self.speed = (self.speed - brake * dt).max(0.0);
        self.travel((before + self.speed) * 0.5 * dt, terrain);
        self.settle(dt, terrain);
        self.brace(dt, 14.0, BRACED, terrain);
        let travelled = self.phase;
        self.phase += self.speed * dt / 1.6;
        for i in 0..4 {
            let at = self.feet[i].at;
            if travelled.floor() != self.phase.floor() {
                prints.push(Print { x: at[0], z: at[2], yaw: self.yaw, time: now, kind: Kind::Paw });
            }
            let push = if i < 2 { 1.0 } else { 0.5 };
            self.throw(at, [0.55, 5.0], push * (self.speed / 25.0).min(1.6) * dt * 26.0);
        }
    }

    fn hiss(
        &mut self,
        dt: f32,
        time: f32,
        now: f64,
        drive: Drive,
        terrain: &Terrain,
        prints: &mut Prints,
    ) {
        self.speed = 0.0;
        self.sway -= self.sway * ease(4.0, dt);
        let after = time + dt;
        self.state = State::Hiss { time: after };
        if after < RECOIL {
            // All four feet leave the snow at once, backwards.
            self.travel(-7.5 * dt, terrain);
            self.settle(dt, terrain);
            let height = 1.1 * (PI * after / RECOIL).sin();
            self.brace(dt, 16.0, ARCHED, terrain);
            for foot in &mut self.feet {
                foot.at[1] += height;
                foot.curl = 0.5 * height;
            }
            return;
        }
        if time < RECOIL {
            for i in 0..4 {
                self.plant(i, now, terrain, prints);
                self.throw(self.feet[i].at, [0.0, 4.0], 0.8);
            }
            self.squash[1] = -4.0;
        }
        self.settle(dt, terrain);
        let slewed = self.turned(ARCHED);
        self.shuffle(dt, slewed, 1.6, now, terrain, prints);
        let bored = drive.turn != 0.0 || drive.forward < 0.0 || drive.pounce;
        if after > HISS || bored && after > 0.8 {
            self.state = State::Ground;
            self.wary = true;
        }
    }

    /// Steps over to a place and a heading, and settles there.
    fn creep_to(
        &mut self,
        dt: f32,
        at: [f32; 2],
        yaw: f32,
        now: f64,
        terrain: &Terrain,
        prints: &mut Prints,
    ) {
        self.speed = 0.0;
        self.sway -= self.sway * ease(4.0, dt);
        let was = self.place();
        let turn = (yaw - self.yaw + PI).rem_euclid(TAU) - PI;
        self.yaw += (turn * ease(6.0, dt)).clamp(-3.0 * dt, 3.0 * dt);
        let (dx, dz) = (at[0] - self.at[0], at[1] - self.at[2]);
        let share = ease(4.0, dt).min(8.0 * dt / dx.hypot(dz).max(1e-3));
        self.at[0] += dx * share;
        self.at[2] += dz * share;
        let _ = self.squeeze(was, terrain);
        self.settle(dt, terrain);
        self.shuffle(dt, FEET, 2.4, now, terrain, prints);
    }

    /// Foot positions turned with the body when it stands askew.
    fn turned(&self, homes: [[f32; 2]; 4]) -> [[f32; 2]; 4] {
        homes.map(|[x, z]| {
            let p = Quat::from_rotation_y(self.body.slew) * vec3(x, 0.0, z);
            [p.x, p.z]
        })
    }

    /// Slides the feet towards a stance, along the snow.
    fn brace(&mut self, dt: f32, rate: f32, homes: [[f32; 2]; 4], terrain: &Terrain) {
        let homes = self.turned(homes);
        for i in 0..4 {
            let mut p = self.local(self.feet[i].at);
            p += (vec3(homes[i][0], p.y, homes[i][1]) - p) * ease(rate, dt);
            let [x, _, z] = self.world(p);
            let at = beside_walls([x, terrain.height(x, z), z], terrain);
            let foot = &mut self.feet[i];
            foot.at = at;
            foot.from = foot.at;
            foot.step = 0.0;
            foot.curl -= (foot.curl + 0.15) * ease(rate, dt);
        }
    }

    fn pounce(&mut self, terrain: &Terrain) {
        let power = self.charge;
        let spring = lerp(12.0, 24.0, power);
        self.run = self.speed;
        let mut want = (self.speed + 3.0 * power).max(lerp(10.0, 32.0, power));
        // Look before leaping: never into the water, nor so close it slides in,
        // nor onto a roof.
        let hurdles = self.hurdles(want * 5.0, terrain);
        let [mut speed, mut length] = self.take_off(spring, want, terrain);
        if !hurdles.is_empty() && !self.safe(speed, length, &hurdles, terrain) {
            if let Some([speed, length]) = self.find_leap(spring, want, &hurdles, terrain) {
                return self.leave(speed, length);
            }
            [speed, length] = self.take_off(spring, want, terrain);
        }
        while want > 0.0 && !self.safe(speed, length, &hurdles, terrain) {
            want = if want < 2.0 { 0.0 } else { want * 0.93 };
            [speed, length] = self.take_off(spring, want, terrain);
        }
        self.leave(speed, length);
    }

    /// Goes, on the leap that `take_off` worked out.
    fn leave(&mut self, speed: f32, length: f32) {
        self.speed = speed;
        self.coil = 0.0;
        self.state = State::Air { time: 0.0, length };
    }

    /// Sets up a leap that would go forward at `want` on the flat. The legs give it
    /// the same push on any ground, so whatever a hill takes to climb comes out of
    /// its speed, and the hill comes up to meet it sooner.
    /// Returns m/s forward, and the seconds until it lands.
    fn take_off(&mut self, spring: f32, want: f32, terrain: &Terrain) -> [f32; 2] {
        let hop = PUSH + 2.0 * spring / GRAVITY;
        let [fx, fz] = self.forward();
        let end = terrain.height(self.at[0] + fx * want * hop, self.at[2] + fz * want * hop);
        let ahead = (end - self.at[1]) / (want * hop).max(1.0);
        self.pull = GRAVITY;
        if ahead <= 0.0 {
            // A sprint hugs the ground downhill; anything slower drops off it.
            self.climb = ahead * want * self.bounding();
            self.rise = self.climb;
            self.spring = spring;
            let length = self.flight(want, terrain);
            if length > hop * 0.5 {
                return [want, length];
            }
        }
        let here = self.slope(terrain).tan().max(0.0);
        let mut steep = ahead.max(0.0);
        loop {
            // Already running, it has no push to spare for going faster uphill.
            let level = if self.run > RUNNING {
                lerp(want, want.min(self.run), smoothstep(0.0, 0.25, steep))
            } else {
                want
            } / (1.0 + steep);
            self.spring = (spring - level * steep).max(spring * 0.55);
            // Forward and climbing together carry no more than it brought along.
            let brought = level * level + (self.run * here).powi(2);
            let (a, b) = (1.0 + steep * steep, steep * self.spring);
            let speed = (((b * b + a * brought).sqrt() - b) / a).min(level);
            self.climb = speed * steep;
            self.rise = self.climb;
            self.pull = GRAVITY;
            let mut length = self.flight(speed, terrain);
            // A ridge in the way: go up more steeply, and so more slowly.
            if length < hop * 0.5 && steep < ahead + 1.0 {
                steep += 0.02;
                continue;
            }
            // Over the top of one it comes back down to the snow and does not sail off.
            while length > hop * 1.3 && self.pull < GRAVITY * 6.0 {
                self.pull *= 1.15;
                length = self.flight(speed, terrain);
            }
            return [speed, length];
        }
    }

    /// m/s upwards, `time` seconds into a leap: the hind legs build it up, and then
    /// it falls away.
    fn rising(&self, time: f32) -> f32 {
        let spring = if time < PUSH {
            self.spring * (time / PUSH).powi(2)
        } else {
            self.spring - self.pull * (time - PUSH)
        };
        self.climb + spring
    }

    /// Height a leap reaches at `time`, from `y` a moment `dt` before.
    fn ascend(&self, y: f32, time: f32, dt: f32, ground: f32) -> f32 {
        let y = y + (self.rising(time - dt) + self.rising(time)) * 0.5 * dt;
        if time <= PUSH { y.max(ground) } else { y }
    }

    /// Seconds a leap at `speed` stays up, over this ground.
    fn flight(&self, speed: f32, terrain: &Terrain) -> f32 {
        const DT: f32 = 1.0 / 60.0;
        let [fx, fz] = self.forward();
        let (mut time, mut y) = (0.0, self.at[1]);
        while time < 12.0 {
            time += DT;
            let d = speed * time;
            let ground = terrain.height(self.at[0] + fx * d, self.at[2] + fz * d);
            y = self.ascend(y, time, DT, ground);
            if time > PUSH && y <= ground {
                break;
            }
        }
        time
    }

    #[allow(clippy::too_many_arguments)]
    fn in_air(
        &mut self,
        dt: f32,
        time: f32,
        length: f32,
        now: f64,
        drive: Drive,
        terrain: &Terrain,
        prints: &mut Prints,
    ) {
        let time = time + dt;
        self.state = State::Air { time, length };
        self.sway -= self.sway * ease(3.0, dt);
        let dry = self.at;
        let feet = self.feet.map(|foot| self.local(foot.at));
        let [fx, fz] = self.forward();
        self.at[0] += fx * self.speed * dt;
        self.at[2] += fz * self.speed * dt;
        self.ground = terrain.height(self.at[0], self.at[2]);
        self.at[1] = self.ascend(self.at[1], time, dt, self.ground);
        self.rise = self.rising(time);
        let slope = self.slope(terrain);
        self.pitch += (slope - self.pitch) * ease(4.0, dt);

        let u = (time / length).min(1.0);
        let push = time / PUSH;
        if push >= GATHER && push - dt / PUSH < GATHER {
            for i in 2..4 {
                self.throw(self.feet[i].at, [-0.3, 7.0], 1.0 + 3.0 * self.charge);
            }
        }
        // Forepaws are carried by the chest and hind ones by the hips, however far
        // those tip; landing ones look for the ground.
        let pose = self.pose();
        let bones = rig::solve(&pose);
        let rest = |i: usize, p: Vec3| {
            bones[if i < 2 { rig::CHEST } else { rig::PELVIS }].transform_point3(p)
        };
        let snow = |x: f32, up: f32, z: f32| vec3(x, up - z * self.pitch.tan(), z);
        // Climbing, the forelegs have less far to reach and stay folded for longer.
        let steep = smoothstep(0.05, 0.45, self.pitch);
        for i in 0..4 {
            let side = FEET[i][0];
            let mut p = feet[i];
            let curl;
            if i < 2 {
                // Wrists folded up against the chest, then out for the landing.
                let tuck = rest(i, vec3(side * 0.65, lerp(2.7, 2.95, steep), lerp(-2.5, -2.4, steep)));
                let fly = rest(i, vec3(side * 0.8, 2.0, -4.3));
                let land = snow(side, 0.0, -3.5);
                let out = smoothstep(lerp(0.48, 0.6, steep), lerp(0.76, 0.84, steep), u);
                let down = smoothstep(0.72, 0.98, u);
                let fold = 1.0 - (pose.tilt - pose.arch) / 1.5;
                p += (tuck.lerp(fly, out).lerp(land, down) - p) * ease(20.0, dt);
                curl = lerp(fold.clamp(0.1, 1.2), 0.2, out) - 0.4 * down;
            } else if push < 1.0 {
                // In under the belly, then down and back until the leg is straight.
                if push < GATHER {
                    p.z += (0.9 - p.z) * ease(40.0, dt);
                } else {
                    let back = lerp(0.9, 4.9, smoothstep(GATHER, 1.0, push));
                    p.z = (p.z + self.speed * dt).min(back);
                }
                let [x, _, z] = self.world(p);
                p.y = terrain.height(x, z) - self.at[1];
                let hip = rest(i, rig::on_side(rig::HIND_AT[0], i - 2));
                p = hip + (p - hip).clamp_length_max(HIND_LEG);
                curl = -0.4 * smoothstep(GATHER, 1.0, push);
            } else {
                // Left trailing at full stretch, then drawn up and through.
                // Uphill that is along the slope and not hanging straight down.
                let trail = rest(i, vec3(side * 0.85, lerp(0.9, 2.3, steep), lerp(5.2, 5.6, steep)));
                let tuck = rest(i, vec3(side, 1.7, 1.4));
                let land = snow(side * 1.1, 0.75, 0.7);
                let draw = smoothstep(0.36, 0.68, u);
                let down = smoothstep(0.75, 1.0, u);
                p += (trail.lerp(tuck, draw).lerp(land, down) - p) * ease(17.0, dt);
                curl = lerp(0.75, 0.5, draw) - 0.4 * down;
            }
            self.feet[i].at = self.world(p);
            // Paws clear the snow until it is time to land.
            let [x, y, z] = self.feet[i].at;
            self.feet[i].at[1] = y.max(terrain.height(x, z));
            self.feet[i].curl += (curl - self.feet[i].curl) * ease(20.0, dt);
        }

        // A hill can come up to meet it before it starts to fall.
        if time > PUSH && self.at[1] <= self.ground {
            if terrain.is_sea(self.at[0], self.at[2]) {
                self.at = dry;
            }
            self.land(now, drive, terrain, prints);
        }
    }

    fn land(&mut self, now: f64, drive: Drive, terrain: &Terrain, prints: &mut Prints) {
        let fall = (self.speed * self.pitch.tan() - self.rise).max(0.0);
        self.at[1] = terrain.height(self.at[0], self.at[2]);
        self.ground = self.at[1];
        self.state = State::Ground;
        self.landed = 1.0;
        self.squash[1] = -(fall * 0.62).min(19.0);
        // What a hill took out of a running jump has to be run up again.
        let kept = if self.run > RUNNING { self.speed.min(self.run) } else { self.speed * 0.7 };
        self.speed = if drive.forward > 0.0 && drive.sprint {
            kept * 0.75
        } else if drive.forward > 0.0 {
            kept * 0.7
        } else {
            kept * 0.35
        };
        let [fx, fz] = self.forward();
        if let Some(away) = terrain.buildings.village_ahead(self.at[0], self.at[2], [fx, fz]) {
            let most = (VISITING * VISITING + 2.0 * HARDEST * away).sqrt();
            self.speed = self.speed.min(most);
        }
        // Forefeet first; the hind feet are still swinging in.
        for i in 0..4 {
            if i < 2 {
                self.plant(i, now, terrain, prints);
                self.throw(self.feet[i].at, [0.35, 5.0], 0.6 + fall * 0.06);
            } else {
                self.feet[i].from = self.feet[i].at;
            }
        }
        if fall > 20.0 {
            let [x, z] = self.under(0.0, -1.5);
            prints.push(Print { x, z, yaw: self.yaw, time: now, kind: Kind::Crater });
        }
        // Forefeet down now, and the hind legs next to drive.
        self.phase = self.phase.floor() + 0.75;
        self.charge = 0.0;
        self.wary = false;
    }

    fn plant(&mut self, i: usize, now: f64, terrain: &Terrain, prints: &mut Prints) {
        let foot = &mut self.feet[i];
        foot.at[1] = terrain.height(foot.at[0], foot.at[2]);
        foot.from = foot.at;
        foot.step = 0.0;
        foot.swing = None;
        foot.curl = 0.0;
        self.paws += 1;
        let at = foot.at;
        if self.gallop > 0.3 {
            // Each paw of a gallop bursts the snow, which is carried some of the way.
            let [fx, fz] = self.forward();
            let along = self.speed * 0.55;
            let amount = self.gallop * if i < 2 { 0.35 } else { 0.6 };
            self.kicks.push(Kick { at, velocity: [fx * along, 3.5, fz * along], amount });
        }
        prints.push(Print {
            x: at[0],
            z: at[2],
            yaw: self.yaw,
            time: now,
            kind: Kind::Paw,
        });
    }

    /// Throws snow from `at`: `lean` along the heading as a share of speed, and up.
    fn throw(&mut self, at: [f32; 3], [lean, up]: [f32; 2], amount: f32) {
        let [fx, fz] = self.forward();
        let along = lean * self.speed.min(40.0);
        self.kicks.push(Kick { at, velocity: [fx * along, up, fz * along], amount });
    }

    /// Steps feet back under the body one or two at a time, without going anywhere.
    fn shuffle(
        &mut self,
        dt: f32,
        homes: [[f32; 2]; 4],
        haste: f32,
        now: f64,
        terrain: &Terrain,
        prints: &mut Prints,
    ) {
        for i in 0..4 {
            let [x, z] = self.under(homes[i][0], homes[i][1]);
            let home = [x, terrain.height(x, z), z];
            let foot = self.feet[i];
            if foot.step > 0.0 {
                let step = foot.step + dt * haste / 0.26;
                if step >= 1.0 {
                    self.feet[i].at = home;
                    self.plant(i, now, terrain, prints);
                    continue;
                }
                let t = smoothstep(0.0, 1.0, step);
                let foot = &mut self.feet[i];
                foot.at = [0, 1, 2].map(|k| lerp(foot.from[k], home[k], t));
                foot.at[1] += 0.45 * (PI * step).sin();
                foot.curl = 0.6 * (PI * step).sin();
                foot.step = step;
                continue;
            }
            let snow = terrain.height(foot.at[0], foot.at[2]);
            let astray = (foot.at[0] - x).hypot(foot.at[2] - z);
            let hanging = foot.at[1] > snow + 0.02;
            let busy = (0..4).filter(|j| self.feet[*j].step > 0.0).count();
            if hanging || astray > 0.4 && (busy as f32) < haste {
                self.feet[i].from = foot.at;
                self.feet[i].step = 1e-3;
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn step_foot(
        &mut self,
        i: usize,
        dt: f32,
        stride: f32,
        duty: f32,
        now: f64,
        terrain: &Terrain,
        prints: &mut Prints,
    ) {
        let trot = smoothstep(CREEP * 1.2, TROT * 0.42, self.speed);
        let mirrored = BOUND_PHASE[i ^ 1];
        let gallop = lerp(mirrored, BOUND_PHASE[i], 0.5 + 0.5 * self.lead);
        let offset = lerp(lerp(WALK_PHASE[i], TROT_PHASE[i], trot), gallop, self.gallop);
        let phase = (self.phase + offset).rem_euclid(1.0);
        let wrapped = phase < self.feet[i].phase - 0.5;
        self.feet[i].phase = phase;
        // A planted foot stays behind as the body passes over it, so it lands ahead.
        let need = stride * duty * 0.5;
        let reach = need.min(lerp(REACH[0], REACH[1], self.gallop));
        // Sliding, the hind feet swing out wide of the turn and catch.
        let mut out = if i < 2 { 0.2 } else { 0.7 } * self.skidding * self.slip.signum() * -1.0;
        // Banked, it plants them outside the line of its body, and galloping the
        // hind feet pass outside the fore.
        out += self.sway.clamp(-1.2, 1.2) * 0.4 * self.gallop;
        if i >= 2 {
            out += FEET[i][0].signum() * 0.3 * self.gallop;
        }
        // Gathered, the hind feet come through past where the forefeet left the
        // snow, and the forefeet land stretched well out ahead.
        let gather = if i < 2 { 0.45 } else { 1.0 } * self.gallop;
        let [x, z] = self.under(FEET[i][0] + out, FEET[i][1] - reach - gather);
        let landing = [x, terrain.height(x, z), z];

        // Faster than the legs can follow, the paws skim along with the body.
        if self.feet[i].swing.is_none() && need > reach {
            let [fx, fz] = self.forward();
            let slip = self.speed * dt * (1.0 - reach / need);
            self.feet[i].at[0] += fx * slip;
            self.feet[i].at[2] += fz * slip;
        }
        // A planted paw does not hold in a drift; it is dragged sideways.
        if self.feet[i].swing.is_none() {
            let drag = self.speed * self.slip.sin() * self.skidding * dt;
            let (sin, cos) = self.yaw.sin_cos();
            self.feet[i].at[0] -= cos * drag;
            self.feet[i].at[2] += sin * drag;
        }
        // Up when its time comes, or sooner if left too far behind.
        let left = self.local(self.feet[i].at).z - FEET[i][1] > reach + 0.25;
        if self.feet[i].step > 0.0 || self.feet[i].swing.is_none() && (phase >= duty || left) {
            self.feet[i].step = 0.0;
            self.feet[i].swing = Some((phase, self.local(self.feet[i].at)));
        }
        if let Some((start, from)) = self.feet[i].swing {
            if wrapped {
                self.feet[i].swing = None;
                self.feet[i].at = landing;
                self.plant(i, now, terrain, prints);
                return;
            }
            // Drawn forward under the body, however fast the snow goes by.
            let t = ((phase - start) / (1.0 - start).max(1e-3)).clamp(0.0, 1.0);
            let to = self.local(landing);
            let mut p = from.lerp(to, smoothstep(0.0, 1.0, t));
            // Galloping, the forepaws are flung out past where they will land,
            // and the hind feet trail out behind before they come through.
            let fling = if i < 2 {
                -0.75 * (PI * smoothstep(0.3, 1.0, t)).sin()
            } else {
                1.05 * (PI * (t * 1.8).min(1.0)).sin()
            };
            p.z += fling * self.gallop;
            let [x, _, z] = self.world(p);
            let arc = (PI * t).sin() * ((1.0 - start) / (1.0 - duty)).min(1.0);
            let left = (from.y - self.local([x, terrain.height(x, z), z]).y).max(0.0);
            let y = terrain.height(x, z)
                + left * (1.0 - smoothstep(0.0, 1.0, t))
                + arc * lerp(0.65, 1.5, self.gallop);
            let foot = &mut self.feet[i];
            foot.at = [x, y, z];
            // The paw droops as it lifts, then the toes come up to meet the snow.
            foot.curl = lerp(0.85, 1.2, self.gallop) * arc.max(0.0).powf(0.8)
                - 0.2 * smoothstep(0.75, 1.0, t);
            return;
        }
        let [x, _, z] = self.feet[i].at;
        self.feet[i].at[1] = terrain.height(x, z);
        self.feet[i].curl = 0.0;
    }

    fn slope(&self, terrain: &Terrain) -> f32 {
        let front = self.under(0.0, FEET[0][1]);
        let back = self.under(0.0, FEET[2][1]);
        let rise = terrain.height(front[0], front[1]) - terrain.height(back[0], back[1]);
        (rise / (FEET[2][1] - FEET[0][1])).atan()
    }

    /// How the body should be held now, and how quickly it gets there.
    fn bearing(&self, drive: Drive) -> (Body, f32) {
        let rest = Body::default();
        match self.state {
            State::Ground if self.coil > 0.0 => {
                let deep = 0.45 + 0.55 * self.charge;
                let goal = Body {
                    // Hips right down, weight back, head up and still.
                    lift: -1.75 * deep,
                    shift: 0.45 * deep,
                    tilt: 0.13 * deep,
                    arch: 0.3 * deep,
                    neck: -0.25 * deep,
                    gaze: 0.04,
                    ears: 0.0,
                    eyes: 0.4 + 0.6 * self.charge,
                    puff: 0.12 * self.charge,
                    lash: 0.25 + 0.75 * self.charge,
                    tail: [-0.4, -0.25, -0.1, 0.05, 0.4, 1.0],
                    ..rest
                };
                (goal, 11.0)
            }
            State::Ground if self.sitting => {
                let goal = Body {
                    lift: -1.2,
                    tilt: 0.75,
                    arch: 0.3,
                    neck: 0.3,
                    lash: 0.05,
                    wrap: 1.0,
                    // Down to the snow, then flat along it.
                    tail: [-0.25, 0.25, 0.37, 0.37, 0.4, 0.55],
                    ..rest
                };
                (goal, 5.5)
            }
            State::Ground => {
                let speed = self.speed.abs();
                let walk = smoothstep(0.3, CREEP, speed);
                let run = self.gallop;
                let low = if drive.creep { 1.0 } else { 0.0 };
                let shy = if self.wary { 1.0 } else { 0.0 };
                let mut goal = Body {
                    lift: -0.85 * low - 0.35 * run - 0.25 * shy,
                    shift: 0.3 * shy,
                    tilt: -0.05 * low,
                    neck: -0.55 * low - 0.6 * run - 0.12 * walk - 0.2 * shy,
                    gaze: 0.05 * low - 0.05,
                    ears: 0.1 * low + 0.35 * run + 0.45 * shy,
                    eyes: 0.5 * low + 0.3 * run,
                    puff: 0.25 * shy,
                    lash: 0.35 * low + 0.3 * shy,
                    ..rest
                };
                // Up and hooked at rest, trailing in a slow curve at a walk,
                // streaming out behind at a run.
                let trail = [-0.55, -0.4, -0.15, 0.2, 0.65, 1.15];
                let stream = [0.05, 0.1, 0.1, 0.05, 0.0, -0.05];
                for i in 0..6 {
                    let tail = lerp(rest.tail[i], trail[i], walk.max(low));
                    goal.tail[i] = lerp(tail, stream[i], run);
                }
                let dig = self.braking;
                if dig > 0.01 {
                    goal.lift = lerp(goal.lift, -1.05, dig);
                    goal.shift = lerp(goal.shift, 0.7, dig);
                    goal.tilt = lerp(goal.tilt, 0.22, dig);
                    goal.arch = lerp(goal.arch, 0.35, dig);
                    goal.neck = lerp(goal.neck, 0.25, dig);
                    goal.ears = goal.ears.max(0.6 * dig);
                    // Side on, if it is being turned as it stops.
                    goal.slew = self.sway.clamp(-1.0, 1.0) * 0.5 * dig;
                    for (i, angle) in goal.tail.iter_mut().enumerate() {
                        *angle = lerp(*angle, 0.5 + 0.25 * i as f32, dig);
                    }
                }
                (goal, 8.0 + 6.0 * dig)
            }
            State::Air { time, length } => {
                let u = (time / length).min(1.0);
                // Nose up off the ground, flat out over the top, nose down to land.
                let up = 1.0 - smoothstep(0.1, 0.5, u);
                let down = smoothstep(0.45, 0.95, u);
                // Against the slope below, which `pitch` already follows.
                let over = self.rise - self.speed * self.pitch.tan();
                let climb = (over / self.speed.max(18.0)).atan();
                // Haunches sink and the chest comes up, and then the hind legs
                // straighten and the spine opens out with them.
                let push = time / PUSH;
                let load = 1.0 - smoothstep(GATHER, 0.85, push);
                let rear = 1.0 - smoothstep(0.8, 2.2, push);
                let steep = smoothstep(0.05, 0.45, self.pitch);
                // It stays long until the forepaws are down; only the loins start to
                // bend, as the hind legs come through.
                let draw = smoothstep(0.45, 0.95, u);
                let open = lerp(-0.2 + 0.1 * steep, -0.1, draw);
                let hips = lerp(-0.34 + 0.12 * steep, 0.06, draw);
                // Rearing on top of a steep slope would stand it upright.
                let most = (0.72 - self.pitch).clamp(0.1, 0.75);
                let goal = Body {
                    tilt: (climb * 0.75).max(0.42 * rear).clamp(-0.5, most),
                    arch: lerp(open, 0.16, load),
                    tuck: lerp(hips, 0.36, load),
                    lift: lerp(-0.1, -1.35, load),
                    neck: -0.35,
                    gaze: 0.2 * up - 0.3 * down,
                    ears: 0.3 * (1.0 - down),
                    eyes: 1.0,
                    puff: 0.1,
                    jaw: 0.25 * down,
                    // Straight out behind, then up for balance on the way down.
                    tail: [0, 1, 2, 3, 4, 5].map(|i| {
                        let i = i as f32;
                        lerp(-0.25 * up + 0.05 * i, 0.55 + 0.16 * i, down)
                    }),
                    ..rest
                };
                (goal, if push < 1.0 { 26.0 } else { 13.0 })
            }
            State::Skid { .. } => {
                let fast = smoothstep(4.0, 45.0, self.speed);
                let goal = Body {
                    lift: -1.05,
                    shift: 0.75,
                    tilt: 0.24,
                    slew: self.side * lerp(0.3, 0.85, fast),
                    arch: 0.38,
                    neck: 0.35,
                    gaze: 0.05,
                    jaw: 0.3,
                    ears: 0.8,
                    puff: 0.55,
                    eyes: 1.0,
                    tail: [0.5, 0.75, 1.0, 1.25, 1.5, 1.8],
                    lash: 0.3,
                    ..rest
                };
                (goal, 12.0)
            }
            State::Brake => {
                // Side on in its own spray, and quite pleased with itself.
                let fast = smoothstep(VISITING, 90.0, self.speed);
                let open = smoothstep(5.0, 14.0, self.room);
                let goal = Body {
                    lift: lerp(-0.4, -1.25, fast),
                    shift: 0.7 * fast,
                    tilt: 0.2 * fast,
                    slew: self.side * 0.95 * fast * open,
                    arch: 0.3 * fast,
                    neck: 0.1,
                    gaze: 0.05,
                    ears: 0.25,
                    eyes: 0.7,
                    tail: [0.1, 0.3, 0.45, 0.6, 0.8, 1.1],
                    lash: 0.15,
                    ..rest
                };
                (goal, 7.0)
            }
            State::Hiss { time } => {
                // The Halloween cat: side on, on tiptoe, twice the size.
                let calm = smoothstep(HISS - 0.6, HISS, time);
                let goal = Body {
                    lift: lerp(0.42, 0.0, calm),
                    slew: self.side * 0.6,
                    arch: lerp(0.74, 0.2, calm),
                    neck: -0.05,
                    gaze: -0.12,
                    jaw: 0.72 * (1.0 - smoothstep(1.4, 1.9, time)),
                    ears: 1.0,
                    puff: lerp(1.0, 0.4, calm),
                    eyes: 1.0,
                    tail: [1.0, 1.35, 1.5, 1.55, 1.5, 1.3],
                    lash: 0.12,
                    ..rest
                };
                (goal, 15.0)
            }
            State::Peek { .. } => {
                // Belly down and chin low, to bring one eye level with the glass.
                let goal = Body {
                    lift: -1.35,
                    tilt: -0.1,
                    neck: -0.7,
                    gaze: 0.12,
                    ears: 0.15,
                    eyes: 0.9,
                    puff: 0.35,
                    lash: 0.7,
                    tail: [-0.4, -0.25, -0.1, 0.05, 0.4, 1.0],
                    ..rest
                };
                (goal, 6.0)
            }
        }
    }

    /// Everything the skeleton needs, relative to the cat's ground point and heading.
    pub fn pose(&self) -> Pose {
        let body = &self.body;
        let t = self.phase.rem_euclid(1.0);
        let wave = |peak: f32| (TAU * (t - peak)).cos();
        let run = self.gallop * self.rhythm;
        let step = (self.speed.abs() / CREEP).min(1.0) * self.rhythm;
        let walk = step * (1.0 - self.gallop);

        // Landing, the forelegs give first with the back still long; then it rounds
        // as the hind feet swing in under it.
        let nod = self.landed * (1.0 - smoothstep(0.75, 1.0, self.landed));
        let round = (PI * self.landed).sin().powi(2);

        // Banked into the turn, the head leading and the tail flung out against it.
        let fast = smoothstep(CREEP, TROT * 0.45, self.speed.abs());
        let lean = self.sway.clamp(-1.6, 1.6);

        let mut pose = Pose {
            lift: body.lift + self.squash[0] - 0.55 * self.skidding,
            shift: body.shift,
            tilt: self.pitch + body.tilt - 0.2 * nod,
            roll: lean * lerp(0.12, 0.38, fast),
            slew: body.slew - self.slip * 0.35,
            arch: body.arch + 0.12 * round,
            tuck: body.tuck + 0.28 * round,
            bend: lean * lerp(0.13, 0.26, fast),
            twist: 0.0,
            neck: body.neck,
            gaze: self.pitch * 0.6 + body.gaze,
            look: (lean * lerp(0.35, 0.55, fast) - self.slip * 0.5 + self.eager * 0.35).clamp(-1.0, 1.0)
                - body.slew * 0.75,
            jaw: body.jaw,
            ears: [body.ears; 2],
            tail: body.tail,
            swing: [0.0; 6],
            ..Pose::default()
        };

        // One long wave a stride: stretched right out in the air off the hind
        // feet, then doubled up as they swing in under the chest.
        // Uphill the haunches sink deeper and drive harder.
        let climb = run * smoothstep(0.05, 0.45, self.pitch);
        pose.lift += run * (-0.08 + 0.17 * wave(0.42)) - climb * 0.3 * (1.0 - wave(0.42));
        // The back is longest in the flight after the hind feet leave the snow and
        // roundest as they reach it again. It bends most at the loins.
        pose.arch += run * (0.07 - 0.21 * wave(0.38));
        pose.tuck += run * (0.12 - 0.4 * wave(0.43)) - climb * 0.08 * wave(0.43);
        pose.tilt += run * 0.07 * wave(0.22);
        // The neck gives against the back, so that the head runs level.
        pose.neck += run * 0.03 * wave(0.55);
        // The tail lifts high as the body stretches, and droops and hooks as it
        // gathers.
        let long = 0.6 + 0.2 * wave(0.45);
        let up = [0.5, 0.55, 0.55, 0.5, 0.45, 0.45];
        let hooked = [0.2, 0.0, -0.2, -0.3, -0.15, 0.35];
        for i in 0..6 {
            pose.tail[i] = lerp(pose.tail[i], lerp(hooked[i], up[i], long), run * (1.0 - self.braking));
        }
        // At a walk the hips and shoulders roll against each other.
        pose.lift += walk * 0.07 * (2.0 * TAU * t).sin();
        // The back only sways, hips furthest over as each hind foot lands; a trot
        // adds a slight give with every beat.
        pose.bend += walk * 0.08 * wave(0.0);
        let trot = smoothstep(CREEP * 1.2, TROT * 0.42, self.speed);
        pose.tuck += walk * trot * 0.03 * (2.0 * TAU * t).cos();
        pose.twist += walk * 0.07 * wave(0.35);
        pose.neck += walk * 0.04 * (2.0 * TAU * t).cos();

        let breath = (self.clock * 1.9).sin();
        pose.lift += 0.03 * breath * (1.0 - step);
        if self.coil > 0.0 {
            // The haunches wiggle just before it goes.
            let wiggle = smoothstep(0.45, 0.8, self.charge) * (1.0 - step);
            let beat = (self.clock * 19.0).sin() * wiggle;
            pose.bend += beat * 0.07;
            pose.twist += beat * 0.13;
            pose.look -= beat * 0.035;
        }
        if let State::Hiss { time } = self.state {
            pose.lift += 0.025 * (self.clock * 70.0).sin() * (1.0 - time / HISS).max(0.0);
        }
        // An ear flicks round to listen every so often.
        for (i, ear) in pose.ears.iter_mut().enumerate() {
            let t = (self.clock + i as f32 * 2.9).rem_euclid(6.1);
            *ear += 0.35 * (1.0 - ((t - 3.0) / 0.12).abs()).max(0.0);
        }

        for i in 0..6 {
            let along = (i + 1) as f32 / 6.0;
            let slow = (self.clock * 1.4 - i as f32 * 0.55).sin() * 0.28 * along;
            let quick = (self.clock * 10.5 - i as f32 * 0.9).sin() * body.lash * 0.75 * along * along;
            let round = [0.3, 1.1, 2.0, 2.7, 3.0, 3.1][i] * body.wrap;
            pose.swing[i] = round - lean * lerp(0.5, 1.1, fast) * along + slow * (1.0 - run) * (1.0 - 0.7 * body.wrap) + quick;
            pose.tail[i] += run * 0.1 * (TAU * (t - 0.12 * i as f32)).sin() * along;
        }

        pose.paws = self.feet.map(|foot| Paw { at: self.local(foot.at), curl: foot.curl });
        pose
    }
}

/// The share of the way to go in `dt` at `rate` a second.
/// Moves a paw to the nearest clear snow, unless it is above the roof.
fn beside_walls(at: [f32; 3], terrain: &Terrain) -> [f32; 3] {
    const CLEAR: f32 = 0.35;
    let [x, y, z] = at;
    match terrain.buildings.roof(x, z, CLEAR) {
        Some(top) if y < top => {
            let [to_x, to_z] = terrain.buildings.clear_of([x, z], CLEAR);
            let up = y - terrain.height(x, z);
            [to_x, terrain.height(to_x, to_z) + up.max(0.0), to_z]
        }
        _ => at,
    }
}

/// How hard the hind legs are driving at `phase` of a bound. It averages 1.
fn push(phase: f32) -> f32 {
    let t = phase.rem_euclid(1.0) / DRIVE_SHARE;
    if t < 1.0 { (1.0 - (TAU * t).cos()) / DRIVE_SHARE } else { 0.0 }
}

fn ease(rate: f32, dt: f32) -> f32 {
    1.0 - (-rate * dt).exp()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::buildings;

    const DT: f32 = 1.0 / 60.0;

    fn plain() -> Terrain {
        Terrain::flat(100.0)
    }

    /// Thirty miles an hour, a gallop that the keys only pass through on the way
    /// to a sprint.
    const LOPE: f32 = TROT * 0.5 / WALK;

    fn ahead(sprint: bool) -> f32 {
        if sprint { 1.0 } else { LOPE }
    }

    fn run(cat: &mut Cat, land: &Terrain, prints: &mut Prints, drive: Drive, seconds: f32) {
        for i in 0..(seconds / DT) as usize {
            cat.step(DT, i as f64 * DT as f64, drive, land, prints);
        }
    }

    #[test]
    fn builds_to_five_hundred_mph_over_several_bounds() {
        let (land, mut prints) = (plain(), Prints::default());
        let mut cat = Cat::new(&land, 0.0, 0.0, 0.0);
        let drive = Drive { forward: 1.0, sprint: true, ..Default::default() };
        run(&mut cat, &land, &mut prints, drive, 3.0);
        assert!(cat.speed < SPRINT * 0.8);
        run(&mut cat, &land, &mut prints, drive, 4.0);
        let mut total = 0.0;
        for _ in 0..600 {
            cat.step(DT, 0.0, drive, &land, &mut prints);
            total += cat.speed;
        }
        assert!((total / 600.0 - SPRINT).abs() < SPRINT * 0.03, "{}", total / 600.0);
    }

    #[test]
    fn only_the_hind_legs_speed_it_up() {
        let (land, mut prints) = (plain(), Prints::default());
        let mut cat = Cat::new(&land, 0.0, 0.0, 0.0);
        let drive = Drive { forward: 1.0, sprint: true, ..Default::default() };
        run(&mut cat, &land, &mut prints, drive, 2.0);
        let (mut gained, mut coasted) = (0, 0);
        for _ in 0..180 {
            let (phase, before) = (cat.phase.rem_euclid(1.0), cat.speed);
            cat.step(DT, 0.0, drive, &land, &mut prints);
            if cat.speed > before {
                assert!(phase < DRIVE_SHARE, "gained at {phase}");
                gained += 1;
            } else if phase >= DRIVE_SHARE {
                coasted += 1;
            }
        }
        assert!(gained > 30 && coasted > 60, "{gained} {coasted}");
    }

    #[test]
    fn climbing_is_slower_than_the_flat() {
        let mut land = plain();
        for (i, sample) in land.samples.iter_mut().enumerate() {
            let up = (1800.0 - (i / 512) as f32).clamp(0.0, 180.0) * 20.0;
            *sample = 4000 + (up * 0.3 / 0.025) as u16;
        }
        let drive = Drive { forward: 1.0, sprint: true, ..Default::default() };
        let mut cat = Cat::new(&land, 0.0, 15000.0, 0.0);
        run(&mut cat, &land, &mut Prints::default(), drive, 7.0);
        assert!(cat.speed < SPRINT * 0.75, "{}", cat.speed);
    }

    #[test]
    fn it_walks_twice_as_fast_as_it_creeps() {
        let (land, mut prints) = (plain(), Prints::default());
        for (creep, pace) in [(false, WALK), (true, CREEP)] {
            let mut cat = Cat::new(&land, 0.0, 0.0, 0.0);
            run(&mut cat, &land, &mut prints, Drive { forward: 1.0, creep, ..Default::default() }, 5.0);
            assert!((cat.speed - pace).abs() < 0.1, "creep {creep}: {}", cat.speed);
        }
    }

    #[test]
    fn steering_is_heavier_at_speed() {
        let (land, mut prints) = (plain(), Prints::default());
        let turned = |speed: f32, prints: &mut Prints| {
            let mut cat = Cat::new(&land, 0.0, 0.0, 0.0);
            cat.speed = speed;
            let sprint = speed > TROT;
            run(&mut cat, &land, prints, Drive { forward: 1.0, turn: 1.0, sprint, ..Default::default() }, 1.0);
            assert!(cat.yaw < 0.0, "right turns are negative yaw");
            -cat.yaw
        };
        assert!(turned(TROT * 0.5, &mut prints) > 3.0 * turned(SPRINT, &mut prints));
    }

    #[test]
    fn a_run_leaves_four_prints_a_stride_beside_the_path() {
        let (land, mut prints) = (plain(), Prints::default());
        let mut cat = Cat::new(&land, 0.0, 0.0, 0.0);
        cat.speed = TROT * 0.5;
        run(&mut cat, &land, &mut prints, Drive { forward: LOPE, ..Default::default() }, 5.0);
        let strides = TROT * 0.5 * 5.0 / cat.stride();
        assert!((prints.len() as f32 - strides * 4.0).abs() <= 4.0, "{}", prints.len());
        assert!(prints.iter().all(|p| (p.x.abs() - FEET[1][0]).abs() < 0.35 && p.kind == Kind::Paw));
    }

    #[test]
    fn sprinting_leaves_a_crater_every_fifty_metres() {
        let (land, mut prints) = (plain(), Prints::default());
        let mut cat = Cat::new(&land, 0.0, 0.0, 0.0);
        cat.speed = SPRINT;
        run(&mut cat, &land, &mut prints, Drive { forward: 1.0, sprint: true, ..Default::default() }, 5.0);
        let craters: Vec<f32> =
            prints.iter().filter(|p| p.kind == Kind::Crater).map(|p| p.z).collect();
        assert!(craters.len() > 15);
        for pair in craters.windows(2) {
            assert!((pair[0] - pair[1] - 50.0).abs() < 4.0, "{pair:?}");
        }
    }

    #[test]
    fn planted_feet_do_not_slide() {
        let (land, mut prints) = (plain(), Prints::default());
        let mut cat = Cat::new(&land, 0.0, 0.0, 0.3);
        cat.speed = CREEP;
        let drive = Drive { forward: 1.0, creep: true, ..Default::default() };
        run(&mut cat, &land, &mut prints, drive, 2.0);
        let mut planted = 0;
        for i in 0..240 {
            let before = cat.feet;
            cat.step(DT, 2.0 + i as f64 * DT as f64, drive, &land, &mut prints);
            for (a, b) in before.iter().zip(&cat.feet) {
                if a.phase < b.phase && b.phase < 0.6 {
                    assert_eq!(a.at, b.at);
                    planted += 1;
                }
            }
        }
        assert!(planted > 400);
    }

    #[test]
    fn stops_at_the_sea() {
        let mut land = plain();
        land.samples[..512 * 1000].fill(0);
        let mut prints = Prints::default();
        let mut cat = Cat::new(&land, 0.0, 0.0, 0.0);
        run(&mut cat, &land, &mut prints, Drive { forward: 1.0, sprint: true, ..Default::default() }, 8.0);
        assert!(!land.is_sea(cat.at[0], cat.at[2]));
        assert!(cat.at[2] > -520.0);
    }

    #[test]
    fn standing_still_leaves_nothing() {
        let (land, mut prints) = (plain(), Prints::default());
        let mut cat = Cat::new(&land, 0.0, 0.0, 0.0);
        run(&mut cat, &land, &mut prints, Drive::default(), 5.0);
        assert!(prints.is_empty());
        assert_eq!(cat.speed, 0.0);
    }

    fn sea_north_of(z: f32) -> Terrain {
        // Rows are 20 m apart, with z = 0 at row 1024.
        let mut land = plain();
        land.samples[..512 * ((1024.0 + z / 20.0) as usize)].fill(0);
        land
    }

    /// Holds the pounce for `hold` seconds and follows it down: distance and height.
    fn leap(cat: &mut Cat, land: &Terrain, hold: f32) -> (f32, f32) {
        let mut prints = Prints::default();
        let from = cat.at;
        run(cat, land, &mut prints, Drive { pounce: true, ..Default::default() }, hold);
        let mut top = 0.0f32;
        for i in 0..600 {
            cat.step(DT, i as f64 * DT as f64, Drive::default(), land, &mut prints);
            top = top.max(cat.at[1] - cat.ground);
            if i > 20 && cat.state == State::Ground {
                break;
            }
        }
        ((cat.at[0] - from[0]).hypot(cat.at[2] - from[2]), top)
    }

    #[test]
    fn holding_longer_pounces_farther() {
        let land = plain();
        let mut last = (5.0, 2.0);
        for hold in [0.05, 0.45, 1.0] {
            let mut cat = Cat::new(&land, 0.0, 0.0, 0.4);
            let (far, high) = leap(&mut cat, &land, hold);
            assert_eq!(cat.state, State::Ground);
            assert!(far > last.0 * 1.2 && high > last.1 * 1.2, "{far} {high} after {last:?}");
            last = (far, high);
        }
    }

    #[test]
    fn running_it_jumps_at_once_and_only_once() {
        let (land, mut prints) = (plain(), Prints::default());
        for sprint in [false, true] {
            let mut cat = Cat::new(&land, 0.0, 0.0, 0.0);
            let go = Drive { forward: ahead(sprint), sprint, ..Default::default() };
            run(&mut cat, &land, &mut prints, go, 3.0);
            let jump = Drive { pounce: true, ..go };
            run(&mut cat, &land, &mut prints, jump, DT * 1.5);
            assert!(matches!(cat.state, State::Air { .. }), "sprint {sprint}");
            // Still held after landing, it runs on.
            run(&mut cat, &land, &mut prints, jump, 2.5);
            assert_eq!((cat.state, cat.coil), (State::Ground, 0.0));
            assert!(cat.speed > RUNNING);
        }
    }

    #[test]
    fn jumping_uphill_stays_above_the_ground() {
        for (slope, wave) in [(0.15f32, 0.0f32), (0.4, 0.0), (0.2, 25.0), (0.0, 40.0), (0.7, 0.0)] {
            // Rises to the north from z = 0, with ridges 400 m apart.
            let mut land = plain();
            land.step = 0.1;
            for (i, sample) in land.samples.iter_mut().enumerate() {
                let north = (1024.0 - (i / 512) as f32) * 20.0;
                let ridge = wave * (1.0 - (north * TAU / 400.0).cos());
                *sample = ((100.0 + slope * north.max(0.0) + ridge) / land.step) as u16;
            }
            for (sprint, wait) in [(false, 2.0), (true, 1.5), (true, 4.5), (true, 4.9)] {
                let (mut cat, mut prints) = (Cat::new(&land, 0.0, 0.0, 0.0), Prints::default());
                let go = Drive { forward: ahead(sprint), sprint, ..Default::default() };
                run(&mut cat, &land, &mut prints, go, wait);
                let jump = Drive { pounce: true, ..go };
                let mut up = 0;
                for i in 0..720 {
                    cat.step(DT, i as f64 * DT as f64, jump, &land, &mut prints);
                    let State::Air { time, .. } = cat.state else {
                        if up > 0 { break } else { continue }
                    };
                    up += 1;
                    let ground = land.height(cat.at[0], cat.at[2]);
                    let above = cat.at[1] - ground;
                    let case = format!("slope {slope} wave {wave} sprint {sprint} at {time}");
                    assert!(above > -0.4, "{case}: {above} above the snow");
                    let bones = rig::solve(&cat.pose());
                    for (bone, at) in [(rig::PELVIS, rig::PELVIS_AT), (rig::CHEST, rig::CHEST_AT), (rig::HEAD, rig::HEAD_AT)] {
                        let [x, y, z] = cat.world(bones[bone].transform_point3(at));
                        let gap = y - land.height(x, z);
                        assert!(gap > 1.2, "{case}: bone {bone} at {gap}");
                    }
                    for foot in &cat.feet {
                        let gap = foot.at[1] - land.height(foot.at[0], foot.at[2]);
                        assert!(gap > -0.4, "{case}: paw at {gap}");
                    }
                }
                assert!(up > 20, "slope {slope} wave {wave} sprint {sprint}: {up} steps up");
            }
        }
    }

    /// Where a jump holds each forepaw and hind paw, frame by frame: how far through
    /// the jump, the forepaw's place on the chest, and hip to toe.
    fn jump_poses(sprint: bool, steep: f32) -> Vec<(f32, f32, Vec3, f32)> {
        let mut land = plain();
        for (i, sample) in land.samples.iter_mut().enumerate() {
            let up = (1800.0 - (i / 512) as f32).clamp(0.0, 180.0) * 20.0;
            *sample = 4000 + (up * steep / 0.025) as u16;
        }
        let mut prints = Prints::default();
        let mut cat = Cat::new(&land, 0.0, 15000.0, 0.0);
        let go = Drive { forward: ahead(sprint), sprint, ..Default::default() };
        run(&mut cat, &land, &mut prints, go, 2.0);
        let mut poses = vec![];
        for i in 0..600 {
            cat.step(DT, i as f64 * DT as f64, Drive { pounce: true, ..go }, &land, &mut prints);
            let State::Air { time, length } = cat.state else { break };
            let bones = rig::solve(&cat.pose());
            let paw = bones[rig::CHEST].inverse().transform_point3(cat.local(cat.feet[1].at));
            let hip = bones[rig::PELVIS].transform_point3(rig::on_side(rig::HIND_AT[0], 1));
            poses.push((time, time / length, paw, hip.distance(cat.local(cat.feet[3].at))));
        }
        assert!(poses.len() > 30);
        poses
    }

    #[test]
    fn jumping_folds_the_forepaws_to_the_chest() {
        let height = |sprint, steep| {
            let poses = jump_poses(sprint, steep);
            let held: Vec<f32> = poses
                .iter()
                .filter(|(time, u, ..)| *time > PUSH * 1.5 && *u < 0.45)
                .map(|(_, _, paw, _)| {
                    assert!(paw.z > -3.0, "reaching ahead at {paw}");
                    paw.y
                })
                .collect();
            held.iter().sum::<f32>() / held.len() as f32
        };
        for sprint in [false, true] {
            let (flat, hill) = (height(sprint, 0.0), height(sprint, 0.4));
            assert!(flat > 2.4 && hill > flat + 0.1, "sprint {sprint}: {flat} and {hill}");
        }
    }

    #[test]
    fn the_hind_legs_fold_and_then_drive_a_jump() {
        for (sprint, steep) in [(false, 0.0), (false, 0.4), (true, 0.0), (true, 0.4)] {
            let poses = jump_poses(sprint, steep);
            let leg = |from: f32, to: f32| {
                poses.iter().filter(move |p| p.0 >= from && p.0 <= to).map(|p| p.3)
            };
            let folded = leg(0.0, PUSH * 0.7).fold(9.0, f32::min);
            let driven = leg(PUSH * 0.7, PUSH * 1.5).fold(0.0, f32::max);
            assert!(folded < 3.0 && driven > 3.75, "{sprint} {steep}: {folded} then {driven}");
        }
    }

    /// Metres per second along the ground before a jump, and the most in the air.
    fn jump_speeds(sprint: bool, steep: f32) -> [f32; 4] {
        let mut land = plain();
        for (i, sample) in land.samples.iter_mut().enumerate() {
            let up = (1800.0 - (i / 512) as f32).clamp(0.0, 180.0) * 20.0;
            *sample = 4000 + (up * steep / 0.025) as u16;
        }
        let mut prints = Prints::default();
        let mut cat = Cat::new(&land, 0.0, 15000.0, 0.0);
        let go = Drive { forward: ahead(sprint), sprint, ..Default::default() };
        run(&mut cat, &land, &mut prints, go, 2.0);
        let (from, before) = (cat.at, cat.speed);
        let (mut most, mut forward) = (0.0f32, 0.0f32);
        for i in 0..600 {
            cat.step(DT, i as f64 * DT as f64, Drive { pounce: true, ..go }, &land, &mut prints);
            if cat.state == State::Ground {
                break;
            }
            most = most.max(cat.speed.hypot(cat.rise));
            forward = forward.max(cat.speed);
        }
        assert!(cat.speed <= before);
        [before.hypot(before * steep), most, forward / before, from[2] - cat.at[2]]
    }

    #[test]
    fn a_hill_slows_a_jump_and_never_boosts_it() {
        for sprint in [false, true] {
            let flat = jump_speeds(sprint, 0.0);
            let mut last = flat;
            for steep in [0.15, 0.28, 0.4] {
                let hill = jump_speeds(sprint, steep);
                let case = format!("sprint {sprint} slope {steep}: {hill:?} after {last:?}");
                assert!(hill[1] / hill[0] < flat[1] / flat[0], "{case}");
                assert!(hill[2] < last[2] && hill[3] < last[3], "{case}");
                last = hill;
            }
            assert!(last[2] < 0.98, "sprint {sprint}: {last:?}");
        }
    }

    #[test]
    fn the_back_stretches_off_the_hind_feet_and_rounds_before_they_land() {
        let (land, mut prints) = (plain(), Prints::default());
        let mut cat = Cat::new(&land, 0.0, 0.0, 0.0);
        let go = Drive { forward: 1.0, sprint: true, ..Default::default() };
        run(&mut cat, &land, &mut prints, go, 4.5);
        let poses: Vec<_> = (0..100)
            .map(|i| {
                cat.phase = i as f32 / 100.0;
                let pose = cat.pose();
                (cat.phase, pose.arch, pose.arch + pose.tuck)
            })
            .collect();
        let long = poses.iter().min_by(|a, b| a.2.total_cmp(&b.2)).unwrap();
        let round = poses.iter().max_by(|a, b| a.2.total_cmp(&b.2)).unwrap();
        // The hind feet leave at about 0.3 and are back at 0.95.
        assert!((0.3..0.5).contains(&long.0) && (0.8..0.95).contains(&round.0));
        let chest = poses.iter().max_by(|a, b| a.1.total_cmp(&b.1)).unwrap();
        assert!(chest.0 < round.0, "the bend starts at the front");
        assert!(round.2 > -long.2, "it rounds more than it hollows");
        assert!(round.2 - long.2 > 2.0 * (chest.1 - long.1), "it bends most at the loins");
    }

    #[test]
    fn a_landing_never_snaps_the_back() {
        for sprint in [false, true] {
            let (land, mut prints) = (plain(), Prints::default());
            let mut cat = Cat::new(&land, 0.0, 0.0, 0.0);
            let go = Drive { forward: 1.0, sprint, ..Default::default() };
            run(&mut cat, &land, &mut prints, go, 3.0);
            let mut last = cat.pose();
            for i in 0..200 {
                cat.step(DT, i as f64 * DT as f64, Drive { pounce: true, ..go }, &land, &mut prints);
                let pose = cat.pose();
                let moved = (pose.arch + pose.tuck - last.arch - last.tuck).abs();
                assert!(moved < 0.24, "sprint {sprint} step {i}: {moved}");
                last = pose;
            }
        }
    }

    #[test]
    fn a_press_counts_in_a_frame_that_takes_no_time() {
        let (land, mut prints) = (plain(), Prints::default());
        let mut cat = Cat::new(&land, 0.0, 0.0, 0.0);
        let hold = Drive { pounce: true, ..Default::default() };
        cat.step(0.0, 0.0, hold, &land, &mut prints);
        run(&mut cat, &land, &mut prints, hold, 0.5);
        assert!(cat.charge > 0.3);
    }

    #[test]
    fn backing_up_stops_and_sits_until_told_to_move() {
        let (land, mut prints) = (plain(), Prints::default());
        let mut cat = Cat::new(&land, 0.0, 0.0, 0.0);
        let go = Drive { forward: 1.0, ..Default::default() };
        run(&mut cat, &land, &mut prints, go, 2.0);
        for _ in 0..180 {
            cat.step(DT, 0.0, Drive { forward: -1.0, ..Default::default() }, &land, &mut prints);
            assert!(cat.speed >= 0.0);
        }
        run(&mut cat, &land, &mut prints, Drive::default(), 1.0);
        assert!(cat.sitting);
        let bones = rig::solve(&cat.pose());
        let hip = bones[rig::PELVIS].transform_point3(rig::HIND_AT[0]).y;
        let shoulder = bones[rig::CHEST].transform_point3(rig::FORE_AT[0]).y;
        assert!(hip < 1.8 && shoulder > hip + 1.8, "hip {hip} shoulder {shoulder}");
        run(&mut cat, &land, &mut prints, go, 0.5);
        assert!(!cat.sitting && cat.speed > 1.0);
    }

    #[test]
    fn speeding_up_and_slowing_down_never_jerks() {
        let (land, mut prints) = (plain(), Prints::default());
        let mut cat = Cat::new(&land, 0.0, 0.0, 0.0);
        let mut last = cat.pose();
        for i in 0..720 {
            let sprint = (120..420).contains(&i);
            let drive = Drive { forward: ahead(sprint), sprint, ..Default::default() };
            cat.step(DT, i as f64 * DT as f64, drive, &land, &mut prints);
            let pose = cat.pose();
            for (foot, (a, b)) in last.paws.iter().zip(&pose.paws).enumerate() {
                let moved = a.at.distance(b.at);
                assert!(moved < 0.8, "step {i}: paw {foot} moved {moved}");
                let astray = b.at.z - FEET[foot][1];
                assert!(astray.abs() < 3.4, "step {i}: paw {foot} is {astray} out");
            }
            assert!((pose.lift - last.lift).abs() < 0.15, "step {i}");
            assert!((pose.arch - last.arch).abs() < 0.12, "step {i}");
            assert!((pose.tuck - last.tuck).abs() < 0.12, "step {i}");
            last = pose;
        }
    }

    #[test]
    fn a_running_turn_drifts_and_a_creeping_one_does_not() {
        for (creep, drifts) in [(false, true), (true, false)] {
            let (land, mut prints) = (plain(), Prints::default());
            let mut cat = Cat::new(&land, 0.0, 0.0, 0.0);
            let go = Drive { forward: if creep { 1.0 } else { LOPE }, creep, ..Default::default() };
            run(&mut cat, &land, &mut prints, go, 2.0);
            run(&mut cat, &land, &mut prints, Drive { turn: -1.0, ..go }, 0.6);
            // Turning left, the momentum is left behind to the right.
            assert_eq!(cat.slip < -0.2, drifts, "creep {creep}: slip {}", cat.slip);
            assert_eq!(cat.skidding > 0.3, drifts, "creep {creep}: {}", cat.skidding);
            run(&mut cat, &land, &mut prints, go, 1.5);
            assert!(cat.slip.abs() < 0.03 && cat.skidding < 0.05);
        }
    }

    #[test]
    fn pulling_back_and_turning_throws_it_into_a_hairpin() {
        let swung = |forward: f32| {
            let (land, mut prints) = (plain(), Prints::default());
            let mut cat = Cat::new(&land, 0.0, 0.0, 0.0);
            run(&mut cat, &land, &mut prints, Drive { forward: LOPE, ..Default::default() }, 2.0);
            run(&mut cat, &land, &mut prints, Drive { forward, turn: -1.0, ..Default::default() }, 0.3);
            cat.yaw
        };
        assert!(swung(-1.0) > swung(1.0) * 1.3);
    }

    #[test]
    fn coiling_sinks_the_hips_and_waits() {
        let (land, mut prints) = (plain(), Prints::default());
        let mut cat = Cat::new(&land, 0.0, 0.0, 0.0);
        run(&mut cat, &land, &mut prints, Drive { pounce: true, ..Default::default() }, 3.0);
        assert_eq!((cat.state, cat.charge), (State::Ground, 1.0));
        let bones = rig::solve(&cat.pose());
        let hip = bones[rig::PELVIS].transform_point3(rig::HIND_AT[0]).y;
        let head = bones[rig::HEAD].transform_point3(rig::HEAD_AT).y;
        assert!(hip < 2.2, "hips at {hip}");
        assert!(head > hip + 1.0, "head at {head}, hips at {hip}");
    }

    #[test]
    fn a_pounce_never_ends_in_the_sea() {
        for shore in [-20.0, -40.0, -60.0, -100.0] {
            let land = sea_north_of(shore);
            for hold in [0.05, 0.4, 1.0] {
                for start in 0..6 {
                    let mut cat = Cat::new(&land, 0.0, shore + 7.0 + 9.0 * start as f32, 0.1);
                    leap(&mut cat, &land, hold);
                    assert!(!land.is_sea(cat.at[0], cat.at[2]), "{shore} {hold} {:?}", cat.at);
                }
            }
        }
    }

    #[test]
    fn water_makes_it_skid_then_hiss_then_sulk() {
        let land = sea_north_of(-400.0);
        let mut prints = Prints::default();
        let mut cat = Cat::new(&land, 0.0, 0.0, 0.0);
        let drive = Drive { forward: 1.0, sprint: true, ..Default::default() };
        let (mut skidded, mut hissed, mut closest) = (0.0, 0.0, f32::MAX);
        for i in 0..900 {
            cat.step(DT, i as f64 * DT as f64, drive, &land, &mut prints);
            match cat.state {
                State::Skid { .. } => skidded += DT,
                State::Hiss { .. } => hissed += DT,
                _ => {}
            }
            closest = closest.min(cat.at[2]);
            assert!(!land.is_sea(cat.at[0], cat.at[2]));
        }
        assert!(skidded > 0.5, "skidded for {skidded} s");
        // Once, however long the key is held.
        assert!((hissed - HISS).abs() < 0.1, "hissed for {hissed} s");
        assert!(cat.speed.abs() < 0.1);
        assert!(closest < -370.0, "{closest}");
    }

    #[test]
    fn paws_stay_within_reach_of_the_legs() {
        // The last joint stops short when a paw is out of reach; on the ground
        // at a walk, a trot or in a crouch that must not show.
        let (land, mut prints) = (plain(), Prints::default());
        for (creep, pounce) in [(false, false), (true, false), (false, true)] {
            let mut cat = Cat::new(&land, 0.0, 0.0, 0.0);
            let drive = Drive { forward: 1.0, creep, pounce, ..Default::default() };
            run(&mut cat, &land, &mut prints, drive, 2.0);
            for i in 0..120 {
                cat.step(DT, i as f64 * DT as f64, drive, &land, &mut prints);
                let pose = cat.pose();
                let bones = rig::solve(&pose);
                let ends = [rig::FORE + 2, rig::FORE + 5, rig::HIND + 3, rig::HIND + 7];
                for (foot, bone) in ends.into_iter().enumerate() {
                    let sole = vec3(FEET[foot][0], 0.0, FEET[foot][1]);
                    let off = bones[bone].transform_point3(sole).distance(pose.paws[foot].at);
                    assert!(off < 0.6, "creep {creep} pounce {pounce} foot {foot}: {off}");
                }
            }
        }
    }

    /// Any part of the trunk or a paw that is inside a building, if there is one.
    fn hit(cat: &Cat, land: &Terrain) -> Option<String> {
        let inside = |x: f32, y: f32, z: f32, by: f32| {
            land.buildings.roof(x, z, by).is_some_and(|top| y < top)
        };
        for back in TRUNK {
            let [x, z] = cat.under(0.0, back);
            if inside(x, cat.at[1], z, GIRTH - 0.05) {
                return Some(format!("trunk {back}"));
            }
        }
        cat.feet.iter().position(|f| inside(f.at[0], f.at[1], f.at[2], 0.3)).map(|i| format!("foot {i}"))
    }

    fn street(buildings: &[(buildings::Kind, f32, f32, f32)], village: Option<[f32; 3]>) -> Terrain {
        let mut land = plain();
        let all = buildings
            .iter()
            .map(|(kind, x, z, yaw)| buildings::Building::new(*kind, *x, *z, *yaw, &land))
            .collect();
        let towns = village.map(|[x, z, radius]| buildings::Village { name: "V".into(), x, z, radius });
        land.buildings = buildings::Buildings::new(all, towns.into_iter().collect());
        land
    }

    #[test]
    fn a_house_ahead_stops_a_run_softly() {
        let land = street(&[(buildings::Kind::House, 0.0, -60.0, 0.0)], None);
        let (mut cat, mut prints) = (Cat::new(&land, 0.0, 0.0, 0.0), Prints::default());
        let drive = Drive { forward: LOPE, ..Default::default() };
        let mut last = 0.0;
        for i in 0..600 {
            cat.step(DT, i as f64 * DT as f64, drive, &land, &mut prints);
            assert_eq!(hit(&cat, &land), None);
            assert!(last - cat.speed < 1.5, "from {last} to {}", cat.speed);
            last = cat.speed;
        }
        assert!(cat.at[2] < -46.0 && cat.speed < 1.0, "{:?} {}", cat.at, cat.speed);
    }

    #[test]
    fn it_slides_along_a_wall_met_at_an_angle() {
        let land = street(&[(buildings::Kind::Church, -2.0, -40.0, 1.0)], None);
        let (mut cat, mut prints) = (Cat::new(&land, 0.0, 0.0, 0.0), Prints::default());
        let drive = Drive { forward: LOPE, ..Default::default() };
        for i in 0..600 {
            cat.step(DT, i as f64 * DT as f64, drive, &land, &mut prints);
            assert_eq!(hit(&cat, &land), None);
        }
        assert!((cat.at[0] + 2.0).hypot(cat.at[2] + 40.0) > 30.0, "{:?}", cat.at);
    }

    #[test]
    fn a_sprint_leaps_a_farm_by_itself() {
        let row = [-10.0, -5.0, 0.0, 5.0, 10.0].map(|x| (buildings::Kind::Turf, x, -900.0, 0.0));
        let land = street(&row, None);
        for start in [0.0, -300.0, -600.0] {
            let (mut cat, mut prints) = (Cat::new(&land, 0.0, start, 0.0), Prints::default());
            let drive = Drive { forward: 1.0, sprint: true, ..Default::default() };
            let mut leaps = 0;
            for i in 0..600 {
                let was = cat.state;
                cat.step(DT, i as f64 * DT as f64, drive, &land, &mut prints);
                assert_eq!(hit(&cat, &land), None);
                leaps += usize::from(was == State::Ground && matches!(cat.state, State::Air { .. }));
            }
            assert_eq!(leaps, 1);
            assert!(cat.speed > SPRINT * 0.95 && cat.at[2] < -1200.0);
        }
    }

    #[test]
    fn a_village_brings_it_down_from_five_hundred() {
        let land = street(&[(buildings::Kind::House, 0.0, -2000.0, 0.0)], Some([0.0, -2000.0, 100.0]));
        let (mut cat, mut prints) = (Cat::new(&land, 0.0, 0.0, 0.0), Prints::default());
        let drive = Drive { forward: 1.0, sprint: true, ..Default::default() };
        let (mut began, mut last) = (None, 0.0);
        for i in 0..1500 {
            cat.step(DT, i as f64 * DT as f64, drive, &land, &mut prints);
            if cat.state == State::Brake && began.is_none() {
                began = Some(cat.at[2]);
            }
            assert!(last - cat.speed < 1.2, "from {last} to {} at {:?}, {:?}", cat.speed, cat.at, cat.state);
            last = cat.speed;
            if cat.at[2] < -1901.0 {
                assert!(cat.speed <= VISITING * 1.1, "{}", cat.speed);
            }
        }
        // About 500 m of skid, as in the design.
        let from = -1900.0 - began.unwrap();
        assert!((-560.0..-470.0).contains(&from), "{from}");
        assert!(cat.at[2] < -1901.0);
    }

    #[test]
    fn it_creeps_to_a_window_and_never_touches_the_wall() {
        let land = street(&[(buildings::Kind::House, 0.0, -20.0, PI / 2.0)], None);
        for (x, z, yaw) in [(3.0, -8.0, 0.5), (-4.0, -6.0, -0.7), (0.0, -9.0, 0.0), (0.0, -4.0, 6.0)] {
            let mut cat = Cat::new(&land, x, z, yaw);
            let mut prints = Prints::default();
            cat.peek([0.0, -16.0 + NOSE], 0.0);
            for i in 0..150 {
                cat.step(DT, i as f64 * DT as f64, Drive::default(), &land, &mut prints);
                assert_eq!(hit(&cat, &land), None, "from {x} {z}");
            }
            let [px, _, pz] = cat.at;
            assert!(px.abs() < 0.1 && (pz + 16.0 - NOSE).abs() < 0.1, "ended at {px} {pz}");
            assert!(cat.yaw.sin().abs() < 0.03 && cat.yaw.cos() > 0.9);
            cat.leave_window();
            assert_eq!(cat.state, State::Ground);
        }
    }

    #[test]
    fn a_roar_opens_the_mouth_and_does_not_stop_a_run() {
        let land = plain();
        let mut cat = Cat::new(&land, 0.0, 0.0, 0.0);
        let mut prints = Prints::default();
        let go = Drive { forward: 1.0, ..Drive::default() };
        run(&mut cat, &land, &mut prints, go, 2.0);
        let speed = cat.speed;
        assert!(cat.roar() && !cat.roar());
        run(&mut cat, &land, &mut prints, go, 0.8);
        assert!(cat.mood()[2] > 0.8 && (cat.speed - speed).abs() < 2.0);
        run(&mut cat, &land, &mut prints, go, 3.0);
        assert!(cat.mood()[2] < 0.05 && cat.roaring() == 0.0);
    }

    #[test]
    fn five_minutes_anywhere_and_no_house_is_hit() {
        let land = Terrain::real();
        let total: Vec<[f32; 5]> = std::thread::scope(|scope| {
            let runs: Vec<_> = (0..48u32)
                .map(|seed| {
                    let land = &land;
                    scope.spawn(move || wander(land, seed))
                })
                .collect();
            runs.into_iter().map(|run| run.join().unwrap()).collect()
        });
        let sum = |i: usize| total.iter().map(|t| t[i]).sum::<f32>();
        println!("leaps {} brakes {} slides {} km {} longest stuck {}", sum(0), sum(1), sum(2), sum(3) / 1000.0,
            total.iter().map(|t| t[4]).fold(0.0, f32::max));
        assert!(sum(0) > 100.0 && sum(1) > 20.0);
    }

    #[test]
    fn it_can_always_turn_away_from_a_wall() {
        let land = Terrain::real();
        let mut prints = Prints::default();
        let mut tight = 0;
        for (i, b) in land.buildings.all.iter().enumerate() {
            // Walk straight into it, then hold the keys to turn away.
            let angle = i as f32 * 2.4;
            let (x, z) = (b.x + angle.sin() * 22.0, b.z + angle.cos() * 22.0);
            let mut cat = Cat::new(&land, x, z, angle);
            if land.is_sea(x, z) || hit(&cat, &land).is_some() {
                continue;
            }
            let mut drive = Drive { forward: 1.0, ..Default::default() };
            for step in 0..240 {
                cat.step(DT, step as f64 * DT as f64, drive, &land, &mut prints);
            }
            // Between two houses there may be no room to turn one way, but then
            // the other works.
            let (from, yaw) = (cat.at, cat.yaw);
            let mut away = |mut cat: Cat, turn: f32| {
                let mut free = false;
                drive.turn = turn;
                for step in 240..600 {
                    cat.step(DT, step as f64 * DT as f64, drive, &land, &mut prints);
                    assert_eq!(hit(&cat, &land), None);
                    free |= (cat.at[0] - from[0]).hypot(cat.at[2] - from[2]) > 5.0
                        || (cat.yaw - yaw).abs() > 3.0;
                }
                free
            };
            let [left, right] = [-1.0, 1.0].map(|turn| away(cat.clone(), turn));
            tight += usize::from(left != right);
            assert!(left || right, "{b:?}: held at {:?}", cat.at);
        }
        assert!(tight < 10, "{tight} places where it can turn only one way");
    }

    #[test]
    fn turning_by_a_wall_does_not_drag_it_backwards() {
        let land = Terrain::real();
        let mut prints = Prints::default();
        let (mut places, mut dragged) = (0, 0);
        for (i, b) in land.buildings.all.iter().enumerate() {
            let angle = i as f32 * 2.4;
            let (x, z) = (b.x + angle.sin() * 22.0, b.z + angle.cos() * 22.0);
            let mut cat = Cat::new(&land, x, z, angle);
            if land.is_sea(x, z) || hit(&cat, &land).is_some() {
                continue;
            }
            // Walk up to it, stop, then turn on the spot.
            let mut drive = Drive { forward: 1.0, ..Default::default() };
            for step in 0..180 {
                drive.forward = if step < 120 { 1.0 } else { 0.0 };
                cat.step(DT, step as f64 * DT as f64, drive, &land, &mut prints);
            }
            for turn in [-1.0, 1.0] {
                let mut cat = cat.clone();
                drive.turn = turn;
                let mut back = 0.0;
                for step in 180..240 {
                    let ([x, _, z], [fx, fz]) = (cat.at, cat.forward());
                    cat.step(DT, step as f64 * DT as f64, drive, &land, &mut prints);
                    back -= ((cat.at[0] - x) * fx + (cat.at[2] - z) * fz).min(0.0);
                    assert_eq!(hit(&cat, &land), None);
                }
                places += 1;
                dragged += usize::from(back > 0.5);
            }
        }
        println!("dragged back in {dragged} of {places} turns");
        assert!(dragged * 10 < places, "dragged back in {dragged} of {places} turns");
    }

    /// Five minutes of someone mashing the keys, always near something to hit.
    fn wander(land: &Terrain, seed: u32) -> [f32; 5] {
        let mut state = seed.wrapping_mul(0x9e37_79b9) | 1;
        let mut dice = || {
            state ^= state << 13;
            state ^= state >> 17;
            state ^= state << 5;
            (state >> 8) as f32 / (1 << 24) as f32
        };
        let mut prints = Prints::default();
        let mut counts = [0.0; 5];
        let mut now = 0.0;
        let mut stuck = 0.0f32;
        for _ in 0..10 {
            // Drop it somewhere near a building, heading roughly that way.
            let mut cat = loop {
                let (angle, far) = (dice() * TAU, 15.0 + 900.0 * dice() * dice());
                // One time in three, a village.
                let (x, z) = if dice() < 0.33 {
                    let v = &land.buildings.villages[(dice() * 6.0) as usize];
                    (v.x, v.z)
                } else {
                    let b = land.buildings.all[(dice() * land.buildings.all.len() as f32) as usize];
                    (b.x, b.z)
                };
                let (x, z) = (x + angle.sin() * far, z + angle.cos() * far);
                let cat = Cat::new(land, x, z, angle + (dice() - 0.5) * 0.3);
                if !land.is_sea(x, z) && hit(&cat, land).is_none() {
                    break cat;
                }
            };
            let mut until = 0.0;
            let mut drive = Drive::default();
            let end = now + 30.0;
            while now < end {
                if now >= until {
                    until = now + 0.2 + 3.0 * dice() as f64;
                    drive = Drive {
                        forward: if dice() < 0.88 { 1.0 } else { -1.0 },
                        turn: ((dice() * 3.0).floor() - 1.0) * dice().sqrt(),
                        creep: dice() < 0.15,
                        sprint: dice() < 0.6,
                        pounce: dice() < 0.15,
                    };
                }
                // Frames come unevenly, down to twenty a second.
                let dt = if dice() < 0.1 { 0.05 } else { 1.0 / 60.0 };
                let (was, from, speed) = (cat.state, cat.at, cat.speed);
                cat.step(dt, now, drive, land, &mut prints);
                now += dt as f64;
                prints.expire(now);
                if let Some(part) = hit(&cat, land) {
                    panic!("seed {seed} at {now:.2}: {part} in a building, {was:?} to {:?}, {speed} m/s, {:?} {}", cat.state, cat.at, cat.yaw);
                }
                let flying = matches!(cat.state, State::Air { .. });
                assert!(flying || !land.is_sea(cat.at[0], cat.at[2]), "seed {seed}: {was:?} to {:?} in the sea", cat.state);
                counts[0] += f32::from(was == State::Ground && matches!(cat.state, State::Air { .. }) && !drive.pounce);
                counts[1] += f32::from(was != State::Brake && cat.state == State::Brake);
                counts[2] += f32::from(cat.stuck(land).is_some() || cat.room < GIRTH + 0.2 && speed > 1.0);
                counts[3] += (cat.at[0] - from[0]).hypot(cat.at[2] - from[2]);
                if drive.forward > 0.0 && drive.turn.abs() > 0.3 && !drive.pounce && cat.state == State::Ground {
                    stuck = if cat.speed < 0.3 { stuck + dt } else { 0.0 };
                }
                counts[4] = counts[4].max(stuck);
            }
        }
        counts
    }
}
