//! Snow thrown up by the cat's paws, hanging in the air a moment and settling.

use bevy::prelude::*;
use yulecat_world::cat::Kick;
use yulecat_world::terrain::Terrain;

/// Most puffs in the air at once.
pub const MOST: usize = 768;

struct Puff {
    at: Vec3,
    velocity: Vec3,
    size: f32,
    age: f32,
    life: f32,
    seed: f32,
}

#[derive(Default)]
pub struct Powder {
    puffs: Vec<Puff>,
    count: u32,
}

impl Powder {
    pub fn step(&mut self, dt: f32, kicks: impl IntoIterator<Item = Kick>, terrain: &Terrain) {
        for kick in kicks {
            let puffs = (3.0 + kick.amount * 9.0).min(40.0) as u32;
            for _ in 0..puffs {
                let [a, b, c, d] = [0, 1, 2, 3].map(|_| self.random());
                let (sin, cos) = (a * std::f32::consts::TAU).sin_cos();
                let burst = 1.4 * kick.amount.sqrt().min(2.5);
                let out = Vec3::new(sin, 0.0, cos) * burst * (0.3 + b) + Vec3::Y * burst * c * 1.3;
                self.puffs.push(Puff {
                    at: Vec3::from(kick.at) + Vec3::new(sin, 0.2, cos) * 0.35 * b,
                    velocity: Vec3::from(kick.velocity) * (0.25 + 0.75 * d) + out,
                    size: 0.16 + 0.22 * c * kick.amount.min(1.6),
                    age: 0.0,
                    life: 0.6 + 0.9 * d * kick.amount.clamp(0.4, 1.4),
                    seed: b,
                });
            }
        }
        let extra = self.puffs.len().saturating_sub(MOST);
        self.puffs.drain(..extra);

        for p in &mut self.puffs {
            p.age += dt;
            // Powder stops quickly in air and then drifts down.
            p.velocity *= (-2.2 * dt).exp();
            p.velocity.y -= 5.0 * dt;
            p.at += p.velocity * dt;
            let ground = terrain.height(p.at.x, p.at.z) + 0.05;
            if p.at.y < ground {
                p.at.y = ground;
                p.velocity *= 0.8;
            }
        }
        self.puffs.retain(|p| p.age < p.life);
    }

    /// Places from `origin` with radius, then opacity and a seed.
    pub fn list(&self, origin: Vec3, out: &mut Vec<[f32; 6]>) {
        out.clear();
        out.extend(self.puffs.iter().map(|p| {
            let t = p.age / p.life;
            let at = p.at - origin;
            let radius = p.size * (1.0 + 3.2 * t.sqrt());
            [at.x, at.y, at.z, radius, 0.6 * (1.0 - t) * (1.0 - t), p.seed]
        }));
    }

    fn random(&mut self) -> f32 {
        self.count = self.count.wrapping_add(0x9e37_79b9);
        let mut h = self.count;
        h = (h ^ (h >> 16)).wrapping_mul(0x21f0_aaad);
        h = (h ^ (h >> 15)).wrapping_mul(0x735a_2d97);
        (h >> 8) as f32 / 16_777_216.0
    }
}
