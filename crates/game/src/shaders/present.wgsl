// Stretches the finished picture over the window, smearing it with speed.

struct Smear {
    towards: vec2<f32>, // where in the picture the cat is running to
    amount: f32,        // how far a point moves away from that, as a share of its distance
    aspect: f32,
    cat: vec4<f32>,     // its middle and half its width and height, kept sharp
}

@group(0) @binding(0) var picture: texture_2d<f32>;
@group(0) @binding(1) var smooth_clamp: sampler;
@group(0) @binding(2) var<uniform> smear: Smear;

struct Corner {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
}

@vertex
fn vertex(@builtin(vertex_index) index: u32) -> Corner {
    let uv = vec2(f32((index << 1u) & 2u), f32(index & 2u));
    return Corner(vec4(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, 0.0, 1.0), uv);
}

/// 1 well away from the cat, 0 on it.
fn clear_of_cat(uv: vec2<f32>) -> f32 {
    return smoothstep(0.8, 1.5, length((uv - smear.cat.xy) / smear.cat.zw));
}

@fragment
fn fragment(in: Corner) -> @location(0) vec4<f32> {
    let sharp = textureSampleLevel(picture, smooth_clamp, in.uv, 0.0).xyz;
    let out = in.uv - smear.towards;
    // Far things ahead hardly move; what passes at the sides streaks.
    let reach = length(out * vec2(smear.aspect, 1.0));
    let along = out * smear.amount * smoothstep(0.08, 0.75, reach) * clear_of_cat(in.uv);
    if dot(along, along) < 1e-7 {
        return vec4(sharp, 1.0);
    }
    // Uneven steps from pixel to pixel turn bands into fine grain.
    let grain = fract(52.9829189 * fract(dot(floor(in.clip.xy), vec2(0.06711056, 0.00583715))));
    var sum = sharp;
    var weight = 1.0;
    for (var i = 0; i < 9; i++) {
        let uv = in.uv + along * ((f32(i) + grain) / 9.0 - 0.5);
        // None of the cat's black fur in the streaks around it.
        let share = clear_of_cat(uv);
        sum += textureSampleLevel(picture, smooth_clamp, uv, 0.0).xyz * share;
        weight += share;
    }
    return vec4(sum / weight, 1.0);
}
