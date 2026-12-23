@group(0) @binding(1) var heights: texture_2d<u32>;
@group(0) @binding(2) var slopes: texture_2d<f32>;
@group(0) @binding(3) var smooth_clamp: sampler;
@group(0) @binding(4) var fine_prints: texture_2d<f32>;
@group(0) @binding(5) var coarse_prints: texture_2d<f32>;
// How near the middle of a trodden path, and where each village's layer lies.
@group(0) @binding(6) var paths: texture_2d_array<f32>;
@group(0) @binding(7) var<uniform> villages: array<vec4<f32>, 8>; // middle, side
// Snow shovelled away round the lit houses.
@group(0) @binding(8) var<uniform> dug: array<vec4<f32>, 12>; // middle, level, 1 if used

const SIDE = 193u;
const REACH = 96.0;

struct Point {
    @builtin(position) clip: vec4<f32>,
    @location(0) relative: vec3<f32>,
    @location(1) ground: vec2<f32>,
    @location(2) base: f32,
}

fn curve(t: f32) -> vec4<f32> {
    let t2 = t * t;
    let t3 = t2 * t;
    return vec4(
        -0.5 * t + t2 - 0.5 * t3,
        1.0 - 2.5 * t2 + 1.5 * t3,
        0.5 * t + 2.0 * t2 - 1.5 * t3,
        -0.5 * t2 + 0.5 * t3,
    );
}

// Must match Terrain::base_height in the world crate.
fn base_height(p: vec2<f32>) -> f32 {
    let uv = p / frame.map.z + frame.map.xy * 0.5;
    let cell = floor(uv);
    let wx = curve(uv.x - cell.x);
    let wz = curve(uv.y - cell.y);
    let top = vec2<i32>(frame.map.xy) - 1;
    var sum = 0.0;
    for (var j = 0; j < 4; j++) {
        var row = 0.0;
        for (var i = 0; i < 4; i++) {
            let at = clamp(vec2<i32>(cell) + vec2(i, j) - 1, vec2(0), top);
            row += wx[i] * f32(textureLoad(heights, at, 0).x);
        }
        sum += wz[j] * row;
    }
    return max(sum * frame.map.w, 0.0);
}

// Height in x, slope in y and z. Must match drift in the world crate.
fn drift(p: vec2<f32>) -> vec3<f32> {
    let along = p.x * 0.8 + p.y * 0.6;
    let across = p.y * 0.8 - p.x * 0.6;
    let a = noise(vec2(along / 34.0, across / 13.0));
    let b = noise(vec2(along / 9.0, across / 4.0));
    let height = (a.x - 0.5) * 1.5 + (b.x - 0.5) * 0.35;
    let s = a.yz * 1.5 / vec2(34.0, 13.0) + b.yz * 0.35 / vec2(9.0, 4.0);
    return vec3(height, s.x * 0.8 - s.y * 0.6, s.x * 0.6 + s.y * 0.8);
}

fn drift_amount(base: f32) -> f32 {
    return smoothstep(0.5, 4.0, base);
}

// Snow in x, its slope in y and z, once dug out. Must match dig in the world crate.
fn dig(p: vec2<f32>, snow: vec3<f32>) -> vec3<f32> {
    var out = snow;
    for (var i = 0; i < 12; i++) {
        let hole = dug[i];
        let off = p - hole.xy;
        let away = length(off);
        let over = out.x - hole.z;
        if hole.w > 0.0 && away < 20.0 && over > 0.0 {
            let t = clamp((away - 10.0) / 10.0, 0.0, 1.0);
            let left = t * t * (3.0 - 2.0 * t);
            let edge = off / max(away, 0.001) * 0.6 * t * (1.0 - t);
            out = vec3(hole.z + over * left, out.yz * left + over * edge);
        }
    }
    return out;
}

fn in_print_map(map: vec4<f32>, p: vec2<f32>) -> vec3<f32> {
    let offset = (p - map.xy) / map.z;
    let edge = max(abs(offset.x), abs(offset.y));
    return vec3(offset + 0.5, 1.0 - smoothstep(0.40, 0.49, edge));
}

// How far prints move the snow here, in metres. Craters alone are in the coarse map.
fn print_height(p: vec2<f32>) -> f32 {
    let near = in_print_map(frame.fine, p);
    let far = in_print_map(frame.coarse, p);
    var height = 0.0;
    if near.z > 0.0 {
        let s = textureSampleLevel(fine_prints, smooth_clamp, near.xy, 0.0).xy;
        height += near.z * (s.y - s.x);
    }
    if near.z < 1.0 && far.z > 0.0 {
        let s = textureSampleLevel(coarse_prints, smooth_clamp, far.xy, 0.0).xy;
        height += (1.0 - near.z) * far.z * (s.y - s.x);
    }
    return height;
}

@vertex
fn vertex(@builtin(vertex_index) index: u32, @builtin(instance_index) level_index: u32) -> Point {
    let level = frame.levels[level_index];
    let grid = vec2(f32(index % SIDE), f32(index / SIDE)) - REACH;

    // Near the rim, odd vertices slide on to even ones: the next level's own grid.
    let away = abs(level.xy + grid * level.z - frame.focus.xy) / level.z;
    let slide = clamp((max(away.x, away.y) - (REACH - 22.0)) / 20.0, 0.0, 1.0);
    let odd = grid - 2.0 * floor(grid * 0.5);
    let ground = level.xy + (grid - odd * slide) * level.z;

    let base = base_height(ground);
    var height = dig(ground, vec3(base + drift(ground).x * drift_amount(base), 0.0, 0.0)).x;
    if frame.motion.w > 0.0 {
        height += print_height(ground);
    }

    var out: Point;
    out.relative = vec3(ground.x, height, ground.y) - frame.camera.xyz;
    out.clip = frame.clip_from_relative * vec4(out.relative, 1.0);
    out.ground = ground;
    out.base = base;
    return out;
}

// Snaefellsjokull's summit, and the lava fields: centre x, z and radius.
const SUMMIT = vec2(-8880.0, 4580.0);
const LAVA = array<vec3<f32>, 4>(
    vec3(8800.0, 3500.0, 2600.0),     // Budahraun
    vec3(29600.0, -11000.0, 3000.0),  // Berserkjahraun
    vec3(-14300.0, 100.0, 6000.0),    // the western point, under the glacier
    vec3(-2600.0, 9300.0, 2200.0),    // Hellnar and Arnarstapi
);

fn lava_field(p: vec2<f32>) -> f32 {
    var inside = 0.0;
    var fields = LAVA;
    // Ragged edges.
    let at = p + (vec2(noise(p / 420.0).x, noise(p / 420.0 + 37.0).x) - 0.5) * 900.0;
    for (var i = 0; i < 4; i++) {
        inside = max(inside, 1.0 - smoothstep(0.75, 1.0, distance(at, fields[i].xy) / fields[i].z));
    }
    return inside;
}

// How much of the ground near a point in the water is land: where the surf breaks.
fn land_near(p: vec2<f32>) -> f32 {
    let top = vec2<i32>(frame.map.xy) - 1;
    var land = 0.0;
    for (var i = 0; i < 6; i++) {
        let turn = f32(i) * 1.0472;
        let away = vec2(cos(turn), sin(turn));
        for (var j = 1; j <= 3; j++) {
            let uv = (p + away * f32(j * j + j) * 13.0) / frame.map.z + frame.map.xy * 0.5;
            let cell = vec2<i32>(floor(uv));
            let f = fract(uv);
            let a = min(f32(textureLoad(heights, clamp(cell, vec2(0), top), 0).x), 1.0);
            let b = min(f32(textureLoad(heights, clamp(cell + vec2(1, 0), vec2(0), top), 0).x), 1.0);
            let c = min(f32(textureLoad(heights, clamp(cell + vec2(0, 1), vec2(0), top), 0).x), 1.0);
            let d = min(f32(textureLoad(heights, clamp(cell + vec2(1, 1), vec2(0), top), 0).x), 1.0);
            land += mix(mix(a, b, f.x), mix(c, d, f.x), f.y) * (0.0833 - 0.0278 * f32(j - 1));
        }
    }
    return clamp(land, 0.0, 1.0);
}

fn distance_to(p: vec2<f32>) -> f32 {
    return distance(p, SUMMIT);
}

// 1 while something `length` metres across is bigger than a pixel, 0 once it is not.
fn resolved(pixel_width: f32, length: f32) -> f32 {
    return 1.0 - smoothstep(0.25, 0.6, pixel_width / length);
}

// How much of the moon the cat hides from a point on the snow.
fn cat_shadow(p: vec3<f32>) -> f32 {
    let from_cat = p - frame.cat.xyz;
    if dot(from_cat, from_cat) > 1600.0 {
        return 1.0;
    }
    var light = 1.0;
    // The nearest each bar comes to the way to the moon.
    for (var i = 0; i < 28; i += 2) {
        let from_a = frame.solid[i].xyz - from_cat;
        let bar = frame.solid[i + 1].xyz - frame.solid[i].xyz;
        let slant = dot(bar, frame.moon.xyz);
        let long = dot(bar, bar);
        let t = clamp(
            (slant * dot(from_a, frame.moon.xyz) - dot(bar, from_a)) / max(long - slant * slant, 0.0001), 0.0, 1.0);
        let nearest = from_a + bar * t;
        let ahead = dot(nearest, frame.moon.xyz);
        let miss = length(nearest - frame.moon.xyz * max(ahead, 0.0));
        let radius = mix(frame.solid[i].w, frame.solid[i + 1].w, t);
        // Edges soften with distance.
        let soft = 0.10 + 0.035 * max(ahead, 0.0);
        light = min(light, smoothstep(radius - soft, radius + soft, miss));
    }
    return light;
}

@fragment
fn fragment(in: Point) -> @location(0) vec4<f32> {
    let map_uv = (in.ground / frame.map.z + 0.5) / frame.map.xy + 0.5;
    let base_slope = textureSample(slopes, smooth_clamp, map_uv).xy;
    let distance = length(in.relative);
    let view = in.relative / distance;
    let world = in.relative + frame.camera.xyz;
    // Lava beds, one flow on another, dipping a little and no two as thick.
    let dip = in.base + dot(in.ground, vec2(0.03, 0.01)) + 17.0 * noise(in.ground / 240.0).x
        + 7.0 * noise(in.ground / 53.0).x;
    let bed = (dip + 14.0 * noise(vec2(dip / 71.0, 0.5)).x) / 27.0;
    let bed_width = fwidth(bed);
    let pixel_width = length(fwidth(in.ground));

    if in.base < 0.1 {
        // Dark water, wrinkled close by.
        let near = exp(-distance * 0.004);
        var ripple = noise(in.ground * 0.35 + frame.camera.w * vec2(0.3, 0.2)).yz * 0.10 * near;
        // A long swell rolling in from the north-west.
        let roll = exp(-distance / 1800.0);
        let first = dot(in.ground, vec2(0.45, 0.89)) / 7.0 - frame.camera.w * 0.9;
        let second = dot(in.ground, vec2(0.80, 0.60)) / 3.1 - frame.camera.w * 1.4;
        ripple += (vec2(0.45, 0.89) * cos(first + noise(in.ground / 23.0).x * 4.0) * 0.07
            + vec2(0.80, 0.60) * cos(second + noise(in.ground / 9.0).x * 4.0) * 0.04) * roll * (0.3 + 1.4 * noise(in.ground / 90.0).x);
        let n = normalize(vec3(-ripple.x, 1.0, -ripple.y));
        let bounced = reflect(view, n);
        let fresnel = 0.03 + 0.6 * pow(1.0 - max(-dot(view, n), 0.0), 5.0);
        var water = vec3(0.004, 0.012, 0.026) + sky_base(vec3(bounced.x, abs(bounced.y), bounced.z)) * fresnel;
        water += MOONLIGHT * 0.5 * pow(max(dot(bounced, frame.moon.xyz), 0.0), 90.0);
        if distance < 6000.0 {
            let land = land_near(in.ground);
            if land > 0.01 {
                // Broken white water, in bands that run in to the rocks.
                let torn = noise(in.ground / 6.0 + frame.camera.w * vec2(0.25, 0.1)).x * 0.65
                    + noise(in.ground / 1.7 - frame.camera.w * vec2(0.3, 0.4)).x * 0.35;
                let wave = 0.5 + 0.5 * sin(land * 17.0 - frame.camera.w * 1.3 + torn * 3.0);
                let foam = smoothstep(0.02, 0.35, land) * smoothstep(0.42, 0.72, torn * 0.6 + wave * 0.25 + land * 0.35);
                // Far off, only a steady pale edge.
                let edge = mix(foam, smoothstep(0.03, 0.3, land) * 0.6, smoothstep(350.0, 900.0, distance));
                water = mix(water, vec3(0.30, 0.38, 0.50), edge * (1.0 - smoothstep(3500.0, 6000.0, distance)));
            }
        }
        return finish(with_fog(water, view, distance));
    }

    var slope = base_slope;
    let detail = exp(-distance / 700.0);
    let amount = drift_amount(in.base);
    if detail > 0.01 {
        let drifted = drift(in.ground);
        slope += drifted.yz * amount * detail;
        slope = dig(in.ground, vec3(in.base + drifted.x * amount, slope)).yz;
    }

    // Lava and cliff show where snow cannot lie.
    let steep = length(base_slope);
    let patch_noise = noise(in.ground / 47.0).x * 0.6 + noise(in.ground / 11.0).x * 0.4;
    let ice = smoothstep(650.0, 850.0, in.base) * (1.0 - smoothstep(3600.0, 5200.0, distance_to(in.ground)));

    // Steep faces are stacked beds: dark risers, snow lying on the ledges between.
    var rock = smoothstep(0.50, 0.78, steep + (patch_noise - 0.5) * 0.35);
    let thick = noise(vec2(floor(bed) * 7.3, in.ground.x / 900.0)).x;
    let ledge_from = 0.66 + 0.20 * thick;
    var ledge = smoothstep(ledge_from, ledge_from + 0.10, fract(bed)) * (1.0 - smoothstep(0.90, 1.0, fract(bed)));
    // No ledge holds its snow all the way along.
    let held = smoothstep(0.36, 0.72, noise(in.ground / 25.0 + floor(bed) * 5.7).x);
    // Flutes cut down across them.
    ledge *= 1.0 - 0.7 * smoothstep(0.55, 0.72, noise(in.ground / 9.0).x) * resolved(pixel_width, 9.0);
    // Far off the beds are too fine to draw, so settle to their average.
    let fine_enough = 1.0 - smoothstep(0.25, 0.7, bed_width);
    rock *= 1.0 - 0.85 * mix(0.12, ledge * held, fine_enough) * smoothstep(0.55, 0.85, steep)
        * (1.0 - smoothstep(1.3, 2.0, steep));
    // Gullies full of snow run down the faces.
    let gully = noise(in.ground / 31.0).x;
    rock *= 1.0 - 0.8 * smoothstep(0.62, 0.80, gully) * (1.0 - smoothstep(1.0, 1.6, steep));
    // Scree and boulders below them.
    let scree = smoothstep(0.34, 0.52, steep) * (1.0 - smoothstep(0.55, 0.75, steep));
    let boulders = smoothstep(0.62, 0.78, noise(in.ground / 5.0).x * 0.5 + gully * 0.5);
    rock = max(rock, scree * mix(0.1, boulders, resolved(pixel_width, 5.0)) * 0.7);

    // The ice cap is smooth and white, but for the knobs on top.
    rock *= 1.0 - ice * (1.0 - smoothstep(0.95, 1.25, steep));

    // Lava: a jumble of broken humps, black where they have split, mossy under the snow.
    var lava = 0.0;
    var broken = vec3(0.0);
    var crack = 0.0;
    if in.base > 1.0 && in.base < 450.0 {
        lava = lava_field(in.ground) * (1.0 - smoothstep(300.0, 450.0, in.base));
    }
    if lava > 0.01 {
        broken = noise(in.ground / 8.0);
        let small = noise(in.ground / 2.6).x;
        crack = smoothstep(0.66, 0.92, 1.0 - abs(broken.x * 2.0 - 1.0) * 0.8 - small * 0.3);
        let mound = noise(in.ground / 29.0).x;
        let heap = smoothstep(0.55, 0.75, mound * 0.6 + small * 0.4);
        // Only the humps have split.
        crack *= smoothstep(0.45, 0.65, mound);
        rock = max(rock, lava * mix(0.15, max(crack * 0.6, heap * 0.75), resolved(pixel_width, 8.0)));
    }
    let shore = 1.0 - smoothstep(0.6, 2.2, in.base + patch_noise);
    rock = max(rock, shore);

    // Paths trodden from door to door and down to the water. `ground.rs` made
    // the map: 1 on the middle of one, 0 from 2.4 m away.
    var trod = 0.0;
    if distance < 2500.0 {
        var near = 0.0;
        for (var i = 0; i < 8; i++) {
            let village = villages[i];
            let uv = (in.ground - village.xy) / max(village.z, 1.0) + 0.5;
            if village.z > 0.0 && all(uv > vec2(0.0)) && all(uv < vec2(1.0)) {
                near = textureSampleLevel(paths, smooth_clamp, uv, i, 0.0).x;
            }
        }
        if near > 0.0 {
            // No edge of one is straight.
            let away = (1.0 - near) * 2.4 + (noise(in.ground / 1.7).x - 0.5) * 0.7;
            trod = (1.0 - smoothstep(0.5, 1.15, away)) * (1.0 - smoothstep(1200.0, 2500.0, distance));
        }
    }

    // Low flat ground is wind-scoured: dead grass pokes through on the frost hummocks.
    let open = (1.0 - smoothstep(0.18, 0.32, steep)) * (1.0 - smoothstep(140.0, 300.0, in.base))
        * smoothstep(1.5, 4.0, in.base) * (1.0 - lava);
    var straw = 0.0;
    if open > 0.01 {
        let scour = smoothstep(0.60, 0.74, noise(in.ground / 57.0).x * 0.65 + noise(in.ground / 13.0).x * 0.35);
        let along = vec2(dot(in.ground, vec2(0.8, 0.6)) / 4.0, dot(in.ground, vec2(-0.6, 0.8)) / 0.7);
        let tuft = smoothstep(0.50, 0.72, noise(along).x * 0.7 + noise(in.ground / 0.31).x * 0.3);
        // Around the cat the snow stays clean, so that it reads.
        let clear = smoothstep(4.0, 14.0, length(in.ground - frame.cat.xz));
        straw = open * scour * mix(0.15, tuft, resolved(pixel_width, 0.7)) * clear * (1.0 - trod);
        // Hummocks, and crust carved along the wind.
        let close = exp(-distance / 90.0);
        if close > 0.01 {
            slope += noise(in.ground / 1.3).yz * 0.13 * open * scour * close;
        }
    }
    // Sastrugi: the crust is carved along the wind at every height.
    let crust = exp(-distance / 220.0) * (1.0 - rock) * smoothstep(1.5, 4.0, in.base);
    if crust > 0.01 {
        let carved = vec2(dot(in.ground, vec2(0.8, 0.6)) / 6.0, dot(in.ground, vec2(-0.6, 0.8)) / 0.9);
        let patchy = smoothstep(0.35, 0.65, noise(in.ground / 21.0).x);
        slope += vec2(-0.6, 0.8) * noise(carved).z * 0.07 * patchy * crust * resolved(pixel_width, 0.9);
    }
    if lava > 0.01 {
        slope += broken.yz * 0.11 * lava * exp(-distance / 500.0);
    }

    // Prints: slope from the map itself, then a short walk towards the moon for shade.
    var hollow = 0.0;
    var print_light = 1.0;
    let near = in_print_map(frame.fine, in.ground);
    let far = in_print_map(frame.coarse, in.ground);
    if frame.motion.w > 0.0 && far.z > 0.0 {
        let texel = select(frame.coarse.z / frame.coarse.w, frame.fine.z / frame.fine.w, near.z > 0.5);
        let step_size = max(texel, distance * 0.0012);
        let here = print_height(in.ground);
        let dx = print_height(in.ground + vec2(step_size, 0.0)) - print_height(in.ground - vec2(step_size, 0.0));
        let dz = print_height(in.ground + vec2(0.0, step_size)) - print_height(in.ground - vec2(0.0, step_size));
        slope += vec2(dx, dz) / (2.0 * step_size);
        hollow = clamp(-here * 3.0, 0.0, 1.0);
        if here < -0.015 {
            let flat_moon = normalize(frame.moon.xz);
            let climb = frame.moon.y / length(frame.moon.xz);
            let stride = max(step_size * 1.7, -here * 0.35);
            for (var i = 1; i <= 5; i++) {
                let t = f32(i) * stride;
                let over = print_height(in.ground + flat_moon * t) - here - climb * t;
                print_light = min(print_light, 1.0 - smoothstep(0.0, 0.05 - here * 0.1, over));
            }
        }
        rock *= 1.0 - smoothstep(0.02, 0.1, abs(here));
    }

    if rock > 0.01 && distance < 1200.0 {
        let rough = noise(in.ground * 0.9).yz * 0.5 + noise(in.ground * 3.1).yz * 0.25;
        slope += rough * rock * exp(-distance / 260.0);
    }

    // Broken up by everyone's boots.
    if trod > 0.0 {
        slope += noise(in.ground / 0.45).yz * 0.16 * trod * exp(-distance / 90.0);
    }

    let n = normalize(vec3(-slope.x, 1.0, -slope.y));
    let shadow = cat_shadow(world) * print_light;
    let facing = dot(n, frame.moon.xyz);
    let light = painted(clamp(facing * 1.05 + 0.18, 0.0, 1.0), 5.0) * mix(0.25, 1.0, shadow);

    var snow = mix(SNOW_SHADE, SNOW_LIT, light);
    snow = mix(snow, snow * vec3(0.45, 0.62, 1.0), hollow * 0.7);
    // Packed and dirtied, it takes less of the moon.
    snow = mix(snow, snow * vec3(0.56, 0.60, 0.70), trod);
    // The aurora lies on whatever faces up; the sky fills the rest with blue.
    let wash = 0.6 + 0.4 * noise(in.ground / 900.0 + frame.camera.w * 0.02).x;
    snow += AURORA * 0.060 * n.y * wash * (1.0 - hollow * 0.6) * dark();
    // Light bounced through the far side of drifts.
    snow += MOONLIGHT * 0.10 * pow(max(dot(view, frame.moon.xyz), 0.0), 3.0) * shadow;

    // Ice is bluer than snow, streaked where it has split, and first to catch the sun.
    if ice > 0.0 {
        let split = smoothstep(0.62, 0.78, noise(vec2(in.ground.x / 210.0, in.ground.y / 34.0)).x);
        snow = mix(snow, snow * vec3(0.92, 1.08, 1.18), ice);
        snow *= 1.0 - 0.22 * split * ice * smoothstep(0.12, 0.35, steep);
    }
    let day = dawn();
    let sunward = smoothstep(0.05, 0.35, dot(n.xz, SUNWARD));
    let line = mix(800.0, 300.0, day.w);
    snow = mix(snow, vec3(1.0, 0.60, 0.42), day.z * smoothstep(line, line + 250.0, in.base) * sunward * 0.4);

    // Basalt: near black, warmer and paler between beds, in streaks on the faces.
    var stone = mix(vec3(0.008, 0.010, 0.017), vec3(0.100, 0.102, 0.122), light)
        * (0.65 + 0.4 * patch_noise + 0.3 * gully);
    stone *= mix(vec3(1.0), vec3(1.35, 1.12, 0.92), thick * fine_enough * smoothstep(0.5, 0.8, steep));
    // Sea cliffs stand in columns.
    if in.base < 45.0 && steep > 0.3 && distance < 900.0 {
        stone *= mix(1.0, 0.45 + 1.1 * noise(in.ground / 1.9).x, resolved(pixel_width, 1.9));
    }
    // Moss, brown and olive, on the lava.
    stone = mix(stone, mix(vec3(0.010, 0.014, 0.008), vec3(0.085, 0.095, 0.040), light),
        lava * (1.0 - crack) * smoothstep(0.35, 0.65, patch_noise));
    var colour = mix(snow, stone, clamp(rock, 0.0, 1.0));
    let grass = mix(vec3(0.016, 0.014, 0.016), vec3(0.165, 0.125, 0.068), light)
        * (0.75 + 0.5 * noise(in.ground / 7.0).x);
    let dull = vec3(dot(grass, vec3(0.3, 0.6, 0.1)));
    colour = mix(colour, mix(grass, dull, 0.6 * dark()), straw * 0.55 * (1.0 - rock));

    // Lamplight, laid on in flat steps like the moon's.
    let warm = spill(world, n);
    colour += mix(vec3(1.0), vec3(0.2), clamp(rock, 0.0, 1.0)) * warm * 0.55 * mix(0.5, 1.0, print_light);

    // The front of a roar, kicking up snow as it rolls away.
    if frame.roar.w > 0.0 {
        let gone = length(in.ground - frame.roar.xy);
        let wide = 2.5 + frame.roar.z * 0.05;
        let front = (gone - frame.roar.z) / wide;
        let crest = exp(-front * front) + 0.35 * exp(-abs(front + 1.6)) * step(front, 0.0);
        colour += MOONLIGHT * crest * frame.roar.w * (0.35 + 0.5 * noise(in.ground * 0.7).x);
    }

    // Glints: one crystal in a few hundred catches the moon.
    if distance < 45.0 && rock < 0.5 {
        let cell = vec2<i32>(floor(in.ground * 22.0));
        let glint = hash21(cell);
        let turn = hash21(cell + 71);
        let caught = step(0.9965, glint) * pow(0.5 + 0.5 * sin(turn * 40.0 + dot(view, vec3(61.0, 47.0, 53.0))), 6.0);
        colour += MOONLIGHT * caught * 1.4 * shadow * (1.0 - distance / 45.0);
    }

    // The cat sits in the snow rather than on it.
    let beneath = world - frame.cat.xyz - frame.cat_back.xyz
        * clamp(dot(world - frame.cat.xyz, frame.cat_back.xyz), -2.6, 2.6);
    colour *= 1.0 - 0.45 * exp(-dot(beneath, beneath) * 0.22);

    return finish(with_fog(colour, view, distance));
}
