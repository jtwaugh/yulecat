//! One lit house: the window the cat looks in at, the three children
//! behind it, and what it takes to scare them.
//!
//! One child has not done their wool work. They wear patched grey, and a basket of
//! wool sits untouched at their feet. The other two each wear one bright new thing.
//! A scare lands best on a child who is looking at the window. Nobody is ever hurt.

use std::f32::consts::PI;

use crate::buildings::{Building, Buildings};
use crate::cat::{Cat, NOSE, State};
use crate::{lerp, smoothstep};

/// Where the house stands in the buildings file.
const HOUSE: [f32; 2] = [-4746.61, -5419.39];
/// The floor of the room is this far above the snow, and the window centre above that.
pub const PLINTH: f32 = 0.8;
pub const SILL: f32 = 0.9;
pub const WINDOW: [f32; 2] = [1.9, 1.5];

/// Seconds for the cat to settle at the glass before the view cuts inside, and to
/// back away again.
const LOCK: f32 = 1.1;
const LEAVE: f32 = 0.7;
/// Metres from the cat's nose to the window at which it is drawn in.
const REACH: f32 = 7.0;
/// Metres from the window at which a finished house is made ready again.
const AWAY: f32 = 45.0;
/// How far a roar carries, in metres.
pub const EARSHOT: f32 = 400.0;

/// Seconds a child hides, and cries, and jumps.
const HIDE: f32 = 20.0;
const CRY: f32 = 5.0;
const JUMP: f32 = 0.8;
/// Seconds between one hiss or tap and the next.
const BREATH: f32 = 0.7;
/// How frightened a meow leaves the child it is meant for: enough that a tap on
/// the glass then finishes it, and never enough by itself.
const DREAD: f32 = 0.6;
/// The nerve at which a child is scared: short of the whole, so that two halves
/// still make it after some has worn off between them.
const ENOUGH: f32 = 0.9;

/// The payoff, in seconds from the scare: the lamp gutters and all goes quiet, the
/// jaws hit the glass, then frozen stiff, up in the air, head first into the basket,
/// legs kicking, knitting, over to the window, and the sock up.
pub mod payoff {
    pub const STRIKE: f32 = 0.75;
    pub const FREEZE: f32 = 0.87;
    pub const LAND: f32 = 1.4;
    pub const DIVE: f32 = 1.75;
    pub const BURROW: f32 = 2.15;
    pub const KNIT: f32 = 3.35;
    pub const RUN: f32 = 3.7;
    pub const SLAP: f32 = 3.9;
    pub const END: f32 = 5.5;
}

/// Where the children sit: right and in from the window, looking out.
pub const SEATS: [[f32; 2]; 3] = [[-2.0, 1.0], [1.55, 0.8], [2.45, 1.5]];

/// A night needs three for each of twelve houses, and none twice.
const NAMES: [&str; 40] = [
    "Jón", "Sigga", "Bjössi", "Gunna", "Láki", "Tóta", "Siggi", "Manga", "Palli", "Dísa", "Nonni",
    "Rúna", "Óli", "Stína", "Doddi", "Lóa", "Kalli", "Helga", "Gvendur", "Imba", "Maggi", "Ella",
    "Einsi", "Bogga", "Finnur", "Þura", "Steini", "Fríða", "Ari", "Dóra", "Halli", "Veiga",
    "Bensi", "Ninna", "Tobbi", "Ásta", "Lalli", "Valla", "Geiri", "Sólveig",
];

/// How many ways a child can be built, and can take a proper scare.
pub const DESIGNS: u8 = 6;
pub const REACTIONS: u8 = 3;

/// How sharp the children are tonight. Word goes round as more are scared.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wits {
    /// Seconds a child stares back at the window: the time there is to hiss.
    pub stare: f32,
    /// The shortest and longest wait between one glance and the next, in seconds.
    gap: [f32; 2],
    /// What a hiss does to a child who is not looking, of a whole fright.
    unseen: f32,
    /// Milk pails put out by each house.
    pub pails: usize,
    /// How many times as fast a sock is knitted, once everyone has seen it done.
    pub knit: f32,
}

impl Wits {
    /// With this many already scared.
    pub const fn after(scared: u32) -> Self {
        let knit = if scared < 3 { 1.0 } else { 2.4 };
        match scared {
            0..=1 => Self { stare: 2.6, gap: [2.0, 3.0], unseen: 0.5, pails: 1, knit },
            2..=4 => Self { stare: 2.0, gap: [3.4, 5.8], unseen: 0.5, pails: 2, knit },
            // From here a meow and a hiss at the back of a head are not enough.
            5..=8 => Self { stare: 1.4, gap: [4.0, 6.0], unseen: 0.3, pails: 3, knit },
            _ => Self { stare: 1.0, gap: [4.0, 7.0], unseen: 0.3, pails: 4, knit },
        }
    }
}

/// How a house is built and furnished.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Room {
    /// A merchant's boarded parlour.
    Parlour,
    /// The living loft of a turf farm.
    Badstofa,
    /// A fisherman's cabin.
    Hut,
    /// A farm kitchen with an iron stove.
    Kitchen,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Clothes {
    /// Grey and patched, with a toe through the sock: no wool work done.
    Patched,
    Mittens,
    Scarf,
    Hat,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Act {
    Busy,
    /// Staring at the window.
    Look,
    /// Jumped, but does not know at what.
    Startle,
    /// Under a blanket.
    Hide,
    Cry,
    Payoff,
}

#[derive(Clone, Copy, Debug)]
pub struct Child {
    pub name: &'static str,
    /// Which of [`SEATS`].
    pub seat: usize,
    pub clothes: Clothes,
    pub act: Act,
    /// Seconds into the act.
    pub time: f32,
    /// Seconds until they next glance at the window.
    glance: f32,
    /// How frightened already, 0 to 1. A whole one is a proper scare.
    pub nerve: f32,
    /// Which hair and build, under [`DESIGNS`], and which fright, under
    /// [`REACTIONS`]. Both go with the name.
    pub design: u8,
    pub reaction: u8,
}

impl Child {
    fn start(&mut self, act: Act) {
        self.act = act;
        self.time = 0.0;
    }

    fn looking(&self) -> bool {
        self.act == Act::Look && self.time > 0.15
    }

    /// Can be scared at all just now.
    fn open(&self) -> bool {
        matches!(self.act, Act::Busy | Act::Look | Act::Startle)
    }
}

/// Where the player is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum View {
    Outside,
    /// The cat is settling at the glass.
    Lock { time: f32 },
    /// In the room, looking out.
    Inside { time: f32 },
    Leaving { time: f32 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Voice {
    Hiss,
    Tap,
    Roar,
    /// Small and pitiful. From the 1932 poem: hear it, and bad luck is close.
    Meow,
}

/// Something to hear, or to put on the page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    Peek,
    Leave,
    Voice(Voice),
    /// A child has noticed the eye.
    Gasp,
    /// The moment before the jaws.
    Hush,
    Yelp,
    Knit,
    /// The sock is up and the name is crossed off.
    Done,
    Cry,
    Hide,
    /// A roar at the glass, loud enough to wake the house.
    Racket,
    /// The house has someone new on the list.
    Renewed,
}

/// What the player asks for in this step, at the window.
#[derive(Clone, Copy, Debug, Default)]
pub struct Paws {
    /// The point in the room the eye is on: right, and up from the floor.
    pub gaze: [f32; 2],
    pub hiss: bool,
    pub tap: bool,
    pub roar: bool,
    pub meow: bool,
    pub leave: bool,
}

/// The middle of the window at the foot of the wall, and the way out of it.
#[derive(Clone, Copy, Debug)]
pub struct Window {
    pub at: [f32; 3],
    pub out: [f32; 2],
    /// Turns the room's axes to the world's. In the room, x is right looking out,
    /// y is up from the floor, and z is in from the window.
    pub yaw: f32,
}

impl Window {
    /// The wall to the right of the ridge.
    pub fn of(building: &Building) -> Self {
        let [w, ..] = building.kind.size();
        let (sin, cos) = building.yaw.sin_cos();
        let out = [cos, -sin];
        Self {
            at: [building.x + out[0] * w * 0.5, building.foot, building.z + out[1] * w * 0.5],
            out,
            yaw: (-out[0]).atan2(-out[1]),
        }
    }

    /// Metres out from the wall, and along it to the right looking out.
    fn from(&self, x: f32, z: f32) -> [f32; 2] {
        let (dx, dz) = (x - self.at[0], z - self.at[2]);
        let (sin, cos) = self.yaw.sin_cos();
        [dx * self.out[0] + dz * self.out[1], dx * cos - dz * sin]
    }

    /// Where the cat stands, `out` metres from the wall.
    fn spot(&self, out: f32) -> [f32; 2] {
        self.beside(out, 0.0)
    }

    /// The ground `out` metres from the wall and `along` it to the right looking out.
    pub(crate) fn beside(&self, out: f32, along: f32) -> [f32; 2] {
        let (sin, cos) = self.yaw.sin_cos();
        [
            self.at[0] + self.out[0] * out + cos * along,
            self.at[2] + self.out[1] * out - sin * along,
        ]
    }
}

pub struct Household {
    /// Index of the house among the buildings.
    pub house: usize,
    pub window: Window,
    pub room: Room,
    /// The village, as the list spells it.
    pub village: &'static str,
    pub children: [Child; 3],
    pub wits: Wits,
    pub view: View,
    pub paws: Paws,
    /// The last sound the cat made here, and seconds since.
    pub voice: Option<(Voice, f32)>,
    /// What the cat is about to do to the glass, once it has gone quiet.
    strike: Option<Voice>,
    /// How bright the room is: 1 with one lamp lit, more when someone fetches another.
    pub lamp: f32,
    /// How brightly the window flares after a roar out in the open, 1 falling to 0.
    pub flare: f32,
    /// Socks finished, and the names that go with them.
    pub done: Vec<&'static str>,
    /// Since the renderer and the page last looked.
    pub events: Vec<Event>,
    /// The window will draw the cat in.
    armed: bool,
    paid: bool,
    /// One night only: nobody new comes once the name is crossed off.
    once: bool,
    /// Names already in use at the other houses.
    taken: Vec<&'static str>,
    seed: u32,
}

impl Household {
    /// `None` if the house is not on the map.
    pub fn new(buildings: &Buildings, seed: u32) -> Option<Self> {
        let (house, window) = Self::find(buildings, HOUSE)?;
        Some(Self::at(house, window, seed, &[]))
    }

    /// One of a night's houses, at `at` in the buildings file, whose children have
    /// none of the names in `taken`.
    pub fn on(buildings: &Buildings, at: [f32; 2], seed: u32, taken: &[&'static str]) -> Option<Self> {
        let (house, window) = Self::find(buildings, at)?;
        Some(Self { once: true, ..Self::at(house, window, seed, taken) })
    }

    fn find(buildings: &Buildings, at: [f32; 2]) -> Option<(usize, Window)> {
        let far = |b: &Building| (b.x - at[0]).hypot(b.z - at[1]);
        let house = (0..buildings.all.len())
            .min_by(|a, b| far(&buildings.all[*a]).total_cmp(&far(&buildings.all[*b])))
            .filter(|i| far(&buildings.all[*i]) < 0.5)?;
        Some((house, Window::of(&buildings.all[house])))
    }

    fn at(house: usize, window: Window, seed: u32, taken: &[&'static str]) -> Self {
        let child = Child {
            name: "",
            seat: 0,
            clothes: Clothes::Patched,
            act: Act::Busy,
            time: 0.0,
            glance: 0.0,
            nerve: 0.0,
            design: 0,
            reaction: 0,
        };
        let mut it = Self {
            house,
            window,
            room: Room::Parlour,
            village: "Ólafsvík",
            children: [child; 3],
            wits: Wits::after(0),
            view: View::Outside,
            paws: Paws { gaze: [0.0, 1.0], ..Paws::default() },
            voice: None,
            strike: None,
            lamp: 1.0,
            flare: 0.0,
            done: Vec::new(),
            events: Vec::new(),
            armed: true,
            paid: false,
            once: false,
            taken: taken.to_vec(),
            seed,
        };
        it.fill();
        it
    }

    /// The name on the list.
    pub fn wanted(&self) -> &'static str {
        self.children[0].name
    }

    /// The name has been crossed off.
    pub fn paid(&self) -> bool {
        self.paid
    }

    pub fn inside(&self) -> bool {
        matches!(self.view, View::Inside { .. })
    }

    /// The right child has had the fright, and the sock is not up yet or the cat is
    /// still watching.
    pub fn finishing(&self) -> bool {
        self.children[0].act == Act::Payoff && (!self.paid || self.inside())
    }

    /// The child the eye is on.
    pub fn target(&self) -> usize {
        let off = |i: &usize| (SEATS[self.children[*i].seat][0] - self.paws.gaze[0]).abs();
        (0..3).min_by(|a, b| off(a).total_cmp(&off(b))).unwrap_or(0)
    }

    fn random(&mut self) -> f32 {
        self.seed = self.seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (self.seed >> 8) as f32 / (1u32 << 24) as f32
    }

    fn pick(&mut self, count: usize) -> usize {
        ((self.random() * count as f32) as usize).min(count - 1)
    }

    /// New children in new places. The first of them is the one on the list.
    fn fill(&mut self) {
        let mut names: Vec<&str> = NAMES
            .into_iter()
            .filter(|n| !self.done.iter().rev().take(6).any(|d| d == n))
            .filter(|n| !self.taken.contains(n))
            .collect();
        // Never the same seat as last time, so it takes a look to know.
        let first = if self.children[0].name.is_empty() {
            self.pick(3)
        } else {
            (self.children[0].seat + 1 + self.pick(2)) % 3
        };
        let flip = self.pick(2);
        let mut bright = vec![Clothes::Mittens, Clothes::Scarf, Clothes::Hat];
        for i in 0..3 {
            let name = names.remove(self.pick(names.len()));
            let seat = if i == 0 { first } else { (first + 1 + (i - 1 + flip) % 2) % 3 };
            let clothes = if i == 0 { Clothes::Patched } else { bright.remove(self.pick(bright.len())) };
            let glance = 2.0 + 1.6 * i as f32 + self.random();
            let which = NAMES.iter().position(|n| *n == name).unwrap_or(0) as u8;
            // The names run boy, girl, boy, girl: the first three designs are
            // boys and the rest girls.
            let design = which % 2 * (DESIGNS / 2) + (which / 2) % (DESIGNS / 2);
            let reaction = (which / 6) % REACTIONS;
            self.children[i] = Child {
                name,
                seat,
                clothes,
                act: Act::Busy,
                time: 0.0,
                glance,
                nerve: 0.0,
                design,
                reaction,
            };
        }
        self.paid = false;
    }

    /// Moves the house and the cat's part in it on by `dt`. Call before the cat's
    /// own step.
    pub fn step(&mut self, dt: f32, paws: Paws, keen: bool, cat: &mut Cat) {
        self.voice = self.voice.map(|(v, t)| (v, t + dt)).filter(|(_, t)| *t < 3.0);
        self.flare = (self.flare - dt / 5.0).max(0.0);
        self.watch(dt, paws, keen, cat);
        let shown = self.view;
        for i in 0..3 {
            self.live(i, dt, matches!(shown, View::Inside { .. }));
        }
        let crying = self.children.iter().any(|c| c.act == Act::Cry && c.time > 0.7);
        let (lamp, rate) = if self.strike.is_some() {
            // It gutters, catching once or twice on the way down.
            let t = self.children[0].time;
            (0.1 + 0.35 * (t * 31.0).sin().max(0.0) * (1.0 - t / payoff::STRIKE).max(0.0), 14.0)
        } else if crying {
            (1.9, 6.0)
        } else {
            (1.0, 6.0)
        };
        self.lamp += (lamp - self.lamp) * (1.0 - (-rate * dt).exp());
    }

    /// Draws the cat in to the window, and lets it go.
    fn watch(&mut self, dt: f32, paws: Paws, keen: bool, cat: &mut Cat) {
        let [out, along] = self.window.from(cat.at[0], cat.at[2]);
        match self.view {
            View::Outside => {
                if self.paid && !self.once && out.hypot(along) > AWAY {
                    self.fill();
                    self.events.push(Event::Renewed);
                }
                if !self.armed {
                    self.armed = out.hypot(along) > NOSE + 9.0;
                    return;
                }
                let [fx, fz] = cat.forward();
                let facing = -(fx * self.window.out[0] + fz * self.window.out[1]);
                let near = out > 1.0 && (out - NOSE).hypot(along) < REACH;
                let slow = cat.state == State::Ground && cat.speed.abs() < 5.5;
                if keen && slow && near && facing > 0.45 {
                    let yaw = self.window.yaw + PI;
                    cat.peek(self.window.spot(NOSE), yaw);
                    self.view = View::Lock { time: 0.0 };
                }
            }
            View::Lock { time } => {
                let time = time + dt;
                self.view = View::Lock { time };
                if paws.leave && time > 0.2 {
                    self.go(cat);
                } else if time > LOCK {
                    self.view = View::Inside { time: 0.0 };
                    self.paws = Paws { gaze: [0.0, 1.0], ..Paws::default() };
                    self.events.push(Event::Peek);
                    // Something soon happens to anyone who only watches.
                    for i in 0..3 {
                        let soon = 1.8 + 1.5 * self.random() + 1.3 * i as f32;
                        self.children[i].glance = self.children[i].glance.clamp(1.5, soon.max(1.5));
                    }
                }
            }
            View::Inside { time } => {
                self.view = View::Inside { time: time + dt };
                self.paws = paws;
                self.play(paws);
                let child = &self.children[0];
                let over = child.act == Act::Payoff && child.time > payoff::END;
                // It has only just come back to look at a finished sock.
                let over = over && time > 4.0;
                if over || paws.leave && time > 0.3 {
                    self.go(cat);
                }
            }
            View::Leaving { time } => {
                self.view = View::Leaving { time: time + dt };
                if time > LEAVE {
                    cat.leave_window();
                    self.view = View::Outside;
                    self.armed = false;
                }
            }
        }
    }

    fn go(&mut self, cat: &mut Cat) {
        cat.peek(self.window.spot(NOSE + 3.5), self.window.yaw + PI);
        self.view = View::Leaving { time: 0.0 };
        self.events.push(Event::Leave);
    }

    /// The cat's side of it.
    fn play(&mut self, paws: Paws) {
        let since = self.voice.map_or(9.0, |(v, t)| if v == Voice::Roar { t - 1.0 } else { t });
        if since < BREATH || self.strike.is_some() {
            return;
        }
        let voice = if paws.roar {
            Voice::Roar
        } else if paws.hiss {
            Voice::Hiss
        } else if paws.tap {
            Voice::Tap
        } else if paws.meow {
            Voice::Meow
        } else {
            return;
        };
        let target = self.target();
        if target == 0 && voice != Voice::Meow && self.frightens(voice) {
            self.hush(voice);
            return;
        }
        self.voice = Some((voice, 0.0));
        self.events.push(Event::Voice(voice));
        if voice == Voice::Meow {
            self.dread();
            return;
        }
        if voice == Voice::Roar {
            // Nobody minds a victory roar.
            if self.children[0].act != Act::Payoff {
                self.events.push(Event::Racket);
            }
            for i in (0..3).filter(|i| *i != target) {
                self.hide(i);
            }
        }
        let fright = self.fright(target, voice);
        let child = &mut self.children[target];
        if !child.open() {
            return;
        }
        let looking = child.looking();
        child.nerve += fright;
        if child.nerve >= ENOUGH {
            self.scare(target);
        } else if voice == Voice::Tap {
            // Tapping again does not hold a look that is already ending.
            if !looking {
                child.start(Act::Look);
                self.events.push(Event::Gasp);
            }
        } else {
            child.start(Act::Startle);
        }
    }

    /// A meow is not aimed. Whoever has nothing new knows who it is for, wherever
    /// the eye is, and looks round. The others have nothing to fear.
    fn dread(&mut self) {
        let child = &mut self.children[0];
        if !child.open() {
            return;
        }
        child.nerve = child.nerve.max(DREAD);
        if child.act != Act::Look {
            child.start(Act::Look);
            self.events.push(Event::Gasp);
        }
    }

    /// How much of a whole fright `voice` is to child `i` as they are now.
    fn fright(&self, i: usize, voice: Voice) -> f32 {
        let looking = self.children[i].looking();
        match voice {
            Voice::Roar => 1.0,
            Voice::Hiss if looking => 1.0,
            Voice::Hiss => self.wits.unseen,
            Voice::Tap if looking => 0.5,
            // Only a noise at the window. They look round.
            Voice::Tap | Voice::Meow => 0.0,
        }
    }

    /// Whether `voice` is all that the child on the list still needs.
    fn frightens(&self, voice: Voice) -> bool {
        self.children[0].open() && self.children[0].nerve + self.fright(0, voice) >= ENOUGH
    }

    /// The scare is on its way: the lamp gutters, nobody moves, and the others
    /// follow the look to the window.
    fn hush(&mut self, voice: Voice) {
        if voice == Voice::Tap {
            // The claw is heard first, and the teeth come after it.
            self.voice = Some((voice, 0.0));
            self.events.push(Event::Voice(voice));
        } else {
            self.voice = None;
        }
        self.strike = Some(if voice == Voice::Roar { Voice::Roar } else { Voice::Hiss });
        self.events.push(Event::Hush);
        self.children[0].nerve = 0.0;
        self.children[0].start(Act::Payoff);
        for child in &mut self.children[1..] {
            if child.open() && child.act != Act::Look {
                child.start(Act::Look);
            }
        }
    }

    /// The jaws hit the glass. One of the others dives for a blanket and one leaps
    /// off the stool; from a roar both hide.
    fn land(&mut self, voice: Voice) {
        self.voice = Some((voice, 0.0));
        self.lamp = 1.7;
        self.events.extend([Event::Voice(voice), Event::Yelp]);
        self.hide(1);
        if voice == Voice::Roar {
            self.events.push(Event::Racket);
            self.hide(2);
        } else if self.children[2].open() {
            self.children[2].start(Act::Startle);
        }
    }

    /// Any child but the one on the list has something new, and only cries.
    fn scare(&mut self, i: usize) {
        let child = &mut self.children[i];
        child.nerve = 0.0;
        child.start(Act::Cry);
        self.events.extend([Event::Yelp, Event::Cry]);
    }

    fn hide(&mut self, i: usize) {
        if self.children[i].act != Act::Payoff {
            self.children[i].start(Act::Hide);
            self.events.push(Event::Hide);
        }
    }

    /// The cat roars somewhere out in the open. True if this house hears it.
    pub fn hear(&mut self, x: f32, z: f32) -> bool {
        let [out, along] = self.window.from(x, z);
        if out.hypot(along) > EARSHOT {
            return false;
        }
        // The window shows where the child on the list is; the others hide from it.
        if !self.paid {
            self.flare = 1.0;
        }
        self.hide(1);
        self.hide(2);
        true
    }

    /// One child's side of it.
    fn live(&mut self, i: usize, dt: f32, watched: bool) {
        let stared = watched && self.target() == i;
        let Wits { stare, gap: [least, most], knit, .. } = self.wits;
        let next = least + (most - least) * self.random();
        // One at a time, so that there is always one to go for.
        let taken = (0..3).any(|j| j != i && self.children[j].act == Act::Look);
        let child = &mut self.children[i];
        let was = child.time;
        let knitting = child.act == Act::Payoff && (payoff::BURROW..payoff::KNIT).contains(&was);
        child.time += if knitting { dt * knit } else { dt };
        child.nerve = (child.nerve - dt / 14.0).max(0.0);
        let after = child.time;
        let passed = |t: f32| was < t && after >= t;
        match child.act {
            Act::Busy => {
                child.glance -= dt * if stared { 1.5 } else { 1.0 };
                if child.glance <= 0.0 && watched && !taken {
                    child.start(Act::Look);
                    self.events.push(Event::Gasp);
                }
            }
            Act::Look if after > stare => {
                child.start(Act::Busy);
                child.glance = next;
            }
            Act::Startle if after > JUMP => child.start(Act::Look),
            Act::Hide if after > HIDE => {
                child.start(Act::Busy);
                child.glance = next;
            }
            Act::Cry if after > CRY => {
                child.start(Act::Busy);
                child.glance = next + 2.0;
            }
            Act::Payoff => {
                let strike = if passed(payoff::STRIKE) { self.strike.take() } else { None };
                if passed(payoff::BURROW) {
                    self.events.push(Event::Knit);
                }
                if passed(payoff::SLAP) {
                    self.paid = true;
                    self.done.push(child.name);
                    self.events.push(Event::Done);
                }
                if let Some(voice) = strike {
                    self.land(voice);
                }
            }
            _ => {}
        }
    }

    /// How much the window lights the snow, with a flicker that the lamp has.
    pub fn glow(&self, now: f64) -> f32 {
        let t = now as f32;
        let flicker = 0.03 * (t * 9.1).sin() + 0.03 * (t * 13.7 + 1.0).sin();
        self.lamp * lerp(1.0, 4.0, smoothstep(0.0, 0.6, self.flare)) + flicker
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cat::Drive;
    use crate::prints::Prints;
    use crate::terrain::Terrain;

    const DT: f32 = 1.0 / 60.0;

    struct Play {
        land: Terrain,
        home: Household,
        cat: Cat,
        prints: Prints,
        heard: Vec<Event>,
    }

    impl Play {
        /// In front of the house, facing it.
        fn new(out: f32) -> Self {
            let land = Terrain::real();
            let home = Household::new(&land.buildings, 7).expect("the house is on the map");
            let [x, z] = home.window.spot(out);
            let cat = Cat::new(&land, x, z, home.window.yaw + PI);
            Self { land, home, cat, prints: Prints::default(), heard: Vec::new() }
        }

        fn at_window() -> Self {
            let mut play = Self::new(9.0);
            play.run(2.0, Paws::default(), true);
            assert!(play.home.inside());
            play
        }

        fn step(&mut self, paws: Paws, keen: bool) {
            let drive = Drive { creep: keen, forward: f32::from(u8::from(keen)), ..Drive::default() };
            self.home.step(DT, paws, keen, &mut self.cat);
            self.cat.step(DT, 0.0, drive, &self.land, &mut self.prints);
            self.heard.append(&mut self.home.events);
        }

        fn run(&mut self, seconds: f32, paws: Paws, keen: bool) {
            for _ in 0..(seconds / DT) as usize {
                self.step(paws, keen);
            }
        }

        fn gaze(&self, i: usize) -> Paws {
            Paws { gaze: [SEATS[self.home.children[i].seat][0], 1.0], ..Paws::default() }
        }

        /// Waits until a child looks at the window, and then does `voice`.
        fn time_it(&mut self, i: usize, voice: impl Fn(Paws) -> Paws) {
            let gaze = self.gaze(i);
            for _ in 0..(12.0 / DT) as usize {
                self.step(gaze, false);
                if self.home.children[i].looking() {
                    return self.step(voice(gaze), false);
                }
            }
            panic!("child {i} never looked");
        }
    }

    fn hiss(paws: Paws) -> Paws {
        Paws { hiss: true, ..paws }
    }

    #[test]
    fn creeping_up_to_the_window_goes_inside() {
        let mut play = Play::new(20.0);
        play.run(0.5, Paws::default(), true);
        assert_eq!(play.home.view, View::Outside);
        play.run(5.0, Paws::default(), true);
        assert!(play.home.inside(), "{:?} at {:?}", play.home.view, play.cat.at);
        assert!(play.heard.contains(&Event::Peek));
    }

    #[test]
    fn facing_away_or_passing_by_does_not() {
        let mut play = Play::new(9.0);
        play.cat.yaw += PI;
        play.step(Paws::default(), true);
        assert_eq!(play.home.view, View::Outside);
        let mut play = Play::new(9.0);
        play.step(Paws::default(), false);
        assert_eq!(play.home.view, View::Outside);
    }

    #[test]
    fn a_hiss_at_the_right_moment_gets_a_sock_and_crosses_off_the_name() {
        let mut play = Play::at_window();
        let name = play.home.wanted();
        play.time_it(0, hiss);
        assert_eq!(play.home.children[0].act, Act::Payoff);
        assert!(!play.home.paid());
        play.run(payoff::SLAP + 0.1, Paws::default(), false);
        assert!(play.home.paid());
        assert_eq!(play.home.done, [name]);
        // The cat is let go by itself, and only once.
        play.run(6.0, Paws::default(), false);
        assert_eq!(play.home.view, View::Outside);
        assert_eq!(play.cat.state, State::Ground);
        assert_eq!(play.heard.iter().filter(|e| **e == Event::Done).count(), 1);
    }

    #[test]
    fn the_lamp_gutters_in_silence_before_the_jaws() {
        let mut play = Play::at_window();
        play.time_it(0, hiss);
        play.heard.clear();
        play.run(payoff::STRIKE - 0.1, Paws::default(), false);
        assert!(play.home.lamp < 0.35, "{}", play.home.lamp);
        assert!(play.heard.is_empty() && play.home.voice.is_none(), "{:?}", play.heard);
        play.run(0.15, Paws::default(), false);
        assert_eq!(play.heard, [Event::Voice(Voice::Hiss), Event::Yelp, Event::Hide]);
        assert!(play.home.lamp > 1.0);
        assert_eq!(play.home.children.map(|c| c.act), [Act::Payoff, Act::Hide, Act::Startle]);
    }

    #[test]
    fn socks_are_knitted_faster_after_the_third() {
        let mut took = Vec::new();
        for scared in [2, 3] {
            let mut play = Play::at_window();
            play.home.wits = Wits::after(scared);
            play.time_it(0, hiss);
            let mut steps = 0;
            while !play.home.paid() {
                play.step(Paws::default(), false);
                steps += 1;
            }
            took.push(steps as f32 * DT);
        }
        assert!((took[0] - payoff::SLAP).abs() < 0.05, "{took:?}");
        assert!(took[1] < took[0] - 0.6, "{took:?}");
    }

    #[test]
    fn a_badly_timed_hiss_only_startles_and_a_second_finishes_it() {
        let mut play = Play::at_window();
        let gaze = play.gaze(0);
        play.step(hiss(gaze), false);
        assert_eq!(play.home.children[0].act, Act::Startle);
        // It looks round at once, which is the moment.
        play.run(JUMP + 0.3, gaze, false);
        assert_eq!(play.home.children[0].act, Act::Look);
        play.step(hiss(gaze), false);
        assert_eq!(play.home.children[0].act, Act::Payoff);
    }

    #[test]
    fn two_hisses_are_enough_however_soon_the_second_comes() {
        // From the earliest the second is heard, to the end of the look that the
        // first one earns.
        for tenths in 7..=25 {
            let mut play = Play::at_window();
            let gaze = play.gaze(0);
            play.step(hiss(gaze), false);
            play.run(tenths as f32 * 0.1 + 0.02, gaze, false);
            play.step(hiss(gaze), false);
            assert_eq!(play.home.children[0].act, Act::Payoff, "{tenths} tenths apart");
        }
    }

    #[test]
    fn a_tap_makes_the_child_look() {
        let mut play = Play::at_window();
        let gaze = play.gaze(0);
        play.step(Paws { tap: true, ..gaze }, false);
        assert_eq!(play.home.children[0].act, Act::Look);
        play.run(BREATH + 0.05, gaze, false);
        play.step(hiss(gaze), false);
        assert_eq!(play.home.children[0].act, Act::Payoff);
    }

    #[test]
    fn a_meow_turns_only_the_child_on_the_list_and_a_tap_then_finishes_it() {
        let mut play = Play::at_window();
        // Looking at somebody else makes no difference.
        let gaze = play.gaze(1);
        play.step(Paws { meow: true, ..gaze }, false);
        let acts = play.home.children.map(|c| c.act);
        assert_eq!(acts, [Act::Look, Act::Busy, Act::Busy]);
        let gaze = play.gaze(0);
        play.run(BREATH + 0.05, gaze, false);
        play.step(Paws { tap: true, ..gaze }, false);
        assert_eq!(play.home.children[0].act, Act::Payoff);
    }

    #[test]
    fn meowing_alone_never_scares_anyone() {
        let mut play = Play::at_window();
        let gaze = play.gaze(0);
        for _ in 0..8 {
            play.step(Paws { meow: true, ..gaze }, false);
            play.run(BREATH + 0.05, gaze, false);
        }
        assert!(!play.heard.contains(&Event::Yelp));
    }

    #[test]
    fn scaring_a_dressed_child_earns_tears_and_a_brighter_lamp() {
        let mut play = Play::at_window();
        play.time_it(1, hiss);
        assert_eq!(play.home.children[1].act, Act::Cry);
        play.run(2.0, Paws::default(), false);
        assert!(play.home.lamp > 1.7);
        assert!(!play.home.paid() && play.home.done.is_empty());
        play.run(CRY, play.gaze(0), false);
        assert!(play.home.lamp < 1.1);
        assert_ne!(play.home.children[1].act, Act::Cry);
    }

    #[test]
    fn a_roar_needs_no_timing_but_sends_the_others_under_blankets() {
        let mut play = Play::at_window();
        let gaze = play.gaze(0);
        play.step(Paws { roar: true, ..gaze }, false);
        assert!(!play.heard.contains(&Event::Voice(Voice::Roar)));
        play.run(payoff::STRIKE + 0.05, gaze, false);
        assert!(play.heard.contains(&Event::Voice(Voice::Roar)));
        let acts = play.home.children.map(|c| c.act);
        assert_eq!(acts, [Act::Payoff, Act::Hide, Act::Hide]);
        // At the wrong child, the one on the list hides too.
        let mut play = Play::at_window();
        let gaze = play.gaze(2);
        play.step(Paws { roar: true, ..gaze }, false);
        assert_eq!(play.home.children.map(|c| c.act), [Act::Hide, Act::Hide, Act::Cry]);
        play.run(HIDE - 1.0, gaze, false);
        assert_eq!(play.home.children[0].act, Act::Hide);
        play.run(1.2, gaze, false);
        assert_ne!(play.home.children[0].act, Act::Hide);
    }

    #[test]
    fn a_roar_at_the_glass_is_heard_but_a_victory_roar_is_not_minded() {
        let mut play = Play::at_window();
        let gaze = play.gaze(0);
        play.step(Paws { roar: true, ..gaze }, false);
        play.run(3.0, gaze, false);
        play.step(Paws { roar: true, ..gaze }, false);
        assert_eq!(play.heard.iter().filter(|e| **e == Event::Voice(Voice::Roar)).count(), 2);
        assert_eq!(play.heard.iter().filter(|e| **e == Event::Racket).count(), 1);
    }

    #[test]
    fn the_children_grow_sharper_as_the_night_goes_on() {
        let wits: Vec<_> = (0..12).map(Wits::after).collect();
        for pair in wits.windows(2) {
            assert!(pair[1].stare <= pair[0].stare && pair[1].pails >= pair[0].pails);
        }
        assert!(wits[11].stare < wits[0].stare * 0.5);
        // The look a tap earns ends sooner, and then the moment has gone.
        for (scared, act) in [(0, Act::Look), (11, Act::Busy)] {
            let mut play = Play::at_window();
            play.home.wits = Wits::after(scared);
            let gaze = play.gaze(0);
            play.step(Paws { tap: true, ..gaze }, false);
            play.run(1.2, gaze, false);
            assert_eq!(play.home.children[0].act, act, "{scared} scared");
        }
    }

    #[test]
    fn late_in_the_night_a_meow_and_a_hiss_need_the_child_to_be_looking() {
        for (scared, looking, act) in [
            (0, false, Act::Payoff),
            (11, false, Act::Startle),
            (11, true, Act::Payoff),
        ] {
            let mut play = Play::at_window();
            play.home.wits = Wits::after(scared);
            let gaze = play.gaze(0);
            play.step(Paws { meow: true, ..gaze }, false);
            play.run(BREATH + 0.05, gaze, false);
            if !looking {
                play.home.children[0].start(Act::Busy);
            }
            play.step(hiss(gaze), false);
            assert_eq!(play.home.children[0].act, act, "{scared} scared, looking: {looking}");
        }
    }

    #[test]
    fn a_roar_in_the_open_lights_the_window_within_earshot() {
        let mut play = Play::new(300.0);
        assert!(play.home.hear(play.cat.at[0], play.cat.at[2]));
        assert_eq!(play.home.flare, 1.0);
        assert_eq!(play.home.children.map(|c| c.act), [Act::Busy, Act::Hide, Act::Hide]);
        let mut play = Play::new(500.0);
        assert!(!play.home.hear(play.cat.at[0], play.cat.at[2]));
        assert_eq!(play.home.flare, 0.0);
    }

    #[test]
    fn it_does_not_pull_the_cat_straight_back_in() {
        let mut play = Play::at_window();
        play.run(0.4, Paws::default(), true);
        play.step(Paws { leave: true, ..Paws::default() }, true);
        play.run(2.0, Paws::default(), true);
        assert_eq!(play.home.view, View::Outside);
        // Creeping again where it stands is not asking to go back in.
        play.run(0.1, Paws::default(), false);
        play.run(2.5, Paws::default(), true);
        assert_eq!(play.home.view, View::Outside);
        // Going away and coming back is.
        let yaw = play.home.window.yaw + PI;
        let [x, z] = play.home.window.spot(NOSE + 14.0);
        play.cat = Cat::new(&play.land, x, z, yaw);
        play.step(Paws::default(), false);
        play.run(4.0, Paws::default(), true);
        assert!(play.home.inside());
    }

    #[test]
    fn someone_new_is_on_the_list_when_the_cat_comes_back() {
        let mut play = Play::at_window();
        let (name, seat) = (play.home.wanted(), play.home.children[0].seat);
        play.time_it(0, hiss);
        play.run(12.0, Paws::default(), false);
        play.cat = Cat::new(&play.land, play.cat.at[0], play.cat.at[2] + 60.0, 0.0);
        play.step(Paws::default(), false);
        assert!(play.heard.contains(&Event::Renewed) && !play.home.paid());
        assert_ne!(play.home.wanted(), name);
        assert_ne!(play.home.children[0].seat, seat);
    }

    #[test]
    fn the_child_on_the_list_may_sit_anywhere() {
        let window = Window { at: [0.0; 3], out: [0.0, 1.0], yaw: PI };
        let (mut first, mut second) = ([0; 3], [0; 3]);
        for seed in 0..600 {
            let mut home = Household::at(0, window, seed * 7919, &[]);
            first[home.children[0].seat] += 1;
            home.fill();
            second[home.children[0].seat] += 1;
        }
        for count in first.into_iter().chain(second) {
            assert!((140..260).contains(&count), "{first:?} then {second:?}");
        }
    }

    #[test]
    fn there_is_always_one_dodger_and_everyone_has_a_seat() {
        for seed in 0..200 {
            let window = Window { at: [0.0; 3], out: [0.0, 1.0], yaw: PI };
            let mut home = Household::at(0, window, seed, &[]);
            for _ in 0..4 {
                home.fill();
                let mut seats = home.children.map(|c| c.seat);
                seats.sort();
                assert_eq!(seats, [0, 1, 2]);
                let grey = home.children.iter().filter(|c| c.clothes == Clothes::Patched).count();
                assert_eq!(grey, 1);
                assert_ne!(home.children[1].clothes, home.children[2].clothes);
            }
        }
    }
}
