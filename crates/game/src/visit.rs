//! The night in the village: what the player's hands mean there, where the camera
//! goes, how far a roar has rolled, and what the page should hear and show.

use bevy::prelude::*;
use yulecat_world::cat::{Cat, Drive, Kick, NOSE};
use yulecat_world::night::{Night, Noise};
use yulecat_world::scare::{Act, EARSHOT, Event, Household, Paws, SEATS, View, Voice, payoff};
use yulecat_world::stage::{self, LAMP, PANE, Prop};
use yulecat_world::terrain::Terrain;
use yulecat_world::trail::Met;
use yulecat_world::{lerp, smoothstep};

use crate::camera::Shot;
use crate::page;
use crate::render::{Light, ROARS};

/// How fast a roar rolls. Real sound would be there before it was seen to leave.
const ROLL: f32 = 170.0;
/// By then every window that a roar lit is dark again, in seconds.
const ASLEEP: f32 = 16.0;
/// Roofs within this many metres lose their snow.
const ROOFS: f32 = 130.0;
/// The room is drawn in full from this near.
const NEAR: f32 = 150.0;
/// Where a far window starts to show as a point of light, and where it shows fully.
const BEACON: [f32; 2] = [250.0, 700.0];
/// A village this near is where the cat is, in metres.
const HERE: f32 = 400.0;
/// How far across the picture a marker goes before it waits at the edge.
const EDGE: f32 = 0.93;
/// Where the camera stands in the room, and what it looks at.
const EYE: Vec3 = Vec3::new(0.0, 1.62, 5.15);
const AIM: Vec3 = Vec3::new(0.0, 1.28, 0.4);
/// How far into the room the eye's gaze falls.
const FALLS: f32 = 1.1;

/// What the player is pressing, whichever way the house takes it.
#[derive(Clone, Copy, Default)]
pub struct Hands {
    /// Where on the picture the mouse points, -1 to 1 right and up, if it has moved.
    pub point: Option<Vec2>,
    /// Right and up, held.
    pub steer: Vec2,
    pub hiss: bool,
    pub tap: bool,
    pub roar: bool,
    pub meow: bool,
    pub leave: bool,
}

struct Roar {
    at: Vec2,
    time: f32,
    /// One bit for each house it has reached.
    heard: u32,
    /// Whether the player has been told what it did.
    told: bool,
}

/// Plays a visit by itself, for looking at things.
#[derive(Clone, Copy, PartialEq)]
pub enum Part {
    /// Only watches.
    Peek,
    /// Scares the child on the list, or one who is not.
    Scare { right: bool, voice: Voice },
    /// Roars out in the open every few seconds.
    Roar,
}

pub struct Visit {
    pub night: Night,
    /// The house the cat is at, or nearest to.
    near: usize,
    /// Where the player wants the eye.
    aim: Vec2,
    /// Where it is.
    gaze: Vec2,
    /// The last few, oldest first. Lit windows outlast the sound.
    roars: Vec<Roar>,
    /// The grace the page was last told of.
    graced: u32,
    clock: f32,
    /// What the page was last told.
    told: String,
    /// The village the page sends the cat to, by name, until its names are done.
    goal: Option<&'static str>,
    /// The player has been told what to do about racks, and about cairns.
    taught: [bool; 2],
}

impl Visit {
    pub fn new(night: Night) -> Self {
        let rest = Vec2::new(0.0, 1.0);
        Self { night, near: 0, aim: rest, gaze: rest, roars: Vec::new(), graced: u32::MAX, clock: 0.0, told: String::new(), goal: None, taught: [false; 2] }
    }

    /// The house the cat has to do with now.
    pub fn home(&self) -> &Household {
        &self.night.homes[self.near]
    }

    /// The player's hands belong to the eye and not to the legs.
    pub fn busy(&self) -> bool {
        self.home().view != View::Outside
    }

    pub fn inside(&self) -> bool {
        self.home().inside()
    }

    /// The right child is having the fright, and the cat is there to see it.
    pub fn scaring(&self) -> bool {
        self.inside() && self.home().finishing()
    }

    /// Moves everything about the house on. Call before the cat's own step.
    pub fn step(&mut self, dt: f32, hands: Hands, drive: Drive, aspect: f32, cat: &mut Cat, terrain: &Terrain) {
        self.clock += dt;
        if self.inside() {
            if let Some(point) = hands.point {
                self.aim = self.falls(point, aspect);
            }
            self.aim += hands.steer * Vec2::new(4.0, 2.4) * dt;
        } else {
            self.aim = Vec2::new(0.0, 1.0);
        }
        self.aim = self.aim.clamp(Vec2::new(-3.0, 0.2), Vec2::new(3.0, 2.4));
        // A big eye, but a quick one.
        self.gaze += (self.aim - self.gaze) * (1.0 - (-14.0 * dt).exp());

        self.night.begun |= drive.forward != 0.0 || drive.turn != 0.0 || drive.pounce || hands.roar || hands.meow;
        let over = self.night.over.is_some();

        let paws = Paws {
            gaze: self.gaze.into(),
            hiss: hands.hiss,
            tap: hands.tap,
            roar: hands.roar,
            meow: hands.meow,
            // Morning calls the cat away from the glass.
            leave: hands.leave || over,
        };
        self.near = self.night.here(cat.at[0], cat.at[2]);
        let outside = !self.busy();
        let events = self.night.step(dt, paws, drive.creep, cat);
        if outside && hands.roar && cat.roar() {
            if self.roars.len() == ROARS {
                self.roars.remove(0);
            }
            self.roars.push(Roar { at: Vec2::new(cat.at[0], cat.at[2]), time: -0.15, heard: 0, told: false });
            page::sound("far roar");
            // The houses hear it as it reaches them; the bell is close enough to hum at once.
            self.night.roared(cat.at[0], cat.at[2]);
        }
        let met = self.night.travel(dt, cat, terrain);
        self.roll(dt, cat, terrain);
        self.meet(met);
        self.tell(events, cat);
        self.choose(cat);
        self.list(cat);
    }

    /// How close the cat is to someone with nothing new to wear, 0 to 1.
    pub fn scent(&self, cat: &Cat) -> f32 {
        let nearest = self
            .night
            .homes
            .iter()
            .filter(|home| !home.paid())
            .map(|home| (cat.at[0] - home.window.at[0]).hypot(cat.at[2] - home.window.at[2]))
            .fold(f32::MAX, f32::min);
        if self.night.over.is_some() { 0.0 } else { 1.0 - smoothstep(15.0, 220.0, nearest) }
    }

    /// The middle of the houses still to visit in a village.
    fn middle(&self, village: &str) -> Option<Vec2> {
        let left = || self.night.homes.iter().filter(|h| h.village == village && !h.paid());
        let sum: Vec2 = left().map(|h| Vec2::new(h.window.at[0], h.window.at[2])).sum();
        (left().count() > 0).then(|| sum / left().count() as f32)
    }

    /// Keeps to one village until everyone there is done, so that the goal never
    /// swings about on the way. Only walking into another village changes it.
    fn choose(&mut self, cat: &Cat) {
        let from = Vec2::new(cat.at[0], cat.at[2]);
        let ahead = Vec2::new(-cat.yaw.sin(), -cat.yaw.cos());
        let ways: Vec<_> = self
            .night
            .homes
            .chunk_by(|a, b| a.village == b.village)
            .filter_map(|v| Some((v[0].village, self.middle(v[0].village)? - from)))
            .collect();
        if let Some((here, _)) = ways.iter().find(|(_, to)| to.length() < HERE) {
            self.goal = Some(here);
        } else if !ways.iter().any(|(village, _)| Some(*village) == self.goal) {
            // Near, but rather ahead than behind.
            let cost = |to: Vec2| to.length() * (1.5 - ahead.dot(to.normalize_or_zero()));
            self.goal = ways.iter().min_by(|a, b| cost(a.1).total_cmp(&cost(b.1))).map(|(village, _)| *village);
        }
    }

    /// Where on the picture the goal is, -1 to 1 right and up, and whether it is
    /// off to the left (-1) or right (1) of it. Nothing once the cat is there.
    pub fn marker(&self, shot: Shot, aspect: f32, cat: &Cat) -> Option<[f32; 3]> {
        let village = self.goal.filter(|_| !self.busy() && self.night.over.is_none())?;
        let at = self.middle(village)?;
        if at.distance(Vec2::new(cat.at[0], cat.at[2])) < HERE {
            return None;
        }
        let high = self.night.homes.iter().find(|h| h.village == village)?.window.at[1];
        let to = Vec3::new(at.x, high, at.y) - shot.eye;
        let (right, up, ahead) = axes(shot.look);
        let tall = (shot.fov * 0.5).tan();
        let deep = to.dot(ahead);
        let x = to.dot(right) / (deep.max(1.0) * tall * aspect);
        let y = to.dot(up) / (deep.max(1.0) * tall);
        if deep > 0.0 && x.abs() < EDGE {
            return Some([x, y.clamp(-0.5, 0.6), 0.0]);
        }
        let side = if to.dot(right) < 0.0 { -1.0 } else { 1.0 };
        Some([side * EDGE, 0.0, side])
    }

    /// Writes the list, village by village, with the way to each from here. The one
    /// to go to has a star after it.
    fn list(&mut self, cat: &Cat) {
        let mut lines = Vec::new();
        for village in self.night.homes.chunk_by(|a, b| a.village == b.village) {
            let name = village[0].village;
            let way = self
                .middle(name)
                .map(|at| bearing(at - Vec2::new(cat.at[0], cat.at[2]), cat.yaw))
                .unwrap_or_default();
            let star = if self.goal == Some(name) { "\t*" } else { "" };
            lines.push(format!("={name}\t{way}{star}"));
            // A dash before those that are crossed off.
            lines.extend(village.iter().map(|h| format!("{}{}", if h.paid() { "-" } else { "" }, h.wanted())));
        }
        let list = lines.join("\n");
        if list != self.told {
            page::names(&list);
            self.told = list;
        }
    }

    /// Where in the room a point of the picture is.
    fn falls(&self, point: Vec2, aspect: f32) -> Vec2 {
        let (right, up, ahead) = axes(AIM - EYE);
        let high = (fov(aspect) * 0.5).tan();
        let ray = ahead + right * point.x * high * aspect + up * point.y * high;
        let hit = EYE + ray * ((FALLS - EYE.z) / ray.z.min(-0.1));
        Vec2::new(hit.x, hit.y)
    }

    /// Rolls every roar on over the valley.
    fn roll(&mut self, dt: f32, cat: &mut Cat, terrain: &Terrain) {
        for roar in &mut self.roars {
            let before = roar.time.max(0.0) * ROLL;
            roar.time += dt;
            let now = roar.time.max(0.0) * ROLL;
            for building in &terrain.buildings.all {
                let away = Vec2::new(building.x, building.z).distance(roar.at);
                if away < before || away >= now || away > ROOFS {
                    continue;
                }
                // The snow slides off both sides of the roof.
                let [wide, long, walls, _] = building.kind.size();
                let (sin, cos) = building.yaw.sin_cos();
                for i in 0..6 {
                    let side = if i % 2 == 0 { 1.0 } else { -1.0 };
                    let along = (i / 2) as f32 - 1.0;
                    let (out, on) = (side * wide * 0.5, along * long * 0.33);
                    cat.kicks.push(Kick {
                        at: [
                            building.x + out * cos + on * sin,
                            building.foot + walls,
                            building.z - out * sin + on * cos,
                        ],
                        velocity: [cos * side * 2.2, 1.2, -sin * side * 2.2],
                        amount: 1.3,
                    });
                }
            }
            for (i, home) in self.night.homes.iter_mut().enumerate() {
                let [x, _, z] = home.window.at;
                if roar.heard & (1 << i) == 0 && Vec2::new(x, z).distance(roar.at) < now {
                    roar.heard |= 1 << i;
                    // Say so once, the first time it lights a window still to visit.
                    if home.hear(roar.at.x, roar.at.y) && !home.paid() && !roar.told {
                        roar.told = true;
                        page::note("Your roar lights the windows: a gold mark shows a name on your list");
                    }
                }
            }
        }
        self.roars.retain(|roar| roar.time < ASLEEP);
    }

    /// Tells of what the cat met on the way. How to deal with each is said once.
    fn meet(&mut self, met: Vec<Met>) {
        for met in met {
            let (kind, sound, words) = match met {
                Met::Racks => (0, "bells", "Fish racks ahead: Space to jump them.".into()),
                Met::Cairns => (1, "bells", "Cairns ahead: weave between the lanterns.".into()),
                Met::Lad(name) => (2, "sleigh", format!("{name} the Yule Lad, on his sled! Run him down.")),
                Met::Cleared => (3, "feat", "Over the racks".into()),
                Met::Threaded => (3, "feat", "Clean through the cairns".into()),
                Met::Caught(name) => (3, "caught", format!("Caught {name}")),
                Met::Crashed => (4, "clatter", "Into the fish racks".into()),
                Met::Toppled => (4, "clatter", "Into a cairn".into()),
                Met::Escaped(name) => (5, "", format!("{name} got away.")),
            };
            if !sound.is_empty() {
                page::sound(sound);
            }
            match kind {
                0 | 1 if self.taught[kind] => {}
                0..=2 | 5 => page::note(&words),
                // Both also move the meter, or would if it were not full.
                _ => {
                    self.graced = self.night.grace;
                    page::grace(self.graced, &words);
                }
            }
            if kind < 2 {
                self.taught[kind] = true;
            }
        }
    }

    /// Lets the page know what to play and what to write.
    fn tell(&mut self, events: Vec<(usize, Event)>, cat: &mut Cat) {
        let mut why = "";
        for (_, event) in events {
            if event == Event::Cry {
                why = "A child cried";
                page::note("Wrong child: that one has something new.");
            }
            if event == Event::Racket && why.is_empty() {
                why = "You roared at the glass";
            }
            page::sound(match event {
                Event::Peek => "peek",
                Event::Leave => "leave",
                Event::Voice(Voice::Hiss) => "hiss",
                Event::Voice(Voice::Tap) => "tap",
                Event::Voice(Voice::Roar) => "roar",
                Event::Voice(Voice::Meow) => "meow",
                Event::Gasp => "gasp",
                Event::Yelp => "yelp",
                Event::Hush => "hush",
                Event::Knit if self.home().wits.knit > 1.0 => "quick knit",
                Event::Knit => "knit",
                Event::Done => "done",
                Event::Cry => "cry",
                Event::Hide => "hide",
                Event::Racket | Event::Renewed => continue,
            });
        }
        for noise in std::mem::take(&mut self.night.noises) {
            match noise {
                Noise::Pail => {
                    why = "Pail knocked";
                    page::sound("pail");
                    // The milk goes up, so that the eye finds which one it was.
                    for pail in self.night.pails.iter().filter(|p| p.since == 0.0) {
                        let [x, y, z] = pail.at;
                        for i in 0..8 {
                            let (sin, cos) = (i as f32 * std::f32::consts::TAU / 8.0).sin_cos();
                            cat.kicks.push(Kick {
                                at: [x, y + 0.8, z],
                                velocity: [cos * 1.6, 3.0, sin * 1.6],
                                amount: 1.3,
                            });
                        }
                    }
                }
                Noise::Bell => {
                    why = "The church bell hums";
                    page::sound("bell");
                }
                Noise::Morning => {
                    if let Some(tally) = self.night.over {
                        page::sound("morning");
                        page::morning(tally.scared, tally.of, tally.to_spare, tally.grace, tally.score);
                    }
                }
            }
        }
        if self.night.grace != self.graced {
            self.graced = self.night.grace;
            page::grace(self.graced, why);
        }
    }

    /// Takes the camera from behind the cat to the glass, and then through it.
    pub fn film(&self, shot: Shot, aspect: f32, shake: bool) -> Shot {
        let home = self.home();
        let place = stage::place(home);
        let out = self.out();
        let pane = place.transform_point3(PANE);
        match home.view {
            View::Outside => shot,
            View::Lock { time } => lean(shot, pane, out, smoothstep(0.15, 1.15, time)),
            View::Leaving { time } => lean(shot, pane, out, 1.0 - smoothstep(0.0, 0.7, time)),
            View::Inside { time } => {
                let sway = Vec2::new(self.gaze.x, self.gaze.y - 1.0);
                let mut eye = EYE + Vec3::new(sway.x * 0.10, sway.y * 0.05, 0.0);
                let mut aim = AIM + Vec3::new(sway.x * 0.06, 0.0, 0.0);
                // Steps back from the wall as it comes in.
                eye.z -= 0.5 * (1.0 - smoothstep(0.0, 0.7, time));
                let child = &home.children[0];
                if child.act == Act::Payoff {
                    // In close for the knitting, then up to the sock.
                    let t = child.time;
                    let close = smoothstep(payoff::LAND, payoff::BURROW, t)
                        * (1.0 - smoothstep(payoff::KNIT, payoff::SLAP, t));
                    // Drawn slowly in to the window as the lamp goes, then thrown back.
                    let drawn = smoothstep(0.0, payoff::STRIKE, t)
                        * (1.0 - smoothstep(payoff::STRIKE, payoff::STRIKE + 0.09, t));
                    eye = eye.lerp(Vec3::new(0.0, 1.62, 2.6), 0.4 * drawn);
                    let [x, z] = SEATS[child.seat];
                    eye = eye.lerp(Vec3::new(x * 0.45, 1.5, z + 2.9), 0.62 * close);
                    aim = aim.lerp(Vec3::new(x, 0.95, z), 0.62 * close);
                    let sock = smoothstep(payoff::KNIT, payoff::SLAP, t);
                    eye = eye.lerp(Vec3::new(0.0, 1.62, 4.1), 0.7 * sock);
                    aim = aim.lerp(Vec3::new(0.0, 1.62, 0.0), 0.7 * sock);
                }
                if shake && let Some((voice, t)) = home.voice {
                    let hard = match voice {
                        Voice::Roar => 0.075 * (1.0 - smoothstep(0.9, 1.6, t)),
                        Voice::Hiss if child.act == Act::Payoff => 0.09 * (1.0 - smoothstep(0.1, 0.55, t)),
                        Voice::Hiss => 0.02 * (1.0 - smoothstep(0.2, 0.6, t)),
                        Voice::Tap | Voice::Meow => 0.0,
                    };
                    let wobble = |rate: f32| (self.clock * rate).sin() * hard;
                    eye += Vec3::new(wobble(71.0), wobble(83.0), 0.0) * 0.5;
                    aim += Vec3::new(wobble(67.0), wobble(91.0), 0.0);
                }
                Shot {
                    eye: place.transform_point3(eye),
                    look: place.transform_vector3(aim - eye).normalize(),
                    fov: fov(aspect),
                }
            }
        }
    }

    fn out(&self) -> Vec3 {
        let [x, z] = self.home().window.out;
        Vec3::new(x, 0.0, z)
    }

    /// What the renderer needs to light the night with.
    pub fn light(&self, now: f64) -> Light {
        let home = self.home();
        let place = stage::place(home);
        let stare = match home.view {
            View::Inside { time } => 1.1 * smoothstep(0.4, 1.0, time),
            _ => 0.0,
        };
        let roar = self.roars.last().filter(|r| r.time > 0.0).map_or(Vec4::ZERO, |r| {
            let rolled = r.time * ROLL;
            Vec4::new(r.at.x, r.at.y, rolled, 1.0 - smoothstep(EARSHOT * 0.5, EARSHOT * 1.25, rolled))
        });
        Light {
            lamp: place.transform_point3(LAMP).extend(home.lamp),
            pane: place.transform_point3(PANE).extend(home.glow(now)),
            hour: self.night.minutes(),
            out: self.out(),
            stare: place.transform_point3(Vec3::new(self.gaze.x, self.gaze.y, FALLS)).extend(stare),
            roar,
            woken: std::array::from_fn(|i| {
                self.roars.get(i).map_or(Vec4::ZERO, |r| Vec4::new(r.at.x, r.at.y, r.time, ROLL))
            }),
        }
    }

    /// Every house and pail, where they stand in the world.
    pub fn props(&self, now: f64, cat: &Cat) -> Vec<Prop> {
        let mut all = Vec::new();
        for (i, home) in self.night.homes.iter().enumerate() {
            let [x, _, z] = home.window.at;
            let near = (cat.at[0] - x).hypot(cat.at[2] - z) < NEAR;
            let place = stage::place(home);
            let filled = near || (i == self.near && self.inside());
            all.extend(stage::build(home, now, filled).into_iter().map(|mut prop| {
                prop.at = place * prop.at;
                prop
            }));
        }
        // Far off, a lit window is a point of orange, and orange means people.
        for home in self.night.homes.iter().filter(|home| !home.paid()) {
            let at = Vec3::from(home.window.at);
            let away = Vec2::new(at.x - cat.at[0], at.z - cat.at[2]).length();
            if away > BEACON[0] {
                let goal = self.goal == Some(home.village);
                all.push(stage::beacon(at, away, smoothstep(BEACON[0], BEACON[1], away), goal));
            }
        }
        // Over each window a roar has reached that still has a name on the list.
        for home in self.night.homes.iter().filter(|home| !home.paid() && home.flare > 0.0) {
            let at = Vec3::from(home.window.at);
            let away = Vec2::new(at.x - cat.at[0], at.z - cat.at[2]).length();
            all.push(stage::mark(at, away, home.flare, now));
        }
        for pail in self.night.pails.iter().filter(|p| p.out) {
            all.extend(stage::pail(pail.at, pail.since));
        }
        if let Some(thing) = &self.night.trail.thing {
            all.extend(stage::trail(thing, cat.at.into(), now));
        }
        all
    }

    /// Plays the part that `act` asks for, in place of the player.
    pub fn act(&self, act: Part) -> Hands {
        let mut hands = Hands::default();
        match act {
            Part::Peek => {}
            Part::Roar => hands.roar = self.clock % 5.0 > 1.0 && self.clock % 5.0 < 1.05,
            Part::Scare { right, voice } => {
                let View::Inside { time } = self.home().view else {
                    return hands;
                };
                let child = &self.home().children[usize::from(!right)];
                let across = SEATS[child.seat][0] - self.aim.x;
                hands.steer.x = if time < 1.2 { 0.0 } else { (across * 1.5).clamp(-1.0, 1.0) };
                let seen = child.act == Act::Look && child.time > 0.5;
                if time > 2.0 && across.abs() < 0.2 && (seen || time > 6.0) {
                    match voice {
                        Voice::Hiss => hands.hiss = true,
                        Voice::Tap => hands.tap = true,
                        Voice::Roar => hands.roar = true,
                        Voice::Meow => hands.meow = true,
                    }
                }
            }
        }
        hands
    }
}

/// An arrow for the way to go, as the cat faces, and how far: `↗ 8 km`.
fn bearing(to: Vec2, yaw: f32) -> String {
    let (sin, cos) = yaw.sin_cos();
    let ahead = -to.x * sin - to.y * cos;
    let right = to.x * cos - to.y * sin;
    let eighth = (right.atan2(ahead) / std::f32::consts::FRAC_PI_4).round() as i32;
    let arrow = ["↑", "↗", "→", "↘", "↓", "↙", "←", "↖"][eighth.rem_euclid(8) as usize];
    match to.length() {
        away if away < HERE => "here".to_string(),
        away => format!("{arrow} {:.0} km", (away / 1000.0).max(1.0)),
    }
}

/// Where the cat starts so that a few steps bring it to the window.
pub fn doorstep(home: &Household) -> [f32; 3] {
    let window = &home.window;
    let far = NOSE + 12.0;
    [window.at[0] + window.out[0] * far, window.at[2] + window.out[1] * far, window.out[0].atan2(window.out[1])]
}

/// Over the cat's head and down towards the glass.
fn lean(shot: Shot, pane: Vec3, out: Vec3, much: f32) -> Shot {
    let over = pane + out * 6.0 + Vec3::Y * 5.2;
    let eye = shot.eye.lerp(over, 0.8 * much);
    let look = shot.look.lerp((pane - eye).normalize(), much).normalize();
    Shot { eye, look, fov: lerp(shot.fov, 0.55, much) }
}

/// Wide enough to have all three children in a picture of any shape.
fn fov(aspect: f32) -> f32 {
    let wide: f32 = 0.80;
    (wide / aspect.max(0.3)).max(0.43).atan() * 2.0
}

/// Right, up and ahead of a camera that looks along `look`.
fn axes(look: Vec3) -> (Vec3, Vec3, Vec3) {
    let ahead = look.normalize();
    let right = ahead.cross(Vec3::Y).normalize();
    (right, right.cross(ahead), ahead)
}

#[cfg(test)]
mod tests {
    use super::*;
    use yulecat_world::buildings::Buildings;
    use yulecat_world::night::LENGTH;
    use yulecat_world::prints::Prints;

    const WIDE: f32 = 16.0 / 9.0;

    fn visit() -> (Terrain, Cat, Visit) {
        let mut terrain =
            Terrain::decode(include_bytes!("../../../assets/map/snaefellsnes.ychm")).unwrap();
        terrain.buildings =
            Buildings::parse(include_str!("../../../assets/map/buildings.txt"), &terrain).unwrap();
        let night = Night::new(&terrain, 7, LENGTH);
        let [x, z, yaw] = doorstep(&night.homes[0]);
        let cat = Cat::new(&terrain, x, z, yaw);
        (terrain, cat, Visit::new(night))
    }

    fn run(seconds: f32, act: Part, mut each: impl FnMut(&Visit)) -> Visit {
        let (terrain, mut cat, mut visit) = visit();
        let mut prints = Prints::default();
        let creep = Drive { forward: 1.0, creep: true, ..Default::default() };
        let dt = 1.0 / 60.0;
        for i in 0..(seconds / dt) as usize {
            let hands = visit.act(act);
            let drive = if act == Part::Roar { Drive::default() } else { creep };
            visit.step(dt, hands, drive, WIDE, &mut cat, &terrain);
            cat.step(dt, f64::from(i as f32 * dt), drive, &terrain, &mut prints);
            each(&visit);
        }
        visit
    }

    #[test]
    fn the_list_points_the_way_as_the_cat_faces() {
        // Facing north, which is -z.
        assert_eq!(bearing(Vec2::new(0.0, -8000.0), 0.0), "↑ 8 km");
        assert_eq!(bearing(Vec2::new(3000.0, 0.0), 0.0), "→ 3 km");
        assert_eq!(bearing(Vec2::new(0.0, 2000.0), 0.0), "↓ 2 km");
        // Facing west, north is on the right.
        assert_eq!(bearing(Vec2::new(0.0, -5000.0), std::f32::consts::FRAC_PI_2), "→ 5 km");
        assert_eq!(bearing(Vec2::new(100.0, 0.0), 1.0), "here");
    }

    #[test]
    fn the_goal_holds_until_its_village_is_done() {
        let (terrain, _, mut visit) = visit();
        let [x, z, yaw] = crate::START;
        let mut cat = Cat::new(&terrain, x, z, yaw);
        visit.choose(&cat);
        // The village it faces, though another is nearer.
        assert_eq!(visit.goal, Some("Ólafsvík"));
        let there = visit.middle("Ólafsvík").unwrap();
        (cat.at[0], cat.at[2]) = (-1950.0, 7500.0);
        visit.choose(&cat);
        assert_eq!(visit.goal, Some("Ólafsvík"), "it swung to the nearest");
        let shot = Shot { eye: Vec3::from(cat.at), look: Vec3::Z, fov: 0.9 };
        assert_ne!(visit.marker(shot, WIDE, &cat).unwrap()[2], 0.0, "it is behind");
        let look = (Vec3::new(there.x, cat.at[1], there.y) - shot.eye).normalize();
        let [across, _, side] = visit.marker(Shot { look, ..shot }, WIDE, &cat).unwrap();
        assert!(across.abs() < 0.02 && side == 0.0);
        (cat.at[0], cat.at[2]) = (there.x, there.y);
        assert!(visit.marker(shot, WIDE, &cat).is_none(), "it is here");
    }

    #[test]
    fn a_visit_ends_with_the_name_crossed_off() {
        for voice in [Voice::Hiss, Voice::Tap, Voice::Roar] {
            let visit = run(45.0, Part::Scare { right: true, voice }, |_| {});
            assert!(visit.night.scared() > 0, "{voice:?} gets no sock");
        }
    }

    #[test]
    fn the_eye_follows_the_mouse_across_the_whole_room() {
        let (.., visit) = visit();
        let across = |x: f32| visit.falls(Vec2::new(x, -0.3), WIDE).x;
        assert!(across(0.0).abs() < 0.01);
        assert!(across(-0.95) < -2.2 && across(0.95) > 2.6, "{} {}", across(-0.95), across(0.95));
        assert!(visit.falls(Vec2::Y, WIDE).y > visit.falls(Vec2::NEG_Y, WIDE).y + 1.5);
    }

    #[test]
    fn a_roar_in_the_open_reaches_the_window_and_dies_away() {
        let (mut flare, mut loud) = (0.0f32, 0.0f32);
        let visit = run(4.9, Part::Roar, |visit| {
            flare = flare.max(visit.night.homes[0].flare);
            loud = loud.max(visit.light(0.0).roar.w);
        });
        assert!(flare > 0.9 && loud > 0.9);
        assert_eq!(visit.light(0.0).roar.w, 0.0);
    }

    #[test]
    fn a_roar_by_the_church_rings_its_bell() {
        let (terrain, mut cat, mut visit) = visit();
        let church = terrain
            .buildings
            .all
            .iter()
            .filter(|b| b.kind == yulecat_world::buildings::Kind::Church)
            .find(|b| visit.night.homes.iter().any(|h| (b.x - h.window.at[0]).hypot(b.z - h.window.at[2]) < 200.0))
            .unwrap();
        cat.at = [church.x + 30.0, cat.at[1], church.z];
        visit.step(1.0 / 60.0, Hands { roar: true, ..Hands::default() }, Drive::default(), WIDE, &mut cat, &terrain);
        assert!(visit.night.grace < yulecat_world::night::GRACE);
    }

    #[test]
    fn a_second_roar_leaves_the_windows_lit_by_the_first() {
        let visit = run(7.0, Part::Roar, |_| {});
        let light = visit.light(0.0);
        assert!(light.woken[0].z > 5.0 && light.woken[1].w > 0.0);
        assert_eq!(light.woken[2], Vec4::ZERO);
    }

    #[test]
    fn the_camera_is_in_the_room_only_while_the_eye_is_at_the_glass() {
        let (mut seen, mut outside) = (false, false);
        run(12.0, Part::Peek, |visit| {
            let far = Shot { eye: Vec3::ZERO, look: Vec3::NEG_Z, fov: 0.8 };
            let shot = visit.film(far, WIDE, false);
            assert!((shot.look.length() - 1.0).abs() < 1e-3);
            let local = stage::place(visit.home()).inverse().transform_point3(shot.eye);
            if visit.inside() {
                assert!(local.x.abs() < 3.0 && local.z > 0.5 && local.z < 5.5 && local.y < 2.6);
                assert!(shot.look.dot(visit.out()) > 0.9, "it looks out");
                seen = true;
            } else {
                outside |= !seen;
            }
        });
        assert!(seen && outside);
    }
}
