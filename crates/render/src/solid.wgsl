// Solid things in the light of a sun, with shadows, a sky and fog.

struct World {
    clip: mat4x4<f32>,
    // From the world to the sun's own picture of it.
    sun_clip: mat4x4<f32>,
    // The eye's place; and 1 if it's a flat view.
    eye: vec4<f32>,
    // The eye's right and up as far as the picture's edge goes one unit
    // ahead, and its forward.
    right: vec4<f32>,
    up: vec4<f32>,
    ahead: vec4<f32>,
    // Towards the sun; and how big one of its picture's dots is, in units.
    sun_way: vec4<f32>,
    sun: vec4<f32>,
    // The sky straight up and at its foot, as they're written; and the light
    // the ground gives back.
    top: vec4<f32>,
    foot: vec4<f32>,
    ground: vec4<f32>,
    // Where fog begins and is thickest, whether there's any, and how much a
    // dot of the sun's picture is of all of it.
    fog: vec4<f32>,
    // How wide a cell of the grid is, how high it lies and how far it goes;
    // and the colours of its lines through the middle.
    grid: vec4<f32>,
    grid_across: vec4<f32>,
    grid_forward: vec4<f32>,
    // Plain colours behind it all, in place of the sky: 1 if they are.
    behind_top: vec4<f32>,
    behind_foot: vec4<f32>,
    behind_under: vec4<f32>,
    // Rooms the sea doesn't come into, and how many: three rows each, from a
    // place in the world to how far in the room it is, 1 at its sides.
    dry_count: vec4<f32>,
    dry: array<vec4<f32>, 24>,
}

@group(0) @binding(0) var<uniform> world: World;
@group(1) @binding(0) var shadow: texture_depth_2d;
@group(1) @binding(1) var shadow_reader: sampler_comparison;

struct Skin {
    // Its colour as it's written, and how solid.
    colour: vec4<f32>,
    // The light it gives off, as it's written; and cut away where it's less
    // solid than this.
    glow: vec4<f32>,
    // How rough and how much like metal it is, how far its bumps lean, and 1
    // if the picture of the first two says where little light gets too.
    feel: vec4<f32>,
}

@group(2) @binding(0) var<uniform> skin: Skin;
@group(2) @binding(1) var picture: texture_2d<f32>;
@group(2) @binding(2) var picture_reader: sampler;
@group(2) @binding(3) var glowing: texture_2d<f32>;
@group(2) @binding(4) var glow_reader: sampler;
// Where little light gets, how rough it is and how much like metal.
@group(2) @binding(5) var feeling: texture_2d<f32>;
@group(2) @binding(6) var feel_reader: sampler;
// Which way its bumps lean.
@group(2) @binding(7) var bumps: texture_2d<f32>;
@group(2) @binding(8) var bump_reader: sampler;
// The same for the sun's picture, which has no shadows to read.
@group(1) @binding(0) var<uniform> cut_skin: Skin;
@group(1) @binding(1) var cut_picture: texture_2d<f32>;
@group(1) @binding(2) var cut_reader: sampler;

struct Solid {
    @location(0) at: vec3<f32>,
    @location(1) out: vec3<f32>,
    @location(2) colour: vec4<f32>,
    @location(3) x: vec3<f32>,
    @location(4) y: vec3<f32>,
    @location(5) z: vec3<f32>,
    @location(6) place: vec3<f32>,
    @location(7) tint: vec4<f32>,
    @location(8) on: vec2<f32>,
}

struct Seen {
    @builtin(position) clip: vec4<f32>,
    @location(0) at: vec3<f32>,
    @location(1) out: vec3<f32>,
    @location(2) colour: vec4<f32>,
    @location(3) on: vec2<f32>,
    // 1 for what isn't drawn in the dry rooms.
    @location(4) stays_out: f32,
}

fn placed(s: Solid) -> vec3<f32> {
    return s.x * s.at.x + s.y * s.at.y + s.z * s.at.z + s.place;
}

@vertex
fn vs_solid(s: Solid) -> Seen {
    var o: Seen;
    o.at = placed(s);
    // A side of something stretched leans the other way than it's stretched.
    let by = s.out / max(vec3(dot(s.x, s.x), dot(s.y, s.y), dot(s.z, s.z)), vec3(1.0e-12));
    o.out = s.x * by.x + s.y * by.y + s.z * by.z;
    o.colour = s.colour * vec4(s.tint.rgb, 1.0);
    o.stays_out = s.tint.a;
    o.on = s.on;
    o.clip = world.clip * vec4(o.at, 1.0);
    return o;
}

@vertex
fn vs_shadow(s: Solid) -> @builtin(position) vec4<f32> {
    return world.sun_clip * vec4(placed(s), 1.0);
}

struct InSun {
    @builtin(position) clip: vec4<f32>,
    @location(0) solid: f32,
    @location(1) on: vec2<f32>,
}

@vertex
fn vs_cut_shadow(s: Solid) -> InSun {
    var o: InSun;
    o.clip = world.sun_clip * vec4(placed(s), 1.0);
    o.solid = s.colour.a;
    o.on = s.on;
    return o;
}

@fragment
fn fs_cut_shadow(s: InSun) {
    let solid = textureSample(cut_picture, cut_reader, s.on).a * s.solid * cut_skin.colour.a;
    if solid < cut_skin.glow.w {
        discard;
    }
}

@vertex
fn vs_mask(s: Solid) -> @builtin(position) vec4<f32> {
    return world.clip * vec4(placed(s), 1.0);
}

@fragment
fn fs_mask() -> @location(0) vec4<f32> {
    return vec4(1.0);
}

// A colour as it's written, as light.
fn light_of(c: vec3<f32>) -> vec3<f32> {
    return select(pow((c + 0.055) / 1.055, vec3(2.4)), c / 12.92, c <= vec3(0.04045));
}

// Light as a colour the screen shows: bright light softly held back, so
// nothing's burnt out.
fn shown(light: vec3<f32>) -> vec3<f32> {
    let c = light * 1.12 / 0.6;
    let a = vec3(
        dot(vec3(0.59719, 0.35458, 0.04823), c),
        dot(vec3(0.07600, 0.90834, 0.01566), c),
        dot(vec3(0.02840, 0.13383, 0.83777), c),
    );
    let b = (a * (a + 0.0245786) - 0.000090537) / (a * (0.983729 * a + 0.4329510) + 0.238081);
    let d = clamp(vec3(
        dot(vec3(1.60475, -0.53108, -0.07367), b),
        dot(vec3(-0.10208, 1.10813, -0.00605), b),
        dot(vec3(-0.00327, -0.07276, 1.07602), b),
    ), vec3(0.0), vec3(1.0));
    return select(1.055 * pow(d, vec3(1.0 / 2.4)) - 0.055, d * 12.92, d <= vec3(0.0031308));
}

// The sky that way, as the screen shows it.
fn sky(way: vec3<f32>) -> vec3<f32> {
    let h = way.y;
    let up = mix(world.foot.rgb, world.top.rgb, pow(clamp(h * 1.5, 0.0, 1.0), 0.7));
    return select(world.foot.rgb, up, h > 0.0);
}

// How much of the sun gets to `at`, whose side is turned `out`: 0 to 1.
fn sunlit(at: vec3<f32>, out: vec3<f32>) -> f32 {
    // A little off the side, so it doesn't shade itself.
    let p = world.sun_clip * vec4(at + out * world.sun_way.w * 2.5, 1.0);
    let uv = vec2(p.x * 0.5 + 0.5, 0.5 - p.y * 0.5);
    let dot_size = world.fog.w;
    var lit = 0.0;
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            let by = vec2(f32(x), f32(y)) * dot_size;
            lit += textureSampleCompareLevel(shadow, shadow_reader, uv + by, p.z);
        }
    }
    // Past the edge of the sun's picture there are no shadows, and they fade
    // out before it.
    let edge = max(abs(p.x), abs(p.y));
    return mix(lit / 9.0, 1.0, smoothstep(0.85, 1.0, edge));
}

// The side of something turned `out`, as its bumps lean there.
fn leaning(s: Seen, out: vec3<f32>) -> vec3<f32> {
    if skin.feel.z <= 0.0 {
        return out;
    }
    let lean = textureSample(bumps, bump_reader, s.on).xyz * 2.0 - 1.0;
    // The ways the picture goes across and down on it, from how both change
    // from dot to dot.
    let p1 = dpdx(s.at);
    let p2 = dpdy(s.at);
    let u1 = dpdx(s.on);
    let u2 = dpdy(s.on);
    let a = cross(p2, out);
    let b = cross(out, p1);
    let hand = select(-1.0, 1.0, dot(p1, a) > 0.0);
    let across = (a * u1.x + b * u2.x) * hand;
    let down = (a * u1.y + b * u2.y) * hand;
    let long = max(dot(across, across), dot(down, down));
    if long <= 0.0 {
        return out;
    }
    let by = skin.feel.z / sqrt(long);
    return normalize(out * max(lean.z, 0.05) + across * lean.x * by - down * lean.y * by);
}

// The light from all round, seen in something `rough` that way.
fn mirrored(way: vec3<f32>, rough: f32) -> vec3<f32> {
    let soft = 0.02 + 0.98 * rough;
    let over = smoothstep(-soft, soft, way.y);
    let clear = light_of(sky(vec3(way.x, max(way.y, 0.001), way.z)));
    let blurred = light_of(mix(world.foot.rgb, world.top.rgb, 0.5));
    return mix(world.ground.rgb, mix(clear, blurred, rough), over);
}

// How lit skin of `colour`, given as light, is at a place seen.
fn seen_in_light(s: Seen, is_front: bool, colour: vec3<f32>, glow: vec3<f32>) -> vec3<f32> {
    let flat_out = normalize(s.out) * select(-1.0, 1.0, is_front);
    let out = leaning(s, flat_out);
    let feel = textureSample(feeling, feel_reader, s.on).rgb;
    let open = mix(1.0, feel.r, skin.feel.w);
    let metal = skin.feel.y * feel.b;
    // Bumps too fine to see one by one make it rougher, not sparkle.
    let by_x = dpdx(out);
    let by_y = dpdy(out);
    let fine = min(dot(by_x, by_x) + dot(by_y, by_y), 0.2);
    let rough = clamp(sqrt(pow(skin.feel.x * feel.g, 2.0) + fine), 0.05, 1.0);
    let to_eye = normalize(select(world.eye.xyz - s.at, -world.ahead.xyz, world.eye.w > 0.0));
    let seen_on = clamp(dot(out, to_eye), 0.001, 1.0);
    // What it sends straight back, looked at straight on, and what it scatters.
    let back = mix(vec3(0.04), colour, metal);
    let scatters = colour * (1.0 - metal);

    let facing = max(dot(out, world.sun_way.xyz), 0.0);
    var sun = 0.0;
    var shine = vec3(0.0);
    if facing > 0.0 && dot(flat_out, world.sun_way.xyz) > 0.0 {
        sun = facing * sunlit(s.at, flat_out);
        let middle = normalize(world.sun_way.xyz + to_eye);
        let nh = max(dot(out, middle), 0.0);
        let vh = max(dot(to_eye, middle), 0.0);
        let a = rough * rough;
        let d = (nh * a * a - nh) * nh + 1.0;
        // Pi's left out of it, as it is from the sun.
        let spread = a * a / (d * d);
        let shaded = 0.5 / mix(2.0 * facing * seen_on, facing + seen_on, a);
        shine = (back + (1.0 - back) * pow(1.0 - vh, 5.0)) * min(spread * shaded, 200.0);
    }
    let round = mix(world.ground.rgb, light_of(mix(world.foot.rgb, world.top.rgb, 0.5)), out.y * 0.5 + 0.5);
    // How much of what's all round it sends back, the more the flatter it's
    // looked along: a fit by Karis to the whole sum.
    let r = rough * vec4(-1.0, -0.0275, -0.572, 0.022) + vec4(1.0, 0.0425, 1.04, -0.04);
    let edge = min(r.x * r.x, exp2(-9.28 * seen_on)) * r.x + r.y;
    let sends = back * (-1.04 * edge + r.z) + max(1.04 * edge + r.w, 0.0);
    let light = (scatters + shine) * world.sun.rgb * sun
        + (scatters * round + sends * mirrored(reflect(-to_eye, out), rough)) * open
        + glow;
    var seen = shown(light);
    if world.fog.z > 0.0 {
        let by = s.at - world.eye.xyz;
        let far = length(by);
        let thick = smoothstep(world.fog.x, world.fog.y, far);
        seen = mix(seen, sky(vec3(by.x, max(by.y, 0.0), by.z) / max(far, 1.0e-3)), thick);
    }
    return seen;
}

// The colour of a skin there, as light, and how solid it is.
fn worn(s: Seen) -> vec4<f32> {
    let on = textureSample(picture, picture_reader, s.on);
    return vec4(
        on.rgb * light_of(s.colour.rgb) * light_of(skin.colour.rgb),
        on.a * s.colour.a * skin.colour.a,
    );
}

fn glow_of(s: Seen) -> vec3<f32> {
    return light_of(skin.glow.rgb) * textureSample(glowing, glow_reader, s.on).rgb;
}

@fragment
fn fs_solid(s: Seen, @builtin(front_facing) is_front: bool) -> @location(0) vec4<f32> {
    return vec4(seen_in_light(s, is_front, worn(s).rgb, glow_of(s)), 1.0);
}

@fragment
fn fs_cut(s: Seen, @builtin(front_facing) is_front: bool) -> @location(0) vec4<f32> {
    let own = worn(s);
    let glow = glow_of(s);
    if own.a < skin.glow.w {
        discard;
    }
    return vec4(seen_in_light(s, is_front, own.rgb, glow), 1.0);
}

@fragment
fn fs_clear(s: Seen, @builtin(front_facing) is_front: bool) -> @location(0) vec4<f32> {
    let own = worn(s);
    let seen = vec4(seen_in_light(s, is_front, own.rgb, glow_of(s)) * own.a, own.a);
    if s.stays_out > 0.5 && is_in_dry(s.at) {
        discard;
    }
    return seen;
}

// Whether a place is in a room the sea doesn't come into.
fn is_in_dry(at: vec3<f32>) -> bool {
    for (var n = 0; n < i32(world.dry_count.x); n++) {
        let p = vec4(at, 1.0);
        let far = vec3(dot(world.dry[n * 3], p), dot(world.dry[n * 3 + 1], p), dot(world.dry[n * 3 + 2], p));
        if all(abs(far) < vec3(1.0)) {
            return true;
        }
    }
    return false;
}

struct All {
    @builtin(position) clip: vec4<f32>,
    @location(0) at: vec2<f32>,
}

// One triangle over the whole picture.
@vertex
fn vs_all(@builtin(vertex_index) n: u32) -> All {
    var o: All;
    let p = vec2(f32((n << 1u) & 2u), f32(n & 2u)) * 2.0 - 1.0;
    o.at = p;
    o.clip = vec4(p, 0.0, 1.0);
    return o;
}

@fragment
fn fs_sky(a: All) -> @location(0) vec4<f32> {
    let is_flat = world.eye.w > 0.0;
    let way = normalize(world.ahead.xyz + world.right.xyz * a.at.x + world.up.xyz * a.at.y);
    if world.behind_top.w > 0.5 {
        if is_flat {
            return vec4(world.behind_under.rgb, 1.0);
        }
        // One clean step at the horizon, a pixel wide.
        let over = clamp(way.y / max(fwidth(way.y), 1.0e-6) + 0.5, 0.0, 1.0);
        let up = mix(world.behind_foot.rgb, world.behind_top.rgb, clamp(way.y * 1.6, 0.0, 1.0));
        return vec4(mix(world.behind_under.rgb, up, over), 1.0);
    }
    if is_flat {
        return vec4(world.foot.rgb, 1.0);
    }
    return vec4(sky(way), 1.0);
}

struct OnGrid {
    @builtin(position) clip: vec4<f32>,
    @location(0) at: vec2<f32>,
}

// The grid, round what's under the eye.
@vertex
fn vs_grid(@builtin(vertex_index) n: u32) -> OnGrid {
    var o: OnGrid;
    let corner = vec2(f32(n & 1u), f32((n >> 1u) & 1u)) * 2.0 - 1.0;
    o.at = world.eye.xz + corner * world.grid.z;
    o.clip = world.clip * vec4(o.at.x, world.grid.y, o.at.y, 1.0);
    // A hair nearer than what it lies on.
    o.clip.z += select(0.003 * o.clip.z, 0.00001, world.eye.w > 0.5);
    return o;
}

// How much of a line a point is on, for lines `cell` apart: those too close to
// tell apart are left out.
fn on_lines(at: vec2<f32>, wide: vec2<f32>, cell: f32) -> f32 {
    let dots = wide / cell;
    let off = abs(fract(at / cell - 0.5) - 0.5) / dots;
    let line = (1.0 - min(off, vec2(1.0))) * (1.0 - smoothstep(vec2(0.1), vec2(0.4), dots));
    return max(line.x, line.y);
}

@fragment
fn fs_grid(g: OnGrid) -> @location(0) vec4<f32> {
    let wide = max(fwidth(g.at), vec2(1.0e-6));
    let cell = world.grid.x;
    let fine = on_lines(g.at, wide, cell) * 0.09;
    let tenth = on_lines(g.at, wide, cell * 10.0) * 0.17;
    let hundredth = on_lines(g.at, wide, cell * 100.0) * 0.17;
    let see = max(fine, max(tenth, hundredth));
    let far = 1.0 - smoothstep(0.3, 1.0, length(g.at - world.eye.xz) / world.grid.z);
    var seen = vec4(vec3(see), see);
    // Across is where forward is 0, and the other way round.
    let axis = 1.0 - min(abs(g.at.yx) / wide.yx / 1.2, vec2(1.0));
    if max(axis.x, axis.y) > 0.0 {
        let is_across = axis.x >= axis.y;
        let by = 0.65 * max(axis.x, axis.y);
        let ink = select(world.grid_forward.rgb, world.grid_across.rgb, is_across);
        seen = seen * (1.0 - by) + vec4(ink * by, by);
    }
    return seen * far;
}

@group(0) @binding(0) var mask: texture_2d<f32>;
@group(0) @binding(1) var<uniform> outline: vec4<f32>;

// A line round whatever's in the mask, two pixels wide.
@fragment
fn fs_outline(a: All) -> @location(0) vec4<f32> {
    let here = vec2<i32>(a.clip.xy);
    if textureLoad(mask, here, 0).r > 0.5 {
        discard;
    }
    let most = vec2<i32>(textureDimensions(mask)) - 1;
    var near = 0.0;
    for (var y = -3; y <= 3; y++) {
        for (var x = -3; x <= 3; x++) {
            let far = length(vec2(f32(x), f32(y)));
            let share = clamp(outline.w + 0.5 - far, 0.0, 1.0);
            if share > near {
                let at = clamp(here + vec2(x, y), vec2(0), most);
                near = max(near, share * textureLoad(mask, at, 0).r);
            }
        }
    }
    return vec4(outline.rgb * near, near);
}
