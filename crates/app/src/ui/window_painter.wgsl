// The interface's shapes and words, in a game's window: as the interface's own
// drawing has them, without what it asks of each pixel that a game doesn't
// need.

/// How big the window is, in points.
@group(0) @binding(0) var<uniform> size: vec4<f32>;
@group(1) @binding(0) var picture: texture_2d<f32>;
@group(1) @binding(1) var sampled: sampler;

struct Corner {
    @builtin(position) at: vec4<f32>,
    @location(0) part: vec2<f32>,
    @location(1) colour: vec4<f32>,
}

@vertex
fn corner(
    @location(0) at: vec2<f32>,
    @location(1) part: vec2<f32>,
    @location(2) colour: vec4<f32>,
) -> Corner {
    var out: Corner;
    out.at = vec4<f32>(2.0 * at.x / size.x - 1.0, 1.0 - 2.0 * at.y / size.y, 0.0, 1.0);
    out.part = part;
    out.colour = colour;
    return out;
}

@fragment
fn shape(in: Corner) -> @location(0) vec4<f32> {
    return in.colour * textureSampleLevel(picture, sampled, in.part, 0.0);
}

@fragment
fn implicit(in: Corner) -> @location(0) vec4<f32> {
    return in.colour * textureSample(picture, sampled, in.part);
}

@fragment
fn loaded(in: Corner) -> @location(0) vec4<f32> {
    let most = vec2<i32>(textureDimensions(picture)) - 1;
    let at = in.part * vec2<f32>(most + 1) - 0.5;
    let low = vec2<i32>(floor(at));
    let share = at - floor(at);
    let zero = vec2<i32>(0);
    let a = textureLoad(picture, clamp(low, zero, most), 0);
    let b = textureLoad(picture, clamp(low + vec2<i32>(1, 0), zero, most), 0);
    let c = textureLoad(picture, clamp(low + vec2<i32>(0, 1), zero, most), 0);
    let d = textureLoad(picture, clamp(low + 1, zero, most), 0);
    return in.colour * mix(mix(a, b, share.x), mix(c, d, share.x), share.y);
}
