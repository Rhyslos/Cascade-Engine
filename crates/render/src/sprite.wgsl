// Sprites: each a picture's rectangle, drawn as a quad in the world.
// Colours are written as they're stored (8-bit, sRGB-encoded), so the
// picture shows exactly the pixels it was given.

struct Camera {
    // x and y scale, then x and y offset, from world units to -1..1.
    to_clip: vec4<f32>,
};

@group(0) @binding(0) var<uniform> camera: Camera;
@group(1) @binding(0) var picture: texture_2d<f32>;
@group(1) @binding(1) var picture_sampler: sampler;

struct Instance {
    // Its feet (the quad's bottom middle) in the world, in units.
    @location(0) feet: vec2<f32>,
    // Its width and height in the world, in units.
    @location(1) size: vec2<f32>,
    // How it's turned about its feet: the cosine and sine of the angle.
    @location(2) turn: vec2<f32>,
    // The picture's part: left, top, right, bottom, from 0 to 1.
    @location(3) part: vec4<f32>,
    // Multiplied with each pixel: red, green, blue, see-through.
    @location(4) tint: vec4<f32>,
    // Laid over each pixel after the tint, by its own see-through.
    @location(5) flash: vec4<f32>,
    // 1 to add its light to what's behind, 0 to cover it; 2 more for a piece
    // of ribbon, whose corners are `feet`, `size`, `turn` and `flash.xy`, its
    // two ends as solid as `flash.zw`; 4 more for a shard, only the piece of
    // it between the four corners packed in `flash`, turned by the angle
    // `turn.x`, with a flash of its own: the colour packed in `turn.y`, and 8
    // more for each 255th of how much of it.
    @location(6) adds: f32,
};

struct Out {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) tint: vec4<f32>,
    @location(2) flash: vec4<f32>,
    @location(3) adds: f32,
    // The middles of the part's corner pixels: nothing is read past them, so
    // a tile never shows its neighbour in the set.
    @location(4) @interpolate(flat) inside: vec4<f32>,
};

@vertex
fn vs_main(@builtin(vertex_index) index: u32, sprite: Instance) -> Out {
    // Two triangles: 0 1 2, 2 1 3, over the corners
    // 0 bottom-left, 1 bottom-right, 2 top-left, 3 top-right.
    var corners = array<vec2<f32>, 6>(
        vec2(0.0, 0.0), vec2(1.0, 0.0), vec2(0.0, 1.0),
        vec2(0.0, 1.0), vec2(1.0, 0.0), vec2(1.0, 1.0),
    );
    var c = corners[index];
    var turn = sprite.turn;
    let is_shard = sprite.adds >= 4.0;
    if is_shard {
        var which = array<u32, 6>(0u, 1u, 2u, 2u, 1u, 3u);
        let both = sprite.flash[which[index]];
        let x = floor(both / 4096.0);
        c = vec2(x, both - x * 4096.0) / 4095.0;
        turn = vec2(cos(sprite.turn.x), sin(sprite.turn.x));
    }
    let local = vec2(c.x - 0.5, c.y) * sprite.size;
    let turned = vec2(
        local.x * turn.x - local.y * turn.y,
        local.x * turn.y + local.y * turn.x,
    );
    var world = sprite.feet + turned;
    var out: Out;
    out.tint = sprite.tint;
    out.flash = sprite.flash;
    out.adds = sprite.adds;
    if is_shard {
        let much = floor(sprite.adds / 8.0);
        let laid = u32(sprite.turn.y);
        let colour = vec3<f32>(vec3(laid >> 16u, laid >> 8u, laid) & vec3(255u));
        out.flash = vec4(colour, much) / 255.0;
        out.adds -= much * 8.0 + 4.0;
    } else if sprite.adds >= 2.0 {
        world = mix(
            mix(sprite.feet, sprite.size, c.x),
            mix(sprite.turn, sprite.flash.xy, c.x),
            c.y,
        );
        out.tint.a *= mix(sprite.flash.z, sprite.flash.w, c.y);
        out.flash = vec4(0.0);
        out.adds -= 2.0;
    }
    out.position = vec4(world * camera.to_clip.xy + camera.to_clip.zw, 0.0, 1.0);
    // The picture's top is its first row, and the quad's top is c.y = 1.
    out.uv = vec2(
        mix(sprite.part.x, sprite.part.z, c.x),
        mix(sprite.part.w, sprite.part.y, c.y),
    );
    let half_pixel = vec2(0.5) / vec2<f32>(textureDimensions(picture));
    let low = min(sprite.part.xy, sprite.part.zw) + half_pixel;
    let high = max(sprite.part.xy, sprite.part.zw) - half_pixel;
    out.inside = vec4(min(low, high), max(low, high));
    return out;
}

/// The pixel `colour` of the picture as `in` shows it.
fn shown(in: Out, read: vec4<f32>) -> vec4<f32> {
    let colour = read * in.tint;
    if colour.a <= 0.0 {
        discard;
    }
    let laid = mix(colour.rgb, in.flash.rgb, in.flash.a) * colour.a;
    return vec4(laid, colour.a * (1.0 - in.adds));
}

@fragment
fn fs_main(in: Out) -> @location(0) vec4<f32> {
    let uv = clamp(in.uv, in.inside.xy, in.inside.zw);
    // At its own size a picture is neither enlarged nor shrunk, and the card
    // takes it for either, pixel by pixel: a little less keeps it sharp.
    let across = dpdx(in.uv) * 0.98;
    let down = dpdy(in.uv) * 0.98;
    return shown(in, textureSampleGrad(picture, picture_sampler, uv, across, down));
}

// The same without a sampler, read by hand: for a computer that draws with its
// processor, where a sampler takes several times longer than all the rest.

/// The four pixels round `at` (in pixels), blended by how near each is.
fn blended(at: vec2<f32>, most: vec2<i32>) -> vec4<f32> {
    let begins = at - 0.5;
    let low = floor(begins);
    let share = begins - low;
    let first = clamp(vec2<i32>(low), vec2(0), most);
    let last = clamp(vec2<i32>(low) + 1, vec2(0), most);
    return mix(
        mix(textureLoad(picture, first, 0), textureLoad(picture, vec2(last.x, first.y), 0), share.x),
        mix(textureLoad(picture, vec2(first.x, last.y), 0), textureLoad(picture, last, 0), share.x),
        share.y,
    );
}

@fragment
fn fs_sharp_by_hand(in: Out) -> @location(0) vec4<f32> {
    let size = vec2<f32>(textureDimensions(picture));
    let at = clamp(in.uv, in.inside.xy, in.inside.zw) * size;
    let across = dpdx(in.uv) * size * 0.98;
    let down = dpdy(in.uv) * size * 0.98;
    let most = vec2<i32>(size) - 1;
    if max(dot(across, across), dot(down, down)) > 1.0 {
        return shown(in, blended(at, most));
    }
    return shown(in, textureLoad(picture, clamp(vec2<i32>(at), vec2(0), most), 0));
}

@fragment
fn fs_smooth_by_hand(in: Out) -> @location(0) vec4<f32> {
    let size = vec2<f32>(textureDimensions(picture));
    let at = clamp(in.uv, in.inside.xy, in.inside.zw) * size;
    return shown(in, blended(at, vec2<i32>(size) - 1));
}
