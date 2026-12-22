//! The cat's skin, grown from soft shapes hung on the skeleton in [`crate::rig`].
//! The shader puts the fur on it and paints the face.
//!
//! The face follows the usual picture of the Yule Cat: a gaunt black wedge, tall
//! ears, slanted eyes under a heavy brow, and more teeth than it needs.
//!
//! Metres, facing -z, feet on y = 0.

use glam::{Vec3, vec3};

use crate::rig::*;
use crate::{lerp, smoothstep};

/// What a vertex is made of. The shader paints each its own way.
pub mod kind {
    pub const FUR: f32 = 0.0;
    /// Bare skin inside the ear.
    pub const EAR: f32 = 1.0;
    pub const MOUTH: f32 = 2.0;
    pub const TOOTH: f32 = 3.0;
    pub const WHISKER: f32 = 4.0;
    pub const EYE: f32 = 5.0;
    pub const CLAW: f32 = 6.0;
    pub const NOSE: f32 = 7.0;
}

/// Centre of the right eyeball, and its radius.
pub const EYE_AT: Vec3 = vec3(0.35, 5.33, -4.74);
pub const EYE_SIZE: f32 = 0.27;

#[derive(Clone, Copy, Debug)]
pub struct Vertex {
    pub position: Vec3,
    pub normal: Vec3,
    /// The way the fur lies, along the skin.
    pub groom: Vec3,
    /// Fur length in metres.
    pub fur: f32,
    pub kind: f32,
    pub bones: [u8; 4],
    /// Out of 255, adding up to it.
    pub weights: [u8; 4],
}

impl Vertex {
    /// As the vertex buffer holds it.
    pub const WORDS: usize = 13;

    pub fn words(&self) -> [u32; Self::WORDS] {
        let [p, n, g] = [self.position, self.normal, self.groom].map(|v| v.to_array().map(f32::to_bits));
        [
            p[0], p[1], p[2], n[0], n[1], n[2], g[0], g[1], g[2],
            self.fur.to_bits(),
            self.kind.to_bits(),
            u32::from_le_bytes(self.bones),
            u32::from_le_bytes(self.weights),
        ]
    }
}

#[derive(Default)]
struct Mesh {
    vertices: Vec<Vertex>,
    indices: Vec<u16>,
}

/// A tapering capsule. Its fur lies from `a` towards `b`.
#[derive(Clone, Copy)]
struct Limb {
    a: Vec3,
    b: Vec3,
    ra: f32,
    rb: f32,
    fur: f32,
    /// The bones that carry each end.
    bones: [usize; 2],
}

fn limb(a: Vec3, b: Vec3, ra: f32, rb: f32, fur: f32, bones: [usize; 2]) -> Limb {
    Limb { a, b, ra, rb, fur, bones }
}

fn body() -> Vec<Limb> {
    let mut limbs = vec![
        // A deep narrow chest, a tucked belly, and lean hips.
        limb(vec3(0.0, 3.72, -1.9), vec3(0.0, 3.8, -0.5), 0.88, 0.93, 0.5, [CHEST, CHEST]),
        limb(vec3(0.0, 3.2, -2.1), vec3(0.0, 3.2, -0.7), 0.52, 0.55, 0.5, [CHEST, CHEST]),
        limb(vec3(0.0, 3.8, -0.5), vec3(0.0, 3.92, 0.5), 0.93, 0.8, 0.5, [CHEST, LOIN]),
        limb(vec3(0.0, 3.92, 0.5), vec3(0.0, 3.92, 1.4), 0.8, 0.8, 0.5, [LOIN, PELVIS]),
        limb(vec3(0.0, 3.92, 1.4), vec3(0.0, 3.85, 2.3), 0.8, 0.68, 0.5, [PELVIS, PELVIS]),
        // Neck, in a great ragged ruff.
        limb(vec3(0.0, 4.85, -3.4), vec3(0.0, 3.95, -2.2), 0.55, 0.78, 0.8, [NECK, CHEST]),
        limb(vec3(0.0, 5.2, -3.75), vec3(0.0, 4.85, -3.4), 0.45, 0.55, 0.62, [HEAD, NECK]),
    ];
    for side in 0..2 {
        let on = |p: Vec3| on_side(p, side);
        let [shoulder, elbow, wrist] = FORE_AT.map(on);
        let arm = FORE + side * 3;
        // Shoulder blades that stand up from the back when it crouches.
        limbs.push(limb(on(vec3(0.42, 4.36, -1.6)), shoulder, 0.28, 0.48, 0.45, [arm, arm]));
        limbs.push(limb(shoulder, elbow, 0.5, 0.33, 0.42, [arm, arm]));
        limbs.push(limb(elbow, wrist, 0.32, 0.215, 0.3, [arm + 1, arm + 1]));
        limbs.push(limb(wrist, on(vec3(0.7, 0.33, -2.25)), 0.215, 0.23, 0.17, [arm + 2, arm + 2]));

        let [hip, knee, hock, ball] = HIND_AT.map(on);
        let leg = HIND + side * 4;
        limbs.push(limb(hip, knee, 0.74, 0.42, 0.45, [leg, leg]));
        limbs.push(limb(knee, hock, 0.4, 0.19, 0.34, [leg + 1, leg + 1]));
        limbs.push(limb(hock, ball, 0.19, 0.2, 0.2, [leg + 2, leg + 2]));
        for (x, z, bone) in [(0.7, -2.3, arm + 2), (0.7, 2.1, leg + 3)] {
            limbs.push(limb(on(vec3(x, 0.3, z + 0.05)), on(vec3(x, 0.31, z - 0.3)), 0.25, 0.25, 0.09, [bone; 2]));
            for toe in [-0.17, 0.0, 0.17] {
                let forward = 0.5 + 0.06 * f32::from(toe == 0.0);
                limbs.push(limb(on(vec3(x + toe, 0.24, z - 0.3)), on(vec3(x + toe * 1.15, 0.21, z - forward)), 0.15, 0.13, 0.05, [bone; 2]));
            }
        }
    }
    for i in 0..6 {
        let (ra, rb) = [(0.24, 0.2), (0.2, 0.19), (0.19, 0.18), (0.18, 0.17), (0.17, 0.15), (0.15, 0.09)][i];
        let fur = [0.36, 0.4, 0.45, 0.5, 0.52, 0.46][i];
        limbs.push(limb(TAIL_AT[i], TAIL_AT[i + 1], ra, rb, fur, [TAIL + i, TAIL + i]));
    }
    limbs
}

fn head() -> Vec<Limb> {
    let on = |x: f32, y: f32, z: f32, side: usize| on_side(vec3(x, y, z), side);
    let h = [HEAD, HEAD];
    let mut limbs = vec![
        limb(vec3(0.0, 5.45, -4.35), vec3(0.0, 5.35, -3.85), 0.55, 0.66, 0.24, h),
        // A long straight nose.
        limb(vec3(0.0, 5.08, -5.28), vec3(0.0, 5.52, -4.65), 0.13, 0.24, 0.045, h),
    ];
    for side in 0..2 {
        // Sharp cheekbones over hollow cheeks, with the ruff starting behind.
        limbs.push(limb(on(0.4, 5.12, -4.55, side), on(0.6, 5.0, -4.0, side), 0.23, 0.34, 0.34, h));
        // Whisker pads.
        limbs.push(limb(on(0.14, 4.97, -5.2, side), on(0.22, 4.98, -4.75, side), 0.2, 0.27, 0.04, h));
        // The brow: low at the nose and swept up to the ears.
        limbs.push(limb(on(0.12, 5.55, -4.86, side), on(0.6, 5.83, -4.4, side), 0.12, 0.13, 0.13, h));
        // Ears: two stiff edges with a hollow between, far apart and very tall.
        let ear = [EARS + side; 2];
        let tip = on(0.95, 6.85, -3.78, side);
        limbs.push(limb(on(0.24, 5.88, -3.98, side), tip, 0.13, 0.035, 0.13, ear));
        limbs.push(limb(on(0.8, 5.55, -3.92, side), tip, 0.13, 0.035, 0.13, ear));
        limbs.push(limb(on(0.5, 5.75, -3.62, side), tip, 0.26, 0.035, 0.15, ear));
    }
    limbs
}

fn jaw() -> Vec<Limb> {
    let j = [JAW, JAW];
    let mut limbs = vec![limb(vec3(0.0, 4.64, -5.08), vec3(0.0, 4.68, -4.2), 0.13, 0.3, 0.14, j)];
    for side in 0..2 {
        limbs.push(limb(
            on_side(vec3(0.1, 4.66, -5.02), side),
            on_side(vec3(0.34, 4.74, -4.2), side),
            0.1,
            0.22,
            0.2,
            j,
        ));
    }
    limbs
}

impl Limb {
    /// Distance from the surface, and how far along the limb.
    fn distance(&self, p: Vec3) -> (f32, f32) {
        let ab = self.b - self.a;
        let t = ((p - self.a).dot(ab) / ab.length_squared()).clamp(0.0, 1.0);
        ((p - self.a - ab * t).length() - lerp(self.ra, self.rb, t), t)
    }
}

/// A union with soft creases.
fn field(limbs: &[Limb], soft: f32, p: Vec3) -> f32 {
    let sum: f32 = limbs.iter().map(|l| (-l.distance(p).0 / soft).exp()).sum();
    // A far point underflows to zero; any large distance will do there.
    if sum > 0.0 { -soft * sum.ln() } else { 10.0 }
}

impl Mesh {
    /// Adds the skin round `limbs`, wound anticlockwise from outside.
    fn grow(&mut self, limbs: &[Limb], cell: f32, soft: f32) {
        let reach = |l: &Limb| Vec3::splat(l.ra.max(l.rb) + cell * 3.0);
        let low = limbs.iter().fold(Vec3::MAX, |m, l| m.min(l.a.min(l.b) - reach(l)));
        let high = limbs.iter().fold(Vec3::MIN, |m, l| m.max(l.a.max(l.b) + reach(l)));
        let [nx, ny, nz] = ((high - low) / cell).to_array().map(|n| n.ceil() as usize + 1);
        let at = |x: usize, y: usize, z: usize| (z * ny + y) * nx + x;
        let place = |x: f32, y: f32, z: f32| low + vec3(x, y, z) * cell;
        let mut values = vec![0.0; nx * ny * nz];
        for z in 0..nz {
            for y in 0..ny {
                for x in 0..nx {
                    values[at(x, y, z)] = field(limbs, soft, place(x as f32, y as f32, z as f32));
                }
            }
        }

        // Surface nets: one vertex in each cell the surface passes through.
        let mut owner = vec![u16::MAX; values.len()];
        for z in 0..nz - 1 {
            for y in 0..ny - 1 {
                for x in 0..nx - 1 {
                    let corner = |i: usize| [i & 1, i >> 1 & 1, i >> 2];
                    let value = |i: usize| {
                        let c = corner(i);
                        values[at(x + c[0], y + c[1], z + c[2])]
                    };
                    let (mut sum, mut count) = ([0.0; 3], 0.0);
                    for i in 0..8 {
                        for bit in [1, 2, 4] {
                            let j = i | bit;
                            let (a, b) = (value(i), value(j));
                            if j == i || (a < 0.0) == (b < 0.0) {
                                continue;
                            }
                            let t = a / (a - b);
                            let (ca, cb) = (corner(i), corner(j));
                            for k in 0..3 {
                                sum[k] += lerp(ca[k] as f32, cb[k] as f32, t);
                            }
                            count += 1.0;
                        }
                    }
                    if count > 0.0 {
                        owner[at(x, y, z)] = self.vertices.len() as u16;
                        let p = place(
                            x as f32 + sum[0] / count,
                            y as f32 + sum[1] / count,
                            z as f32 + sum[2] / count,
                        );
                        self.vertices.push(skin(limbs, soft, p));
                    }
                }
            }
        }

        for z in 1..nz - 1 {
            for y in 1..ny - 1 {
                for x in 1..nx - 1 {
                    for axis in 0..3 {
                        let step = |a: usize| [0, 1, 2].map(|i| usize::from(i == a));
                        let (e, u, v) = (step(axis), step((axis + 1) % 3), step((axis + 2) % 3));
                        let inside = values[at(x, y, z)] < 0.0;
                        if inside == (values[at(x + e[0], y + e[1], z + e[2])] < 0.0) {
                            continue;
                        }
                        let cell = |i: usize, j: usize| {
                            owner[at(
                                x - u[0] * i - v[0] * j,
                                y - u[1] * i - v[1] * j,
                                z - u[2] * i - v[2] * j,
                            )]
                        };
                        let (a, b, c, d) = (cell(1, 1), cell(0, 1), cell(0, 0), cell(1, 0));
                        if inside {
                            self.indices.extend([a, b, c, a, c, d]);
                        } else {
                            self.indices.extend([a, c, b, a, d, c]);
                        }
                    }
                }
            }
        }
    }

    /// Adds a round bar through `rings`, closed to a point at both ends.
    fn tube(&mut self, rings: &[(Vec3, f32)], sides: usize, bone: usize, kind: f32) {
        let first = self.vertices.len() as u16;
        let last = rings.len() - 1;
        let hard = |position: Vec3, normal: Vec3, groom: Vec3| Vertex {
            position,
            normal,
            groom,
            fur: 0.0,
            kind,
            bones: [bone as u8, 0, 0, 0],
            weights: [255, 0, 0, 0],
        };
        for (i, (centre, radius)) in rings.iter().enumerate() {
            let along = (rings[(i + 1).min(last)].0 - rings[i.saturating_sub(1)].0).normalize();
            let u = along.any_orthonormal_vector();
            let v = along.cross(u);
            for k in 0..sides {
                let (sin, cos) = (k as f32 / sides as f32 * std::f32::consts::TAU).sin_cos();
                let out = u * cos + v * sin;
                self.vertices.push(hard(*centre + out * *radius, out, along));
            }
        }
        let n = sides as u16;
        for i in 0..last as u16 {
            for k in 0..n {
                let (a, b) = (first + i * n + k, first + i * n + (k + 1) % n);
                self.indices.extend([a, b, b + n, a, b + n, a + n]);
            }
        }
        for (ring, out) in [(0, -1.0), (last, 1.0)] {
            let along = (rings[last].0 - rings[0].0).normalize() * out;
            let cap = self.vertices.len() as u16;
            self.vertices.push(hard(rings[ring].0, along, along));
            for k in 0..n {
                let (a, b) = (first + ring as u16 * n + k, first + ring as u16 * n + (k + 1) % n);
                self.indices.extend(if out > 0.0 { [a, b, cap] } else { [b, a, cap] });
            }
        }
    }

    fn cone(&mut self, base: Vec3, tip: Vec3, bend: Vec3, radius: f32, bone: usize, kind: f32) {
        let ring = |t: f32| {
            (base.lerp(tip, t) + bend * (4.0 * t * (1.0 - t)), radius * (1.0 - t).powf(0.75).max(0.04))
        };
        self.tube(&[ring(0.0), ring(0.35), ring(0.7), ring(1.0)], 6, bone, kind);
    }

    fn ball(&mut self, centre: Vec3, size: Vec3, bone: usize, kind: f32) {
        // Squashed rings along z, so the finest part of the mesh faces front.
        let first = self.vertices.len();
        let rings: Vec<_> = (0..=10)
            .map(|i| {
                let angle = (i as f32 / 10.0).clamp(0.02, 0.98) * std::f32::consts::PI;
                (vec3(0.0, 0.0, -angle.cos()), angle.sin())
            })
            .collect();
        self.tube(&rings, 14, bone, kind);
        for v in &mut self.vertices[first..] {
            v.normal = (v.position / size).normalize();
            v.position = centre + v.position * size;
        }
    }
}

/// Vertices and triangles, wound anticlockwise from outside.
pub fn build() -> (Vec<Vertex>, Vec<u16>) {
    let mut mesh = Mesh::default();
    mesh.grow(&body(), 0.15, 0.13);
    let furred = mesh.vertices.len();
    mesh.grow(&head(), 0.066, 0.055);
    mesh.grow(&jaw(), 0.066, 0.05);
    for v in &mut mesh.vertices[furred..] {
        paint_head(v);
    }

    let (tooth, claw) = (kind::TOOTH, kind::CLAW);
    mesh.ball(vec3(0.0, 5.13, -5.4), vec3(0.115, 0.075, 0.06), HEAD, kind::NOSE);
    mesh.ball(vec3(0.0, 4.8, -4.75), vec3(0.17, 0.06, 0.4), JAW, kind::MOUTH);
    for side in 0..2 {
        let on = |x: f32, y: f32, z: f32| on_side(vec3(x, y, z), side);
        mesh.ball(on_side(EYE_AT, side), Vec3::splat(EYE_SIZE), HEAD, kind::EYE);
        // Fangs that show even when its mouth is shut.
        let back = vec3(0.0, 0.0, -0.035);
        mesh.cone(on(0.185, 4.88, -5.2), on(0.16, 4.38, -5.15), back, 0.06, HEAD, tooth);
        mesh.cone(on(0.12, 4.7, -5.06), on(0.125, 5.0, -5.1), -back, 0.045, JAW, tooth);
        for i in 0..4 {
            let t = i as f32;
            let (x, z) = (0.24 + 0.025 * t, -5.02 + 0.14 * t);
            mesh.cone(on(x, 4.83, z), on(x, 4.62 + 0.012 * t, z), Vec3::ZERO, 0.04, HEAD, tooth);
            mesh.cone(on(x - 0.06, 4.72, z + 0.05), on(x - 0.05, 4.89, z + 0.05), Vec3::ZERO, 0.035, JAW, tooth);
        }
        for i in 0..2 {
            let x = 0.035 + 0.06 * i as f32;
            mesh.cone(on(x, 4.85, -5.3), on(x, 4.73, -5.3), Vec3::ZERO, 0.026, HEAD, tooth);
            mesh.cone(on(x * 0.8, 4.7, -5.14), on(x * 0.8, 4.81, -5.15), Vec3::ZERO, 0.022, JAW, tooth);
        }
        for i in 0..5 {
            let t = i as f32 / 4.0;
            let root = on(0.27, 5.05 - 0.1 * t, -5.2 + 0.1 * t);
            let tip = on(1.75 - 0.25 * t, 5.3 - 0.85 * t, -4.85 + 0.35 * t);
            whisker(&mut mesh, root, tip, 0.22);
        }
        for i in 0..2 {
            let t = i as f32;
            whisker(&mut mesh, on(0.3 + 0.12 * t, 5.72, -4.75), on(0.75 + 0.4 * t, 6.55 - 0.2 * t, -4.95), 0.1);
        }
        for (z, bone) in [(-2.3, FORE + side * 3 + 2), (2.1, HIND + side * 4 + 3)] {
            for toe in [-0.17, 0.0, 0.17] {
                let x = 0.7 + toe * 1.15;
                let front = z - 0.58 - 0.06 * f32::from(toe == 0.0);
                mesh.cone(on(x, 0.17, front), on(x, 0.03, front - 0.2), vec3(0.0, 0.03, -0.02), 0.045, bone, claw);
            }
        }
    }
    (mesh.vertices, mesh.indices)
}

fn whisker(mesh: &mut Mesh, root: Vec3, tip: Vec3, droop: f32) {
    let ring = |i: usize| {
        let t = i as f32 / 6.0;
        (root.lerp(tip, t) + Vec3::Y * droop * 2.5 * t * (1.0 - t), lerp(0.009, 0.003, t))
    };
    mesh.tube(&[0, 1, 2, 3, 4, 5, 6].map(ring), 3, HEAD, kind::WHISKER);
}

fn skin(limbs: &[Limb], soft: f32, p: Vec3) -> Vertex {
    let slope = |d: Vec3| field(limbs, soft, p + d) - field(limbs, soft, p - d);
    let normal = vec3(slope(Vec3::X * 0.02), slope(Vec3::Y * 0.02), slope(Vec3::Z * 0.02))
        .normalize_or(Vec3::Y);

    let (mut fur, mut total, mut flow) = (0.0, 0.0, Vec3::ZERO);
    let mut held = [0.0f32; BONES];
    for limb in limbs {
        let (distance, t) = limb.distance(p);
        let weight = (-distance.max(0.0) / 0.13).exp();
        fur += limb.fur * weight;
        flow += (limb.b - limb.a).normalize() * weight;
        total += weight;
        held[limb.bones[0]] += weight * (1.0 - smoothstep(0.0, 1.0, t));
        held[limb.bones[1]] += weight * smoothstep(0.0, 1.0, t);
    }
    fur /= total;
    let (bones, weights) = strongest(&held);

    // Fur hangs a little under its own weight.
    let flow = flow / total - Vec3::Y * 0.45;
    let groom = (flow - normal * flow.dot(normal)).normalize_or(normal.any_orthonormal_vector());
    // A ragged crest runs down the spine.
    let crest = smoothstep(0.55, 0.95, normal.y) * smoothstep(3.9, 4.4, p.y) * f32::from(p.z < 2.4);
    Vertex { position: p, normal, groom, fur: fur + 0.13 * crest, kind: kind::FUR, bones, weights }
}

/// The four bones with the most say, as shares of 255.
fn strongest(held: &[f32; BONES]) -> ([u8; 4], [u8; 4]) {
    let mut order: Vec<usize> = (0..BONES).collect();
    order.sort_by(|a, b| held[*b].total_cmp(&held[*a]));
    let bones = [0, 1, 2, 3].map(|i| order[i]);
    let total: f32 = bones.iter().map(|b| held[*b]).sum();
    let mut weights = bones.map(|b| (held[b] / total * 255.0).round() as i32);
    weights[0] += 255 - weights.iter().sum::<i32>();
    (bones.map(|b| b as u8), weights.map(|w| w as u8))
}

/// Bare skin and short fur where a cat has them, all swept back from the nose.
fn paint_head(v: &mut Vertex) {
    let p = v.position;
    let nose = vec3(0.0, 5.1, -5.6);
    let flow = p - nose;
    let on_ear = smoothstep(5.85, 6.1, p.y) * smoothstep(0.2, 0.35, p.x.abs());
    let flow = flow.normalize().lerp(Vec3::Y * 0.9 + Vec3::Z * 0.2, on_ear);
    v.groom = (flow - v.normal * flow.dot(v.normal)).normalize_or(v.normal.any_orthonormal_vector());

    // Lids: nothing to grow over the eyes.
    let eye = vec3(p.x.abs(), p.y, p.z).distance(EYE_AT);
    v.fur *= smoothstep(EYE_SIZE * 0.95, EYE_SIZE * 1.9, eye).max(0.12);

    // The hollow of the ear faces forwards between its two edges.
    let along = ((p.y - 5.95) / 1.1).clamp(0.0, 1.0);
    let middle = lerp(0.55, 0.92, along);
    let width = lerp(0.24, 0.02, along);
    let hollow = smoothstep(width, width * 0.55, (p.x.abs() - middle).abs())
        * smoothstep(0.0, 0.5, -v.normal.z)
        * f32::from(p.y > 5.95);
    if hollow > 0.0 {
        v.kind = kind::EAR * hollow;
        v.fur *= 1.0 - 0.75 * hollow;
    }

    // The roof and the floor of the mouth meet when it is shut.
    let jawed = v.bones[0] as usize == JAW;
    let facing = if jawed { v.normal.y } else { -v.normal.y };
    let inner = smoothstep(0.35, 0.7, facing) * smoothstep(-4.25, -4.45, p.z);
    if inner > 0.0 && (jawed || p.y < 4.95) {
        v.kind = kind::MOUTH * inner;
        v.fur *= 1.0 - inner;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cat::FEET;
    use std::collections::HashMap;

    #[test]
    fn is_closed_and_faces_outwards() {
        let (vertices, indices) = build();
        assert!((3_000..20_000).contains(&vertices.len()), "{}", vertices.len());
        let mut edges: HashMap<(u16, u16), i32> = HashMap::new();
        let mut volume = 0.0;
        for t in indices.chunks_exact(3) {
            for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
                *edges.entry((a.min(b), a.max(b))).or_default() += if a < b { 1 } else { -1 };
            }
            let [a, b, c] = [t[0], t[1], t[2]].map(|i| vertices[i as usize].position);
            volume += a.dot(b.cross(c)) / 6.0;
        }
        assert!(edges.values().all(|n| *n == 0), "the skin has a hole");
        assert!((15.0..60.0).contains(&volume), "{volume} cubic metres");
    }

    #[test]
    fn hard_parts_face_outwards_too() {
        let mut mesh = Mesh::default();
        mesh.ball(Vec3::ONE, vec3(0.3, 0.2, 0.1), HEAD, kind::EYE);
        mesh.cone(Vec3::ZERO, Vec3::Y, Vec3::ZERO, 0.1, HEAD, kind::TOOTH);
        for t in mesh.indices.chunks_exact(3) {
            let [a, b, c] = [t[0], t[1], t[2]].map(|i| mesh.vertices[i as usize]);
            let face = (b.position - a.position).cross(c.position - a.position);
            assert!(face.dot(a.normal + b.normal + c.normal) >= 0.0);
        }
    }

    #[test]
    fn is_the_size_the_design_asks_for() {
        let (vertices, _) = build();
        let extent = |axis: usize| {
            let v = vertices.iter().map(|v| v.position[axis]);
            (v.clone().fold(f32::MAX, f32::min), v.fold(f32::MIN, f32::max))
        };
        let (front, back) = extent(2);
        assert!((11.0..13.0).contains(&(back - front)), "{front} to {back}");
        let (sole, _) = extent(1);
        assert!(sole.abs() < 0.1, "{sole}");
        // With fur on, the shoulder stands about 5 m.
        let shoulder = vertices
            .iter()
            .filter(|v| (v.position[2] + 1.5).abs() < 0.5)
            .map(|v| v.position[1] + v.fur)
            .fold(0.0, f32::max);
        assert!((4.6..5.6).contains(&shoulder), "{shoulder}");
    }

    #[test]
    fn every_vertex_is_held_by_the_right_bones() {
        let (vertices, _) = build();
        for v in &vertices {
            assert_eq!(v.weights.iter().map(|w| u32::from(*w)).sum::<u32>(), 255);
            assert!((v.normal.length() - 1.0).abs() < 0.01 && (v.groom.length() - 1.0).abs() < 0.01);
        }
        for ([x, z], bone) in FEET.into_iter().zip([FORE + 2, FORE + 5, HIND + 3, HIND + 7]) {
            let sole = vertices
                .iter()
                .filter(|v| v.position.distance(vec3(x, 0.0, z - 0.2)) < 0.25)
                .collect::<Vec<_>>();
            assert!(!sole.is_empty() && sole.iter().all(|v| v.bones[0] as usize == bone));
        }
    }
}
