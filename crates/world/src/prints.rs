//! Every mark the cat leaves: a short record each, aged by the clock alone.

use crate::smoothstep;

/// Snow fills a print completely in this long when the wind is calm.
pub const LIFETIME: f32 = 90.0;

/// Enough for 90 s at the fastest trot. Past it, the oldest prints go first.
pub const CAPACITY: usize = 2048;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Paw,
    /// Thrown up where a sprinting cat lands.
    Crater,
}

#[derive(Clone, Copy, Debug)]
pub struct Print {
    pub x: f32,
    pub z: f32,
    /// Heading in radians, as [`crate::cat::Cat::yaw`].
    pub yaw: f32,
    pub time: f64,
    pub kind: Kind,
}

/// What the snow has done to a print so far.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wear {
    /// 1 when fresh, 0 when filled.
    pub depth: f32,
    /// 0 when crisp, 1 when the edges have slumped.
    pub soft: f32,
}

/// Edges go first, then the hollow fills.
pub fn wear(age: f32) -> Wear {
    let t = age / LIFETIME;
    Wear {
        depth: 1.0 - smoothstep(0.3, 1.0, t),
        soft: smoothstep(0.02, 0.6, t),
    }
}

#[derive(Default)]
pub struct Prints {
    items: std::collections::VecDeque<Print>,
}

impl Prints {
    pub fn push(&mut self, print: Print) {
        if self.items.len() == CAPACITY {
            self.items.pop_front();
        }
        self.items.push_back(print);
    }

    /// Drops prints that have filled in.
    pub fn expire(&mut self, now: f64) {
        while self
            .items
            .front()
            .is_some_and(|p| now - p.time >= LIFETIME as f64)
        {
            self.items.pop_front();
        }
    }

    pub fn iter(&self) -> impl Iterator<Item = &Print> {
        self.items.iter()
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(time: f64) -> Print {
        Print { x: 0.0, z: 0.0, yaw: 0.0, time, kind: Kind::Paw }
    }

    #[test]
    fn edges_soften_before_the_hollow_fills() {
        assert_eq!(wear(0.0), Wear { depth: 1.0, soft: 0.0 });
        let early = wear(LIFETIME * 0.3);
        assert!(early.soft > 0.3 && early.depth == 1.0);
        assert_eq!(wear(LIFETIME), Wear { depth: 0.0, soft: 1.0 });
    }

    #[test]
    fn a_print_only_ever_gets_shallower() {
        for i in 0..LIFETIME as i32 {
            let (a, b) = (wear(i as f32), wear(i as f32 + 1.0));
            assert!(b.depth <= a.depth && b.soft >= a.soft);
        }
    }

    #[test]
    fn old_prints_expire_and_the_list_stays_bounded() {
        let mut prints = Prints::default();
        prints.push(at(0.0));
        prints.push(at(50.0));
        prints.expire(89.9);
        assert_eq!(prints.len(), 2);
        prints.expire(90.0);
        assert_eq!(prints.len(), 1);

        for i in 0..CAPACITY * 2 {
            prints.push(at(50.0 + i as f64 * 0.001));
        }
        assert_eq!(prints.len(), CAPACITY);
        assert!(prints.iter().next().unwrap().time > 50.0);
    }
}
