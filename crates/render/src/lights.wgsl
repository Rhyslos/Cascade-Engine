// Lights over the dark. First each light's shape is added up in a picture
// that starts as dark as the level is; then that picture is multiplied
// over the level's.

struct Lit {
    @builtin(position) position: vec4<f32>,
    // From the light's middle, 1 at its reach.
    @location(0) out: vec2<f32>,
    @location(1) colour: vec3<f32>,
};

@vertex
fn vs_light(
    @location(0) position: vec2<f32>,
    @location(1) out: vec2<f32>,
    @location(2) colour: vec3<f32>,
) -> Lit {
    return Lit(vec4(position, 0.0, 1.0), out, colour);
}

@fragment
fn fs_light(in: Lit) -> @location(0) vec4<f32> {
    // A little over full in the middle, fading evenly to nothing.
    let bright = 1.25 * clamp(1.0 - length(in.out), 0.0, 1.0);
    return vec4(in.colour * bright, 1.0);
}

@group(0) @binding(0) var lights: texture_2d<f32>;

@vertex
fn vs_all(@builtin(vertex_index) index: u32) -> @builtin(position) vec4<f32> {
    // One triangle over the whole picture.
    let corner = vec2(f32((index << 1u) & 2u), f32(index & 2u));
    return vec4(corner * 2.0 - 1.0, 0.0, 1.0);
}

@fragment
fn fs_all(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
    return vec4(textureLoad(lights, vec2<i32>(at.xy), 0).rgb, 1.0);
}
