// The lit house and everyone in it: plain shapes, each with one kind of paint.

// The numbers of `Paint` in crates/world/src/stage.rs.
const PATCHED = 1;
const STRIPES = 2;
const PLANKS = 3;
const GLOW = 4;
const CAT_EYE = 5;
const FUR = 6;
const WOOL = 7;
const SNOW = 8;
const EYE = 9;
const WICKER = 10;

struct Surface {
    @builtin(position) clip: vec4<f32>,
    @location(0) relative: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) unit: vec3<f32>,  // on the shape as it was made, -1 to 1
    @location(3) own: vec3<f32>,   // the same in metres
    @location(4) faces: vec3<f32>, // the normal before it was turned
    @location(5) @interpolate(flat) colour: vec4<f32>,
    @location(6) @interpolate(flat) extra: vec4<f32>,
    @location(7) @interpolate(flat) outdoors: f32,
}

@vertex
fn vertex(
    @location(0) at: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) row_x: vec4<f32>,
    @location(3) row_y: vec4<f32>,
    @location(4) row_z: vec4<f32>,
    @location(5) colour: vec4<f32>,
    @location(6) extra: vec4<f32>,
    @location(7) outdoors: f32,
) -> Surface {
    let x = vec3(row_x.x, row_y.x, row_z.x);
    let y = vec3(row_x.y, row_y.y, row_z.y);
    let z = vec3(row_x.z, row_y.z, row_z.z);
    let squares = max(vec3(dot(x, x), dot(y, y), dot(z, z)), vec3(1e-8));
    var out: Surface;
    out.relative = x * at.x + y * at.y + z * at.z + vec3(row_x.w, row_y.w, row_z.w);
    out.clip = frame.clip_from_relative * vec4(out.relative, 1.0);
    out.normal = x * normal.x / squares.x + y * normal.y / squares.y + z * normal.z / squares.z;
    out.unit = at;
    out.own = at * sqrt(squares);
    out.faces = normal;
    out.colour = colour;
    out.extra = extra;
    out.outdoors = outdoors;
    return out;
}

// Which way over a surface its boards are counted, and which way they run.
fn boards(own: vec3<f32>, faces: vec3<f32>) -> vec2<f32> {
    let a = abs(faces);
    if a.y > a.x && a.y > a.z {
        return own.xz;
    }
    return select(own.xy, own.zy, a.x > a.z);
}

// Lines thinner than a pixel fade to their average.
fn line(gap: f32, half_width: f32, pixel: f32) -> f32 {
    return (1.0 - smoothstep(half_width, half_width + pixel, gap)) * clamp(half_width / pixel, 0.0, 1.0);
}

fn planks(colour: vec3<f32>, at: vec2<f32>) -> vec3<f32> {
    let x = at.x / 0.21 + 100.0;
    let pixel = fwidth(x);
    let board = i32(floor(x));
    let tone = 0.82 + 0.36 * hash21(vec2(board, 3));
    let grain = noise(vec2(at.x * 55.0, at.y * 2.5 + hash21(vec2(board, 8)) * 40.0)).x - 0.5;
    let gap = 0.5 - abs(fract(x) - 0.5);
    return colour * tone * (1.0 + 0.32 * grain * (1.0 - smoothstep(0.1, 0.6, pixel))) * (1.0 - 0.6 * line(gap, 0.035, pixel));
}

// Grey cloth mended so often that it is mostly patches, each sewn on with big stitches.
fn patched(colour: vec3<f32>, own: vec3<f32>, unit: vec3<f32>) -> vec3<f32> {
    let around = atan2(unit.x, unit.z) * 0.32;
    let p = vec2(around + 0.03 * sin(own.y * 9.0), own.y) / 0.17 + vec2(7.3, 9.6);
    let cell = floor(p);
    let kind = hash21(vec2<i32>(cell));
    let q = abs(fract(p) - 0.5);
    let edge = max(q.x, q.y);
    let pixel = fwidth(p.x) + fwidth(p.y);
    if kind < 0.42 || pixel > 0.9 {
        return colour * (0.93 + 0.14 * noise(p * 6.0).x);
    }
    let on = smoothstep(0.42 + pixel * 0.5, 0.42 - pixel * 0.5, edge);
    let cloth = mix(vec3(0.33, 0.32, 0.31), vec3(0.10, 0.10, 0.115), step(0.72, kind));
    let run = select(p.y, p.x, q.y > q.x);
    let stitch = step(0.45, fract(run * 6.0)) * line(abs(edge - 0.35), 0.022, pixel);
    return mix(mix(colour, cloth, on), vec3(0.62, 0.58, 0.5), stitch);
}

fn wool(colour: vec3<f32>, unit: vec3<f32>, own: vec3<f32>) -> vec3<f32> {
    let p = (own.y + own.x * 0.6 + own.z * 0.3) * 62.0;
    let q = (own.x - own.y * 0.5 - own.z * 0.6) * 62.0;
    let over = step(0.0, sin(unit.x * 4.0 + unit.y * 3.0 + unit.z * 5.0));
    let thread = 0.5 + 0.5 * sin(select(p, q, over > 0.5));
    let shown = 1.0 - smoothstep(0.8, 2.5, fwidth(p));
    return colour * mix(0.85, 0.62 + 0.46 * thread, shown);
}

fn wicker(colour: vec3<f32>, unit: vec3<f32>, own: vec3<f32>) -> vec3<f32> {
    let p = vec2(atan2(unit.x, unit.z) * 5.1 + 40.0, own.y / 0.045 + 40.0);
    let row = i32(floor(p.y));
    let weave = 0.5 + 0.5 * sin(p.x * 3.1416 * 2.0 + select(0.0, 3.1416, (row & 1) == 0));
    let gap = abs(fract(p.y) - 0.5) * 2.0;
    return colour * (0.45 + 0.75 * weave) * (1.0 - 0.6 * smoothstep(0.6, 1.0, gap));
}

// Right and up over the front of a ball that looks along `extra.xy`, with what faces
// the way it looks in z.
fn looking(unit: vec3<f32>, look: vec2<f32>) -> vec3<f32> {
    let ahead = normalize(vec3(look, 1.0));
    let right = normalize(cross(vec3(0.0, 1.0, 0.0), ahead));
    let p = normalize(unit);
    return vec3(dot(p, right), dot(p, cross(ahead, right)), dot(p, ahead));
}

// The whole window of it: gold, with a slit that swells when it has seen someone.
fn cat_eye(in: Surface, view: vec3<f32>) -> vec3<f32> {
    let p = normalize(in.unit);
    let open = in.extra.w;
    // Lids of black fur, corners a little slanted, that follow the ball and not the look.
    let tilt = p.y - p.x * 0.10;
    let arch = 1.0 - 0.55 * p.x * p.x;
    let lid = min(0.60 * open * arch - tilt, tilt + 0.56 * open * arch);
    let hair = (hash21(vec2<i32>(i32(floor((p.x + p.y * 0.12) * 90.0)), 4)) - 0.5) * 0.05;
    let shown = smoothstep(0.0, 0.012, lid + hair);

    let q = looking(in.unit, in.extra.xy);
    let out = length(q.xy) / 0.80;
    let slit = 0.62 * in.extra.z * sqrt(max(1.0 - q.y * q.y / 0.46, 0.0)) * mix(0.42, 0.85, in.extra.z);
    let pixel = fwidth(q.x) + 0.004;
    let pupil = smoothstep(slit + pixel, slit - pixel, abs(q.x)) * step(0.0, q.z);
    let turn = atan2(q.y, q.x);
    let ray = noise(vec2(turn * 9.0 + 60.0, out * 2.2)).x * 0.6 + noise(vec2(turn * 27.0 + 90.0, out * 4.0)).x * 0.4;
    var iris = mix(vec3(1.0, 0.80, 0.16), vec3(0.98, 0.30, 0.02), smoothstep(0.25, 1.0, out + (ray - 0.5) * 0.35));
    iris = mix(iris, vec3(0.62, 0.85, 0.12), 0.45 * smoothstep(0.35, 0.05, abs(q.x) - slit));
    iris *= 0.75 + 0.55 * ray;
    iris *= 1.0 - 0.75 * smoothstep(0.90, 1.12, out);
    // Dark under the upper lid.
    iris *= 0.45 + 0.55 * smoothstep(0.0, 0.22, lid);
    var colour = mix(iris * 1.35, vec3(0.006, 0.003, 0.004), pupil);
    // The lamp and the window it looks through, caught in the wet of it.
    let shine = distance(p.xy, vec2(-0.27, 0.25));
    colour += vec3(1.5, 1.2, 0.8) * smoothstep(0.105, 0.085, shine);
    colour += vec3(0.5, 0.42, 0.3) * smoothstep(0.045, 0.035, distance(p.xy, vec2(0.20, -0.20)));
    let lash = vec3(0.028, 0.024, 0.030) * (0.7 + 14.0 * abs(hair)) * smoothstep(-0.55, 0.0, lid);
    return mix(lash, colour, shown);
}

fn child_eye(in: Surface) -> vec3<f32> {
    let q = looking(in.unit, in.extra.xy);
    let round = length(q.xy);
    let pixel = fwidth(round) + 0.01;
    let pupil = smoothstep(in.extra.z + pixel, in.extra.z - pixel, round) * step(0.0, q.z);
    let shine = smoothstep(0.16 + pixel, 0.16 - pixel, distance(q.xy, vec2(-0.16, 0.2) * (0.5 + in.extra.z)));
    return mix(mix(vec3(0.92, 0.9, 0.85), vec3(0.018, 0.012, 0.016), pupil), vec3(1.3), shine * pupil);
}

@fragment
fn fragment(in: Surface) -> @location(0) vec4<f32> {
    let distance = length(in.relative);
    let view = -in.relative / distance;
    let world = in.relative + frame.camera.xyz;
    let n = normalize(in.normal);
    let paint = i32(in.colour.w + 0.5);

    var colour = in.colour.xyz;
    // Worked out for all, as slopes may not be taken inside a branch.
    let board = planks(colour, boards(in.own, in.faces));
    let cloth = patched(colour, in.own, in.unit);
    let yarn = wool(colour, in.unit, in.own);
    let eye = child_eye(in);
    let watching = cat_eye(in, view);
    let bands = (in.unit.y * 0.5 + 0.5) * in.extra.w * 0.5;
    let band_edge = clamp((0.25 - abs(fract(bands) - 0.5)) / max(fwidth(bands), 0.001) + 0.5, 0.0, 1.0);
    if paint == GLOW {
        // Hottest where it faces us.
        let heart = clamp(dot(n, view), 0.0, 1.0);
        return finish(with_fog(in.colour.xyz * (0.55 + 0.75 * heart) * max(frame.lamp.w, 0.4), -view, distance));
    }
    if paint == CAT_EYE {
        return finish(watching);
    }
    switch paint {
        case PATCHED: { colour = cloth; }
        case STRIPES: { colour = mix(colour, in.extra.xyz, band_edge); }
        case PLANKS: { colour = board; }
        case WOOL: { colour = yarn; }
        case WICKER: { colour = wicker(colour, in.unit, in.own); }
        case EYE: { colour = eye; }
        case FUR: {
            let tuft = noise(vec2(in.own.x * 38.0 + in.own.z * 21.0, in.own.y * 9.0)).x;
            colour = colour * (0.5 + 1.1 * tuft);
        }
        default: {}
    }
    let edge = 1.0 - clamp(dot(n, view), 0.0, 1.0);

    if in.outdoors > 0.5 {
        let facing = dot(n, frame.moon.xyz);
        if paint == SNOW {
            let light = painted(clamp(facing * 0.95 + 0.25, 0.0, 1.0), 5.0);
            colour = mix(SNOW_SHADE, SNOW_LIT, light) + AURORA * 0.05 * max(n.y, 0.0) * dark();
            colour += spill(world, n) * 0.5;
        } else {
            let light = painted(clamp(facing * 0.8 + 0.3, 0.0, 1.0), 5.0);
            colour = colour * mix(vec3(0.20, 0.27, 0.46), vec3(1.25, 1.45, 1.8), light) + AURORA * 0.012 * max(n.y, 0.0) * dark();
            colour += in.colour.xyz * spill(world, n) * 1.6;
        }
        return finish(with_fog(colour, -view, distance));
    }

    // Lamplight: warm, in flat steps, weaker into the corners.
    let to_lamp = frame.lamp.xyz - world;
    let range = length(to_lamp);
    let facing = dot(n, to_lamp / range);
    let reach = 1.0 / (1.0 + 0.055 * range * range);
    let light = painted(clamp(facing * 0.55 + 0.45, 0.0, 1.0), 4.0) * reach * frame.lamp.w;
    var lit = colour * (vec3(2.35, 1.62, 0.92) * light + vec3(0.155, 0.115, 0.125) * (0.7 + 0.3 * n.y));
    // A dark edge, like a line drawn round it.
    if paint != FUR && paint != PLANKS && paint != EYE {
        lit *= 1.0 - 0.45 * smoothstep(0.62, 0.92, edge);
    }
    if paint == FUR {
        lit += vec3(0.30, 0.17, 0.08) * pow(edge, 3.0) * light;
    }
    // The stare: amber light on whoever the eye has settled on.
    let off = world - frame.stare.xyz;
    let near = exp(-dot(off.xz, off.xz) * 2.6 - max(abs(off.y) - 0.5, 0.0) * 1.5);
    lit += (colour * 0.9 + 0.03) * vec3(1.0, 0.62, 0.10) * frame.stare.w * near * (0.5 + 0.5 * clamp(dot(n, frame.out.xyz) + 0.3, 0.0, 1.0));
    return finish(with_fog(lit, -view, distance));
}
