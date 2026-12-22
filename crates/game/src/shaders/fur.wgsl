// The cat is drawn once per shell, each a little further out along its fur.
// A hair is solid near the skin and thins to nothing at its tip, and hairs draw
// together into tufts, so the coat ends in ragged points.

struct Skin {
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) groom: vec3<f32>, // the way the fur lies
    @location(3) coat: vec2<f32>,  // fur length, kind
    @location(4) bones: vec4<u32>,
    @location(5) weights: vec4<f32>,
}

struct Strand {
    @builtin(position) clip: vec4<f32>,
    @location(0) root: vec3<f32>, // on the skin of the cat at rest
    @location(1) skin: vec3<f32>,
    @location(2) normal: vec3<f32>,
    @location(3) relative: vec3<f32>,
    @location(4) along: vec3<f32>, // the way the hair points here
    @location(5) shell: f32,
    @location(6) coat: vec2<f32>,
}

// Kinds of skin, as in cat_mesh.rs. Between 0 and 2 they blend.
const TOOTH = 3.0;
const WHISKER = 4.0;
const EYE = 5.0;
const CLAW = 6.0;

const HAIR = 0.043; // metres between hairs
const TUFT = 0.36;  // and between tufts
const EYE_AT = vec3(0.35, 5.33, -4.74);
const EYE_SIZE = 0.27;
const EYE_LIGHT = vec3(1.0, 0.62, 0.05);

struct Posed {
    position: vec3<f32>,
    normal: vec3<f32>,
    groom: vec3<f32>,
}

// Where the bones carry a piece of skin, in metres from the cat, axes of the world.
fn posed(in: Skin) -> Posed {
    var x = vec4(0.0);
    var y = vec4(0.0);
    var z = vec4(0.0);
    for (var i = 0; i < 4; i++) {
        let bone = in.bones[i] * 3u;
        x += frame.bones[bone] * in.weights[i];
        y += frame.bones[bone + 1u] * in.weights[i];
        z += frame.bones[bone + 2u] * in.weights[i];
    }
    let turn = transpose(mat3x3(x.xyz, y.xyz, z.xyz));
    let p = vec4(in.position, 1.0);
    return Posed(vec3(dot(x, p), dot(y, p), dot(z, p)), normalize(turn * in.normal), normalize(turn * in.groom));
}

struct Hair {
    at: vec3<f32>,
    along: vec3<f32>,
}

// From the skin to a point some way along a hair one metre long.
fn hair(p: vec3<f32>, normal: vec3<f32>, groom: vec3<f32>, t: f32) -> Hair {
    let time = frame.camera.w;
    let wind = frame.motion.x;
    let puff = frame.mood.x;
    // Hair lies along the body, stands up in a fright, and streams back at speed.
    let ripple = sin(time * (1.6 + wind * 24.0) + dot(p, vec3(2.7, 1.9, 2.3)));
    let stands = mix(mix(0.62, 0.34, wind), 1.25, puff);
    let lies = mix(0.95, 0.12, puff);
    var lean = groom * lies + (frame.cat_back.xyz * 0.8 + vec3(0.0, 0.12 * ripple, 0.0)) * wind;
    lean += frame.cat_right.xyz * (frame.motion.y * 0.25 + ripple * mix(0.05, 0.09, wind));
    lean -= normal * min(dot(lean, normal), 0.0); // never back into the skin
    let out = normal * stands;
    return Hair(out * t + lean * t * t * 0.8, normalize(out + lean * 1.6 * t));
}

fn length_of(fur: f32) -> f32 {
    return fur * (1.0 + 0.55 * frame.mood.x);
}

@vertex
fn vertex(@builtin(instance_index) instance: u32, in: Skin) -> Strand {
    var out: Strand;
    let hard = in.coat.y > 2.5;
    if hard && instance > 0u {
        return out; // no area; teeth and claws need drawing only once
    }
    // Outermost first, so that near hairs hide far ones from the GPU early.
    let shell = select(1.0 - f32(instance) / max(frame.cat.w - 1.0, 1.0), 0.0, hard);
    let skin = posed(in);
    let strand = hair(in.position, skin.normal, skin.groom, shell);

    out.root = in.position;
    out.skin = in.normal;
    out.normal = skin.normal;
    out.along = select(strand.along, skin.groom, hard);
    out.relative = frame.cat.xyz - frame.camera.xyz + skin.position + strand.at * length_of(in.coat.x);
    out.clip = frame.clip_from_relative * vec4(out.relative, 1.0);
    out.shell = shell;
    out.coat = in.coat;
    return out;
}

// Shells seen edge on are stripes with gaps between. There, real tufts stand up
// from the skin: a few hairs to each vertex, each a bent blade, drawn to one point.
const BENDS = 3u;

@vertex
fn strand(@builtin(vertex_index) index: u32, @builtin(instance_index) instance: u32, in: Skin) -> Strand {
    var out: Strand;
    let fur = in.coat.x;
    if fur < 0.03 || in.coat.y > 0.3 {
        return out;
    }
    let skin = posed(in);
    let from_eye = frame.cat.xyz - frame.camera.xyz + skin.position;
    let facing = abs(dot(skin.normal, normalize(from_eye)));
    let grown = 1.0 - smoothstep(0.34, 0.66, facing);
    if grown <= 0.0 {
        return out;
    }

    let blade = index / (BENDS * 6u);
    let tuft = hash33(vec3(i32(instance), 3, 7));
    let random = hash33(vec3(i32(instance), i32(blade), 31));
    var spread = (random - 0.5) * min(fur * 0.8, 0.30); // short fur is on small parts
    spread -= skin.normal * dot(spread, skin.normal);
    let corner = index % 6u;
    let bend = (index / 6u) % BENDS + select(0u, 1u, corner == 1u || corner == 2u || corner == 4u);
    let side = select(-1.0, 1.0, corner == 2u || corner == 4u || corner == 5u);
    let t = f32(bend) / f32(BENDS);

    let size = length_of(fur) * grown * (0.72 + 0.55 * tuft.x * tuft.x + 0.18 * random.x);
    let normal = normalize(skin.normal + (tuft - 0.5) * 0.55);
    let strand = hair(in.position, normal, skin.groom, t);
    let relative = from_eye + spread * (1.0 - 0.8 * t) + strand.at * size;
    let across = normalize(cross(strand.along, relative));
    // Never much thinner than a pixel, or it would sparkle.
    let width = max(min(0.024, fur * 0.09), length(relative) * 0.0009) * (1.0 - t);

    out.root = in.position;
    out.skin = in.normal;
    out.normal = skin.normal;
    out.along = strand.along;
    out.relative = relative + across * side * width;
    out.clip = frame.clip_from_relative * vec4(out.relative, 1.0);
    out.shell = t;
    out.coat = vec2(fur, random.x);
    return out;
}

// Light from the eyes on whatever is close to them.
fn eye_glow(root: vec3<f32>) -> vec3<f32> {
    let gap = distance(vec3(abs(root.x), root.yz), EYE_AT + vec3(0.0, -0.02, -0.12));
    return EYE_LIGHT * (0.05 + 0.10 * frame.mood.y) * exp(-gap * gap * 14.0);
}

// Colour of a hair some way along its length: black, but for what the night lends it.
fn shade(in: Strand, view: vec3<f32>, random: vec3<f32>, tuft: vec3<f32>, pale: f32) -> vec3<f32> {
    let n = normalize(in.normal);
    let along = normalize(in.along);
    let facing = clamp(abs(dot(n, view)), 0.0, 1.0);
    let moon = clamp(dot(n, frame.moon.xyz) * 0.65 + 0.35, 0.0, 1.0);
    let depth = in.shell * in.shell; // dark at the roots
    var colour = vec3(0.0035, 0.0045, 0.009) + vec3(0.013, 0.017, 0.030) * depth * (0.4 + random.x);
    // A sheen across each hair, broken up tuft by tuft.
    let halfway = normalize(view + frame.moon.xyz);
    let bias = dot(along, halfway) + (tuft.z - 0.5) * 0.5;
    let sheen = pow(max(1.0 - bias * bias, 0.0), 14.0) * moon;
    colour += MOONLIGHT * 0.12 * painted(sheen, 3.0) * depth;
    // A few pale hairs, like strokes of a dry brush.
    let stroke = step(0.86, random.y) * smoothstep(0.25, 0.7, in.shell);
    colour += vec3(0.10, 0.125, 0.18) * pale * stroke * (0.25 + 0.75 * moon);
    // Snow and aurora always edge the cat with cold light.
    let rim = pow(1.0 - facing, 3.0) * (0.08 + 0.92 * depth);
    let above = 0.5 + 0.5 * n.y;
    colour += (mix(vec3(0.20, 0.33, 0.58), vec3(0.12, 0.46, 0.38), above) * 0.24 + MOONLIGHT * 0.45 * moon * moon) * rim;
    // Bounce from the snow below.
    colour += vec3(0.016, 0.030, 0.062) * (1.0 - above) * (0.3 + depth);
    colour += eye_glow(in.root) * (0.3 + depth);
    // Lamplight from the window it looks in at.
    colour += spill(in.relative + frame.camera.xyz, n) * (0.012 + 0.10 * depth * (0.4 + random.x) + 0.35 * rim);
    return colour;
}

// The skin laid flat by whichever way it mostly faces.
fn flat(root: vec3<f32>, skin: vec3<f32>) -> vec3<f32> {
    let a = abs(skin);
    if a.x >= a.y && a.x >= a.z {
        return vec3(root.yz, 1.0);
    }
    if a.y >= a.z {
        return vec3(root.xz, 2.0);
    }
    return vec3(root.xy, 3.0);
}

struct Spot {
    centre: vec2<f32>,
    gap: f32,
    random: vec3<f32>,
}

// The nearest of a scatter of points one unit apart.
fn nearest(p: vec2<f32>, seed: i32) -> Spot {
    var best = Spot(vec2(0.0), 9.0, vec3(0.0));
    let corner = floor(p - 0.5);
    for (var i = 0; i < 4; i++) {
        let cell = corner + vec2(f32(i & 1), f32(i >> 1));
        let random = hash33(vec3(vec2<i32>(cell), seed));
        let centre = cell + 0.5 + (random.xy - 0.5) * 0.8;
        let gap = distance(p, centre);
        if gap < best.gap {
            best = Spot(centre, gap, random);
        }
    }
    best.random = fract(best.random * vec3(7.13, 11.7, 5.31) + best.random.yzx);
    return best;
}

@fragment
fn strand_fragment(in: Strand) -> @location(0) vec4<f32> {
    let distance = length(in.relative);
    let view = -in.relative / distance;
    let random = fract(in.coat.y * vec3(1.0, 7.7, 13.1));
    let colour = shade(in, view, random, random.zxy, 1.0);
    return vec4(finish(with_fog(colour, -view, distance)).xyz, 1.0);
}

// A narrow slanted eye that burns, with the pupil a slit down the middle.
fn eye(root: vec3<f32>, pixel: f32, lid: vec3<f32>) -> vec3<f32> {
    let wide = frame.mood.y;
    let open = 1.0 - frame.mood.w;
    var p = vec2(abs(root.x) - EYE_AT.x, root.y - EYE_AT.y) / EYE_SIZE;
    // Outer corner up. The ball faces a little outwards, so its middle does too.
    p -= vec2(0.10, 0.02);
    p = vec2(p.x * 0.90 + p.y * 0.44, p.y * 0.90 - p.x * 0.44);
    let reach = max(1.0 - p.x * p.x / 0.80, 0.0);
    let upper = reach * mix(0.40, 0.62, wide);
    let lower = -pow(reach, 0.7) * mix(0.42, 0.56, wide);
    let edge = min(upper * open - p.y, p.y - lower * open);
    let soft = max(pixel / EYE_SIZE, 0.01);
    let shown = smoothstep(0.0, soft * 1.5, edge) * step(0.05, reach);

    let slit = mix(0.055, 0.15, wide * wide) * sqrt(max(1.0 - p.y * p.y / 0.36, 0.0));
    let pupil = smoothstep(slit + soft, slit - soft, abs(p.x));
    let out = clamp(length(p) / 0.8, 0.0, 1.0);
    let ray = hash21(vec2(i32(floor(atan2(p.y, p.x) * 11.0)), 5));
    var iris = mix(vec3(1.0, 0.86, 0.22), vec3(1.0, 0.30, 0.02), smoothstep(0.15, 0.95, out));
    iris *= (1.75 + 0.7 * wide) * (0.85 + 0.25 * ray) * (0.55 + 0.45 * smoothstep(0.0, 0.16, edge));
    iris = mix(iris, vec3(0.010, 0.004, 0.0), pupil);
    // The moon, caught once in each eye.
    iris += vec3(0.9) * smoothstep(0.10, 0.05, distance(p, vec2(-0.20, 0.17)));
    let rimmed = lid * smoothstep(0.0, -0.16, edge); // dark along the lashes
    return mix(rimmed, iris, shown);
}

fn hard_part(in: Strand, view: vec3<f32>, pixel: f32) -> vec3<f32> {
    let kind = in.coat.y;
    let n = normalize(in.normal);
    let moon = clamp(dot(n, frame.moon.xyz) * 0.5 + 0.5, 0.0, 1.0);
    let shine = pow(max(dot(n, normalize(view + frame.moon.xyz)), 0.0), 40.0);
    if kind < TOOTH + 0.5 {
        let shaded = painted(moon * 0.75 + 0.25 * clamp(dot(n, view), 0.0, 1.0), 4.0);
        return mix(vec3(0.16, 0.13, 0.10), vec3(0.74, 0.72, 0.62), shaded) + shine * 0.5;
    }
    if kind < WHISKER + 0.5 {
        return vec3(0.30, 0.35, 0.44) * (0.5 + 0.6 * moon);
    }
    if kind < EYE + 0.5 {
        let fine = hash33(vec3<i32>(floor(in.root * 70.0)));
        return eye(in.root, pixel, shade(in, view, fine, fine, 0.0) * (0.7 + 0.6 * fine.x));
    }
    if kind < CLAW + 0.5 {
        return vec3(0.075, 0.075, 0.085) * (0.4 + moon) + MOONLIGHT * shine * 0.6;
    }
    // The nose, damp.
    return vec3(0.030, 0.018, 0.022) * (0.4 + moon) + MOONLIGHT * (shine * 0.4 + 0.04 * pow(1.0 - abs(dot(n, view)), 2.0));
}

@fragment
fn fragment(in: Strand) -> @location(0) vec4<f32> {
    let distance = length(in.relative);
    let view = -in.relative / distance;
    let facing = clamp(dot(normalize(in.normal), view), 0.0, 1.0);
    let blur = fwidth(in.root);
    let pixel = max(blur.x, max(blur.y, blur.z)) / HAIR;
    if in.coat.y > 2.5 {
        return vec4(finish(with_fog(hard_part(in, view, pixel * HAIR), -view, distance)).xyz, 1.0);
    }

    // Towards the outline the blades take over.
    let shown = mix(1.0, smoothstep(0.04, 0.42, facing), smoothstep(0.1, 0.5, in.shell));
    if shown < 0.08 {
        discard;
    }

    let lie = flat(in.root, normalize(in.skin));
    let seed = i32(lie.z) * 97;
    // Short fur has small tufts.
    let scale = select(TUFT, TUFT * 0.45, in.coat.x < 0.2);
    let tuft = nearest(lie.xy / scale, seed);
    // Hairs lean in to the middle of their tuft, more so towards the tips.
    let pull = 1.0 / (1.0 - 0.60 * in.shell * in.shell);
    let at = (tuft.centre + (lie.xy / scale - tuft.centre) * pull) * scale;

    // The outside of a tuft is shorter than its middle, which makes the points.
    let edge = min(tuft.gap * pull, 1.2);
    let longest = (0.62 + 0.38 * tuft.random.x) * (1.0 - 0.42 * edge * edge);
    // Each pixel sits a little above or below its shell, which hides the steps.
    let dither = hash21(vec2<i32>(in.clip.xy)) - 0.5;
    let reach = (in.shell + dither / frame.cat.w) / longest;
    let bare = in.shell <= 0.001 || in.coat.x <= 0.012;
    if reach > 1.0 && !bare {
        discard; // above every hair here, so there is none to look for
    }
    let one = nearest(at / HAIR, seed + 31);
    let height = reach / (0.80 + 0.20 * one.random.z);

    var cover = 1.0;
    if !bare {
        let width = 0.60 * sqrt(max(1.0 - height, 0.0));
        let soft = clamp(pixel, 0.06, 0.5);
        cover = smoothstep(width + soft, width - soft, one.gap) * step(height, 1.0);
        // Hairs smaller than a pixel become an even veil.
        cover = mix(cover, clamp(width * width * 2.4, 0.0, 1.0), smoothstep(0.6, 1.8, pixel));
        cover *= shown;
    }
    if cover < 0.08 {
        discard;
    }

    var colour = shade(in, view, one.random, tuft.random, 0.35);
    if in.coat.y > 0.0 {
        let n = normalize(in.normal);
        let light = 0.45 + 0.55 * clamp(dot(n, frame.moon.xyz) * 0.5 + 0.5, 0.0, 1.0);
        let ear = vec3(0.16, 0.030, 0.026) * light;
        let mouth = vec3(0.34, 0.018, 0.016) * light;
        colour = mix(colour, ear, clamp(in.coat.y, 0.0, 1.0) * (1.0 - 0.6 * in.shell));
        colour = mix(colour, mouth, clamp(in.coat.y - 1.0, 0.0, 1.0));
    }
    return vec4(finish(with_fog(colour, -view, distance)).xyz, cover);
}
