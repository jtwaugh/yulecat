//! One night on Snæfellsnes: twelve names on the list in six villages, the hours
//! until sunrise, and how quietly it was all done.
//!
//! A night always ends in a result, never a game over. A child who is missed wakes
//! up to Christmas with nothing new to wear.

use crate::buildings::Kind;
use crate::cat::{CREEP, Cat, State};
use crate::scare::{Event, Household, Paws, Room, View, Wits};
use crate::terrain::Terrain;
use crate::trail::{Met, Trail};

/// Real seconds from midnight to sunrise.
pub const LENGTH: f32 = 720.0;

/// Sunrise at Ólafsvík on 25 December, 10:09, in minutes after midnight.
pub const SUNRISE: f32 = 609.0;

/// A lit house with a name on the list.
pub struct Lit {
    pub village: &'static str,
    /// Where it stands in the buildings file.
    pub at: [f32; 2],
    pub room: Room,
}

const fn lit(village: &'static str, x: f32, z: f32, room: Room) -> Lit {
    Lit { village, at: [x, z], room }
}

/// The twelve, village by village, as the list is written.
pub const HOUSES: [Lit; 12] = [
    lit("Ólafsvík", -4746.61, -5419.39, Room::Parlour),
    lit("Ólafsvík", -4758.45, -5469.28, Room::Kitchen),
    lit("Ólafsvík", -4804.78, -5540.08, Room::Parlour),
    lit("Ólafsvík", -4699.2, -5527.61, Room::Badstofa),
    lit("Sandur", -12807.73, -8225.44, Room::Hut),
    lit("Sandur", -12808.53, -8191.18, Room::Hut),
    lit("Arnarstapi", -1894.43, 9066.21, Room::Badstofa),
    lit("Arnarstapi", -2000.55, 9083.24, Room::Kitchen),
    lit("Hellnar", -3111.22, 11014.78, Room::Badstofa),
    lit("Búðir", 10032.46, 3913.84, Room::Parlour),
    lit("Grundarfjörður", 16466.48, -7128.05, Room::Badstofa),
    lit("Grundarfjörður", 16574.4, -7088.2, Room::Kitchen),
];

/// What grace a night starts with, and what each thing costs.
pub const GRACE: u32 = 100;
const CRIED: u32 = 12;
const PAIL: u32 = 4;
/// A roar at the glass always works, so it is what the clumsy pay for.
const ROAR: u32 = 6;
/// Points for each game minute left before sunrise. At this rate a kicked pail is
/// paid for by about twenty seconds saved.
const SPARE: u32 = 5;
const BELL: u32 = 6;

/// Milk pails by each window: metres out from the wall, and along it. A cat that
/// creeps straight up to the glass passes between them. They are put out in this
/// order as the night goes on.
const PAILS: [[f32; 2]; 4] = [[2.2, 5.0], [13.0, -5.0], [8.0, -4.5], [20.0, 4.5]];

/// How near the tail has to pass to set a pail wobbling, and the church to set its
/// bell humming, in metres.
const BRUSH: f32 = 2.2;
const HUM: f32 = 17.0;
/// The tail, in metres behind the middle of the cat.
const TAIL: [f32; 2] = [3.0, 9.0];
/// Faster than this the tail swings.
const CAREFUL: f32 = CREEP * 1.15;
/// Seconds a pail wobbles and a bell hums, before either can be set off again.
pub const SETTLE: f32 = 6.0;

#[derive(Clone, Copy, Debug)]
pub struct Pail {
    pub at: [f32; 3],
    /// The house it belongs to, and its place in the order they are put out.
    home: usize,
    order: usize,
    /// It has been put out. Until then it is neither seen nor knocked.
    pub out: bool,
    /// Seconds since it was knocked; [`SETTLE`] or more when still.
    pub since: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Noise {
    Pail,
    Bell,
    /// The night is over.
    Morning,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tally {
    pub scared: u32,
    pub of: u32,
    /// Minutes of the night still to run when the last name was crossed off.
    pub to_spare: u32,
    pub grace: u32,
    pub score: u32,
}

impl Tally {
    fn new(scared: u32, of: u32, to_spare: u32, grace: u32, feats: u32) -> Self {
        // Grace counts for as much as there is something to be graceful about.
        let score = scared * (1000 + 2 * grace) + SPARE * to_spare + feats;
        Self { scared, of, to_spare, grace, score }
    }
}

pub struct Night {
    pub homes: Vec<Household>,
    pub pails: Vec<Pail>,
    /// What it meets between the villages, and the score that has brought.
    pub trail: Trail,
    pub feats: u32,
    church: Option<[f32; 2]>,
    bell: f32,
    /// Real seconds gone, and how many there are.
    pub clock: f32,
    pub length: f32,
    /// Off in free play: the clock stands at midnight and the sun never ends it.
    pub timed: bool,
    pub grace: u32,
    /// Nothing moves the clock until the player does.
    pub begun: bool,
    pub over: Option<Tally>,
    /// Since the page last listened.
    pub noises: Vec<Noise>,
}

impl Night {
    pub fn new(land: &Terrain, seed: u32, length: f32) -> Self {
        let mut taken = Vec::new();
        let mut homes = Vec::new();
        for (i, lit) in HOUSES.iter().enumerate() {
            let seed = seed.wrapping_add(i as u32 * 7919);
            if let Some(mut home) = Household::on(&land.buildings, lit.at, seed, &taken) {
                home.village = lit.village;
                home.room = lit.room;
                taken.extend(home.children.iter().map(|c| c.name));
                homes.push(home);
            }
        }
        let pails = homes
            .iter()
            .enumerate()
            .flat_map(|(home, it)| {
                let mut order = 0..;
                PAILS.map(|[out, along]| {
                    let [x, z] = it.window.beside(out, along);
                    let order = order.next().unwrap_or(0);
                    let out = order < Wits::after(0).pails;
                    Pail { at: [x, land.height(x, z), z], home, order, out, since: SETTLE }
                })
            })
            .collect();
        let church =
            land.buildings.all.iter().filter(|b| b.kind == Kind::Church).map(|b| [b.x, b.z]).find(
                |[x, z]| HOUSES.iter().any(|h| (x - h.at[0]).hypot(z - h.at[1]) < 200.0),
            );
        Self {
            homes,
            pails,
            trail: Trail::new(seed),
            feats: 0,
            church,
            bell: SETTLE,
            clock: 0.0,
            length: length.max(10.0),
            timed: true,
            grace: GRACE,
            begun: false,
            over: None,
            noises: Vec::new(),
        }
    }

    /// The hour, in minutes after midnight.
    pub fn minutes(&self) -> f32 {
        SUNRISE * (self.clock / self.length).clamp(0.0, 1.0)
    }

    pub fn scared(&self) -> u32 {
        self.homes.iter().filter(|h| h.paid()).count() as u32
    }

    /// Seconds since the bell was set humming.
    pub fn bell(&self) -> f32 {
        self.bell
    }

    /// The house the cat is at, or failing that the nearest.
    pub fn here(&self, x: f32, z: f32) -> usize {
        let far = |i: &usize| {
            let home = &self.homes[*i];
            let [wx, _, wz] = home.window.at;
            if home.view == View::Outside { (x - wx).hypot(z - wz) } else { -1.0 }
        };
        (0..self.homes.len()).min_by(|a, b| far(a).total_cmp(&far(b))).unwrap_or(0)
    }

    /// The cat roars out in the open. True if any house hears it.
    pub fn hear(&mut self, x: f32, z: f32) -> bool {
        self.roared(x, z);
        self.homes.iter_mut().fold(false, |heard, home| home.hear(x, z) || heard)
    }

    /// A roar close enough to the church sets its bell humming, at a cost.
    pub fn roared(&mut self, x: f32, z: f32) {
        if let Some(church) = self.church
            && (x - church[0]).hypot(z - church[1]) < 3.0 * HUM
        {
            self.ring();
        }
    }

    /// Moves the village on by `dt`. Call before the cat's own step. Returns what
    /// happened at the houses, with the house it happened at.
    pub fn step(&mut self, dt: f32, paws: Paws, keen: bool, cat: &mut Cat) -> Vec<(usize, Event)> {
        let here = self.here(cat.at[0], cat.at[2]);
        let over = self.over.is_some();
        let mut events = Vec::new();
        for (i, home) in self.homes.iter_mut().enumerate() {
            let paws = if i == here { paws } else { Paws { gaze: home.paws.gaze, ..Paws::default() } };
            // Only one house draws the cat in, and none once morning has come.
            home.step(dt, paws, keen && i == here && !over, cat);
            events.extend(home.events.drain(..).map(|e| (i, e)));
        }
        self.sharpen();
        self.disturb(dt, cat);
        if over {
            return events;
        }
        if events.iter().any(|(_, e)| *e == Event::Cry) {
            self.lose(CRIED);
        }
        if events.iter().any(|(_, e)| *e == Event::Racket) {
            self.lose(ROAR);
        }
        if self.begun && self.timed {
            self.clock = (self.clock + dt).min(self.length);
        }
        // Let the last sock go up, and the cat slink away, before morning.
        let out = self.homes.iter().all(|h| h.view == View::Outside);
        let of = self.homes.len() as u32;
        let all = self.scared() == of && out;
        // A fright that beat the sun counts, though the sock goes up after it.
        let finishing = self.homes.iter().any(Household::finishing);
        if all || self.clock >= self.length && !finishing {
            let to_spare = if all && self.timed { (SUNRISE - self.minutes()) as u32 } else { 0 };
            self.over = Some(Tally::new(self.scared(), of, to_spare, self.grace, self.feats));
            self.noises.push(Noise::Morning);
        }
        events
    }

    /// With each child scared the others grow warier, and more pails go out by the
    /// houses still to come.
    fn sharpen(&mut self) {
        let wits = Wits::after(self.scared());
        for home in &mut self.homes {
            home.wits = wits;
        }
        for pail in &mut self.pails {
            pail.out |= pail.order < wits.pails && !self.homes[pail.home].paid();
        }
    }

    /// Moves on what the cat meets in open country. Call before the cat's own step.
    /// Returns what happened there.
    pub fn travel(&mut self, dt: f32, cat: &mut Cat, land: &Terrain) -> Vec<Met> {
        if self.over.is_some() || self.homes.iter().any(|h| h.view != View::Outside) {
            return Vec::new();
        }
        let homes: Vec<_> = self.homes.iter().map(|h| [h.window.at[0], h.window.at[2]]).collect();
        self.trail.step(dt, &homes, cat, land);
        let met = std::mem::take(&mut self.trail.met);
        for met in &met {
            let grace = met.grace();
            self.lose((-grace).max(0) as u32);
            self.grace = (self.grace + grace.max(0) as u32).min(GRACE);
            self.feats += met.points();
        }
        met
    }

    fn lose(&mut self, grace: u32) {
        if self.over.is_none() {
            self.grace = self.grace.saturating_sub(grace);
        }
    }

    fn ring(&mut self) {
        if self.bell >= SETTLE {
            self.bell = 0.0;
            self.noises.push(Noise::Bell);
            self.lose(BELL);
        }
    }

    /// The comedy of the near miss: nothing breaks, but it is heard.
    fn disturb(&mut self, dt: f32, cat: &Cat) {
        self.bell += dt;
        let moving = !matches!(cat.state, State::Air { .. }) && cat.speed.abs() > CAREFUL;
        let [fx, fz] = cat.forward();
        let [x, _, z] = cat.at;
        let mut knocked = 0;
        for pail in self.pails.iter_mut().filter(|p| p.out) {
            pail.since += dt;
            let (dx, dz) = (pail.at[0] - x, pail.at[2] - z);
            let back = (-(dx * fx + dz * fz)).clamp(TAIL[0], TAIL[1]);
            let near = (dx + fx * back).hypot(dz + fz * back) < BRUSH;
            if moving && near && pail.since >= SETTLE {
                pail.since = 0.0;
                knocked += 1;
            }
        }
        for _ in 0..knocked {
            self.noises.push(Noise::Pail);
            self.lose(PAIL);
        }
        if moving
            && let Some(church) = self.church
            && (x - church[0]).hypot(z - church[1]) < HUM
        {
            self.ring();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cat::Drive;
    use crate::prints::Prints;

    const DT: f32 = 1.0 / 60.0;

    struct Play {
        land: Terrain,
        night: Night,
        cat: Cat,
        prints: Prints,
    }

    impl Play {
        fn new(length: f32) -> Self {
            let land = Terrain::real();
            let night = Night::new(&land, 7, length);
            let cat = Cat::new(&land, -4696.0, -5125.0, 0.0);
            Self { land, night, cat, prints: Prints::default() }
        }

        fn run(&mut self, seconds: f32, paws: Paws, keen: bool) {
            let drive = Drive { creep: keen, forward: f32::from(u8::from(keen)), ..Drive::default() };
            for _ in 0..(seconds / DT) as usize {
                self.night.step(DT, paws, keen, &mut self.cat);
                self.cat.step(DT, 0.0, drive, &self.land, &mut self.prints);
            }
        }

        /// Stands the cat before the window of house `i`, facing it.
        fn visit(&mut self, i: usize, out: f32) {
            let window = self.night.homes[i].window;
            let [x, z] = window.beside(out, 0.0);
            self.cat = Cat::new(&self.land, x, z, window.yaw + std::f32::consts::PI);
        }

        /// Goes to each house in turn, and roars at the glass.
        fn scare_everyone(&mut self) {
            for i in 0..self.night.homes.len() {
                self.visit(i, 9.0);
                self.run(2.0, Paws::default(), true);
                assert!(self.night.homes[i].inside(), "house {i} at {:?}", self.cat.at);
                let gaze = self.night.homes[i].children[0].seat;
                let gaze = [crate::scare::SEATS[gaze][0], 1.0];
                self.run(0.1, Paws { gaze, roar: true, ..Paws::default() }, false);
                self.run(14.0, Paws { gaze, ..Paws::default() }, false);
                assert!(self.night.homes[i].paid(), "house {i}");
            }
        }
    }

    #[test]
    fn twelve_lit_houses_and_thirty_six_different_children() {
        let play = Play::new(LENGTH);
        assert_eq!(play.night.homes.len(), 12);
        let mut names: Vec<_> =
            play.night.homes.iter().flat_map(|h| h.children.map(|c| c.name)).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), 36);
        let mut villages: Vec<_> = play.night.homes.iter().map(|h| h.village).collect();
        villages.dedup();
        assert_eq!(villages.len(), 6);
    }

    #[test]
    fn the_clock_waits_for_the_player_and_the_sun_ends_the_night() {
        let mut play = Play::new(20.0);
        play.run(5.0, Paws::default(), false);
        assert_eq!(play.night.minutes(), 0.0);
        play.night.begun = true;
        play.run(19.0, Paws::default(), false);
        assert!(play.night.over.is_none());
        play.run(2.0, Paws::default(), false);
        let tally = play.night.over.expect("sunrise");
        assert_eq!((tally.scared, tally.of, tally.to_spare, tally.score), (0, 12, 0, 0));
        assert!(play.night.noises.contains(&Noise::Morning));
    }

    #[test]
    fn a_scare_just_before_sunrise_still_counts() {
        for leave in [false, true] {
            let mut play = Play::new(LENGTH);
            play.visit(0, 9.0);
            play.run(2.0, Paws::default(), true);
            assert!(play.night.homes[0].inside());
            play.night.begun = true;
            play.night.clock = LENGTH - 1.0;
            let gaze = [crate::scare::SEATS[play.night.homes[0].children[0].seat][0], 1.0];
            play.run(0.1, Paws { gaze, roar: true, ..Paws::default() }, false);
            // Even if the cat slinks away before the sock is up.
            play.run(3.0, Paws { gaze, leave, ..Paws::default() }, false);
            assert!(play.night.over.is_none(), "leave: {leave}");
            play.run(8.0, Paws { gaze, ..Paws::default() }, false);
            let tally = play.night.over.expect("sunrise");
            assert_eq!((tally.scared, tally.to_spare), (1, 0), "leave: {leave}");
        }
    }

    #[test]
    fn sunrise_does_not_wait_for_a_cat_that_is_only_looking() {
        let mut play = Play::new(LENGTH);
        play.visit(0, 9.0);
        play.run(2.0, Paws::default(), true);
        play.night.begun = true;
        play.night.clock = LENGTH - 0.5;
        play.run(1.0, Paws::default(), false);
        assert_eq!(play.night.over.expect("sunrise").scared, 0);
    }

    #[test]
    fn roaring_through_the_night_costs_most_of_the_grace() {
        let mut play = Play::new(LENGTH);
        play.scare_everyone();
        assert_eq!(play.night.grace, GRACE - 12 * ROAR);
    }

    #[test]
    fn more_pails_go_out_as_the_night_goes_on_and_none_in_a_wall() {
        let mut play = Play::new(LENGTH);
        let out = |night: &Night| night.pails.iter().filter(|p| p.out).count();
        assert_eq!(out(&play.night), 12);
        play.scare_everyone();
        // One each at the first two, two at the next three, three at four, and four.
        assert_eq!(out(&play.night), 2 + 3 * 2 + 4 * 3 + 3 * 4);
        for pail in &play.night.pails {
            let clear = play.land.buildings.clearance(pail.at[0], pail.at[2]);
            assert!(clear > 0.6, "pail {} of house {}: {clear}", pail.order, pail.home);
        }
    }

    #[test]
    fn free_play_has_no_sunrise_and_ends_only_with_the_list() {
        let mut play = Play::new(20.0);
        play.night.timed = false;
        play.night.begun = true;
        play.run(30.0, Paws::default(), false);
        assert!(play.night.over.is_none());
        assert_eq!(play.night.minutes(), 0.0);
        play.scare_everyone();
        let tally = play.night.over.expect("all done");
        assert_eq!((tally.scared, tally.to_spare), (12, 0));
    }

    #[test]
    fn scaring_all_twelve_ends_the_night_with_time_to_spare() {
        let mut play = Play::new(LENGTH);
        play.night.begun = true;
        play.scare_everyone();
        let tally = play.night.over.expect("all done");
        assert_eq!((tally.scared, tally.of), (12, 12));
        assert!(tally.to_spare > 0, "{tally:?}");
        assert_eq!(tally.score, 12 * (1000 + 2 * tally.grace) + SPARE * tally.to_spare);
        // Nobody new comes to the list in the same night.
        play.visit(0, 60.0);
        play.run(1.0, Paws::default(), false);
        assert_eq!(play.night.scared(), 12);
    }

    #[test]
    fn a_tail_that_swings_past_a_pail_costs_grace_and_a_creeping_one_does_not() {
        let mut play = Play::new(LENGTH);
        let [x, _, z] = play.night.pails[0].at;
        // Heading north with the pail where the tail is.
        play.cat = Cat::new(&play.land, x, z - 6.0, 0.0);
        play.cat.speed = CREEP * 0.8;
        play.night.disturb(DT, &play.cat);
        assert_eq!(play.night.grace, GRACE);
        play.cat.speed = CREEP * 3.0;
        play.night.disturb(DT, &play.cat);
        play.night.disturb(DT, &play.cat);
        assert_eq!(play.night.grace, GRACE - PAIL);
        assert_eq!(play.night.noises, [Noise::Pail]);
    }

    #[test]
    fn walking_is_loud_and_creeping_is_not() {
        const { assert!(crate::cat::WALK > CAREFUL && CREEP < CAREFUL) };
    }

    #[test]
    fn creeping_straight_up_to_a_window_disturbs_nothing() {
        for i in 0..HOUSES.len() {
            let mut play = Play::new(LENGTH);
            play.visit(i, 20.0);
            play.run(8.0, Paws::default(), true);
            assert!(play.night.homes[i].inside(), "house {i} at {:?}", play.cat.at);
            assert_eq!(play.night.grace, GRACE, "house {i}: {:?}", play.night.noises);
        }
    }

    #[test]
    fn hurrying_past_the_church_sets_the_bell_humming() {
        let mut play = Play::new(LENGTH);
        let [x, z] = play.night.church.expect("Ólafsvík has a church");
        play.cat = Cat::new(&play.land, x + 14.0, z, 0.0);
        play.cat.speed = CREEP * 3.0;
        play.night.disturb(DT, &play.cat);
        assert_eq!(play.night.noises, [Noise::Bell]);
        assert_eq!(play.night.grace, GRACE - BELL);
    }
}
