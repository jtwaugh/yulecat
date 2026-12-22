//! A fixed run past the camera that times every frame. Opened with `?bench`.

use yulecat_world::cat::Drive;

struct Phase {
    name: &'static str,
    seconds: f32,
    drive: Drive,
    /// Camera distance in metres.
    distance: f32,
}

const STILL: Drive = Drive { forward: 0.0, turn: 0.0, creep: false, sprint: false, pounce: false };
const GO: Drive = Drive { forward: 1.0, ..STILL };

/// Shaders compile and memory settles before timing starts.
const WARMUP: f32 = 3.0;

/// Fur filling the screen first, then prints, then the ground at full speed.
const PHASES: [Phase; 4] = [
    Phase { name: "closeup", seconds: 5.0, drive: STILL, distance: 8.0 },
    Phase { name: "creep", seconds: 6.0, drive: Drive { creep: true, ..GO }, distance: 14.0 },
    Phase { name: "trot", seconds: 6.0, drive: GO, distance: 14.0 },
    Phase { name: "sprint", seconds: 12.0, drive: Drive { sprint: true, ..GO }, distance: 14.0 },
];

/// Which phase is running; none while warming up or once over.
fn phase_at(clock: f32) -> Option<usize> {
    let mut t = clock - WARMUP;
    if t < 0.0 {
        return None;
    }
    PHASES.iter().position(|phase| {
        t -= phase.seconds;
        t < 0.0
    })
}

#[derive(Default)]
pub struct Bench {
    clock: f32,
    frames: [Vec<f32>; PHASES.len()],
    done: bool,
}

impl Bench {
    /// Takes the time of the last frame; gives what to do in the next one.
    pub fn next(&mut self, frame: f32) -> (Drive, f32) {
        // A frame belongs to the phase it began in, so a stall cannot skip its own phase.
        if let Some(i) = phase_at(self.clock) {
            self.frames[i].push(frame * 1000.0);
        }
        self.clock += frame;
        let phase = &PHASES[phase_at(self.clock).unwrap_or(0)];
        (phase.drive, phase.distance)
    }

    /// Results, once, when the run is over.
    pub fn finish(&mut self, size: [u32; 2]) -> Option<String> {
        let length = WARMUP + PHASES.iter().map(|p| p.seconds).sum::<f32>();
        if self.done || self.clock < length {
            return None;
        }
        self.done = true;
        let phases: Vec<String> = PHASES
            .iter()
            .zip(&self.frames)
            .map(|(phase, frames)| {
                let mut sorted = frames.clone();
                sorted.sort_by(f32::total_cmp);
                // A stall can swallow a whole phase.
                if sorted.is_empty() {
                    sorted.push(0.0);
                }
                let at = |p: f32| sorted[((sorted.len() - 1) as f32 * p) as usize];
                let mean = sorted.iter().sum::<f32>() / sorted.len() as f32;
                // Anything that took a second 60 Hz refresh.
                let late = sorted.iter().filter(|t| **t > 25.0).count();
                format!(
                    r#""{}":{{"fps":{:.1},"p50":{:.1},"p95":{:.1},"p99":{:.1},"worst":{:.1},"late":{late},"frames":{}}}"#,
                    phase.name,
                    1000.0 / mean,
                    at(0.5),
                    at(0.95),
                    at(0.99),
                    at(1.0),
                    sorted.len(),
                )
            })
            .collect();
        Some(format!(r#"{{"size":[{},{}],{}}}"#, size[0], size[1], phases.join(",")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stall_at_the_end_is_counted() {
        let mut bench = Bench::default();
        while bench.clock < 31.0 {
            bench.next(0.01);
        }
        bench.next(6.0);
        let sprint = &bench.frames[3];
        assert_eq!(*sprint.last().unwrap(), 6000.0);
        assert!(bench.finish([1, 1]).unwrap().contains(r#""worst":6000.0"#));
    }
}
