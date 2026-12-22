// Stamps one print into a map of the snow: hollow in red, raised rim in green.

struct Stamp {
    @builtin(position) clip: vec4<f32>,
    @location(0) local: vec2<f32>,
    @location(1) @interpolate(flat) kind: f32,
    @location(2) @interpolate(flat) wear: vec3<f32>,
}

override COARSE: bool = false;

@vertex
fn vertex(
    @builtin(vertex_index) corner: u32,
    @location(0) place: vec4<f32>, // x, z, heading, kind
    @location(1) wear: vec4<f32>,  // depth, softness, seed
) -> Stamp {
    let map = select(frame.fine, frame.coarse, COARSE);
    let reach = select(0.55, 6.0, place.w > 0.5);
    let local = (vec2(f32(corner & 1u), f32(corner >> 1u)) * 2.0 - 1.0) * reach;
    let s = sin(place.z);
    let c = cos(place.z);
    let world = place.xy + vec2(local.x * c + local.y * s, local.y * c - local.x * s);
    let at = (world - map.xy) / map.z * 2.0;

    var out: Stamp;
    out.clip = vec4(at.x, -at.y, 0.0, 1.0);
    out.local = local;
    out.kind = place.w;
    out.wear = wear.xyz;
    return out;
}

fn ellipse(p: vec2<f32>, centre: vec2<f32>, radii: vec2<f32>) -> f32 {
    let q = (p - centre) / radii;
    return (length(q) - 1.0) * min(radii.x, radii.y);
}

// A pad and four toes, 60 cm across, toes towards -y.
fn paw(p: vec2<f32>) -> f32 {
    let q = vec2(abs(p.x), p.y);
    var d = ellipse(p, vec2(0.0, 0.07), vec2(0.150, 0.120));
    d = min(d, ellipse(q, vec2(0.085, 0.135), vec2(0.085, 0.075)));
    d = min(d, ellipse(q, vec2(0.082, -0.165), vec2(0.062, 0.088)));
    d = min(d, ellipse(q, vec2(0.215, -0.055), vec2(0.060, 0.082)));
    return d;
}

@fragment
fn fragment(in: Stamp) -> @location(0) vec4<f32> {
    let depth = in.wear.x;
    let soft = in.wear.y;
    if in.kind > 0.5 {
        // A crater with ragged spray thrown out behind.
        let angle = atan2(in.local.x, in.local.y);
        // Smooth in the bowl, ragged at the lip.
        let ragged = 1.0 + smoothstep(1.5, 4.0, length(in.local)) * ( 0.10 * sin(angle * 7.0 + in.wear.z * 40.0) + 0.06 * sin(angle * 13.0 - in.wear.z * 25.0));
        let r = length(in.local * vec2(1.15, 0.85)) / ragged;
        let bowl = 1.0 - smoothstep(0.6 - soft * 0.4, 3.0 + soft * 0.8, r);
        let ridge = (r - 3.4) / (0.7 + soft * 0.6);
        let behind = 0.6 + 0.4 * smoothstep(-2.0, 3.0, in.local.y);
        return vec4(1.1 * bowl * depth, 0.38 * exp(-ridge * ridge) * depth * behind * (1.0 - 0.4 * soft), 0.0, 0.0);
    }
    let d = paw(in.local);
    let edge = mix(0.018, 0.10, soft);
    let press = 1.0 - smoothstep(-edge, edge, d);
    // Snow between the toes goes down too, though not as far.
    let dish = 1.0 - smoothstep(0.20, 0.36, length(in.local * vec2(1.0, 0.95)));
    let hollow = max(press * 0.26, dish * 0.10);
    let ring = (length(in.local * vec2(1.0, 0.95)) - 0.37) / mix(0.045, 0.09, soft);
    let rim = 0.055 * exp(-ring * ring) * (1.0 - 0.7 * soft);
    return vec4(hollow, rim, 0.0, 0.0) * depth;
}
