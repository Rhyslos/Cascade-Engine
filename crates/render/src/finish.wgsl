// The finished picture, from one that's kept brighter than a screen shows: how much
// light the eye lets in, what glows, and the colours. With `tone.wgsl` before it.

struct How {
    // How warm, colourful and strong its colours are, and how dark its edges.
    grade: vec4<f32>,
    // What dark and bright colours are multiplied by; how much glows; and 1 if the
    // eye gets used to how bright it is.
    dark: vec4<f32>,
    bright: vec4<f32>,
    // How far across the line is that it's plain to the left of; how much of the
    // way the eye goes to a brighter picture this time, and to a darker one.
    line: vec4<f32>,
}

@group(0) @binding(0) var<uniform> how: How;
@group(0) @binding(1) var reader: sampler;
@group(0) @binding(2) var from_it: texture_2d<f32>;
@group(0) @binding(3) var glows: texture_2d<f32>;
@group(0) @binding(4) var eye: texture_2d<f32>;

struct All {
    @builtin(position) clip: vec4<f32>,
    @location(0) on: vec2<f32>,
}

@vertex
fn vs_all(@builtin(vertex_index) n: u32) -> All {
    var o: All;
    let p = vec2(f32((n << 1u) & 2u), f32(n & 2u));
    o.on = vec2(p.x, 1.0 - p.y);
    o.clip = vec4(p * 2.0 - 1.0, 0.0, 1.0);
    return o;
}

fn most(c: vec3<f32>) -> f32 {
    return max(c.r, max(c.g, c.b));
}

fn bright_of(c: vec3<f32>) -> f32 {
    return dot(c, vec3(0.2126, 0.7152, 0.0722));
}

fn there(on: vec2<f32>) -> vec3<f32> {
    return textureSampleLevel(from_it, reader, on, 0.0).rgb;
}

// Half as big, as light. One very bright dot counts for less, so it doesn't flicker.
@fragment
fn fs_half(a: All) -> @location(0) vec4<f32> {
    let dot_size = 1.0 / vec2<f32>(textureDimensions(from_it));
    var sum = vec3(0.0);
    var all = 0.0;
    for (var n = 0; n < 4; n++) {
        let by = vec2(f32(n & 1), f32(n >> 1u)) * 2.0 - 1.0;
        let root = there(a.on + by * dot_size * 0.75);
        let light = root * root;
        let share = 1.0 / (1.0 + most(light));
        sum += light * share;
        all += share;
    }
    return vec4(min(sum / all, vec3(1000.0)), 1.0);
}

// How much light the eye lets in, as a power of two: more in the dark, as eyes do,
// but never so much that night looks like day.
@fragment
fn fs_eye(a: All) -> @location(0) vec4<f32> {
    if how.bright.w < 0.5 {
        return vec4(0.0);
    }
    var sum = 0.0;
    var all = 0.0;
    for (var y = 0; y < 18; y++) {
        for (var x = 0; x < 32; x++) {
            let on = (vec2(f32(x), f32(y)) + 0.5) / vec2(32.0, 18.0);
            let by = on * 2.0 - 1.0;
            let share = exp(-1.5 * dot(by, by));
            sum += share * log2(bright_of(there(on)) + 0.002);
            all += share;
        }
    }
    let wants = clamp(-0.35 * (sum / all + 2.0), -1.2, 0.8);
    let was = textureLoad(eye, vec2(0), 0).r;
    let by = select(how.line.z, how.line.y, wants < was);
    return vec4(mix(was, wants, by));
}

// Half as big again, softly.
fn smaller(on: vec2<f32>) -> vec3<f32> {
    let d = 1.0 / vec2<f32>(textureDimensions(from_it));
    var sum = there(on) * 0.125;
    for (var n = 0; n < 4; n++) {
        let by = vec2(f32(n & 1), f32(n >> 1u)) * 2.0 - 1.0;
        sum += there(on + by * d) * 0.125;
        sum += there(on + by * d * 2.0) * 0.03125;
        let side = select(vec2(by.x, 0.0), vec2(0.0, by.x), n >= 2);
        sum += there(on + side * d * 2.0) * 0.0625;
    }
    return sum;
}

@fragment
fn fs_smaller(a: All) -> @location(0) vec4<f32> {
    return vec4(smaller(a.on), 1.0);
}

// The same, of only what's bright enough to glow.
@fragment
fn fs_bright(a: All) -> @location(0) vec4<f32> {
    let light = smaller(a.on) * exp2(textureLoad(eye, vec2(0), 0).r);
    return vec4(light * smoothstep(0.7, 1.6, most(light)), 1.0);
}

// Twice as big, laid over what's there.
@fragment
fn fs_bigger(a: All) -> @location(0) vec4<f32> {
    let d = 1.0 / vec2<f32>(textureDimensions(from_it));
    var sum = vec3(0.0);
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            let share = f32((2 - abs(x)) * (2 - abs(y))) / 16.0;
            sum += there(a.on + vec2(f32(x), f32(y)) * d) * share;
        }
    }
    return vec4(sum, 1.0);
}

@fragment
fn fs_finish(a: All) -> @location(0) vec4<f32> {
    let root = textureLoad(from_it, vec2<i32>(a.clip.xy), 0).rgb;
    var light = root * root;
    if a.on.x < how.line.x {
        return vec4(shown(light), 1.0);
    }
    light *= exp2(textureLoad(eye, vec2(0), 0).r);
    light += textureSampleLevel(glows, reader, a.on, 0.0).rgb * how.dark.w;
    light = max(mix(vec3(bright_of(light)), light, how.grade.y), vec3(0.0));
    light *= vec3(1.0 + 0.16 * how.grade.x, 1.0, 1.0 - 0.2 * how.grade.x);
    let by = a.on * 2.0 - 1.0;
    light *= 1.0 - how.grade.w * clamp(dot(by, by) - 0.45, 0.0, 1.4) / 1.4;

    var c = clamp(0.45 + (shown(light) - 0.45) * how.grade.z, vec3(0.0), vec3(1.0));
    let y = bright_of(c);
    c *= mix(how.dark.rgb, vec3(1.0), smoothstep(0.0, 0.6, y));
    c *= mix(vec3(1.0), how.bright.rgb, smoothstep(0.3, 0.95, y));
    // Dots a hair brighter and darker, so a dark sky has no steps in it.
    let grain = fract(52.9829189 * fract(dot(a.clip.xy, vec2(0.06711056, 0.00583715))));
    return vec4(c + (grain - 0.5) / 255.0, 1.0);
}
