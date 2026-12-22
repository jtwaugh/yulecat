// Snow in the air: soft round puffs that always face the camera.

struct Puff {
    @builtin(position) clip: vec4<f32>,
    @location(0) across: vec2<f32>,
    @location(1) relative: vec3<f32>,
    @location(2) look: vec2<f32>, // opacity, seed
}

@vertex
fn vertex(
    @builtin(vertex_index) index: u32,
    @location(0) place: vec4<f32>, // from the cat, and radius
    @location(1) look: vec2<f32>,
) -> Puff {
    let corner = vec2(f32(index & 1u), f32(index >> 1u)) * 2.0 - 1.0;
    let right = normalize(frame.camera_right.xyz);
    let up = normalize(frame.camera_up.xyz);
    var out: Puff;
    out.across = corner;
    out.relative = frame.cat.xyz - frame.camera.xyz + place.xyz + (right * corner.x + up * corner.y) * place.w;
    out.clip = frame.clip_from_relative * vec4(out.relative, 1.0);
    out.look = look;
    return out;
}

@fragment
fn fragment(in: Puff) -> @location(0) vec4<f32> {
    let gap = length(in.across);
    let lumps = noise(in.across * 2.3 + in.look.y * 91.0).x * 0.6 + noise(in.across * 5.1 - in.look.y * 47.0).x * 0.4;
    let cover = smoothstep(1.0, 0.25, gap + (lumps - 0.5) * 0.9) * in.look.x;
    if cover < 0.004 {
        discard;
    }
    // Lit from the moon's side.
    let across = in.across.x * normalize(frame.camera_right.xyz) + in.across.y * normalize(frame.camera_up.xyz);
    let light = clamp(0.62 + 0.38 * dot(across, frame.moon.xyz) + (lumps - 0.5) * 0.35, 0.0, 1.0);
    let colour = mix(SNOW_SHADE * 1.6, SNOW_LIT * 1.15, light);
    // Thin out against the lens.
    let near = smoothstep(0.6, 3.5, length(in.relative));
    return vec4(finish(colour).xyz, cover * near);
}
