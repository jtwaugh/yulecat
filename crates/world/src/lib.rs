//! The game world with no engine in it: terrain, the cat's movement, its prints, and
//! the shapes that draw them.
//!
//! Rendering reads from here and never the other way round, so the renderer can be
//! replaced without touching how the game behaves.

pub mod buildings;
pub mod cat;
pub mod cat_mesh;
pub mod clipmap;
pub mod ground;
pub mod night;
pub mod prints;
pub mod rig;
pub mod scare;
pub mod stage;
pub mod terrain;
pub mod trail;

pub fn smoothstep(lo: f32, hi: f32, x: f32) -> f32 {
    let t = ((x - lo) / (hi - lo)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

pub fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}
