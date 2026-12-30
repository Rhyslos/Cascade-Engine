// Solid things in the light of a sun, with shadows, a sky and fog.

struct World {
    clip: mat4x4<f32>,
    // From the world to something else's picture of it: the sun's, a lamp's or the
    // eye's own.
    sun_clip: mat4x4<f32>,
    // The eye's place; and 1 if it's a flat view.
    eye: vec4<f32>,
    // The eye's right and up as far as the picture's edge goes one unit
    // ahead, and its forward.
    right: vec4<f32>,
    up: vec4<f32>,
    ahead: vec4<f32>,
    // Towards the sun; and 1 if how far off everything is is known.
    sun_way: vec4<f32>,
    sun: vec4<f32>,
    // The sky straight up and at its foot, as they're written; and the light
    // the ground gives back.
    top: vec4<f32>,
    foot: vec4<f32>,
    ground: vec4<f32>,
    // Where fog begins and is thickest, whether there's any, and how long water's
    // gone on moving.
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
    // The right and up of the sun's pictures; how many there are, how much of all of
    // them one is, across and down, and a dot of one.
    suns_right: vec4<f32>,
    suns_up: vec4<f32>,
    suns: vec4<f32>,
    // Of each: how far off its middle is, one over how far it reaches, and how big a
    // dot is; and how near it is for how far along, what's added, and its corner.
    sun_lies: array<vec4<f32>, 4>,
    sun_deep: array<vec4<f32>, 4>,
    // How dark corners are, how much of the picture's size the one of them is, and
    // what takes a depth to how far ahead it is.
    corners: vec4<f32>,
    // The colour, as light, of the water the eye's under, and one over how far is seen
    // in it: 0 for none.
    under: vec4<f32>,
}

@group(0) @binding(0) var<uniform> world: World;
// Where each hook puts what hangs on it: three rows beside each other, 256 hooks
// across.
@group(0) @binding(1) var hooks: texture_2d<f32>;
@group(1) @binding(0) var shadow: texture_depth_2d;
@group(1) @binding(1) var shadow_reader: sampler_comparison;

struct Lamp {
    // Where it is, and how far it reaches.
    at: vec4<f32>,
    // Its light, and its first picture of what's round it: under 0 for none.
    light: vec4<f32>,
    // The way it shines, and the cosine of half its cone.
    way: vec4<f32>,
    // One over how much of that is the soft edge, 1 for a cone, and how wide a dot
    // of its pictures is a metre off.
    more: vec4<f32>,
}

struct Lamps {
    // How many there are; where the first cells away end, and how many there are
    // each time that far again; and 1 for a flat view.
    head: vec4<f32>,
    // The picture's size in dots; how much of all the lamps' pictures one is, and a
    // dot of it.
    size: vec4<f32>,
    all: array<Lamp, 128>,
    faces: array<mat4x4<f32>, 64>,
}

@group(1) @binding(2) var<uniform> lamps: Lamps;
// Which lamps each part of what's seen may be lit by, a bit each: so many cells
// across, down and away.
@group(1) @binding(3) var<uniform> cells: array<vec4<u32>, 3456>;
@group(1) @binding(4) var lamp_shadows: texture_depth_2d;
// How far off what's seen is, and how open it is there: half as big as the picture.
@group(1) @binding(5) var far_off: texture_depth_2d;
@group(1) @binding(6) var opened: texture_2d<f32>;
const CELLS = vec3<f32>(16.0, 9.0, 24.0);

struct Skin {
    // Its colour as it's written, and how solid.
    colour: vec4<f32>,
    // The light it gives off, as it's written; and cut away where it's less
    // solid than this.
    glow: vec4<f32>,
    // How rough and how much like metal it is, how far its bumps lean, and 1
    // if the picture of the first two says where little light gets too.
    feel: vec4<f32>,
    // How many units wide one picture lies on it, whatever its size: 0 to lie
    // as the shape says.
    laid: vec4<f32>,
    // For water: how far into it is seen, how much foams and how much ripples.
    water: vec4<f32>,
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
    // Never past the edge of what it's on, where it'd be inside what's beside it.
    @location(0) @interpolate(perspective, centroid) at: vec3<f32>,
    @location(1) out: vec3<f32>,
    @location(2) colour: vec4<f32>,
    @location(3) on: vec2<f32>,
    // 1 for what isn't drawn in the dry rooms.
    @location(4) stays_out: f32,
    // Its place in the shape, as big as the shape is, and the way its side is
    // turned there.
    @location(5) own: vec3<f32>,
    @location(6) own_out: vec3<f32>,
}

// What a corner that bends hangs on.
struct Hold {
    @location(9) hooks: vec4<u32>,
    @location(10) shares: vec4<f32>,
    // Where its shape's first hook is.
    @location(11) first: u32,
}

// `s` where its hooks have it.
fn bent(s: Solid, h: Hold) -> Solid {
    var rows = array<vec4<f32>, 3>(vec4(0.0), vec4(0.0), vec4(0.0));
    for (var n = 0; n < 4; n++) {
        if h.shares[n] <= 0.0 {
            continue;
        }
        let hook = h.first + h.hooks[n];
        let at = vec2(3u * (hook % 256u), hook / 256u);
        rows[0] += textureLoad(hooks, at, 0) * h.shares[n];
        rows[1] += textureLoad(hooks, at + vec2(1u, 0u), 0) * h.shares[n];
        rows[2] += textureLoad(hooks, at + vec2(2u, 0u), 0) * h.shares[n];
    }
    var o = s;
    let at = vec4(s.at, 1.0);
    o.at = vec3(dot(rows[0], at), dot(rows[1], at), dot(rows[2], at));
    o.out = normalize(vec3(
        dot(rows[0].xyz, s.out),
        dot(rows[1].xyz, s.out),
        dot(rows[2].xyz, s.out),
    ));
    return o;
}

fn placed(s: Solid) -> vec3<f32> {
    return s.x * s.at.x + s.y * s.at.y + s.z * s.at.z + s.place;
}

@vertex
fn vs_solid(s: Solid) -> Seen {
    return seen(s, s.at, s.out);
}

@vertex
fn vs_solid_bent(s: Solid, h: Hold) -> Seen {
    // Its pictures lie on it as they did before it bent.
    return seen(bent(s, h), s.at, s.out);
}

// A corner as it's seen, that's at `own` in its shape and faces `own_out` there.
fn seen(s: Solid, own: vec3<f32>, own_out: vec3<f32>) -> Seen {
    var o: Seen;
    o.at = placed(s);
    // A side of something stretched leans the other way than it's stretched.
    let by = s.out / max(vec3(dot(s.x, s.x), dot(s.y, s.y), dot(s.z, s.z)), vec3(1.0e-12));
    o.out = s.x * by.x + s.y * by.y + s.z * by.z;
    o.colour = s.colour * vec4(s.tint.rgb, 1.0);
    o.stays_out = s.tint.a;
    o.on = s.on;
    let size = vec3(length(s.x), length(s.y), length(s.z));
    o.own = own * size;
    o.own_out = own_out / max(size, vec3(1.0e-6));
    o.clip = world.clip * vec4(o.at, 1.0);
    return o;
}

@vertex
fn vs_shadow(s: Solid) -> @builtin(position) vec4<f32> {
    return world.sun_clip * vec4(placed(s), 1.0);
}

@vertex
fn vs_shadow_bent(s: Solid, h: Hold) -> @builtin(position) vec4<f32> {
    return world.sun_clip * vec4(placed(bent(s, h)), 1.0);
}

struct InSun {
    @builtin(position) clip: vec4<f32>,
    @location(0) solid: f32,
    @location(1) on: vec2<f32>,
}

@vertex
fn vs_cut_shadow(s: Solid) -> InSun {
    return in_sun(s);
}

// Corners that aren't solid at all say where their picture lies, in units, and are.
fn lies_as_said(solid: f32) -> bool {
    return solid < 0.002;
}

fn solid_of(solid: f32) -> f32 {
    return select(solid, 1.0, lies_as_said(solid));
}

fn in_sun(s: Solid) -> InSun {
    var o: InSun;
    o.clip = world.sun_clip * vec4(placed(s), 1.0);
    o.solid = solid_of(s.colour.a);
    o.on = s.on;
    return o;
}

@vertex
fn vs_cut_shadow_bent(s: Solid, h: Hold) -> InSun {
    return in_sun(bent(s, h));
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

@vertex
fn vs_mask_bent(s: Solid, h: Hold) -> @builtin(position) vec4<f32> {
    return world.clip * vec4(placed(bent(s, h)), 1.0);
}

@fragment
fn fs_mask() -> @location(0) vec4<f32> {
    return vec4(1.0);
}

// Whether light's kept brighter than a screen shows, to be finished after: as its
// square root, in which it blends much as it's shown.
override is_kept_bright: bool = false;

// A colour, as it's written into the picture.
fn put(c: vec3<f32>) -> vec3<f32> {
    if is_kept_bright {
        return sqrt(unshown(c));
    }
    return c;
}

// The sky that way, as the screen shows it.
fn sky(way: vec3<f32>) -> vec3<f32> {
    let h = way.y;
    let up = mix(world.foot.rgb, world.top.rgb, pow(clamp(h * 1.5, 0.0, 1.0), 0.7));
    return select(world.foot.rgb, up, h > 0.0);
}

// How much of the sun gets to `at`, whose side is turned `out`, by its picture `n`;
// and how near that picture's edge it is, 1 being there.
fn sunlit_in(n: i32, at: vec3<f32>, out: vec3<f32>) -> vec2<f32> {
    let lies = world.sun_lies[n];
    let deep = world.sun_deep[n];
    // A little off the side, so it doesn't shade itself: more, the flatter light
    // falls along it.
    let flat = 1.0 - clamp(dot(out, world.sun_way.xyz), 0.0, 1.0);
    let p = at + out * lies.w * (1.0 + 2.0 * flat) + world.sun_way.xyz * lies.w;
    let on = vec2(dot(world.suns_right.xyz, p) + lies.x, dot(world.suns_up.xyz, p) + lies.y) * lies.z;
    let edge = max(abs(on.x), abs(on.y));
    if edge >= 1.0 {
        return vec2(1.0, edge);
    }
    let near = -dot(world.sun_way.xyz, p) * deep.x + deep.y;
    let own = (on * vec2(0.5, -0.5) + 0.5);
    let dot_size = world.suns.w;
    var lit = 0.0;
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            let by = clamp(own + vec2(f32(x), f32(y)) * dot_size, vec2(dot_size), vec2(1.0 - dot_size));
            lit += textureSampleCompareLevel(shadow, shadow_reader, deep.zw + by * world.suns.yz, near);
        }
    }
    return vec2(lit / 9.0, edge);
}

// The same by the sharpest of its pictures it's in, going over into the next at the
// edge. Past the last there are no shadows.
fn sunlit(at: vec3<f32>, out: vec3<f32>) -> f32 {
    let count = i32(world.suns.x);
    for (var n = 0; n < count; n++) {
        let one = sunlit_in(n, at, out);
        if one.y >= 1.0 {
            continue;
        }
        let over = smoothstep(0.85, 0.98, one.y);
        if over <= 0.0 {
            return one.x;
        }
        var next = 1.0;
        if n + 1 < count {
            next = sunlit_in(n + 1, at, out).x;
        }
        return mix(one.x, next, over);
    }
    return 1.0;
}

// How far ahead what's as deep as `d` is.
fn ahead_of(d: f32) -> f32 {
    if world.eye.w > 0.0 {
        return (0.5 - d) * world.corners.w;
    }
    return world.corners.w / max(d, 1.0e-10);
}

// How much of the light from all round gets to what's seen at a dot, that's at `at`.
fn open_at(clip: vec2<f32>, at: vec3<f32>) -> f32 {
    if world.corners.x <= 0.0 {
        return 1.0;
    }
    let ahead = dot(at - world.eye.xyz, world.ahead.xyz);
    let near = 0.05 * abs(ahead) + 0.02 + 3.0 * fwidth(ahead);
    let on = clip * world.corners.yz - 0.5;
    let low = floor(on);
    let by = on - low;
    let most = vec2<i32>(textureDimensions(opened)) - 1;
    var sum = 0.0;
    var all = 0.0;
    for (var n = 0; n < 4; n++) {
        let step = vec2(n & 1, n >> 1u);
        let to = clamp(vec2<i32>(low) + step, vec2(0), most);
        let far = ahead_of(textureLoad(far_off, to, 0));
        let beside = mix(1.0 - by, by, vec2<f32>(step));
        let share = beside.x * beside.y * max(1.0 - abs(far - ahead) / near, 0.0);
        sum += share * textureLoad(opened, to, 0).r;
        all += share;
    }
    if all < 0.01 {
        return 1.0;
    }
    let open = sum / all;
    return mix(1.0, open * sqrt(open), world.corners.x);
}

// Where on the pictures a place is, and how that changes from dot to dot.
struct On {
    at: vec2<f32>,
    by_x: vec2<f32>,
    by_y: vec2<f32>,
}

// What the pictures say of a place, all but its colour as numbers.
struct Worn {
    colour: vec4<f32>,
    glow: vec3<f32>,
    // How open to the light, how rough and how much like metal.
    feel: vec3<f32>,
    // The way its bumps lean there, in the world.
    out: vec3<f32>,
}

fn read_there(on: On, at_x: vec3<f32>, at_y: vec3<f32>, out: vec3<f32>) -> Worn {
    var w: Worn;
    w.colour = textureSampleGrad(picture, picture_reader, on.at, on.by_x, on.by_y);
    w.glow = textureSampleGrad(glowing, glow_reader, on.at, on.by_x, on.by_y).rgb;
    w.feel = textureSampleGrad(feeling, feel_reader, on.at, on.by_x, on.by_y).rgb;
    w.out = out;
    if skin.feel.z <= 0.0 {
        return w;
    }
    let lean = textureSampleGrad(bumps, bump_reader, on.at, on.by_x, on.by_y).xyz * 2.0 - 1.0;
    // The ways the picture goes across and down on it, from how both change
    // from dot to dot.
    let a = cross(at_y, out);
    let b = cross(out, at_x);
    let hand = select(-1.0, 1.0, dot(at_x, a) > 0.0);
    let across = (a * on.by_x.x + b * on.by_y.x) * hand;
    let down = (a * on.by_x.y + b * on.by_y.y) * hand;
    let long = max(dot(across, across), dot(down, down));
    if long > 0.0 {
        let by = skin.feel.z / sqrt(long);
        w.out = normalize(out * max(lean.z, 0.05) + across * lean.x * by - down * lean.y * by);
    }
    return w;
}

// What the skin's like there, its side being turned `out`: laid as the shape
// says, or straight onto each of its sides.
fn worn(s: Seen, out: vec3<f32>) -> Worn {
    let at_x = dpdx(s.at);
    let at_y = dpdy(s.at);
    var w: Worn;
    let on = s.on / select(skin.laid.x, 1.0, skin.laid.x <= 0.0);
    let on_x = dpdx(on);
    let on_y = dpdy(on);
    if skin.laid.x <= 0.0 || lies_as_said(s.colour.a) {
        w = read_there(On(on, on_x, on_y), at_x, at_y, out);
    } else {
        let p = s.own / skin.laid.x;
        let p_x = dpdx(p);
        let p_y = dpdy(p);
        // Which side a place is on, blended where it's between two.
        var share = pow(abs(normalize(s.own_out)), vec3(8.0));
        share = max(share / (share.x + share.y + share.z) - 0.02, vec3(0.0));
        share /= share.x + share.y + share.z;
        let to = select(vec3(-1.0), vec3(1.0), s.own_out > vec3(0.0));
        w.colour = vec4(0.0);
        w.glow = vec3(0.0);
        w.feel = vec3(0.0);
        w.out = vec3(0.0);
        for (var side = 0; side < 3; side++) {
            if share[side] <= 0.0 {
                continue;
            }
            var on: On;
            if side == 0 {
                let turn = vec2(to.x, -1.0);
                on = On(p.zy * turn, p_x.zy * turn, p_y.zy * turn);
            } else if side == 1 {
                let turn = vec2(1.0, -to.y);
                on = On(p.xz * turn, p_x.xz * turn, p_y.xz * turn);
            } else {
                let turn = vec2(-to.z, -1.0);
                on = On(p.xy * turn, p_x.xy * turn, p_y.xy * turn);
            }
            let one = read_there(on, at_x, at_y, out);
            w.colour += one.colour * share[side];
            w.glow += one.glow * share[side];
            w.feel += one.feel * share[side];
            w.out += one.out * share[side];
        }
        w.out = normalize(w.out);
    }
    w.colour *= vec4(light_of(s.colour.rgb) * light_of(skin.colour.rgb), solid_of(s.colour.a) * skin.colour.a);
    w.glow *= light_of(skin.glow.rgb);
    return w;
}

// The light from all round, seen in something `rough` that way.
fn mirrored(way: vec3<f32>, rough: f32) -> vec3<f32> {
    let soft = 0.02 + 0.98 * rough;
    let over = smoothstep(-soft, soft, way.y);
    let clear = light_of(sky(vec3(way.x, max(way.y, 0.001), way.z)));
    let blurred = light_of(mix(world.foot.rgb, world.top.rgb, 0.5));
    return mix(world.ground.rgb, mix(clear, blurred, rough), over);
}

// The way the side seen there is turned.
fn faced(s: Seen, is_front: bool) -> vec3<f32> {
    return normalize(s.out) * select(-1.0, 1.0, is_front);
}

// What light from one way comes to on a skin.
struct Falls {
    // The way its side is turned, and the way to the eye.
    out: vec3<f32>,
    to_eye: vec3<f32>,
    seen_on: f32,
    // What it scatters, and what it sends straight back, looked at straight on.
    scatters: vec3<f32>,
    back: vec3<f32>,
    rough: f32,
}

// How much of light that comes from `way` it sends to the eye.
fn sent(f: Falls, way: vec3<f32>) -> vec3<f32> {
    let facing = max(dot(f.out, way), 0.0);
    if facing <= 0.0 {
        return vec3(0.0);
    }
    let middle = normalize(way + f.to_eye);
    let nh = max(dot(f.out, middle), 0.0);
    let vh = max(dot(f.to_eye, middle), 0.0);
    let a = f.rough * f.rough;
    let d = (nh * a * a - nh) * nh + 1.0;
    // Pi's left out of it, as it is from the lights.
    let spread = a * a / (d * d);
    let shaded = 0.5 / mix(2.0 * facing * f.seen_on, facing + f.seen_on, a);
    let shine = (f.back + (1.0 - f.back) * pow(1.0 - vh, 5.0)) * min(spread * shaded, 200.0);
    return (f.scatters + shine) * facing;
}

// How much of the lamp's light gets to `at`, whose side is turned `out`.
fn lamplit(lamp: Lamp, at: vec3<f32>, out: vec3<f32>) -> f32 {
    let far = distance(at, lamp.at.xyz);
    // A little off the side, so it doesn't shade itself.
    let p = at + out * lamp.more.z * far * 2.5;
    var tile = i32(lamp.light.w);
    if lamp.more.y < 0.5 {
        let by = p - lamp.at.xyz;
        let long = abs(by);
        if long.x >= long.y && long.x >= long.z {
            tile += select(1, 0, by.x > 0.0);
        } else if long.y >= long.z {
            tile += select(3, 2, by.y > 0.0);
        } else {
            tile += select(5, 4, by.z > 0.0);
        }
    }
    let q = lamps.faces[tile] * vec4(p, 1.0);
    if q.w <= 0.0 {
        return 1.0;
    }
    let corner = vec2(f32(tile % 8), f32(tile / 8)) * lamps.size.z;
    let uv = corner + (q.xy / q.w * vec2(0.5, -0.5) + 0.5) * lamps.size.z;
    let dot_size = lamps.size.w;
    let low = corner + dot_size * 0.5;
    let high = corner + lamps.size.z - dot_size * 0.5;
    var lit = 0.0;
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            let on = clamp(uv + vec2(f32(x), f32(y)) * dot_size, low, high);
            lit += textureSampleCompareLevel(lamp_shadows, shadow_reader, on, q.z / q.w);
        }
    }
    return lit / 9.0;
}

// What all the lamps near a place seen come to on it.
fn by_lamps(s: Seen, f: Falls, flat_out: vec3<f32>) -> vec3<f32> {
    var sum = vec3(0.0);
    if lamps.head.x < 0.5 {
        return sum;
    }
    var near = vec4<u32>(0xffffffffu);
    if lamps.head.w < 0.5 {
        let away = dot(s.at - world.eye.xyz, world.ahead.xyz);
        let slice = clamp(floor(log(max(away, 0.01) / lamps.head.y) * lamps.head.z), 0.0, CELLS.z - 1.0);
        let on = clamp(floor(s.clip.xy / lamps.size.xy * CELLS.xy), vec2(0.0), CELLS.xy - 1.0);
        near = cells[u32((slice * CELLS.y + on.y) * CELLS.x + on.x)];
    }
    let count = u32(lamps.head.x);
    for (var word = 0u; word < 4u; word++) {
        var left = near[word];
        while left != 0u {
            let n = word * 32u + firstTrailingBit(left);
            left &= left - 1u;
            if n >= count {
                break;
            }
            let lamp = lamps.all[n];
            let by = lamp.at.xyz - s.at;
            let far = length(by);
            let share = far / lamp.at.w;
            if share >= 1.0 {
                continue;
            }
            let way = by / max(far, 1.0e-4);
            var lit = (1.0 - share * share * share * share);
            lit = lit * lit / max(far * far, 0.01);
            if lamp.more.y > 0.5 {
                let edge = clamp((dot(-way, lamp.way.xyz) - lamp.way.w) * lamp.more.x, 0.0, 1.0);
                lit *= edge * edge * (3.0 - 2.0 * edge);
            }
            if lit <= 0.0 || dot(flat_out, way) <= 0.0 {
                continue;
            }
            if lamp.light.w >= 0.0 {
                lit *= lamplit(lamp, s.at, flat_out);
            }
            sum += sent(f, way) * lamp.light.rgb * lit;
        }
    }
    return sum;
}

// How lit a skin that's like `w` is at a place seen, whose side is turned
// `flat_out`.
fn seen_in_light(s: Seen, w: Worn, flat_out: vec3<f32>) -> vec3<f32> {
    let colour = w.colour.rgb;
    let out = w.out;
    let feel = w.feel;
    let open = mix(1.0, feel.r, skin.feel.w) * open_at(s.clip.xy, s.at);
    let metal = skin.feel.y * feel.b;
    // Bumps too fine to see one by one make it rougher, not sparkle.
    let by_x = dpdx(out);
    let by_y = dpdy(out);
    let fine = min(dot(by_x, by_x) + dot(by_y, by_y), 0.2);
    let rough = clamp(sqrt(pow(skin.feel.x * feel.g, 2.0) + fine), 0.05, 1.0);
    let to_eye = normalize(select(world.eye.xyz - s.at, -world.ahead.xyz, world.eye.w > 0.0));
    let seen_on = clamp(dot(out, to_eye), 0.001, 1.0);
    let back = mix(vec3(0.04), colour, metal);
    let scatters = colour * (1.0 - metal);
    let falls = Falls(out, to_eye, seen_on, scatters, back, rough);

    var sun = vec3(0.0);
    let to_sun = world.sun_way.xyz;
    if dot(out, to_sun) > 0.0 && dot(flat_out, to_sun) > 0.0 {
        sun = sent(falls, to_sun) * sunlit(s.at, flat_out);
    }
    let round = mix(world.ground.rgb, light_of(mix(world.foot.rgb, world.top.rgb, 0.5)), out.y * 0.5 + 0.5);
    // How much of what's all round it sends back, the more the flatter it's
    // looked along: a fit by Karis to the whole sum.
    let r = rough * vec4(-1.0, -0.0275, -0.572, 0.022) + vec4(1.0, 0.0425, 1.04, -0.04);
    let edge = min(r.x * r.x, exp2(-9.28 * seen_on)) * r.x + r.y;
    let sends = back * (-1.04 * edge + r.z) + max(1.04 * edge + r.w, 0.0);
    let light = sun * world.sun.rgb
        + by_lamps(s, falls, flat_out)
        + (scatters * round + sends * mirrored(reflect(-to_eye, out), rough)) * open
        + w.glow;
    var seen = light;
    if is_kept_bright {
        seen = sqrt(max(light, vec3(0.0)));
    } else {
        seen = shown(light);
    }
    if world.fog.z > 0.0 {
        let by = s.at - world.eye.xyz;
        let far = length(by);
        let thick = smoothstep(world.fog.x, world.fog.y, far);
        seen = mix(seen, put(sky(vec3(by.x, max(by.y, 0.0), by.z) / max(far, 1.0e-3))), thick);
    }
    return in_water(seen, length(s.at - world.eye.xyz));
}

@fragment
fn fs_solid(s: Seen, @builtin(front_facing) is_front: bool) -> @location(0) vec4<f32> {
    let out = faced(s, is_front);
    return vec4(seen_in_light(s, worn(s, out), out), 1.0);
}

@fragment
fn fs_cut(s: Seen, @builtin(front_facing) is_front: bool) -> @location(0) vec4<f32> {
    let out = faced(s, is_front);
    let own = worn(s, out);
    let seen = seen_in_light(s, own, out);
    if own.colour.a < skin.glow.w {
        discard;
    }
    return vec4(seen, 1.0);
}

@fragment
fn fs_clear(s: Seen, @builtin(front_facing) is_front: bool) -> @location(0) vec4<f32> {
    let out = faced(s, is_front);
    let own = worn(s, out);
    let seen = vec4(seen_in_light(s, own, out) * own.colour.a, own.colour.a);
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

// Light in water, from the sky and the sun, sent back by what's in it.
fn water_lit(colour: vec3<f32>, sun: f32) -> vec3<f32> {
    let round = light_of(mix(world.foot.rgb, world.top.rgb, 0.5));
    return colour * (0.55 * round + world.sun.rgb * sun * 0.2 * max(world.sun_way.y, 0.0));
}

// `seen`, as it's written into the picture, `far` through the water the eye's under.
fn in_water(seen: vec3<f32>, far: f32) -> vec3<f32> {
    if world.under.w <= 0.0 {
        return seen;
    }
    var deep = water_lit(world.under.rgb, 1.0);
    if is_kept_bright {
        deep = sqrt(deep);
    } else {
        deep = shown(deep);
    }
    return mix(deep, seen, exp(-3.0 * far * world.under.w));
}

fn dice(p: vec2<f32>) -> f32 {
    let q = fract(vec3(p.xyx) * 0.1031);
    let r = q + dot(q, q.yzx + 33.33);
    return fract((r.x + r.y) * r.z);
}

// Soft patches, from 0 to 1.
fn patches(p: vec2<f32>) -> f32 {
    let cell = floor(p);
    let by = p - cell;
    let soft = by * by * (3.0 - 2.0 * by);
    return mix(
        mix(dice(cell), dice(cell + vec2(1.0, 0.0)), soft.x),
        mix(dice(cell + vec2(0.0, 1.0)), dice(cell + vec2(1.0, 1.0)), soft.x),
        soft.y,
    );
}

// How far small ripples lean the water at `p`, those a dot of the picture, `wide`,
// can show.
fn ripples(p: vec2<f32>, wide: f32) -> vec2<f32> {
    var leans = vec2(0.0);
    var long = 1.9;
    var way = vec2(0.8, 0.6);
    for (var n = 0; n < 7; n++) {
        // Shorter ones go slower.
        let k = 6.2831853 / long;
        let at = dot(way, p) * k - world.fog.w * sqrt(9.8 * k) + f32(n) * 1.7;
        let shows = clamp(long / max(wide, 1.0e-4) * 0.25 - 0.5, 0.0, 1.0);
        leans += way * cos(at) * shows * 0.06;
        long *= 0.68;
        way = vec2(way.x * -0.36 - way.y * 0.933, way.x * 0.933 - way.y * 0.36);
    }
    return leans;
}

// How far through the water seen at a dot what's behind it is, `ahead` being how far
// off its surface is: as long as it's seen into where that isn't known.
fn through_water(clip: vec2<f32>, ahead: f32) -> f32 {
    if world.sun_way.w < 0.5 {
        return skin.water.x * 0.3;
    }
    let on = clip * world.corners.yz - 0.5;
    let low = floor(on);
    let by = on - low;
    let most = vec2<i32>(textureDimensions(far_off)) - 1;
    var sum = 0.0;
    var all = 0.0;
    for (var n = 0; n < 4; n++) {
        let step = vec2(n & 1, n >> 1u);
        let far = ahead_of(textureLoad(far_off, clamp(vec2<i32>(low) + step, vec2(0), most), 0)) - ahead;
        let beside = mix(1.0 - by, by, vec2<f32>(step));
        // What's in front of it is beside it in the picture, not behind.
        let share = select(0.0, beside.x * beside.y + 1.0e-4, far > -0.02 * ahead);
        sum += max(far, 0.0) * share;
        all += share;
    }
    return sum / max(all, 1.0e-4);
}

@fragment
fn fs_water(s: Seen, @builtin(front_facing) is_front: bool) -> @location(0) vec4<f32> {
    let flat_out = faced(s, is_front);
    let far = length(s.at - world.eye.xyz);
    let ahead = dot(s.at - world.eye.xyz, world.ahead.xyz);
    let to_eye = normalize(select(world.eye.xyz - s.at, -world.ahead.xyz, world.eye.w > 0.0));
    let wide = length(fwidth(s.at));
    let is_top = abs(flat_out.y) > 0.4;
    let through = through_water(s.clip.xy, ahead) * select(far / max(ahead, 1.0e-3), 1.0, world.eye.w > 0.0);
    // Its far sides are seen only from in it: from over it there's no telling where it
    // ends.
    let is_far_side = !is_front && world.under.w <= 0.0;
    if is_far_side || (s.stays_out > 0.5 && is_in_dry(s.at)) {
        discard;
    }
    let colour = light_of(skin.colour.rgb) * s.colour.rgb;
    let lit = sunlit(s.at, flat_out);
    if !is_front {
        // From in it: up out of it, or out by its side, through all that's between.
        let deep = 1.0 - exp(-3.0 * far / skin.water.x);
        var from_under = water_lit(colour, lit);
        if is_kept_bright {
            from_under = sqrt(from_under);
        } else {
            from_under = shown(from_under);
        }
        // Looked along, it's a mirror of what's under it.
        let out = abs(dot(flat_out, to_eye));
        let hides = max(deep, select(0.0, 1.0 - smoothstep(0.55, 0.75, out), is_top));
        return vec4(from_under * hides, hides);
    }
    var out = flat_out;
    if is_top && skin.water.z > 0.0 {
        let leans = ripples(s.at.xz, wide) * skin.water.z;
        out = normalize(flat_out + vec3(-leans.x, 0.0, -leans.y));
        // Never turned from the eye.
        out = normalize(out + to_eye * max(0.02 - dot(out, to_eye), 0.0));
    }
    let seen_on = clamp(dot(out, to_eye), 0.001, 1.0);
    // How much it mirrors: little looked down into, all of it looked along.
    let mirrors = 0.02 + 0.98 * pow(1.0 - seen_on, 5.0);
    let hides = 1.0 - exp(-3.0 * through / skin.water.x);
    let rough = 0.06 + 0.12 * skin.water.z;
    let falls = Falls(out, to_eye, seen_on, colour * 0.5, vec3(0.02), rough);
    var glints = vec3(0.0);
    let to_sun = world.sun_way.xyz;
    if dot(out, to_sun) > 0.0 && lit > 0.0 {
        let shines = Falls(out, to_eye, seen_on, vec3(0.0), vec3(0.02), rough);
        glints = sent(shines, to_sun) * world.sun.rgb * lit;
    }
    glints += by_lamps(s, falls, flat_out);
    let mirrored_sky = mirrored(reflect(-to_eye, out), rough);

    // Foam where it's shallow, and where waves are steep.
    var foam = 0.0;
    if skin.water.y > 0.0 && is_top {
        let t = world.fog.w;
        let p = s.at.xz;
        let torn = patches(p * 5.0 + vec2(t * 0.35, t * 0.2)) * 0.6 + patches(p * 11.0 - vec2(t * 0.3, t * 0.45)) * 0.4;
        let down = through * max(abs(to_eye.y), 0.15);
        let shore = 1.0 - clamp(down / (0.45 * skin.water.y), 0.0, 1.0);
        let steep = smoothstep(0.93, 0.8, abs(flat_out.y)) * skin.water.y;
        let much = 0.8 * max(shore * world.sun_way.w, steep);
        let shows = clamp(0.4 / max(wide * 5.0, 1.0e-3), 0.0, 1.0);
        foam = mix(much * 0.6, smoothstep(1.0 - much, 1.15 - much, torn), shows) * step(0.001, much);
    }
    let body = water_lit(colour, lit) * hides * (1.0 - mirrors);
    var light = body + mirrored_sky * mirrors + glints;
    var solid = hides * (1.0 - mirrors) + mirrors;
    light = mix(light, water_lit(vec3(0.9), lit) * 2.0, foam);
    solid = mix(solid, 0.9, foam);
    // What glints isn't seen through.
    solid = clamp(max(solid, glints.g), 0.02, 1.0);
    light /= solid;
    var seen = light;
    if is_kept_bright {
        seen = sqrt(light);
    } else {
        seen = shown(light);
    }
    if world.fog.z > 0.0 {
        let by = s.at - world.eye.xyz;
        let thick = smoothstep(world.fog.x, world.fog.y, far);
        seen = mix(seen, put(sky(vec3(by.x, max(by.y, 0.0), by.z) / max(far, 1.0e-3))), thick);
        solid = mix(solid, 1.0, thick);
    }
    return vec4(seen * solid, solid);
}

@fragment
fn fs_sky(a: All) -> @location(0) vec4<f32> {
    let is_flat = world.eye.w > 0.0;
    let way = normalize(world.ahead.xyz + world.right.xyz * a.at.x + world.up.xyz * a.at.y);
    if world.behind_top.w > 0.5 {
        if is_flat {
            return vec4(put(world.behind_under.rgb), 1.0);
        }
        // One clean step at the horizon, a pixel wide.
        let over = clamp(way.y / max(fwidth(way.y), 1.0e-6) + 0.5, 0.0, 1.0);
        let up = mix(world.behind_foot.rgb, world.behind_top.rgb, clamp(way.y * 1.6, 0.0, 1.0));
        return vec4(put(mix(world.behind_under.rgb, up, over)), 1.0);
    }
    if is_flat {
        return vec4(put(world.foot.rgb), 1.0);
    }
    return vec4(put(sky(way)), 1.0);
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
