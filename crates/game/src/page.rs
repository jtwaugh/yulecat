//! The few things the game asks of the web page around it. See web/index.html.

#[cfg(target_arch = "wasm32")]
mod bridge {
    use wasm_bindgen::prelude::*;

    #[wasm_bindgen(js_namespace = yulecat)]
    extern "C" {
        /// A value from the page's address, such as `?bench`.
        pub fn param(name: &str) -> Option<String>;
        pub fn hud(text: &str);
        /// Whether the player has left an effect on: `shake` or `blur`.
        pub fn on(name: &str) -> bool;
        /// How much to draw: 0 all of it, 1 less, 2 least.
        pub fn quality() -> u32;
        /// Whether the settings are open. Asked every frame.
        pub fn paused() -> bool;
        /// Whether the player chose free play, with no sunrise.
        pub fn free() -> bool;
        /// The first gamepad: left stick, right stick, then buttons. Empty without one.
        #[wasm_bindgen(js_name = pad)]
        pub fn sticks() -> Vec<f32>;
        /// Plays one of the page's sounds.
        pub fn sound(name: &str);
        /// What the unbroken sounds and the music go by: minutes after midnight,
        /// how hard the wind blows, how near a child is (both 0 to 1), whether the
        /// cat is at a window, whether a paw came down, and whether it is morning.
        pub fn mood(minutes: f32, rush: f32, near: f32, window: bool, paw: bool, over: bool);
        /// The list of who to visit, a line each: `=village<tab>way`, then its names,
        /// with a dash before those done. The goal has `<tab>*` after its way.
        pub fn names(list: &str);
        /// Whether the cat is looking in at a window, where the keys mean other things, and
        /// whether the right child is having the fright, when nothing may cover it.
        #[wasm_bindgen(js_name = atWindow)]
        pub fn at_window(is: bool, scaring: bool);
        /// Where the goal is on the picture, -1 to 1 right and up, and which side it is
        /// off to: -1 left, 1 right, 0 when it can be seen. Asked every frame.
        pub fn marker(show: bool, x: f32, y: f32, side: f32);
        /// Different every time the page loads.
        pub fn moment() -> f32;
        /// The first picture is on screen.
        pub fn ready();
        /// Benchmark results, as JSON.
        pub fn report(json: &str);
        /// What just got disturbed, in words.
        pub fn note(text: &str);
        /// The grace left, and what has just cost some of it, if anything has.
        pub fn grace(left: u32, why: &str);
        /// The hour of the night, in minutes after midnight, for whoever asks for a clock.
        pub fn hour(minutes: f32);
        /// The night is over, and this is how it went.
        pub fn morning(scared: u32, of: u32, to_spare: u32, grace: u32, score: u32);
        /// Whether the player has asked for another night. True once.
        pub fn again() -> bool;
    }
}

#[cfg(target_arch = "wasm32")]
pub use bridge::*;

#[cfg(not(target_arch = "wasm32"))]
mod bridge {
    pub fn param(_: &str) -> Option<String> {
        None
    }
    pub fn hud(_: &str) {}
    pub fn on(_: &str) -> bool {
        true
    }
    pub fn quality() -> u32 {
        0
    }
    pub fn paused() -> bool {
        false
    }
    pub fn free() -> bool {
        false
    }
    pub fn grace(_: u32, _: &str) {}
    pub fn sticks() -> Vec<f32> {
        Vec::new()
    }
    pub fn sound(_: &str) {}
    pub fn mood(_: f32, _: f32, _: f32, _: bool, _: bool, _: bool) {}
    pub fn names(_: &str) {}
    pub fn at_window(_: bool, _: bool) {}
    pub fn marker(_: bool, _: f32, _: f32, _: f32) {}
    pub fn moment() -> f32 {
        std::process::id() as f32
    }
    pub fn ready() {}
    pub fn report(json: &str) {
        println!("{json}");
    }
    pub fn note(_: &str) {}
    pub fn hour(_: f32) {}
    pub fn morning(_: u32, _: u32, _: u32, _: u32, _: u32) {}
    pub fn again() -> bool {
        false
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub use bridge::*;

pub fn number(name: &str, default: f32) -> f32 {
    param(name).and_then(|v| v.parse().ok()).unwrap_or(default)
}

/// What a gamepad asks for, all nothing without one.
#[derive(Clone, Copy, Default)]
pub struct Pad {
    pub forward: f32,
    pub turn: f32,
    /// Right and down.
    pub look: [f32; 2],
    pub pounce: bool,
    pub creep: bool,
    pub sprint: bool,
    pub tap: bool,
    pub roar: bool,
    pub meow: bool,
}

pub fn pad() -> Pad {
    read(&sticks())
}

fn read(sticks: &[f32]) -> Pad {
    let &[x, y, look_x, look_y, pounce, creep, sprint, tap, roar, meow] = sticks else {
        return Pad::default();
    };
    // Sticks rarely rest at exactly nothing.
    let dead = |v: f32| ((v.abs() - 0.18).max(0.0) / 0.82).min(1.0).copysign(v);
    let ahead = -dead(y);
    Pad {
        // Backwards sits the cat down, so only when clearly meant.
        forward: if ahead < 0.0 && ahead > -0.7 { 0.0 } else { ahead },
        turn: dead(x),
        look: [dead(look_x), dead(look_y)],
        pounce: pounce > 0.5,
        creep: creep > 0.5,
        sprint: sprint > 0.3,
        tap: tap > 0.5,
        roar: roar > 0.5,
        meow: meow > 0.5,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_resting_stick_does_nothing() {
        let pad = read(&[0.1, -0.12, 0.05, 0.0, 0.0, 0.0, 0.1, 0.0, 0.0, 0.0]);
        assert_eq!((pad.forward, pad.turn, pad.look), (0.0, 0.0, [0.0, 0.0]));
        assert!(!pad.sprint && !pad.creep && !pad.pounce);
        let pad = read(&[1.0, -1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 1.0, 0.0]);
        assert_eq!((pad.forward, pad.turn, pad.sprint), (1.0, 1.0, true));
        assert!(pad.roar && !pad.tap);
        assert_eq!(read(&[]).forward, 0.0);
    }
}
