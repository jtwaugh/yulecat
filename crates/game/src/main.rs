//! Milestone 6, the release: from the glacier, the Yule Cat runs to six villages in one night,
//! looks in at their windows, and scares whoever has nothing new to wear.

mod bench;
mod camera;
mod page;
mod powder;
mod props;
mod render;
mod visit;

use bench::Bench;
use bevy::input::mouse::{AccumulatedMouseMotion, AccumulatedMouseScroll};
use bevy::math::Affine3A;
use bevy::prelude::*;
use bevy::time::Real;
use bevy::window::PresentMode;
use bevy::winit::WinitSettings;
use camera::{Camera, Shot};
use powder::Powder;
use render::{Rendered, Scene, SnowPlugin};
use yulecat_world::buildings::Buildings;
use yulecat_world::cat::{Cat, Drive, MPH, SPRINT, WALK};
use yulecat_world::ground::{self, Laid};
use yulecat_world::night::{LENGTH, Night, SUNRISE};
use yulecat_world::prints::Prints;
use visit::{Hands, Part, Visit};
use yulecat_world::rig;
use yulecat_world::scare::Voice;
use yulecat_world::terrain::Terrain;

/// On the glacier, facing Ólafsvík.
const START: [f32; 3] = [-8880.0, 4580.0, -0.39];
/// South coast, looking west along the shore to Snæfellsjökull, where there is room
/// for the benchmark to run flat out.
const COAST: [f32; 3] = [9000.0, 3500.0, 1.57];

#[derive(Resource)]
struct Game {
    terrain: Terrain,
    grounds: Laid,
    cat: Cat,
    prints: Prints,
    powder: Powder,
    now: f64,
    bench: Option<Bench>,
    /// Holds one drive from the page's address, for looking at things.
    auto: Option<Auto>,
    /// How fast time passes.
    rate: f32,
    /// Seconds a frame has taken lately.
    pace: f32,
    ready: bool,
    camera: Camera,
    shot: Shot,
    visit: Visit,
    /// Plays at the window by itself.
    part: Option<Part>,
    /// The mouse, last time it moved.
    pointed: Option<Vec2>,
    /// The gamepad a frame ago, to tell a press from a hold.
    pad: page::Pad,
    /// What this night's children were drawn with.
    seed: u32,
}

#[derive(Clone, Copy)]
enum Auto {
    Hold(Drive),
    /// Winds up and pounces, over and over.
    Pounce(Drive),
    /// Two seconds of one, then the other.
    Then(Drive, Drive),
}

impl Auto {
    fn drive(self, now: f64) -> Drive {
        match self {
            Self::Hold(drive) => drive,
            Self::Pounce(drive) => Drive { pounce: now % 4.0 > 1.5 && now % 4.0 < 2.8, ..drive },
            Self::Then(first, then) => if now < 2.0 { first } else { then },
        }
    }
}

fn main() {
    let mut terrain = Terrain::decode(include_bytes!("../../../assets/map/snaefellsnes.ychm"))
        .expect("the bundled map is valid");
    terrain.buildings =
        Buildings::parse(include_str!("../../../assets/map/buildings.txt"), &terrain)
            .expect("the bundled villages are valid");
    let seed = page::number("seed", page::moment()) as u32;
    let night = new_night(&terrain, seed);
    let voice = match page::param("voice").as_deref() {
        Some("tap") => Voice::Tap,
        Some("roar") => Voice::Roar,
        Some("meow") => Voice::Meow,
        _ => Voice::Hiss,
    };
    let part = page::param("auto").and_then(|name| match name.as_str() {
        "peek" => Some(Part::Peek),
        "scare" => Some(Part::Scare { right: true, voice }),
        "mistake" => Some(Part::Scare { right: false, voice }),
        "roar" => Some(Part::Roar),
        _ => None,
    });
    let from = match part {
        Some(Part::Peek | Part::Scare { .. }) => visit::doorstep(&night.homes[page::number("home", 0.0).max(0.0) as usize % night.homes.len()]),
        _ if page::param("bench").is_some() => COAST,
        _ => START,
    };
    let start = |name, i: usize| page::number(name, from[i]);
    let cat = Cat::new(&terrain, start("x", 0), start("z", 1), start("yaw", 2));
    let go = Drive { forward: 1.0, turn: page::number("turn", 0.0), ..Default::default() };
    let auto = page::param("auto").map(|name| match name.as_str() {
        "creep" | "peek" | "scare" | "mistake" => Auto::Hold(Drive { creep: true, ..go }),
        "trot" => Auto::Hold(go),
        "sprint" => Auto::Hold(Drive { sprint: true, ..go }),
        "pounce" => Auto::Pounce(Drive::default()),
        "leap" => Auto::Pounce(Drive { sprint: true, ..go }),
        "speedup" => Auto::Then(go, Drive { sprint: true, ..go }),
        "jump" => Auto::Then(go, Drive { pounce: true, ..go }),
        "sit" => Auto::Then(go, Drive { forward: -1.0, ..go }),
        _ => Auto::Hold(Drive::default()),
    });
    let mut camera = Camera::new(
        &cat,
        page::number("orbit", 0.0),
        page::number("pitch", 0.2),
        page::number("distance", 15.0),
    );
    let shot = camera.follow(0.0, &cat, false, false, &terrain);

    let grounds = ground::lay(&terrain);
    App::new()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "Yule Cat".into(),
                canvas: Some("#view".into()),
                fit_canvas_to_parent: true,
                present_mode: PresentMode::Fifo,
                ..default()
            }),
            ..default()
        }))
        .add_plugins(SnowPlugin::new(&terrain, &night.homes, &grounds.villages))
        // Bevy slows down without keyboard focus; browsers already pause hidden tabs.
        .insert_resource(WinitSettings::continuous())
        .insert_resource(Game {
            terrain,
            grounds,
            cat,
            prints: Prints::default(),
            powder: Powder::default(),
            now: 0.0,
            bench: page::param("bench").map(|_| Bench::default()),
            auto,
            rate: page::number("slow", 1.0).clamp(0.01, 1.0),
            pace: 1.0 / 60.0,
            ready: false,
            camera,
            shot,
            visit: Visit::new(night),
            seed,
            part,
            pointed: None,
            pad: page::Pad::default(),
        })
        .add_systems(Update, (look, play, show).chain())
        .run();
}

/// A night of the usual length, or `?night=` seconds of one, starting at `?hour=`
/// minutes after midnight.
fn new_night(terrain: &Terrain, seed: u32) -> Night {
    let mut night = Night::new(terrain, seed, page::number("night", LENGTH).max(10.0));
    if let Some(kind) = page::param("meet") {
        night.trail.soon(kind.parse().unwrap_or(0));
    }
    night.clock = night.length * (page::number("hour", 0.0) / SUNRISE).clamp(0.0, 1.0);
    night
}

/// Back to the doorstep of a fresh night, without loading anything again.
fn restart(game: &mut Game) {
    game.seed = game.seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
    let houses: Vec<_> = game.visit.night.homes.iter().map(|h| h.house).collect();
    let night = new_night(&game.terrain, game.seed);
    // The renderer has left out the grey boxes of these houses and no others.
    debug_assert!(night.homes.iter().map(|h| h.house).eq(houses));
    game.cat = Cat::new(&game.terrain, START[0], START[1], START[2]);
    game.prints = Prints::default();
    game.powder = Powder::default();
    game.camera = Camera::new(&game.cat, 0.0, 0.2, 15.0);
    game.shot = game.camera.follow(0.0, &game.cat, false, false, &game.terrain);
    game.visit = Visit::new(night);
    game.auto = None;
    game.part = None;
}

fn play(
    mut game: ResMut<Game>,
    keys: Res<ButtonInput<KeyCode>>,
    buttons: Res<ButtonInput<MouseButton>>,
    windows: Query<&Window>,
    time: Res<Time<Real>>,
    rendered: Res<Rendered>,
) {
    if page::again() {
        restart(&mut game);
    }
    let Game {
        terrain,
        grounds: _,
        cat,
        prints,
        powder,
        now,
        bench,
        auto,
        rate,
        pace,
        ready,
        camera,
        shot,
        visit,
        part,
        pointed,
        pad: before,
        seed: _,
    } = &mut *game;
    let Some(size) = rendered.size() else {
        return;
    };
    if !*ready {
        *ready = true;
        page::ready();
        return;
    }

    // The night stands still while the settings are open.
    if page::paused() {
        return;
    }

    let frame = time.delta_secs();
    let held = |a, b| f32::from(u8::from(keys.any_pressed([a, b])));
    let pad = page::pad();
    let mut drive = auto.map(|a| a.drive(*now)).unwrap_or(Drive {
        forward: (held(KeyCode::KeyW, KeyCode::ArrowUp) - held(KeyCode::KeyS, KeyCode::ArrowDown)
            + pad.forward)
            .clamp(-1.0, 1.0),
        turn: (held(KeyCode::KeyD, KeyCode::ArrowRight) - held(KeyCode::KeyA, KeyCode::ArrowLeft)
            + pad.turn)
            .clamp(-1.0, 1.0),
        creep: keys.any_pressed([KeyCode::ControlLeft, KeyCode::KeyC]) || pad.creep,
        sprint: keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]) || pad.sprint,
        pounce: keys.pressed(KeyCode::Space) || pad.pounce,
    });
    if let Some(bench) = bench {
        (drive, camera.distance) = bench.next(frame);
        if let Some(json) = bench.finish(size) {
            page::report(&json);
        }
    }

    let aspect = size[0] as f32 / size[1].max(1) as f32;
    let mouse = windows.iter().next().and_then(|w| {
        let at = w.cursor_position()? / w.size().max(Vec2::ONE);
        Some(Vec2::new(at.x * 2.0 - 1.0, 1.0 - at.y * 2.0))
    });
    let hands = part.map(|part| visit.act(part)).unwrap_or(Hands {
        point: mouse.filter(|_| mouse != *pointed),
        steer: Vec2::new(drive.turn + pad.look[0], -pad.look[1]).clamp(Vec2::NEG_ONE, Vec2::ONE),
        hiss: keys.just_pressed(KeyCode::Space)
            || buttons.just_pressed(MouseButton::Left)
            || pad.pounce && !before.pounce,
        tap: keys.just_pressed(KeyCode::KeyE) || pad.tap && !before.tap,
        roar: keys.just_pressed(KeyCode::KeyR) || pad.roar && !before.roar,
        meow: keys.just_pressed(KeyCode::KeyM) || pad.meow && !before.meow,
        leave: keys.any_just_pressed([KeyCode::KeyS, KeyCode::ArrowDown, KeyCode::Backspace])
            || pad.forward < 0.0 && before.forward >= 0.0,
    });
    *pointed = mouse;
    *before = pad;

    // After a pause, carry on from where we were rather than leap ahead.
    let dt = frame.min(0.05) * *rate;
    *now += dt as f64;
    visit.night.timed = !page::free();
    visit.step(dt, hands, drive, aspect, cat, terrain);
    // The legs wait while the eye is busy.
    let drive = if visit.busy() { Drive::default() } else { drive };
    cat.step(dt, *now, drive, terrain, prints);
    powder.step(dt, std::mem::take(&mut cat.kicks), terrain);
    prints.expire(*now);
    let shake = page::on("shake");
    *shot = visit.film(camera.follow(dt, cat, drive.creep, shake, terrain), aspect, shake);
    let [x, y, side] = visit.marker(*shot, aspect, cat).unwrap_or([f32::NAN; 3]);
    page::marker(!x.is_nan(), x, y, side);
    page::at_window(visit.inside(), visit.scaring());
    page::hour(visit.night.minutes());
    let rush = ((cat.speed.abs() - WALK) / (SPRINT - WALK)).clamp(0.0, 1.0).sqrt();
    page::mood(
        visit.night.minutes(),
        rush,
        visit.scent(cat),
        visit.busy(),
        std::mem::take(&mut cat.paws) > 0,
        visit.night.over.is_some(),
    );

    let tick = (*now * 4.0) as u64;
    *pace += (frame - *pace) * 0.05;
    if tick != ((*now - dt as f64) * 4.0) as u64 {
        page::hud(&format!(
            "{:.0} mph · {:.0} fps · {}×{}",
            cat.speed.abs() / MPH,
            1.0 / *pace,
            size[0],
            size[1]
        ));
    }
}

/// Lets the player move the camera.
fn look(
    mut game: ResMut<Game>,
    time: Res<Time<Real>>,
    buttons: Res<ButtonInput<MouseButton>>,
    motion: Res<AccumulatedMouseMotion>,
    scroll: Res<AccumulatedMouseScroll>,
) {
    if game.visit.busy() || page::paused() {
        return;
    }
    let camera = &mut game.camera;
    if buttons.pressed(MouseButton::Left) {
        camera.turn(motion.delta.x * 0.005, motion.delta.y * 0.004);
    }
    let [right, down] = page::pad().look;
    let dt = time.delta_secs().min(0.05);
    camera.turn(right * 2.6 * dt, down * 1.6 * dt);
    if scroll.delta.y != 0.0 {
        camera.zoom((-scroll.delta.y.clamp(-3.0, 3.0) * 0.05).exp());
    }
}

/// Works out what the renderer needs from the state of play.
fn show(game: Res<Game>, mut scene: ResMut<Scene>) {
    let Game { cat, shot, visit, terrain, grounds, .. } = &*game;
    let pace = camera::pace(cat);
    scene.quality = page::quality() as usize;
    scene.eye = shot.eye;
    scene.look = shot.look;
    scene.fov = shot.fov;
    scene.now = game.now;
    scene.inside = visit.inside();
    scene.light = visit.light(game.now);
    scene.props = visit.props(game.now, cat);
    scene.props.extend(ground::props(grounds, terrain, cat.at[0], cat.at[2]));
    scene.smear = if page::on("blur") { 0.09 * pace } else { 0.0 };
    scene.towards = Vec3::new(-cat.yaw.sin(), 0.0, -cat.yaw.cos());

    let origin = Vec3::from(cat.at);
    let turn = Affine3A::from_rotation_y(cat.yaw);
    scene.cat = origin;
    scene.cat_axes = Mat3::from_rotation_y(cat.yaw);
    scene.bones.clear();
    scene.bones.extend(rig::solve(&cat.pose()).iter().map(|bone| turn * *bone));
    scene.mood = cat.mood();
    game.powder.list(origin, &mut scene.powder);
    scene.wind = pace;
    scene.sway = cat.sway.clamp(-1.0, 1.0);
    scene.bounding = cat.bounding();
    scene.prints.clear();
    scene.prints.extend(game.prints.iter().copied());
}
