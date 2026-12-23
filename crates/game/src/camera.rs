//! The camera behind the cat: low at the shoulder when it creeps, wide and close
//! to the snow off its hip at a sprint, and never inside a house.

use bevy::prelude::*;
use yulecat_world::cat::{Cat, MPH, SPRINT, State, TROT};
use yulecat_world::terrain::Terrain;
use yulecat_world::{lerp, smoothstep};

/// Metres kept between the camera and the snow, walls and roofs.
const OFF_SNOW: f32 = 0.7;
const OFF_WALLS: f32 = 0.9;
/// Metres from the middle of the cat, at least.
const CLOSEST: f32 = 5.0;
/// Below this speed the camera finds a way round houses; above it, over them.
const QUICK: f32 = 25.0 * MPH;
/// The camera stands off the right hip at every pace, and a little high, not
/// dead astern, where the tail hides the head and the cat looks like a bush.
/// Radians round, easy and at a sprint, and up, which closes as it speeds up.
const QUARTER: [f32; 2] = [0.55, 0.68];
const ABOVE: f32 = 0.08;
/// Radians that it looks from the cat towards the way ahead at a sprint, so that
/// there is something to steer by.
const AHEAD: f32 = 0.13;
/// Metres right of the cat that the camera looks, down at the shoulder.
const SHOULDER: f32 = 0.4;

pub struct Camera {
    /// Set by the player: around the cat from straight behind, radians.
    pub yaw: f32,
    pub pitch: f32,
    pub distance: f32,
    heading: f32,
    height: f32,
    /// 0 to 1, how far down at the shoulder.
    low: f32,
    /// Metres to the right of the cat.
    side: f32,
    /// Radians higher than asked, to see over a house in the way.
    lift: f32,
    /// Metres from the cat, when houses leave less than asked.
    reach: f32,
    /// Metres higher than asked, over houses passed at speed.
    over: f32,
    /// 1 at a hard landing, falling to 0.
    jolt: f32,
    /// The average speed lately, and how far the cat is ahead of where that
    /// would put it.
    cruise: f32,
    surge: f32,
    clock: f32,
    before: State,
}

#[derive(Clone, Copy)]
pub struct Shot {
    pub eye: Vec3,
    pub look: Vec3,
    /// Radians.
    pub fov: f32,
}

/// How much `eye` must rise for the snow not to come between it and `to`.
fn brow(terrain: &Terrain, eye: Vec3, to: Vec3) -> f32 {
    (0..10).fold(0.0, |most, i| {
        let t = i as f32 * 0.09;
        let p = eye.lerp(to, t);
        most.max((terrain.height(p.x, p.z) + 0.3 - p.y) / (1.0 - t))
    })
}

/// 0 at a trot, 1 at a full sprint.
pub fn pace(cat: &Cat) -> f32 {
    smoothstep(TROT * 0.6, SPRINT * 0.9, cat.speed)
}

impl Camera {
    pub fn new(cat: &Cat, yaw: f32, pitch: f32, distance: f32) -> Self {
        Self {
            yaw,
            pitch,
            distance,
            heading: cat.yaw,
            height: cat.at[1],
            low: 0.0,
            side: 0.0,
            lift: 0.0,
            reach: distance,
            over: 0.0,
            jolt: 0.0,
            surge: 0.0,
            cruise: cat.speed,
            clock: 0.0,
            before: cat.state,
        }
    }

    pub fn turn(&mut self, right: f32, down: f32) {
        self.yaw -= right;
        self.pitch = (self.pitch + down).clamp(-0.15, 1.4);
    }

    pub fn zoom(&mut self, by: f32) {
        self.distance = (self.distance * by).clamp(6.0, 60.0);
    }

    /// Moves on by `dt` and gives the picture to take.
    pub fn follow(&mut self, dt: f32, cat: &Cat, creep: bool, shake: bool, terrain: &Terrain) -> Shot {
        let ease = |rate: f32| 1.0 - (-rate * dt).exp();
        let pace = pace(cat);
        self.clock += dt;
        // Behind the way it is going, so that a drift is seen side on.
        self.heading += (cat.yaw + cat.slip * 0.8 - self.heading) * ease(5.0);
        // Rise only part of the way with a pounce, so that it reads as height.
        let height = lerp(cat.ground, cat.at[1], 0.6);
        self.height += (height - self.height) * ease(8.0 + cat.speed.abs() * 0.3);
        self.low += (f32::from(u8::from(creep)) * (1.0 - pace) - self.low) * ease(2.5);

        let yaw = self.heading + self.yaw + lerp(QUARTER[0], QUARTER[1], pace);
        let right = Vec3::new(yaw.cos(), 0.0, -yaw.sin());
        let body = Vec3::new(cat.at[0], self.height + 3.6 - 0.5 * self.low - 0.4 * pace, cat.at[2]);
        let shoulder = body + right * SHOULDER;
        let beside = terrain.buildings.clearance(shoulder.x, shoulder.z);
        self.side += (SHOULDER * self.low * smoothstep(1.0, 2.5, beside) - self.side) * ease(4.0);

        let distance = self.distance * lerp(1.0, 0.95, self.low) - 1.5 * pace;
        let pitch = (self.pitch + ABOVE * (1.0 - pace) - 0.13 * self.low - 0.11 * pace).clamp(-0.15, 1.4);
        let quick = cat.speed.abs() > QUICK || matches!(cat.state, State::Air { .. });

        // Slowly, among houses: the lowest view of the cat that none of them blocks.
        let back = |pitch: f32| Vec3::new(yaw.sin() * pitch.cos(), pitch.sin(), yaw.cos() * pitch.cos());
        let (mut lift, mut reach) = (0.0, distance);
        if !quick {
            reach = 0.0;
            for i in 0..=9 {
                let higher = (i as f32 * 0.14).min(1.4 - pitch);
                let free = free(terrain, body, back(pitch + higher), distance);
                if free > reach + 0.5 {
                    (lift, reach) = (higher, free);
                }
                if free >= distance {
                    break;
                }
            }
        }
        // Feeling a little to each side, so as to draw in before a corner does it
        // all at once.
        if !quick {
            let pitch = (pitch + lift).min(1.4);
            for side in [-0.5, -0.25, 0.25, 0.5_f32] {
                let turned = Quat::from_rotation_y(side) * back(pitch);
                reach = reach.min(free(terrain, body, turned, distance) + 16.0 * side.abs());
            }
        }
        self.lift += (lift - self.lift) * ease(if lift > self.lift { 6.0 } else { 2.0 });
        self.reach += (reach - self.reach) * ease(if reach < self.reach { 10.0 } else { 3.0 });
        let away = back((pitch + self.lift).min(1.4));
        let mut far = self.reach;
        if !quick {
            far = far.min(free(terrain, body, away, far));
        }
        let focus = body + right * self.side;
        let mut eye = focus + away * far;
        // The camera runs at the cat's average speed, so each shove of its hind
        // legs carries it ahead and it drifts back as it coasts.
        self.cruise += (cat.speed - self.cruise) * ease(2.5);
        let surge = ((cat.speed - self.cruise) * 0.12).clamp(-2.0, 2.0);
        if matches!(cat.state, State::Ground) {
            self.surge += (surge - self.surge) * ease(20.0);
        } else {
            self.surge -= self.surge * ease(4.0);
        }
        eye -= Vec3::new(-cat.yaw.sin(), 0.0, -cat.yaw.cos()) * self.surge;

        // At speed: rise in good time over a house on the way.
        let mut over = 0.0f32;
        if quick {
            let ahead = Vec3::new(-cat.yaw.sin(), 0.0, -cat.yaw.cos()) * cat.speed.abs() * 0.5;
            for i in 0..=24 {
                let p = eye + (body + ahead - eye) * (i as f32 / 24.0);
                if let Some(top) = terrain.buildings.roof(p.x, p.z, 4.0) {
                    over = over.max(top + 1.5 - eye.y);
                }
            }
        }
        // Over a ridge or the brow of a hill that would hide the cat's legs.
        let legs = Vec3::new(cat.at[0], cat.at[1] + 1.2, cat.at[2]);
        over = over.max(brow(terrain, eye, legs).min(distance));
        self.over += (over - self.over) * ease(if over > self.over { 9.0 } else { 1.5 });
        eye.y += self.over;
        // Walls all round: look down from above rather than from inside the fur.
        let flat = (eye - body).with_y(0.0).length();
        eye.y = eye.y.max(body.y + (CLOSEST * CLOSEST - flat * flat).max(0.0).sqrt());
        eye.y = eye.y.max(terrain.height(eye.x, eye.z) + OFF_SNOW);
        if let Some(top) = terrain.buildings.roof(eye.x, eye.z, 0.5) {
            eye.y = eye.y.max(top + 0.5);
        }

        let mut look = (focus - eye).normalize_or(Vec3::NEG_Z);
        look = Quat::from_rotation_y(-AHEAD * pace) * look;
        self.feel(dt, cat);
        if shake {
            let strength = self.strength(cat);
            let wobble = |rate: f32, seed: f32| {
                let t = self.clock * rate + seed;
                (t.sin() + (t * 2.3 + seed).sin() * 0.6) / 1.6
            };
            let up = right.cross(look);
            eye += (right * wobble(31.0, 1.0) + up.abs() * wobble(37.0, 4.0)) * 0.16 * strength;
            eye.y = eye.y.max(terrain.height(eye.x, eye.z) + OFF_SNOW * 0.8);
            look = (look + (right * wobble(23.0, 7.0) + Vec3::Y * wobble(27.0, 2.0)) * 0.011 * strength)
                .normalize();
        }
        Shot { eye, look, fov: (48.0 + 17.0 * pace - 2.0 * self.low).to_radians() }
    }

    fn feel(&mut self, dt: f32, cat: &Cat) {
        self.jolt *= (-6.0 * dt).exp();
        if let (State::Air { time, .. }, State::Ground | State::Brake | State::Skid { .. }) =
            (self.before, cat.state)
        {
            self.jolt = self.jolt.max((time * 0.55).min(1.0));
        }
        self.before = cat.state;
    }

    /// How hard to shake, 0 to 1 or so.
    fn strength(&self, cat: &Cat) -> f32 {
        let speed = (cat.speed.abs() / SPRINT).min(1.0);
        self.jolt
            + match cat.state {
                State::Air { .. } => 0.1 * speed,
                State::Skid { .. } | State::Brake => 0.15 + 0.55 * speed,
                _ => 0.4 * pace(cat),
            }
    }
}

/// How far from `body` the camera can go along `back`, up to `most` metres,
/// before a house comes between.
fn free(terrain: &Terrain, body: Vec3, back: Vec3, most: f32) -> f32 {
    let steps = (most / 0.4).ceil();
    // The fur itself fills the first metres.
    for i in 4..=steps as u32 {
        let far = most * i as f32 / steps;
        let p = body + back * far;
        if terrain.buildings.roof(p.x, p.z, OFF_WALLS).is_some_and(|top| p.y < top + OFF_WALLS) {
            return most * (i - 1) as f32 / steps;
        }
    }
    most
}

#[cfg(test)]
mod tests {
    use super::*;
    use yulecat_world::buildings::Buildings;
    use yulecat_world::cat::Drive;
    use yulecat_world::prints::Prints;

    fn land() -> Terrain {
        let mut land =
            Terrain::decode(include_bytes!("../../../assets/map/snaefellsnes.ychm")).unwrap();
        land.buildings =
            Buildings::parse(include_str!("../../../assets/map/buildings.txt"), &land).unwrap();
        land
    }

    /// Runs through every village and past a hundred farms.
    #[test]
    fn it_stays_out_of_houses_and_snow() {
        let land = land();
        let farms: Vec<_> = land.buildings.all.iter().step_by(5).collect();
        for (n, b) in farms.iter().enumerate() {
            let yaw = n as f32 * 2.4;
            let (x, z) = (b.x + yaw.sin() * 90.0, b.z + yaw.cos() * 90.0);
            let mut cat = Cat::new(&land, x, z, yaw);
            let mut camera = Camera::new(&cat, 0.0, 0.2, 15.0);
            let mut prints = Prints::default();
            let (creep, sprint) = (n % 3 == 0, n % 3 == 1);
            let mut nearest = f32::MAX;
            for i in 0..900 {
                let now = i as f64 / 60.0;
                let turn = ((now as f32 * 0.7 + n as f32).sin() * 1.4).clamp(-1.0, 1.0);
                let drive = Drive { forward: 1.0, turn, creep, sprint, ..Default::default() };
                cat.step(1.0 / 60.0, now, drive, &land, &mut prints);
                cat.kicks.clear();
                let shot = camera.follow(1.0 / 60.0, &cat, creep, i % 2 == 0, &land);
                let eye = shot.eye;
                assert!(shot.look.is_normalized() && shot.fov.is_finite());
                assert!(eye.y > land.height(eye.x, eye.z) + 0.5, "in the snow by {b:?}");
                let roof = land.buildings.roof(eye.x, eye.z, 0.2);
                assert!(roof.is_none_or(|top| eye.y > top + 0.1), "in a house by {b:?}");
                nearest = nearest.min(eye.distance(Vec3::from(cat.at) + Vec3::Y * 3.0));
            }
            assert!(nearest > 4.0, "{nearest} m from the cat by {b:?}");
        }
    }

    /// The three views of the design: creep, trot and sprint.
    #[test]
    fn it_drops_and_widens_with_speed() {
        let land = land();
        let view = |speed: f32, creep: bool| {
            let mut cat = Cat::new(&land, 9000.0, 3500.0, 1.57);
            cat.speed = speed;
            let mut camera = Camera::new(&cat, 0.0, 0.2, 15.0);
            let shot = (0..300).map(|_| camera.follow(1.0 / 60.0, &cat, creep, false, &land)).last();
            let shot = shot.unwrap();
            let back = shot.eye - Vec3::from(cat.at);
            (back.with_y(0.0).length(), -shot.look.y, shot.fov)
        };
        let (creep, trot, sprint) = (view(3.0, true), view(13.0, false), view(SPRINT, false));
        assert!(creep.0 < trot.0 && sprint.0 < trot.0 + 1.0, "{creep:?} {trot:?} {sprint:?}");
        assert!(creep.1 < trot.1 && sprint.1 < trot.1, "{creep:?} {trot:?} {sprint:?}");
        assert!(sprint.2 > trot.2 + 0.25);
    }
}
