//! Meshes for the handful of plain shapes that houses and people are built from,
//! and the props themselves in the form the GPU wants.

use bevy::math::{Affine3A, Vec3};
use bytemuck::{Pod, Zeroable};
use std::f32::consts::{PI, TAU};
use std::ops::Range;
use yulecat_world::stage::{Prop, SHAPES, Shape};

/// Most props drawn at once.
pub const MOST: usize = 4096;

/// Place, then normal.
pub type Corner = [f32; 6];

/// One prop as the GPU sees it.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct Piece {
    /// Rows of its place, from its own axes to the world's, kept relative to the camera.
    rows: [[f32; 4]; 3],
    /// And the number of its paint.
    colour: [f32; 4],
    extra: [f32; 4],
    outdoors: f32,
}

/// Props sorted by shape, with where each shape's own begin and end.
pub fn pieces(props: &[Prop], place: Affine3A, eye: Vec3) -> (Vec<Piece>, [Range<u32>; 5]) {
    let mut out = Vec::with_capacity(props.len().min(MOST));
    let ranges = SHAPES.map(|shape| {
        let start = out.len() as u32;
        for prop in props.iter().filter(|p| p.shape == shape) {
            if out.len() < MOST {
                out.push(piece(prop, place, eye));
            }
        }
        start..out.len() as u32
    });
    (out, ranges)
}

fn piece(prop: &Prop, place: Affine3A, eye: Vec3) -> Piece {
    let mut at = place * prop.at;
    at.translation -= bevy::math::Vec3A::from(eye);
    let m = at.matrix3.transpose();
    let row = |axis: bevy::math::Vec3A, shift: f32| [axis.x, axis.y, axis.z, shift];
    let [r, g, b] = prop.colour;
    Piece {
        rows: [
            row(m.x_axis, at.translation.x),
            row(m.y_axis, at.translation.y),
            row(m.z_axis, at.translation.z),
        ],
        colour: [r, g, b, prop.paint as u8 as f32],
        extra: prop.extra,
        outdoors: f32::from(u8::from(prop.outdoors)),
    }
}

/// Every shape one after another as plain triangles, with where each begins and ends.
pub fn meshes() -> (Vec<Corner>, [Range<u32>; 5]) {
    let mut out = Vec::new();
    let ranges = SHAPES.map(|shape| {
        let start = out.len() as u32;
        match shape {
            Shape::Ball => lathe(&mut out, 24, &arc(14)),
            Shape::Box => block(&mut out),
            Shape::Tube => lathe(
                &mut out,
                18,
                &[
                    ([0.0, -1.0], [0.0, -1.0]),
                    ([1.0, -1.0], [0.0, -1.0]),
                    ([1.0, -1.0], [1.0, 0.0]),
                    ([1.0, 1.0], [1.0, 0.0]),
                    ([1.0, 1.0], [0.0, 1.0]),
                    ([0.0, 1.0], [0.0, 1.0]),
                ],
            ),
            Shape::Cone => lathe(
                &mut out,
                18,
                &[
                    ([0.0, -1.0], [0.0, -1.0]),
                    ([1.0, -1.0], [0.0, -1.0]),
                    ([1.0, -1.0], [0.894, 0.447]),
                    ([0.0, 1.0], [0.894, 0.447]),
                ],
            ),
            Shape::Wedge => wedge(&mut out),
        }
        start..out.len() as u32
    });
    (out, ranges)
}

/// A point of an outline and the way it faces, both out from the axis and up.
type Turned = ([f32; 2], [f32; 2]);

fn arc(steps: usize) -> Vec<Turned> {
    (0..=steps)
        .map(|i| {
            let (sin, cos) = (i as f32 / steps as f32 * PI).sin_cos();
            ([sin, -cos], [sin, -cos])
        })
        .collect()
}

/// Turns an outline, given from the bottom up, around y.
fn lathe(out: &mut Vec<Corner>, sides: usize, outline: &[Turned]) {
    let corner = |(at, facing): Turned, side: usize| {
        let (sin, cos) = ((side % sides) as f32 / sides as f32 * TAU).sin_cos();
        [at[0] * sin, at[1], at[0] * cos, facing[0] * sin, facing[1], facing[0] * cos]
    };
    for pair in outline.windows(2) {
        // A sharp edge is listed twice, with nothing between.
        if pair[0].0 == pair[1].0 {
            continue;
        }
        for side in 0..sides {
            let [a, b] = [corner(pair[0], side), corner(pair[0], side + 1)];
            let [c, d] = [corner(pair[1], side), corner(pair[1], side + 1)];
            if pair[0].0[0] > 1e-4 {
                out.extend([a, b, d]);
            }
            if pair[1].0[0] > 1e-4 {
                out.extend([a, d, c]);
            }
        }
    }
}

fn face(out: &mut Vec<Corner>, corners: &[Vec3]) {
    let n = (corners[1] - corners[0]).cross(corners[2] - corners[0]).normalize();
    for i in 1..corners.len() - 1 {
        for p in [corners[0], corners[i], corners[i + 1]] {
            out.push([p.x, p.y, p.z, n.x, n.y, n.z]);
        }
    }
}

fn block(out: &mut Vec<Corner>) {
    for (u, v) in [
        (Vec3::X, Vec3::Y),
        (Vec3::Y, Vec3::X),
        (Vec3::Y, Vec3::Z),
        (Vec3::Z, Vec3::Y),
        (Vec3::Z, Vec3::X),
        (Vec3::X, Vec3::Z),
    ] {
        let n = u.cross(v);
        face(out, &[n - u - v, n + u - v, n + u + v, n - u + v]);
    }
}

fn wedge(out: &mut Vec<Corner>) {
    let p = Vec3::new;
    let [left, right] = [p(-1.0, 1.0, 0.0), p(1.0, 1.0, 0.0)];
    let foot = |x: f32, z: f32| p(x, -1.0, z);
    face(out, &[foot(-1.0, 1.0), foot(1.0, 1.0), right, left]);
    face(out, &[foot(1.0, -1.0), foot(-1.0, -1.0), left, right]);
    face(out, &[foot(1.0, 1.0), foot(1.0, -1.0), right]);
    face(out, &[foot(-1.0, -1.0), foot(-1.0, 1.0), left]);
    face(out, &[foot(-1.0, -1.0), foot(1.0, -1.0), foot(1.0, 1.0), foot(-1.0, 1.0)]);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_triangle_faces_out_and_fits_its_cube() {
        let (corners, ranges) = meshes();
        assert_eq!(ranges[4].end as usize, corners.len());
        for triangle in corners.chunks_exact(3) {
            let at = [0, 1, 2].map(|i| Vec3::from_slice(&triangle[i][..3]));
            assert!(at.iter().all(|p| p.abs().max_element() < 1.0001));
            let turn = (at[1] - at[0]).cross(at[2] - at[0]);
            assert!(turn.length() > 1e-4, "a triangle has no size");
            for corner in triangle {
                assert!(turn.normalize().dot(Vec3::from_slice(&corner[3..])) > 0.8);
            }
            assert!(turn.dot(at[0] + at[1] + at[2]) > 0.0);
        }
    }
}
