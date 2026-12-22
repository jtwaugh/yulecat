// Shared by every shader: put in front of each one by render.rs.

struct Frame {
    // World positions are kept relative to the camera, so nothing shakes 30 km out.
    clip_from_relative: mat4x4<f32>,
    camera: vec4<f32>,         // position, seconds
    camera_right: vec4<f32>,   // scaled to the edge of the view
    camera_up: vec4<f32>,      // scaled to the edge of the view
    camera_forward: vec4<f32>,
    moon: vec4<f32>,           // direction to it
    map: vec4<f32>,            // width, height, metres per sample, metres per unit
    focus: vec4<f32>,          // x, z the terrain grids are centred on
    fine: vec4<f32>,           // print map: centre x, z, metres across, texels across
    coarse: vec4<f32>,
    cat: vec4<f32>,            // position, number of fur shells
    cat_right: vec4<f32>,
    cat_up: vec4<f32>,
    cat_back: vec4<f32>,
    motion: vec4<f32>,         // wind from speed 0..1, turning, bounding 0..1, prints on
    mood: vec4<f32>,           // fur on end, eyes wide, jaw open, eyelids shut
    lamp: vec4<f32>,           // the lamp in the one lit room, its strength
    pane: vec4<f32>,           // middle of that room's window, light leaving it
    out: vec4<f32>,            // out of the window; 1 when the camera is in the room
    stare: vec4<f32>,          // where the cat's eye throws its light, its strength
    roar: vec4<f32>,           // x, z it began at, metres rolled, loudness left
    hour: vec4<f32>,           // x: minutes after midnight
    woken: array<vec4<f32>, 8>, // roars that lit windows: x, z, seconds since, metres in one
    bones: array<vec4<f32>, 84>, // three rows for each bone, from the cat at rest
    solid: array<vec4<f32>, 28>, // ends of 14 bars that cast its shadow: place, radius
    levels: array<vec4<f32>, 16>, // centre x, z, metres per cell
}

@group(0) @binding(0) var<uniform> frame: Frame;

const SNOW_LIT = vec3(0.50, 0.63, 0.84);
const SNOW_SHADE = vec3(0.045, 0.085, 0.20);
const MOONLIGHT = vec3(0.62, 0.74, 0.95);
const LAMPLIGHT = vec3(1.0, 0.56, 0.20);
const AURORA = vec3(0.10, 0.85, 0.42);
// South-south-east: at midwinter this far north the sun barely clears the south.
const SUNWARD = vec2(0.342, 0.940);

// The sky is the clock. How far along: the blue edge at half past six, light
// enough for the mountains to stand out by half past seven, pink snow before nine,
// and the sun over the horizon at nine minutes past ten.
fn dawn() -> vec4<f32> {
    let m = frame.hour.x;
    return vec4(smoothstep(370.0, 450.0, m), smoothstep(430.0, 540.0, m),
        smoothstep(480.0, 545.0, m), smoothstep(550.0, 609.0, m));
}

// How much of the night's own lights are left: aurora and stars.
fn dark() -> f32 {
    return 1.0 - smoothstep(420.0, 523.0, frame.hour.x);
}

fn hash21(p: vec2<i32>) -> f32 {
    var h = (bitcast<u32>(p.x) * 0x8da6b343u) ^ (bitcast<u32>(p.y) * 0xd8163841u);
    h ^= h >> 13u;
    h *= 0x5bd1e995u;
    h ^= h >> 15u;
    return f32(h & 0xffffffu) / 16777216.0;
}

fn hash33(p: vec3<i32>) -> vec3<f32> {
    var h = (bitcast<u32>(p.x) * 0x8da6b343u) ^ (bitcast<u32>(p.y) * 0xd8163841u)
        ^ (bitcast<u32>(p.z) * 0xcb1ab31fu);
    h ^= h >> 13u;
    h *= 0x5bd1e995u;
    h ^= h >> 15u;
    let k = h * 0x9e3779b1u;
    return vec3(f32(h & 0xffffu), f32(k >> 16u), f32((h * 0x85ebca6bu) >> 16u)) / 65536.0;
}

// Value in x, slope in y and z.
fn noise(p: vec2<f32>) -> vec3<f32> {
    let cell = floor(p);
    let f = p - cell;
    let i = vec2<i32>(cell);
    let a = hash21(i);
    let b = hash21(i + vec2(1, 0));
    let c = hash21(i + vec2(0, 1));
    let d = hash21(i + vec2(1, 1));
    let s = f * f * (3.0 - 2.0 * f);
    let ds = 6.0 * f * (1.0 - f);
    let k = a - b - c + d;
    return vec3(
        mix(mix(a, b, s.x), mix(c, d, s.x), s.y),
        ds.x * (b - a + k * s.y),
        ds.y * (c - a + k * s.x),
    );
}

// Sky without stars. Distant land fades into this too.
fn sky_base(dir: vec3<f32>) -> vec3<f32> {
    let up = max(dir.y, 0.0);
    var colour = mix(vec3(0.060, 0.105, 0.175), vec3(0.008, 0.016, 0.045), smoothstep(0.0, 0.55, up));
    colour += AURORA * 0.028 * exp(-up * 4.0) * dark();
    let near_moon = max(dot(dir, frame.moon.xyz), 0.0);
    let day = dawn();
    colour += MOONLIGHT * (0.05 * pow(near_moon, 12.0) + 0.16 * pow(near_moon, 220.0)) * (1.0 - day.y);
    // Morning, from the south-south-east.
    let toward = 0.5 + 0.5 * dot(dir.xz / max(length(dir.xz), 0.0001), SUNWARD);
    colour += vec3(0.035, 0.11, 0.27) * day.x * exp(-up * 7.0) * pow(toward, 4.0);
    let pale = mix(vec3(0.27, 0.38, 0.60), vec3(0.05, 0.10, 0.27), smoothstep(0.0, 0.5, up));
    colour = mix(colour, pale, day.y * (0.55 + 0.45 * toward));
    colour = mix(colour, vec3(0.78, 0.40, 0.42), day.z * exp(-up * 6.0) * pow(toward, 2.0) * 0.75);
    colour += vec3(0.85, 0.45, 0.12) * day.w * exp(-up * 9.0) * pow(toward, 8.0);
    return colour;
}

// The haze that glows around the lit window, for what lies further off than it.
fn halo(dir: vec3<f32>, distance: f32) -> vec3<f32> {
    let to = frame.pane.xyz - frame.camera.xyz;
    let along = dot(to, dir);
    if frame.pane.w <= 0.0 || frame.out.w > 0.5 || along < 0.0 || distance < along - 1.5 {
        return vec3(0.0);
    }
    let far = length(to);
    let faces = smoothstep(-0.1, 0.5, -dot(to, frame.out.xyz) / far);
    let miss = length(to - dir * along) / (1.1 + far * 0.012);
    return LAMPLIGHT * frame.pane.w * faces * 0.30 * exp(-miss * 1.6);
}

// Lamplight that falls out through the window on to a point outside. The lamp,
// the glass and the point are in line, or the wall is in the way.
fn spill(at: vec3<f32>, normal: vec3<f32>) -> vec3<f32> {
    let from_pane = at - frame.pane.xyz;
    let ahead = dot(from_pane, frame.out.xyz);
    let range = dot(from_pane, from_pane);
    if frame.pane.w <= 0.0 || ahead <= 0.0 || range > 2500.0 {
        return vec3(0.0);
    }
    let ray = at - frame.lamp.xyz;
    let t = dot(frame.pane.xyz - frame.lamp.xyz, frame.out.xyz) / dot(ray, frame.out.xyz);
    let cross_at = frame.lamp.xyz + ray * t - frame.pane.xyz;
    let aside = abs(cross_at.x * frame.out.z - cross_at.z * frame.out.x);
    let soft = 0.05 + 0.16 * (1.0 - t);
    var light = smoothstep(0.95 + soft, 0.95 - soft, aside) * smoothstep(0.75 + soft, 0.75 - soft, abs(cross_at.y));
    // The bars across the glass.
    light *= 1.0 - 0.45 * (1.0 - smoothstep(0.03, 0.03 + soft, aside));
    light *= 1.0 - 0.45 * (1.0 - smoothstep(0.03, 0.03 + soft, abs(cross_at.y)));
    light = light * 1.5 + 0.10; // and some that has bounced about the room
    let faces = clamp(dot(normal, -normalize(ray)) * 0.7 + 0.42, 0.0, 1.0);
    return LAMPLIGHT * frame.pane.w * light * faces / (1.0 + 0.022 * range) * smoothstep(2500.0, 1200.0, range);
}

fn with_fog(colour: vec3<f32>, dir: vec3<f32>, distance: f32) -> vec3<f32> {
    let day = dawn() * (1.0 - step(0.5, frame.out.w)); // the room keeps its own light
    // Daylight on whatever is out of doors, and the pink of a low sun on the snow.
    let lit = mix(colour * (1.0 + 0.7 * day.y), colour * vec3(1.45, 1.25, 1.4) + vec3(0.02, 0.005, 0.012), day.z * 0.7);
    // The air clears as it lightens, so the mountains stand against the sky.
    let amount = (1.0 - exp(-pow(distance / 19000.0, 1.3))) * (1.0 - 0.35 * day.y);
    return mix(lit, sky_base(vec3(dir.x, max(dir.y, 0.02), dir.z)), amount) + halo(dir, distance);
}

// Flat painted steps of light with softened joins.
fn painted(light: f32, steps: f32) -> f32 {
    let x = clamp(light, 0.0, 1.0) * steps;
    return (floor(x) + smoothstep(0.3, 0.7, fract(x))) / steps;
}

fn finish(colour: vec3<f32>) -> vec4<f32> {
    let x = colour * 0.46;
    return vec4((x * (2.51 * x + 0.03)) / (x * (2.43 * x + 0.59) + 0.14), 1.0);
}
