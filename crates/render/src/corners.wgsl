// How dark it gets where things meet, from how far off everything seen is: how much
// of what's round each place its neighbours hide.

struct How {
    // How far the picture's edges are, across and up, one unit ahead or, seen flat,
    // anywhere; what takes a depth to how far ahead it is; and 1 if it's flat.
    seen: vec4<f32>,
    // How far round a place its neighbours count, in units, and the farthest that
    // is, for how high the picture is.
    round: vec4<f32>,
}

@group(0) @binding(0) var<uniform> how: How;
@group(0) @binding(1) var depth: texture_depth_2d;
@group(0) @binding(2) var rough: texture_2d<f32>;

const PI = 3.14159265;
const SLICES = 2;
const STEPS = 4;

struct All {
    @builtin(position) clip: vec4<f32>,
}

@vertex
fn vs_all(@builtin(vertex_index) n: u32) -> All {
    var o: All;
    o.clip = vec4(vec2(f32((n << 1u) & 2u), f32(n & 2u)) * 2.0 - 1.0, 0.0, 1.0);
    return o;
}

// How far ahead what's at a dot is: a very long way where there's nothing.
fn ahead(at: vec2<i32>) -> f32 {
    let d = textureLoad(depth, at, 0);
    if how.seen.w > 0.5 {
        return select((0.5 - d) * how.seen.z, 1.0e9, d <= 0.0);
    }
    return how.seen.z / max(d, 1.0e-10);
}

// Where a dot is, seen from the eye: to its right, up and ahead.
fn place(at: vec2<i32>, size: vec2<f32>) -> vec3<f32> {
    let far = ahead(at);
    let on = (vec2<f32>(at) + 0.5) / size * vec2(2.0, -2.0) + vec2(-1.0, 1.0);
    return vec3(on * how.seen.xy * select(far, 1.0, how.seen.w > 0.5), far);
}

// The way from `p`, seen at `here`, to whichever of its neighbours `by` before and
// after is more on the same thing. At the picture's edge there's only one.
fn along(p: vec3<f32>, here: vec2<i32>, by: vec2<i32>, size: vec2<f32>) -> vec3<f32> {
    let most = vec2<i32>(size) - 1;
    let a = place(max(here - by, vec2(0)), size);
    let b = place(min(here + by, most), size);
    let is_first = any(here < by);
    let is_last = any(here + by > most);
    return select(b - p, p - a, is_last || (!is_first && abs(a.z - p.z) < abs(b.z - p.z)));
}

@fragment
fn fs_corners(o: All) -> @location(0) vec4<f32> {
    let size = vec2<f32>(textureDimensions(depth));
    let most = vec2<i32>(size) - 1;
    let here = vec2<i32>(o.clip.xy);
    let p = place(here, size);
    if p.z > 1.0e6 {
        return vec4(1.0);
    }
    let is_flat = how.seen.w > 0.5;
    let to_eye = select(-normalize(p), vec3(0.0, 0.0, -1.0), is_flat);
    let x = along(p, here, vec2(1, 0), size);
    let y = along(p, here, vec2(0, 1), size);
    var out = normalize(cross(x, y));
    out *= select(-1.0, 1.0, dot(out, to_eye) > 0.0);

    // How many dots that is there.
    let units = 2.0 * how.seen.y * select(p.z, 1.0, is_flat) / size.y;
    var round = how.round.x;
    let dots = min(round / units, how.round.y * size.y);
    round = dots * units;
    if dots < 1.5 {
        return vec4(1.0);
    }
    // Each of sixteen neighbours looks other ways: blurred after, they're all of
    // them.
    let own = u32((here.x & 3) | ((here.y & 3) << 2u));
    let turned = (f32((own * 7u) % 16u) + 0.5) / 16.0;
    let shifted = (f32((own * 11u + 5u) % 16u) + 0.5) / 16.0;

    var open = 0.0;
    for (var slice = 0; slice < SLICES; slice++) {
        let angle = (f32(slice) + turned) * PI / f32(SLICES);
        let way = vec2(cos(angle), sin(angle));
        // Down the picture is down.
        let across = vec3(way.x, -way.y, 0.0);
        let side = normalize(across - to_eye * dot(across, to_eye));
        let axis = normalize(cross(side, to_eye));
        let flat_out = out - axis * dot(out, axis);
        let long = max(length(flat_out), 1.0e-4);
        let leans = atan2(dot(flat_out, side), dot(flat_out, to_eye));
        // How low each side is with nothing there: along its own side.
        let low = vec2(cos(max(leans - 0.5 * PI, -PI)), cos(min(leans + 0.5 * PI, PI)));
        var high = low;
        for (var n = 0; n < STEPS; n++) {
            let share = (f32(n) + shifted) / f32(STEPS);
            let off = max(share * share * dots, f32(n) + 1.0);
            for (var s = 0; s < 2; s++) {
                let by = way * off * select(1.0, -1.0, s == 0);
                let at = vec2<i32>(floor(o.clip.xy + by));
                if any(at < vec2(0)) || any(at > most) {
                    continue;
                }
                let to = place(at, size) - p;
                let far = length(to);
                let fades = clamp(1.0 - far * far / (round * round), 0.0, 1.0);
                let seen = mix(low[s], dot(to, to_eye) / max(far, 1.0e-6), fades);
                high[s] = max(high[s], seen);
            }
        }
        let first = leans + max(-acos(clamp(high.x, -1.0, 1.0)) - leans, -0.5 * PI);
        let last = leans + min(acos(clamp(high.y, -1.0, 1.0)) - leans, 0.5 * PI);
        let c = cos(leans);
        let sn = sin(leans);
        open += long * 0.25
            * ((c + 2.0 * first * sn - cos(2.0 * first - leans))
                + (c + 2.0 * last * sn - cos(2.0 * last - leans)));
    }
    // Over so few dots that little is certain, there's little of it.
    return vec4(mix(1.0, clamp(open / f32(SLICES), 0.0, 1.0), smoothstep(1.5, 8.0, dots)));
}

// Four dots by four together, those on the same thing.
@fragment
fn fs_smooth(o: All) -> @location(0) vec4<f32> {
    let most = vec2<i32>(textureDimensions(depth)) - 1;
    let here = vec2<i32>(o.clip.xy);
    let far = ahead(here);
    var sum = 0.0;
    var all = 0.0;
    for (var y = -2; y < 2; y++) {
        for (var x = -2; x < 2; x++) {
            let at = clamp(here + vec2(x, y), vec2(0), most);
            let share = max(1.0 - abs(ahead(at) - far) / (0.04 * abs(far) + 0.02), 0.001);
            sum += textureLoad(rough, at, 0).r * share;
            all += share;
        }
    }
    return vec4(sum / all);
}
