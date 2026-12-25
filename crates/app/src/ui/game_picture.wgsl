// The game's picture put in a window: its pixels as they are, with nothing
// worked out for each that needn't be, as a computer without a graphics card
// does all of it by itself.

/// Where it goes, from -1 to 1 across the window: its left, top, right and
/// bottom.
@group(0) @binding(0) var<uniform> place: vec4<f32>;
@group(0) @binding(1) var picture: texture_2d<f32>;
@group(0) @binding(2) var smoothly: sampler;

struct Corner {
    @builtin(position) at: vec4<f32>,
    /// Across the picture and down it, 0 to 1.
    @location(0) part: vec2<f32>,
}

@vertex
fn corner(@builtin(vertex_index) n: u32) -> Corner {
    let part = vec2<f32>(f32(n & 1u), f32(n >> 1u));
    var out: Corner;
    out.at = vec4<f32>(mix(place.xy, place.zw, part), 0.0, 1.0);
    out.part = part;
    return out;
}

@fragment
fn sharp(in: Corner) -> @location(0) vec4<f32> {
    let size = textureDimensions(picture);
    let pixel = min(vec2<u32>(in.part * vec2<f32>(size)), size - 1u);
    return vec4<f32>(textureLoad(picture, pixel, 0).rgb, 1.0);
}

@fragment
fn smoothed(in: Corner) -> @location(0) vec4<f32> {
    return vec4<f32>(textureSampleLevel(picture, smoothly, in.part, 0.0).rgb, 1.0);
}
