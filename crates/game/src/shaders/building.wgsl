// Houses, turf farms and the church: walls and a ridged roof made from nothing,
// with doors and windows painted on in metres from the floor. The windows are
// dark until a roar wakes whoever is asleep behind them.

const EARSHOT = 400.0; // also in scare.rs

// `Kind` in buildings.rs, in order.
const TURF = 0u;
const HOUSE = 1u;
const HUT = 2u;
const CHURCH = 3u;
const COTTAGE = 4u;

// Faces: the two long walls, +right then -right, the gable behind and the one
// in front, which looks downhill; then the church tower's front and other sides.
const FRONT = 3u;
const TOWER_FRONT = 4u;
const TOWER_SIDE = 5u;

// The tower: half its width, its walls and the point of its spire over the floor.
const TOWER = vec3(1.45, 9.8, 12.8);

struct Wall {
    @builtin(position) clip: vec4<f32>,
    @location(0) relative: vec3<f32>,
    @location(1) @interpolate(flat) normal: vec3<f32>,
    @location(2) @interpolate(flat) tone: vec4<f32>, // grey, 1 on a roof, kind, face
    @location(3) above: f32, // metres over the lowest snow around it
    @location(4) wall: vec2<f32>, // metres along the wall from its middle, and over the floor
    @location(5) @interpolate(flat) shape: vec3<f32>, // half the wall, eaves over the floor, rise of the roof
    @location(6) @interpolate(flat) home: vec2<f32>, // where the house is
}

// Right, up and back: 1 is the full half width, wall height or half length, and
// up 2 is the ridge. Anticlockwise from outside.
const CORNERS = array<vec3<f32>, 42>(
    // The two long walls.
    vec3(1.0, 0.0, 1.0), vec3(1.0, 0.0, -1.0), vec3(1.0, 1.0, -1.0),
    vec3(1.0, 0.0, 1.0), vec3(1.0, 1.0, -1.0), vec3(1.0, 1.0, 1.0),
    vec3(-1.0, 0.0, -1.0), vec3(-1.0, 0.0, 1.0), vec3(-1.0, 1.0, 1.0),
    vec3(-1.0, 0.0, -1.0), vec3(-1.0, 1.0, 1.0), vec3(-1.0, 1.0, -1.0),
    // The two gable ends.
    vec3(-1.0, 0.0, 1.0), vec3(1.0, 0.0, 1.0), vec3(1.0, 1.0, 1.0),
    vec3(-1.0, 0.0, 1.0), vec3(1.0, 1.0, 1.0), vec3(-1.0, 1.0, 1.0),
    vec3(-1.0, 1.0, 1.0), vec3(1.0, 1.0, 1.0), vec3(0.0, 2.0, 1.0),
    vec3(1.0, 0.0, -1.0), vec3(-1.0, 0.0, -1.0), vec3(-1.0, 1.0, -1.0),
    vec3(1.0, 0.0, -1.0), vec3(-1.0, 1.0, -1.0), vec3(1.0, 1.0, -1.0),
    vec3(1.0, 1.0, -1.0), vec3(-1.0, 1.0, -1.0), vec3(0.0, 2.0, -1.0),
    // The two slopes of the roof.
    vec3(1.0, 1.0, 1.0), vec3(1.0, 1.0, -1.0), vec3(0.0, 2.0, -1.0),
    vec3(1.0, 1.0, 1.0), vec3(0.0, 2.0, -1.0), vec3(0.0, 2.0, 1.0),
    vec3(-1.0, 1.0, -1.0), vec3(-1.0, 1.0, 1.0), vec3(0.0, 2.0, 1.0),
    vec3(-1.0, 1.0, -1.0), vec3(0.0, 2.0, 1.0), vec3(0.0, 2.0, -1.0),
);

@vertex
fn vertex(
    @builtin(vertex_index) index: u32,
    @location(0) place: vec4<f32>, // lowest snow around it, and heading
    @location(1) size: vec4<f32>,  // width, length, wall and ridge from that snow
    @location(2) extra: vec3<f32>, // grey, kind, and the floor over that snow
) -> Wall {
    let kind = u32(extra.y + 0.5);
    let sunk = extra.z;
    let right = vec3(cos(place.w), 0.0, -sin(place.w));
    let back = vec3(sin(place.w), 0.0, cos(place.w));
    let eaves = size.z - sunk;
    var local: vec3<f32>; // right, up from the lowest snow, back
    var normal: vec3<f32>; // the same way
    var along = 0.0;
    var half = 0.0;
    var face = 0u;
    var roof = false;
    var out: Wall;
    out.shape = vec3(0.0, eaves, size.w - size.z);
    if index < 42u {
        var corners = CORNERS;
        let c = corners[index];
        roof = index >= 30u;
        // Down into the snow, which is drawn coarser far away.
        var up = -3.0;
        if c.y > 1.5 {
            up = size.w;
        } else if c.y > 0.5 {
            up = size.z;
        }
        local = vec3(c.x * size.x * 0.5, up, c.z * size.y * 0.5);
        if roof {
            let side = select(-1.0, 1.0, index < 36u);
            normal = normalize(vec3(side * (size.w - size.z), size.x * 0.5, 0.0));
        } else if index < 12u {
            face = select(1u, 0u, index < 6u);
            normal = vec3(select(-1.0, 1.0, index < 6u), 0.0, 0.0);
            along = local.z;
            half = size.y * 0.5;
        } else {
            face = select(FRONT, 2u, index < 21u);
            normal = vec3(0.0, 0.0, select(-1.0, 1.0, index < 21u));
            along = local.x;
            half = size.x * 0.5;
        }
    } else {
        // Only a church has a tower. It stands in the front gable, a hand proud.
        let n = index - 42u;
        let spire = n >= 24u;
        let side = select(n / 6u, (n - 24u) / 3u, spire);
        var ways = array<vec2<f32>, 4>(vec2(0.0, -1.0), vec2(1.0, 0.0), vec2(0.0, 1.0), vec2(-1.0, 0.0));
        let d = ways[side];
        let t = vec2(d.y, -d.x);
        var quad = array<vec2<f32>, 6>(vec2(-1.0, 0.0), vec2(1.0, 0.0), vec2(1.0, 1.0), vec2(-1.0, 0.0), vec2(1.0, 1.0), vec2(-1.0, 1.0));
        var tip = array<vec2<f32>, 3>(vec2(-1.0, 0.0), vec2(1.0, 0.0), vec2(0.0, 1.0));
        var flat_at = vec2(0.0);
        var up = 0.0;
        if spire {
            let c = tip[(n - 24u) % 3u];
            let reach = (TOWER.x + 0.15) * (1.0 - c.y);
            flat_at = d * reach + t * c.x * reach;
            up = sunk + mix(TOWER.y, TOWER.z, c.y);
            normal = normalize(vec3(d.x * (TOWER.z - TOWER.y), TOWER.x, d.y * (TOWER.z - TOWER.y)));
            roof = true;
        } else {
            let c = quad[n % 6u];
            flat_at = (d + t * c.x) * TOWER.x;
            up = mix(-3.0, sunk + TOWER.y, c.y);
            normal = vec3(d.x, 0.0, d.y);
            along = c.x * TOWER.x;
        }
        local = vec3(flat_at.x, up, flat_at.y - size.y * 0.5 + TOWER.x - 0.15);
        face = select(TOWER_SIDE, TOWER_FRONT, side == 0u);
        half = TOWER.x;
        out.shape = vec3(0.0, TOWER.y, 0.0);
    }
    out.relative = place.xyz - frame.camera.xyz + right * local.x + back * local.z;
    out.relative.y += local.y;
    out.clip = frame.clip_from_relative * vec4(out.relative, 1.0);
    if index >= 42u && kind != CHURCH {
        out.clip = vec4(0.0, 0.0, 0.0, 1.0);
    }
    out.normal = right * normal.x + vec3(0.0, normal.y, 0.0) + back * normal.z;
    out.tone = vec4(extra.x, select(0.0, 1.0, roof), f32(kind), f32(face));
    out.above = local.y;
    out.wall = vec2(along, local.y - sunk);
    out.shape.x = half;
    out.home = place.xz;
    return out;
}

// How brightly a window burns: up when a roar has reached the house and someone
// has found the lamp, and out again when they have gone back to bed.
fn woken(home: vec2<f32>, luck: f32) -> f32 {
    var lit = 0.0;
    for (var i = 0; i < 8; i++) {
        let roar = frame.woken[i];
        let away = length(home - roar.xy);
        if roar.w <= 0.0 || away > EARSHOT {
            continue;
        }
        let since = roar.z - away / roar.w - 0.2 - 1.6 * luck;
        let bed = 7.0 + 4.0 * fract(luck * 7.3);
        lit = max(lit, smoothstep(0.0, 0.25, since) * (1.0 - smoothstep(bed, bed + 0.5, since)));
    }
    return lit;
}

// The door or window nearest a spot on a wall.
struct Hole {
    off: vec2<f32>,  // from its middle, both ways
    half: vec2<f32>,
    far: f32,        // past its edge, negative inside
    id: f32,
    door: f32,
}

// One on each side of the middle, `at.x` metres out; one in all if that is 0.
fn put(best: ptr<function, Hole>, p: vec2<f32>, at: vec2<f32>, half: vec2<f32>, door: f32) {
    let off = abs(vec2(abs(p.x) - at.x, p.y - at.y));
    let far = max(off.x - half.x, off.y - half.y);
    if far < (*best).far {
        let side = select(0.0, 1.0, p.x < 0.0 && at.x > 0.0);
        *best = Hole(off, half, far, at.x * 3.0 + at.y * 17.0 + side * 41.0, door);
    }
}

// Where each kind of building has its doors and windows: x from the middle of
// the wall, y from the floor.
fn facade(kind: u32, face: u32, p: vec2<f32>, grey: f32) -> Hole {
    var best = Hole(vec2(0.0), vec2(0.0), 1e9, 0.0, 0.0);
    let gable = face == 2u || face == FRONT;
    switch kind {
        case HOUSE: {
            if gable {
                // The door in the middle of the gable, windows stacked over it.
                if face == FRONT {
                    put(&best, p, vec2(0.0, 1.1), vec2(0.6, 1.1), 1.0);
                } else {
                    put(&best, p, vec2(0.0, 1.55), vec2(0.45, 0.65), 0.0);
                }
                put(&best, p, vec2(2.3, 1.55), vec2(0.48, 0.65), 0.0);
                put(&best, p, vec2(0.0, 3.6), vec2(0.45, 0.55), 0.0);
                put(&best, p, vec2(2.3, 3.6), vec2(0.45, 0.55), 0.0);
                put(&best, p, vec2(0.75, 6.0), vec2(0.34, 0.42), 0.0);
            } else {
                for (var i = 0; i < 3; i++) {
                    put(&best, p, vec2(f32(i) * 2.3, 1.55), vec2(0.48, 0.65), 0.0);
                    put(&best, p, vec2(f32(i) * 2.3, 3.6), vec2(0.45, 0.55), 0.0);
                }
            }
        }
        case COTTAGE: {
            if gable {
                put(&best, p, vec2(1.05, 1.35), vec2(0.36, 0.46), 0.0);
                put(&best, p, vec2(0.0, 3.2), vec2(0.25, 0.3), 0.0);
            } else if face == 0u {
                put(&best, p, vec2(0.0, 0.95), vec2(0.5, 0.95), 1.0);
                put(&best, p, vec2(2.2, 1.35), vec2(0.42, 0.52), 0.0);
            } else {
                put(&best, p, vec2(1.8, 1.35), vec2(0.42, 0.52), 0.0);
            }
        }
        case HUT: {
            if gable {
                if face == FRONT {
                    put(&best, p, vec2(0.0, 0.9), vec2(0.45, 0.9), 1.0);
                }
                put(&best, p, vec2(0.0, 2.65), vec2(0.24, 0.26), 0.0);
            } else if face == 0u {
                put(&best, p, vec2(0.0, 1.15), vec2(0.36, 0.42), 0.0);
            }
        }
        case TURF: {
            // Only the timber front has any: turf walls leak round a window.
            if face == FRONT {
                if fract(grey * 7.31) < 0.4 {
                    put(&best, p, vec2(0.0, 0.95), vec2(0.45, 0.95), 1.0);
                    put(&best, p, vec2(0.0, 2.7), vec2(0.3, 0.3), 0.0);
                } else {
                    put(&best, p, vec2(0.0, 1.35), vec2(0.36, 0.44), 0.0);
                    put(&best, p, vec2(0.0, 2.9), vec2(0.22, 0.24), 0.0);
                }
            }
        }
        case CHURCH: {
            if face == TOWER_FRONT {
                put(&best, p, vec2(0.0, 1.2), vec2(0.65, 1.2), 1.0);
                put(&best, p, vec2(0.0, 5.4), vec2(0.4, 0.65), 0.0);
                put(&best, p, vec2(0.0, 8.7), vec2(0.45, 0.6), 0.0);
            } else if face == TOWER_SIDE {
                put(&best, p, vec2(0.0, 8.7), vec2(0.45, 0.6), 0.0);
            } else if gable {
                put(&best, p, vec2(2.6, 2.6), vec2(0.45, 1.25), 0.0);
            } else {
                // Four tall windows a side, their heads under the eaves.
                put(&best, p, vec2(1.7, 2.6), vec2(0.45, 1.25), 0.0);
                put(&best, p, vec2(5.1, 2.6), vec2(0.45, 1.25), 0.0);
            }
        }
        default: {}
    }
    return best;
}

@fragment
fn fragment(in: Wall) -> @location(0) vec4<f32> {
    let distance = length(in.relative);
    let blur = length(fwidth(in.wall)) * 0.5;
    let soft = max(blur, 0.02);
    let kind = u32(in.tone.z + 0.5);
    let face = u32(in.tone.w + 0.5);
    let grey = in.tone.x;
    let roof = in.tone.y > 0.5;
    let p = in.wall;
    let facing = dot(in.normal, frame.moon.xyz);
    let light = painted(clamp(facing * 0.8 + 0.25, 0.0, 1.0), 5.0);
    let tar = mix(vec3(0.022, 0.028, 0.048), vec3(0.22, 0.24, 0.30), light) * grey;
    let turf = mix(vec3(0.014, 0.024, 0.026), vec3(0.14, 0.17, 0.14), light) * grey;
    let stone = mix(vec3(0.030, 0.040, 0.066), vec3(0.24, 0.27, 0.34), light);
    let white = mix(vec3(0.070, 0.090, 0.135), vec3(0.52, 0.57, 0.68), light);
    let turfed = kind == TURF && (face != FRONT || abs(p.x) > 1.75);
    var colour = tar;
    var burning = vec2(0.0); // glass, and the lamplight on it
    if roof {
        // Roofs a shade lighter, so that their edges show against the walls. Snow
        // lies on turf as on any bank.
        colour = tar * 1.6;
        if kind == TURF {
            colour = mix(vec3(0.060, 0.085, 0.140), vec3(0.42, 0.50, 0.66), light);
        }
    } else {
        if kind == CHURCH {
            colour = tar * 1.35;
        }
        if turfed {
            // Courses of cut sod.
            colour = turf * (1.0 - 0.25 * step(0.82, fract(p.y * 3.3)) * (1.0 - smoothstep(0.03, 0.12, blur)));
        } else {
            // Upright boards.
            colour *= 1.0 - 0.22 * step(0.86, fract(p.x * 3.6)) * (1.0 - smoothstep(0.03, 0.12, blur));
        }
        let half = in.shape.x;
        let eaves = in.shape.y;
        if kind != TURF {
            // White corner boards, and barge boards under the edges of the roof.
            var trim = smoothstep(-soft, soft, abs(p.x) - (half - 0.14));
            if (face == 2u || face == FRONT) && p.y > eaves - 0.1 {
                let edge = eaves + in.shape.z * (1.0 - abs(p.x) / half) - p.y;
                trim = max(trim, 1.0 - smoothstep(0.2 - soft, 0.2 + soft, edge));
            }
            colour = mix(colour, white, trim * 0.85);
        }
        if p.y < 0.0 && !turfed {
            // The stone footing that levels it on a slope.
            colour = stone * (1.0 - 0.2 * step(0.85, fract(p.y * 2.4)));
        }
        let hole = facade(kind, face, p, grey);
        let inside = 1.0 - smoothstep(-soft, soft, hole.far);
        let frame_in = (1.0 - smoothstep(0.1 - soft, 0.1 + soft, hole.far)) * (1.0 - inside);
        if hole.far < 1.0 {
            colour = mix(colour, white, frame_in);
        }
        if hole.door > 0.5 {
            let planks = 1.0 - 0.3 * step(0.84, fract(p.x * 4.5));
            colour = mix(colour, mix(vec3(0.010, 0.030, 0.040), vec3(0.08, 0.20, 0.22), light) * planks, inside);
        } else if hole.far < 2.0 {
            // Six panes: a bar up the middle and two across.
            let across = abs(hole.off.y - hole.half.y * 0.333);
            let bar = (1.0 - smoothstep(0.028, 0.028 + soft, min(hole.off.x, across))) * (1.0 - smoothstep(0.05, 0.2, blur));
            let louvre = kind == CHURCH && (face == TOWER_FRONT || face == TOWER_SIDE) && p.y > 7.0;
            var glass = inside * (1.0 - 0.8 * bar);
            colour = mix(colour, white, inside * bar * 0.8);
            if louvre {
                glass = inside * step(0.4, fract(p.y * 5.0));
            }
            // Not every room has someone in it, and nobody sleeps in a church.
            let which = f32(face) + floor(grey * 977.0);
            let luck = hash21(vec2<i32>(vec2(which * 13.0 + floor(hole.id) * 71.0, which + floor(hole.id) * 37.0)));
            var burns = 0.0;
            if kind != CHURCH && luck < 0.62 {
                burns = woken(in.home, fract(luck * 5.0));
            }
            let round = exp(-3.0 * max(hole.far, 0.0));
            burning = vec2(glass, burns * (glass + 0.16 * round * (1.0 - inside)));
        }
    }
    colour += AURORA * 0.02 * max(in.normal.y, 0.0) * dark();
    // Darker where a wall meets the snow.
    colour *= mix(0.55, 1.0, smoothstep(-0.2, 1.6, in.above));
    colour += spill(in.relative + frame.camera.xyz, in.normal) * vec3(0.30, 0.26, 0.24);
    colour = mix(colour, vec3(0.012, 0.020, 0.040), burning.x * 0.8);
    colour += LAMPLIGHT * burning.y * 2.2;
    return finish(with_fog(colour, in.relative / distance, distance));
}
