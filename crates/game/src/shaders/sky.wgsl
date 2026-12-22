struct Ray {
    @builtin(position) clip: vec4<f32>,
    @location(0) dir: vec3<f32>,
}

@vertex
fn vertex(@builtin(vertex_index) index: u32) -> Ray {
    let at = vec2(f32((index << 1u) & 2u), f32(index & 2u)) * 2.0 - 1.0;
    var out: Ray;
    out.clip = vec4(at, 0.0, 1.0); // depth 0 is infinitely far
    out.dir = frame.camera_forward.xyz + frame.camera_right.xyz * at.x + frame.camera_up.xyz * at.y;
    return out;
}

fn stars(dir: vec3<f32>, pixel: f32) -> f32 {
    let scale = 90.0;
    let p = dir * scale;
    let cell = floor(p);
    let random = hash33(vec3<i32>(cell));
    if random.x < 0.955 {
        return 0.0;
    }
    let star = normalize(cell + 0.3 + 0.4 * random.zyx);
    let bright = random.y * random.y;
    let size = max(pixel, 0.0009);
    return smoothstep(size * 1.4, 0.0, distance(dir, star)) * (0.4 + 4.0 * bright);
}

// Curtains: a wandering line in the high air, smeared upwards.
fn aurora(dir: vec3<f32>, jitter: f32) -> vec3<f32> {
    if dir.y < 0.03 {
        return vec3(0.0);
    }
    let time = frame.camera.w * 0.03;
    var total = vec3(0.0);
    for (var i = 0; i < 12; i++) {
        let rise = (f32(i) + jitter) / 12.0;
        let p = dir.xz / dir.y * (1.0 + rise * 0.65);
        let bend = noise(p * 0.45 + vec2(time, -time * 0.6));
        let line = abs(p.x * 0.55 + p.y * 0.83 + 1.5 + (bend.x - 0.5) * 4.2);
        let folds = 0.45 + 0.55 * noise(vec2(p.y * 0.55 - p.x * 0.83, bend.x * 3.0) * 4.0 + time * 6.0).x;
        let glow = exp(-line * 5.0) * folds * exp(-rise * 2.4);
        total += mix(vec3(0.08, 0.95, 0.42), vec3(0.34, 0.20, 0.75), rise * rise) * glow;
    }
    return total * 0.20 * smoothstep(0.03, 0.22, dir.y) * exp(-length(dir.xz / dir.y) * 0.10);
}

// Long bands of cloud coming in off the sea, clear overhead for the aurora.
fn cloud(dir: vec3<f32>) -> f32 {
    if dir.y <= 0.012 {
        return 0.0;
    }
    let p = dir.xz / (dir.y + 0.07);
    let drift = vec2(frame.camera.w * 0.004, 0.0);
    let q = vec2(p.x * 0.8 + p.y * 0.3, p.y * 0.8 - p.x * 0.3) * vec2(0.18, 0.85) + drift;
    let density = noise(q).x * 0.55 + noise(q * 2.7 + 11.0).x * 0.3 + noise(q * 7.1 + 5.0).x * 0.15;
    return smoothstep(0.51, 0.63, density) * smoothstep(0.012, 0.07, dir.y) * (1.0 - smoothstep(0.30, 0.62, dir.y));
}

@fragment
fn fragment(in: Ray) -> @location(0) vec4<f32> {
    let pixel = length(fwidth(in.dir)) * 0.7;
    let dir = normalize(in.dir);
    var colour = sky_base(dir);
    colour += aurora(dir, hash21(vec2<i32>(in.clip.xy))) * dark();
    colour += vec3(0.80, 0.88, 1.0) * stars(dir, pixel) * smoothstep(0.0, 0.2, dir.y) * dark();

    let day = dawn();
    let cover = cloud(dir);
    if cover > 0.0 {
        let toward = 0.5 + 0.5 * dot(dir.xz / max(length(dir.xz), 0.0001), SUNWARD);
        var body = vec3(0.026, 0.040, 0.068) + AURORA * 0.012 * dark();
        body = mix(body, vec3(0.13, 0.17, 0.30), day.y);
        body = mix(body, vec3(0.90, 0.42, 0.34), day.z * pow(toward, 2.0));
        body = mix(body, vec3(1.3, 0.70, 0.28), day.w * pow(toward, 6.0));
        colour = mix(colour, body, cover * 0.85);
    }
    // The Westfjords, flat-topped, far across Breidafjordur.
    let north = -dir.z / max(length(dir.xz), 0.0001);
    if north > 0.6 && dir.y < 0.02 {
        let along = dir.x / max(length(dir.xz), 0.0001);
        let top = (0.0035 + 0.0065 * smoothstep(0.30, 0.45, noise(vec2(along * 19.0, 0.5)).x)
            + 0.0015 * noise(vec2(along * 67.0, 3.5)).x) * smoothstep(0.6, 0.85, north);
        let land = smoothstep(top + pixel, top - pixel, dir.y);
        let snowy = smoothstep(top - 0.004, top - 0.001, dir.y);
        colour = mix(colour, colour * mix(0.68, 1.12, snowy), land);
    }

    // A thin moon: one disc with another laid over most of it.
    let right = normalize(cross(frame.moon.xyz, vec3(0.0, 1.0, 0.0)));
    let up = cross(right, frame.moon.xyz);
    let at = vec2(dot(dir, right), dot(dir, up));
    if dot(dir, frame.moon.xyz) > 0.9 {
        let disc = smoothstep(0.024 + pixel, 0.024 - pixel, length(at));
        let bite = smoothstep(0.023 - pixel, 0.023 + pixel, length(at - vec2(0.010, 0.006)));
        colour = mix(colour, vec3(0.020, 0.030, 0.055), disc);
        colour += vec3(4.5, 4.35, 3.75) * disc * bite;
    }
    // The sun, which only has to clear the hills once.
    if day.w > 0.0 {
        let sun = normalize(vec3(SUNWARD.x, mix(-0.03, 0.13, day.w), SUNWARD.y));
        let off = distance(dir, sun);
        colour += vec3(5.0, 3.4, 1.7) * smoothstep(0.022 + pixel, 0.022 - pixel, off);
        colour += vec3(1.1, 0.55, 0.20) * day.w * exp(-off * 14.0);
    }
    colour += halo(dir, 1e9);
    // A breath of noise, so the gradient does not band.
    let done = finish(colour).xyz + (hash21(vec2<i32>(in.clip.xy) + 9) - 0.5) / 400.0;
    return vec4(done, 1.0);
}
