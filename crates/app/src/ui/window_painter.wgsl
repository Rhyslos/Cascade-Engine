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
    return in.colour * textureSample(picture, sampled, in.part);
}

// The same without a sampler, read by hand: for a computer that draws with its
// processor, where a sampler takes several times longer than all the rest.
// What's only a colour is at the picture's very corner, which is white.

@fragment
fn sharp_by_hand(in: Corner) -> @location(0) vec4<f32> {
    if all(in.part <= vec2(0.0)) {
        return in.colour;
    }
    let size = vec2<i32>(textureDimensions(picture));
    let pixel = clamp(vec2<i32>(in.part * vec2<f32>(size)), vec2(0), size - 1);
    return in.colour * textureLoad(picture, pixel, 0);
}

@fragment
fn smooth_by_hand(in: Corner) -> @location(0) vec4<f32> {
    if all(in.part <= vec2(0.0)) {
        return in.colour;
    }
    let size = vec2<i32>(textureDimensions(picture));
    let begins = in.part * vec2<f32>(size) - 0.5;
    let low = floor(begins);
    let share = begins - low;
    let first = clamp(vec2<i32>(low), vec2(0), size - 1);
    let last = clamp(vec2<i32>(low) + 1, vec2(0), size - 1);
    return in.colour * mix(
        mix(textureLoad(picture, first, 0), textureLoad(picture, vec2(last.x, first.y), 0), share.x),
        mix(textureLoad(picture, vec2(first.x, last.y), 0), textureLoad(picture, last, 0), share.x),
        share.y,
    );
}
