//! The skeleton. A `Pose` says where the paws are and how the spine is held;
//! `solve` turns it into one matrix a bone, taking the rest shape to the posed one.
//!
//! Metres, facing -z, +x to the right, ground at y = 0. Angles are radians.

use glam::{Affine3A, EulerRot, Mat3, Quat, Vec3, vec3};

use crate::cat::FEET;

pub const BONES: usize = 28;

pub const LOIN: usize = 0;
pub const PELVIS: usize = 1;
pub const CHEST: usize = 2;
pub const NECK: usize = 3;
pub const HEAD: usize = 4;
pub const JAW: usize = 5;
/// Left, then right.
pub const EARS: usize = 6;
/// Six, root to tip.
pub const TAIL: usize = 8;
/// Upper arm, forearm and paw; left, then right.
pub const FORE: usize = 14;
/// Thigh, shin, long foot and toes; left, then right.
pub const HIND: usize = 20;

pub const LOIN_AT: Vec3 = vec3(0.0, 4.05, 0.5);
pub const PELVIS_AT: Vec3 = vec3(0.0, 4.05, 1.25);
pub const CHEST_AT: Vec3 = vec3(0.0, 3.95, -0.35);
pub const NECK_AT: Vec3 = vec3(0.0, 4.15, -2.4);
pub const HEAD_AT: Vec3 = vec3(0.0, 5.1, -3.55);
pub const JAW_AT: Vec3 = vec3(0.0, 4.86, -3.95);
pub const EAR_AT: Vec3 = vec3(0.5, 5.72, -3.8);
pub const TAIL_AT: [Vec3; 7] = [
    vec3(0.0, 4.2, 2.75),
    vec3(0.0, 4.0, 3.7),
    vec3(0.0, 4.3, 4.65),
    vec3(0.0, 5.05, 5.3),
    vec3(0.0, 6.0, 5.55),
    vec3(0.0, 6.9, 5.3),
    vec3(0.0, 7.5, 4.6),
];
/// Shoulder, elbow, wrist, for the right side.
pub const FORE_AT: [Vec3; 3] = [
    vec3(0.62, 3.6, -2.15),
    vec3(0.7, 2.3, -1.7),
    vec3(0.7, 0.72, -2.15),
];
/// Hip, knee, hock, ball of the foot, for the right side.
pub const HIND_AT: [Vec3; 4] = [
    vec3(0.58, 3.6, 1.95),
    vec3(0.8, 2.35, 1.1),
    vec3(0.72, 1.25, 2.6),
    vec3(0.7, 0.24, 2.2),
];

#[derive(Clone, Copy, Debug, Default)]
pub struct Paw {
    /// Where the sole is, relative to the cat's own ground point and heading.
    pub at: Vec3,
    /// 0 flat, 1 hanging curled under, a little negative with toes raised to land.
    pub curl: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct Pose {
    /// Body offset: up, and back.
    pub lift: f32,
    pub shift: f32,
    /// Nose up, lean, and heading of the whole body.
    pub tilt: f32,
    pub roll: f32,
    pub slew: f32,
    /// Spine: rounded up when positive, hollow and stretched when negative.
    pub arch: f32,
    /// More of the same at the loins alone, where a running cat bends most.
    pub tuck: f32,
    /// Spine: sideways, nose left when positive.
    pub bend: f32,
    /// Hips rolled against the chest.
    pub twist: f32,
    /// Neck raised above its rest angle.
    pub neck: f32,
    /// Where the eyes point: up, and left.
    pub gaze: f32,
    pub look: f32,
    pub jaw: f32,
    /// 0 pricked, 1 flat against the skull.
    pub ears: [f32; 2],
    /// How far each part of the tail rises above level.
    pub tail: [f32; 6],
    /// Sideways swing of each part of the tail, in the same sense as yaw.
    pub swing: [f32; 6],
    pub paws: [Paw; 4],
}

impl Default for Pose {
    fn default() -> Self {
        Self {
            lift: 0.0,
            shift: 0.0,
            tilt: 0.0,
            roll: 0.0,
            slew: 0.0,
            arch: 0.0,
            tuck: 0.0,
            bend: 0.0,
            twist: 0.0,
            neck: 0.0,
            gaze: 0.0,
            look: 0.0,
            jaw: 0.0,
            ears: [0.0; 2],
            tail: tail_at_rest(),
            swing: [0.0; 6],
            paws: FEET.map(|[x, z]| Paw { at: vec3(x, 0.0, z), curl: 0.0 }),
        }
    }
}

/// The angle above level of each part of the resting tail.
pub fn tail_at_rest() -> [f32; 6] {
    [0, 1, 2, 3, 4, 5].map(|i| {
        let d = TAIL_AT[i + 1] - TAIL_AT[i];
        d.y.atan2(d.z)
    })
}

/// A right-side joint, or its mirror image.
pub fn on_side(p: Vec3, side: usize) -> Vec3 {
    if side == 0 { vec3(-p.x, p.y, p.z) } else { p }
}

/// Turns the body about `rest`, which has moved to `now`.
fn joint(now: Vec3, turn: Quat, rest: Vec3) -> Affine3A {
    Affine3A::from_rotation_translation(turn, now) * Affine3A::from_translation(-rest)
}

fn hinge(parent: Affine3A, turn: Quat, rest: Vec3) -> Affine3A {
    let (_, held, _) = parent.to_scale_rotation_translation();
    joint(parent.transform_point3(rest), held * turn, rest)
}

/// The turn that takes the plane of (`along`, `side`) to that of (`along2`, `side2`).
fn between(along: Vec3, side: Vec3, along2: Vec3, side2: Vec3) -> Quat {
    let frame = |a: Vec3, s: Vec3| {
        let a = a.normalize();
        let s = (s - a * s.dot(a)).normalize();
        Mat3::from_cols(a, s, a.cross(s))
    };
    Quat::from_mat3(&(frame(along2, side2) * frame(along, side).transpose()))
}

/// Bends two bones so the last joint meets `goal`. Returns both bone matrices
/// and where the last joint ended up.
fn reach(rest: [Vec3; 3], held: Quat, root: Vec3, goal: Vec3) -> (Affine3A, Affine3A, Vec3) {
    let [a, b, c] = rest;
    let (upper, lower) = ((b - a).length(), (c - b).length());
    let line = goal - root;
    let far = line.length().clamp((upper - lower).abs() + 0.15, (upper + lower) * 0.997);
    let line = line.normalize_or(Vec3::NEG_Y);

    // The joint bends the way it does at rest, carried round with the limb.
    let rest_line = (c - a).normalize();
    let bow = (b - a) - rest_line * (b - a).dot(rest_line);
    let carried = Quat::from_rotation_arc(held * rest_line, line) * (held * bow);
    let bow_now = (carried - line * carried.dot(line)).normalize();

    let along = (upper * upper - lower * lower + far * far) / (2.0 * far);
    let out = (upper * upper - along * along).max(0.0).sqrt();
    let middle = root + line * along + bow_now * out;
    let end = root + line * far;
    let normal = rest_line.cross(bow);
    let normal_now = line.cross(bow_now);
    (
        joint(root, between(b - a, normal, middle - root, normal_now), a),
        joint(middle, between(c - b, normal, end - middle, normal_now), b),
        end,
    )
}

pub fn solve(pose: &Pose) -> [Affine3A; BONES] {
    let mut bones = [Affine3A::IDENTITY; BONES];
    let x = Quat::from_rotation_x;
    let y = Quat::from_rotation_y;
    let z = Quat::from_rotation_z;

    let held = Quat::from_euler(EulerRot::YXZ, pose.slew, pose.tilt, pose.roll);
    let slew = y(pose.slew);
    bones[LOIN] = joint(
        slew * (LOIN_AT + vec3(0.0, 0.0, pose.shift)) + vec3(0.0, pose.lift, 0.0),
        held,
        LOIN_AT,
    );
    bones[PELVIS] = hinge(
        bones[LOIN],
        y(-pose.bend) * x(pose.arch + pose.tuck) * z(pose.twist),
        PELVIS_AT,
    );
    bones[CHEST] = hinge(
        bones[LOIN],
        y(pose.bend) * x(-pose.arch) * z(-pose.twist),
        CHEST_AT,
    );

    // The head stays level while the body pitches under it.
    let chest = pose.tilt - pose.arch;
    let neck = (pose.neck + 0.6 * (pose.gaze - chest)).clamp(-1.1, 1.1);
    let head = (pose.gaze - chest - neck).clamp(-1.0, 1.0);
    let look = pose.look - pose.bend * 0.5;
    bones[NECK] = hinge(bones[CHEST], y(look * 0.45) * x(neck), NECK_AT);
    bones[HEAD] = hinge(bones[NECK], y(look * 0.55) * x(head) * z(-pose.roll * 0.7), HEAD_AT);
    bones[JAW] = hinge(bones[HEAD], x(-pose.jaw), JAW_AT);
    for side in 0..2 {
        let (out, flat) = ([1.0, -1.0][side], pose.ears[side]);
        bones[EARS + side] = hinge(
            bones[HEAD],
            z(out * flat * 0.75) * x(flat * 0.95),
            on_side(EAR_AT, side),
        );
    }

    // The tail hangs off the hips but keeps its own angle to the ground.
    let rest = tail_at_rest();
    let mut parent = bones[PELVIS];
    let hips = (pose.tilt + pose.arch + pose.tuck) * 0.35;
    for i in 0..6 {
        let turn = slew * y(pose.swing[i] - pose.bend) * x(rest[i] - pose.tail[i] + hips);
        parent = joint(parent.transform_point3(TAIL_AT[i]), turn, TAIL_AT[i]);
        bones[TAIL + i] = parent;
    }

    for side in 0..2 {
        // Forelegs. The shoulder blade slides along the ribs after the paw.
        let [shoulder, elbow, wrist] = FORE_AT.map(|p| on_side(p, side));
        let paw = pose.paws[side];
        let sole = vec3(wrist.x, 0.0, FEET[side][1]);
        let turn = slew * x(-1.5 * paw.curl);
        let goal = paw.at + turn * (wrist - sole);
        let home = bones[CHEST].transform_point3(shoulder);
        let drop = shoulder - wrist;
        let pull = goal + slew * drop - home;
        let slide = vec3(pull.x * 0.15, pull.y * 0.3, pull.z * 0.3).clamp_length_max(0.65);
        let (_, body, _) = bones[CHEST].to_scale_rotation_translation();
        let (upper, lower, end) =
            reach([shoulder, elbow, wrist], body, home + slide, goal);
        bones[FORE + side * 3] = upper;
        bones[FORE + side * 3 + 1] = lower;
        bones[FORE + side * 3 + 2] = joint(end, turn, wrist);

        // Hind legs. The long foot lies flat when the hips sink on to it and
        // stands up straight as the leg drives.
        let [hip, knee, hock, ball] = HIND_AT.map(|p| on_side(p, side));
        let paw = pose.paws[2 + side];
        let sole = vec3(ball.x, 0.0, FEET[2 + side][1]);
        let toes = slew * x(-1.1 * paw.curl);
        let ball_now = paw.at + toes * (ball - sole);
        let home = bones[PELVIS].transform_point3(hip);
        let line = slew.inverse() * (home - ball_now);
        let rest_line = hip - ball;
        let far = line.length() - rest_line.length();
        let round = line.y.atan2(line.z) - rest_line.y.atan2(rest_line.z);
        let round = (round + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU)
            - std::f32::consts::PI;
        let stands = (hock - ball).y.atan2((hock - ball).z);
        let rise = (far * 0.66 + round * 0.65).clamp(0.08 - stands, 1.6);
        let foot = slew * x(-rise);
        let hock_goal = ball_now + foot * (hock - ball);
        let (_, body, _) = bones[PELVIS].to_scale_rotation_translation();
        let (thigh, shin, end) = reach([hip, knee, hock], body, home, hock_goal);
        let bone = HIND + side * 4;
        bones[bone] = thigh;
        bones[bone + 1] = shin;
        bones[bone + 2] = joint(end, foot, hock);
        bones[bone + 3] = joint(bones[bone + 2].transform_point3(ball), toes, ball);
    }
    bones
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_resting_pose_leaves_every_bone_alone() {
        for (i, bone) in solve(&Pose::default()).iter().enumerate() {
            for p in [vec3(0.0, 0.0, 0.0), vec3(1.0, 5.0, -4.0)] {
                assert!(bone.transform_point3(p).distance(p) < 0.01, "bone {i}");
            }
        }
    }

    #[test]
    fn paws_stay_put_when_the_body_crouches() {
        let pose = Pose { lift: -1.5, tilt: 0.1, ..Pose::default() };
        let bones = solve(&pose);
        for (bone, foot) in [(FORE + 2, 0), (FORE + 5, 1), (HIND + 3, 2), (HIND + 7, 3)] {
            let sole = vec3(FEET[foot][0], 0.0, FEET[foot][1]);
            assert!(bones[bone].transform_point3(sole).distance(sole) < 0.05, "foot {foot}");
        }
        // The hocks come down flat behind the feet, as they do in a real crouch.
        let hock = bones[HIND + 6].transform_point3(HIND_AT[2]);
        assert!(hock.y < 0.75, "hock at {hock}");
    }

    #[test]
    fn no_pose_tears_the_skeleton() {
        for i in 0..2000 {
            let r = |k: u32| {
                let n = (i as u32 * 31 + k).wrapping_mul(2_654_435_761);
                (n >> 8) as f32 / (1 << 23) as f32 - 1.0
            };
            let mut pose = Pose {
                lift: r(1) * 2.0,
                tilt: r(2),
                arch: r(3),
                tuck: r(3) * 0.5,
                slew: r(4),
                bend: r(5) * 0.4,
                ..Pose::default()
            };
            for (j, paw) in pose.paws.iter_mut().enumerate() {
                let j = j as u32 * 4;
                paw.at += vec3(r(10 + j), r(11 + j) + 1.0, r(12 + j) * 5.0);
                paw.curl = r(13 + j);
            }
            for bone in solve(&pose) {
                assert!(bone.is_finite());
                assert!((bone.matrix3.determinant() - 1.0).abs() < 0.01);
            }
        }
    }
}
