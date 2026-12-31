// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// The ground close to. The mesh gives each point the colour of the land and
// what it is made of. This lays turf, stones or sand over it, then the rock
// that comes through, then whatever roads run there, holes and all.

#import bevy_pbr::{
    forward_io::{VertexOutput, FragmentOutput},
    mesh_view_bindings::view,
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
}
#import tango::air::{Air, shaded}

// These four match `terrain.rs`.
struct Stretch {
    a: vec2<f32>,
    b: vec2<f32>,
    worn: vec2<f32>,
    half_width: f32,
    along: f32,
    kind: u32,
    first: u32,
    last: u32,
    yard: u32,
}
struct Hole {
    at: vec2<f32>,
    way: vec2<f32>,
    half: vec2<f32>,
    depth: f32,
    turn: f32,
}
const PLOT: f32 = 32.0;
const ACROSS: i32 = 128;
const DOWN: i32 = 176;

@group(#{MATERIAL_BIND_GROUP}) @binding(100) var<uniform> air: Air;
@group(#{MATERIAL_BIND_GROUP}) @binding(101) var grain: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(102) var grain_s: sampler;
@group(#{MATERIAL_BIND_GROUP}) @binding(103) var cloud: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(104) var cloud_s: sampler;
@group(#{MATERIAL_BIND_GROUP}) @binding(105) var cover: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(106) var cover_s: sampler;
@group(#{MATERIAL_BIND_GROUP}) @binding(107) var<storage, read> plots: array<vec2<u32>>;
@group(#{MATERIAL_BIND_GROUP}) @binding(108) var<storage, read> close: array<u32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(109) var<storage, read> stretches: array<Stretch>;
@group(#{MATERIAL_BIND_GROUP}) @binding(110) var<storage, read> holes: array<Hole>;

// What this island was grown from.
@group(#{MATERIAL_BIND_GROUP}) @binding(111) var<uniform> seed: u32;
// How far the ground slides under the lens while a frame is taken, x z, m.
@group(#{MATERIAL_BIND_GROUP}) @binding(112) var<uniform> slide: vec2<f32>;

// How wide the grain picture lies on the ground, m.
const TILE: f32 = 4.0;

// As light, not as the eye sees them.
const GRAVEL: vec3<f32> = vec3<f32>(0.205, 0.180, 0.143);
const DIRT: vec3<f32> = vec3<f32>(0.112, 0.070, 0.036);
const TAR: vec3<f32> = vec3<f32>(0.040, 0.041, 0.045);
const BLEACHED: vec3<f32> = vec3<f32>(0.086, 0.083, 0.078);
const PAINT: vec3<f32> = vec3<f32>(0.42, 0.40, 0.34);
const ROCK: vec3<f32> = vec3<f32>(0.060, 0.049, 0.038);
const LAVA: vec3<f32> = vec3<f32>(0.0165, 0.0160, 0.0175);
const LICHEN: vec3<f32> = vec3<f32>(0.135, 0.128, 0.088);

// Where on the nearest road of one kind a point is.
struct On {
    // how far in from its edge, m; far below 0 when there is none
    rim: f32,
    lateral: f32,
    along: f32,
    worn: f32,
    stretch: u32,
}

fn hash(p: vec2<f32>) -> vec2<f32> {
    let q = vec2<u32>(vec2<i32>(p) + vec2<i32>(1 << 20u));
    var h = (q.x * 0x9E3779B1u) ^ (q.y * 0x85EBCA77u);
    h = (h ^ (h >> 15u)) * 0x2C1B3C6Du;
    h = h ^ (h >> 13u);
    return vec2<f32>(f32(h & 0xffffu), f32(h >> 16u)) / 65535.0;
}

// `noise::noise` in `tango_core`, to the bit where it matters: the mats of
// the tundra are drawn here and the blades that grow in them there.
fn corner(at: vec2<i32>, seed: u32, d: vec2<f32>) -> f32 {
    let q = bitcast<vec2<u32>>(at);
    var h = (q.x * 0x9E3779B1u) ^ (q.y * 0x85EBCA77u) ^ (seed * 0xC2B2AE3Du);
    h ^= h >> 15u;
    h *= 0x2C1B3C6Du;
    h ^= h >> 12u;
    h *= 0x297A2D39u;
    h ^= h >> 15u;
    let turn = f32(h >> 8u) / 16777216.0 * 6.2831853;
    return cos(turn) * d.x + sin(turn) * d.y;
}

fn noise(p: vec2<f32>, seed: u32) -> f32 {
    let f = floor(p);
    let i = vec2<i32>(f);
    let d = p - f;
    let u = d * d * d * (d * (d * 6.0 - 15.0) + 10.0);
    let low = mix(corner(i, seed, d), corner(i + vec2<i32>(1, 0), seed, d - vec2<f32>(1.0, 0.0)), u.x);
    let high = mix(corner(i + vec2<i32>(0, 1), seed, d - vec2<f32>(0.0, 1.0)), corner(i + vec2<i32>(1, 1), seed, d - 1.0), u.x);
    return mix(low, high, u.y) * 1.5;
}

// Three octaves of it, leaving out what is too fine for a pixel to hold.
fn fbm(at: vec2<f32>, seed: u32, span: f32) -> f32 {
    var p = at;
    var sum = 0.0;
    var amp = 1.0;
    var size = span;
    for (var o = 0u; o < 3u; o++) {
        let show = 1.0 - smoothstep(0.25, 0.6, size);
        if show > 0.0 { sum += noise(p, seed + o * 131u) * amp * show; }
        amp *= 0.5;
        size *= 2.0;
        p = vec2<f32>(p.x * 1.6 - p.y * 1.2, p.x * 1.2 + p.y * 1.6);
    }
    return sum / 1.75;
}

fn eye(c: vec3<f32>) -> vec3<f32> { return pow(max(c, vec3<f32>(0.0)), vec3<f32>(1.0 / 2.2)); }

// What one pixel takes in of the ground: a step across the screen, a step down
// it, and what slides by meanwhile. Looked along, that is hardly wider than a
// crack one way and many times as long the other.
struct Foot {
    x: vec2<f32>,
    y: vec2<f32>,
}

// How long it is along `way`, m.
fn reach(foot: Foot, way: vec2<f32>) -> f32 {
    return abs(dot(foot.x, way)) + abs(dot(foot.y, way)) + abs(dot(slide, way));
}

// How much of a pixel `wide` across is on a line `half` to either side of
// nothing, when the middle of it is `off` from there. A line too thin to see
// goes faint. It must never come and go.
fn band(off: f32, half: f32, wide: f32) -> f32 {
    let w = max(wide, 0.4 * half);
    return max(min(off + 0.5 * w, half) - max(off - 0.5 * w, -half), 0.0) / w;
}

// How much of a pixel at `p`, in plates, is on the crack between two plates of
// old tar. `size` is that of a plate, m, and `half` how wide the crack is, in plates.
fn crack(p: vec2<f32>, size: f32, half: f32, foot: Foot) -> f32 {
    let cell = floor(p);
    let f = p - cell;
    var one = vec3<f32>(0.0, 0.0, 8.0);
    var two = one;
    for (var j = -1; j <= 1; j++) {
        for (var i = -1; i <= 1; i++) {
            let o = vec2<f32>(f32(i), f32(j));
            let to = f - (o + 0.1 + 0.8 * hash(cell + o));
            let d = length(to);
            if d < one.z { two = one; one = vec3<f32>(to, d); } else if d < two.z { two = vec3<f32>(to, d); }
        }
    }
    // Which way it is to the crack, and how fast it comes nearer.
    let way = two.xy / max(two.z, 0.001) - one.xy / max(one.z, 0.001);
    return band(two.z - one.z, half, reach(foot, way) / size);
}

// Metres of paint down the middle of the road from its start to `along`.
fn painted(along: f32) -> f32 { return floor(along / 5.0) * 2.0 + min(along - floor(along / 5.0) * 5.0, 2.0); }

// The step of a picture from one pixel to the next, with the slide in it. Close
// under the lens that would be a smear of fifty pixels, and stones that size do
// not shimmer: a few are enough there.
fn dragged(step: vec2<f32>, by: vec2<f32>) -> vec2<f32> {
    let k = dot(step, by) / max(length(step) * length(by), 1e-9);
    return step + by * k * abs(k) * min(1.0, 6.0 * length(step) / max(length(by), 1e-9));
}

// `Flaw::inside` in `tango_core`, for a hole: 0 outside .. 1 on the floor of it.
fn within(h: Hole, p: vec2<f32>) -> f32 {
    let off = p - h.at;
    let q = vec2<f32>(dot(off, h.way), h.way.x * off.y - h.way.y * off.x) / h.half;
    let r = length(q);
    if r > 1.25 || r < 0.001 { return f32(r < 1.0); }
    let a = atan2(q.y, q.x);
    let ragged = 1.0 + 0.13 * sin(3.0 * a + h.turn) + 0.08 * sin(5.0 * a - 2.0 * h.turn);
    return 1.0 - smoothstep(0.45, 1.0, r / ragged);
}

// What the point is made of so far: its colour, how much of each picture
// shows (turf, stones, sand, rock), and what smooths or tips it.
struct Made {
    c: vec3<f32>,
    w: vec4<f32>,
    tip: vec2<f32>,
    water: f32,
}

fn lay(m: Made, share: f32, c: vec3<f32>, w: vec4<f32>) -> Made {
    return Made(mix(m.c, c, share), mix(m.w, w, share), m.tip * (1.0 - share), m.water * (1.0 - share));
}

// The pictures as they lie on a wall, looked at from the side: the near and the
// large one, how high the near one stands a little along and a little up, and the slow patches.
struct Wall {
    a: vec4<f32>,
    b: vec4<f32>,
    along: vec4<f32>,
    up: vec4<f32>,
    slow: f32,
}

fn wall(q: vec2<f32>, qx: vec2<f32>, qy: vec2<f32>, by: f32) -> Wall {
    let e = 1.5 / 1024.0;
    let uv = q / TILE;
    let gx = dragged(qx / TILE, vec2<f32>(by, 0.0) / TILE);
    let gy = dragged(qy / TILE, vec2<f32>(by, 0.0) / TILE);
    let turn = mat2x2<f32>(0.8, 0.6, -0.6, 0.8);
    let large = turn * uv / 3.7;
    let lx = turn * gx / 3.7;
    let ly = turn * gy / 3.7;
    return Wall(
        textureSampleGrad(grain, grain_s, uv, gx, gy),
        textureSampleGrad(grain, grain_s, large, lx, ly),
        textureSampleGrad(grain, grain_s, uv + vec2<f32>(e, 0.0), gx, gy),
        textureSampleGrad(grain, grain_s, uv + vec2<f32>(0.0, e), gx, gy),
        textureSampleGrad(cloud, cloud_s, large / 6.0, lx / 6.0, ly / 6.0).r,
    );
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var pbr_input = pbr_input_from_standard_material(in, is_front);
    let at = in.world_position.xyz;
    let far = distance(at, view.world_position.xyz);
    let wet = air.cover.w;

    // Sheared by height, so that a steep bank is not one long smear.
    let p = at.xz + at.y * vec2<f32>(0.5, 0.35);
    let uv = p / TILE;
    let turned = vec2<f32>(p.x * 0.8 - p.y * 0.6, p.x * 0.6 + p.y * 0.8) / (TILE * 3.7);
    let e = 1.5 / 1024.0;
    let gx = dragged(dpdx(uv), slide / TILE);
    let gy = dragged(dpdy(uv), slide / TILE);
    var a = textureSampleGrad(grain, grain_s, uv, gx, gy);
    let ax = textureSampleGrad(grain, grain_s, uv + vec2<f32>(e, 0.0), gx, gy);
    let az = textureSampleGrad(grain, grain_s, uv + vec2<f32>(0.0, e), gx, gy);
    // The same again much larger, turned, so that the repeat never shows.
    let drag = vec2<f32>(slide.x * 0.8 - slide.y * 0.6, slide.x * 0.6 + slide.y * 0.8) / (TILE * 3.7);
    var b = textureSampleGrad(grain, grain_s, turned, dragged(dpdx(turned), drag), dragged(dpdy(turned), drag));
    // Slow patches a dozen metres over, for what no picture that small can do.
    var slow = textureSample(cloud, cloud_s, turned / 6.0).r;
    // How the pictures stand out: x and z from above, and all three ways on a wall.
    var rx = ax - a;
    var ry = vec4<f32>(0.0);
    var rz = az - a;
    // The shear undoes itself on a cliff that happens to lean its way, so where
    // it is steep they are laid on from whichever side it faces.
    let face = normalize(in.world_normal);
    let steep = 1.0 - smoothstep(0.62, 0.82, face.y);
    let step_x = dpdx(at);
    let step_y = dpdy(at);
    if steep > 0.0 {
        let east = smoothstep(0.35, 0.65, face.x * face.x / max(face.x * face.x + face.z * face.z, 1e-6));
        var s = Wall(vec4<f32>(0.0), vec4<f32>(0.0), vec4<f32>(0.0), vec4<f32>(0.0), 0.0);
        if east > 0.0 { s = wall(at.zy, step_x.zy, step_y.zy, slide.y); }
        let sz = (s.along - s.a) * east;
        var t = s;
        if east < 1.0 { t = wall(at.xy, step_x.xy, step_y.xy, slide.x); }
        let sx = (t.along - t.a) * (1.0 - east);
        rx = mix(rx, sx, steep);
        ry = mix(t.up - t.a, s.up - s.a, east) * steep;
        rz = mix(rz, sz, steep);
        a = mix(a, mix(t.a, s.a, east), steep);
        b = mix(b, mix(t.b, s.b, east), steep);
        slow = mix(slow, mix(t.slow, s.slow, east), steep);
    }
    // How much ground one pixel takes in, m.
    let span = clamp(max(length(fwidth(at.xz)), 0.001), 0.001, 8.0);
    let foot = Foot(dpdx(at.xz), dpdy(at.xz));

    // `World::planted`: crowberry, bilberry and lichen, in their own mats.
    var land = pbr_input.material.base_color.rgb;
    let own = in.uv_b.y;
    if own > 0.01 {
        let mat = fbm(at.xz / 9.0, seed ^ 62u, span / 9.0) + 0.3 * noise(at.xz / 61.0, seed ^ 53u);
        let rust = fbm(at.xz / 21.0, seed ^ 63u, span / 21.0) + 0.2 * smoothstep(40.0, 230.0, at.y);
        var seen = eye(land);
        // Leaves fray where one mat meets the next.
        let frayed = mat + (a.r - 0.5) * 0.25 + (b.r - 0.5) * 0.3;
        seen = mix(seen, vec3<f32>(0.53, 0.52, 0.37), smoothstep(0.16, 0.52, -frayed) * 0.4 * own);
        seen = mix(seen, vec3<f32>(0.44, 0.325, 0.185), smoothstep(0.08, 0.46, rust + (b.r - 0.5) * 0.3) * 0.45 * own);
        seen = mix(seen, vec3<f32>(0.24, 0.25, 0.135), smoothstep(0.03, 0.36, frayed) * 0.6 * own);
        land = pow(seen, vec3<f32>(2.2));
    }

    var m = Made(land * (0.86 + 0.28 * slow),vec4<f32>(in.uv.x, in.uv.y, in.uv_b.x, 0.0), vec2<f32>(0.0), 0.0);

    // Bare rock, sharp at the edge where the turf gives out, with lichen on
    // its shoulders and moss holding on where it lies flat.
    let stone = in.color.a;
    if stone > 0.02 {
        let soft = 0.06 + 0.25 * smoothstep(0.05, 1.5, span);
        let share = smoothstep(0.5 - soft, 0.5 + soft, stone + ((a.a - a.r) * 0.35 + (b.a - 0.5) * 0.5) * (1.0 - abs(2.0 * stone - 1.0)));
        // `World::under` is next to black where it is lava and nowhere else.
        let young = 1.0 - smoothstep(0.009, 0.017, pbr_input.material.base_color.g);
        var c = mix(ROCK, LAVA, young) * (0.7 + 0.75 * slow);
        c = mix(c, LICHEN, (0.55 - 0.4 * young) * smoothstep(0.56, 0.72, b.a + (a.a - 0.5) * 0.3));
        c = mix(c, mix(land * 0.75, vec3<f32>(0.075, 0.085, 0.04), young), 0.6 * smoothstep(0.55, 0.7, b.r + (a.r - 0.5) * 0.4) * smoothstep(0.8, 0.95, pbr_input.N.y));
        m = lay(m, share, c, vec4<f32>(0.0, 0.0, 0.0, 1.0));
    }

    // The nearest road of each kind. The better made lies over the worse.
    var on: array<On, 3>;
    for (var k = 0; k < 3; k++) { on[k] = On(-100.0, 0.0, 0.0, 0.0, 0u); }
    let plot = vec2<i32>(floor(at.xz / PLOT));
    var any = false;
    if all(plot >= vec2<i32>(0)) && plot.x < ACROSS && plot.y < DOWN {
        let list = plots[plot.y * ACROSS + plot.x];
        for (var i = list.x; i < list.y; i++) {
            let id = close[i];
            let s = stretches[id];
            let ab = s.b - s.a;
            let long = length(ab);
            let ap = at.xz - s.a;
            let t = clamp(dot(ap, ab) / (long * long), 0.0, 1.0);
            let rim = s.half_width - distance(ap, ab * t);
            if rim > on[s.kind].rim {
                on[s.kind] = On(rim, (ab.x * ap.y - ab.y * ap.x) / long, s.along + t * long, mix(s.worn.x, s.worn.y, t), id);
                any = any || rim > -1.0;
            }
        }
    }
    if any {
        // Stones lie among the blades at a road's edge in place of a blur.
        let fray = (b.g - 0.5) * 0.9 + (a.g - a.r) * 0.3;
        for (var k = 0u; k < 3u; k++) {
            let o = on[k];
            let soft = max(0.1 + 0.8 * length(slide), span * 0.6);
            let share = smoothstep(0.27 - soft, 0.27 + soft, o.rim + fray * (1.0 - smoothstep(0.3, 2.0, span)));
            if share <= 0.0 { continue; }
            let s = stretches[o.stretch];
            let off = abs(o.lateral);
            var c: vec3<f32>;
            var w: vec4<f32>;
            if k == 0u {
                // Two ruts, with what will grow holding on between them. A path
                // is narrower than a cart, and bare down the middle.
                let rut = 1.0 - smoothstep(0.1, 0.34, select(abs(off - 0.62), off, s.half_width < 1.0));
                c = DIRT * mix(1.18, 0.72, rut) * (0.8 + 0.4 * slow);
                let crown = (1.0 - rut) * (0.25 + 0.5 * smoothstep(0.4, 0.65, b.r + (a.r - 0.5) * 0.4));
                c = mix(c, m.c * 0.9, crown);
                w = vec4<f32>(crown * 0.8, 0.5 * (1.0 - crown), 0.5, 0.0);
            } else if k == 1u {
                // `paving::packed`: pale and firm in the wheel lines, dark
                // and loose on the crown and along the sides.
                let q = (off - 0.8) / 0.34;
                let line = exp(-q * q);
                let firm = select(mix(-(0.35 + 0.65 * o.worn), 1.0 - 0.35 * o.worn, line), 0.3, s.yard > 0u);
                c = GRAVEL * (1.0 + 0.3 * firm) * (0.86 + 0.28 * slow);
                // Earth shows through where the stones have been thrown off.
                c = mix(c, DIRT * 1.9, 0.5 * max(firm, 0.0) * o.worn * smoothstep(0.42, 0.62, b.b));
                w = vec4<f32>(0.0, 0.8 - 0.4 * firm, 0.25 * max(firm, 0.0), 0.0);
            } else {
                // Tar goes grey with the years and polished under the wheels.
                let line = 1.0 - smoothstep(0.15, 0.55, abs(off - 0.8));
                let age = clamp(o.worn + (slow - 0.5) * 0.35, 0.0, 1.0);
                c = mix(TAR, BLEACHED, 0.25 + 0.75 * age) * (1.0 - 0.14 * line);
                w = vec4<f32>(0.0, 0.22 + 0.25 * age, 0.3, 0.0);
                // Past this the plates are smaller than a pixel is long.
                let whole = 1.0 - smoothstep(0.3, 1.2, span);
                if whole > 0.0 {
                    let bend = vec2<f32>(noise(at.xz * 1.7, 5u), noise(at.xz * 1.7, 6u)) + 0.3 * vec2<f32>(noise(at.xz * 7.0, 7u), noise(at.xz * 7.0, 8u));
                    let bent = at.xz + bend * 0.22;
                    // Long wandering cracks anywhere, plates where it is far gone.
                    let split = crack(bent / 2.6, 2.6, 0.008, foot);
                    let gone = smoothstep(0.5, 0.75, o.worn + 0.45 * noise(at.xz / 2.4, 9u));
                    var plates = 0.0;
                    if gone > 0.0 && span < 0.25 { plates = crack(bent / 0.34, 0.34, 0.036, foot) * gone * (1.0 - smoothstep(0.08, 0.25, span)); }
                    c *= 1.0 - 0.7 * whole * max(split * smoothstep(0.1, 0.4, age), 0.8 * plates);
                }
                // What is left of the line down the middle.
                if s.yard == 0u && s.half_width > 2.5 {
                    let down = normalize(s.b - s.a);
                    let long = max(reach(foot, down), 0.06);
                    let dash = (painted(o.along + 0.5 * long) - painted(o.along - 0.5 * long)) / long;
                    let paint = dash * band(off, 0.0625, max(reach(foot, vec2<f32>(-down.y, down.x)), 0.015));
                    c = mix(c, PAINT, paint * smoothstep(age * 0.55, age * 0.55 + 0.25, a.b * 0.5 + b.g * 0.5 + 0.12));
                }
                // Grit washes up along the sides.
                let grit = (1.0 - smoothstep(0.25, 0.85, o.rim + (b.g - 0.5) * 0.8)) * 0.65;
                c = mix(c, GRAVEL * 0.85, grit);
                w = mix(w, vec4<f32>(0.0, 0.9, 0.0, 0.0), grit);
            }
            var tip = vec2<f32>(0.0);
            var water = 0.0;
            for (var i = s.first; i < s.last; i++) {
                let h = holes[i];
                if distance(at.xz, h.at) > length(h.half) * 1.3 { continue; }
                if h.depth < 0.0 {
                    // Newer tar, with a bead of it run round the edge.
                    let to = at.xz - h.at;
                    let side = vec2<f32>(-h.way.y, h.way.x);
                    let out = abs(vec2<f32>(dot(to, h.way), dot(to, side)));
                    let wide = max(vec2<f32>(reach(foot, h.way), reach(foot, side)), vec2<f32>(0.02));
                    let laid = band(out.x, h.half.x, wide.x) * band(out.y, h.half.y, wide.y);
                    let bead = max(band(out.x - h.half.x + 0.025, 0.02, wide.x), band(out.y - h.half.y + 0.025, 0.02, wide.y));
                    c = mix(c, TAR * 1.05 * (1.0 - 0.4 * bead), laid);
                    w = mix(w, vec4<f32>(0.0, 0.2, 0.45, 0.0), laid);
                    continue;
                }
                let deep = within(h, at.xz);
                let d = 0.02;
                let slope = vec2<f32>(within(h, at.xz + vec2<f32>(d, 0.0)), within(h, at.xz + vec2<f32>(0.0, d))) - deep;
                tip -= slope * h.depth / d * 0.8;
                // Tar breaks off in a clean edge over the stones beneath it.
                let bare = select(deep, smoothstep(0.12, 0.3, deep), k == 2u);
                c = mix(c, mix(GRAVEL * 0.62, DIRT * 0.9, deep * 0.6), bare * 0.9);
                w = mix(w, vec4<f32>(0.0, 1.0, 0.0, 0.0), bare);
                // Rain stands in it, higher the wetter the day.
                let full = smoothstep(0.35, 0.9, wet);
                water = max(water, smoothstep(0.0, 0.12, deep - (1.0 - 0.8 * full)) * step(0.01, full));
            }
            m = lay(m, share, c, w);
            m.tip += tip * share;
            m.water = max(m.water, water * share);
        }
    }

    // Each stuff in the share that shows here.
    var c = m.c;
    let w = m.w;
    let h = dot(w, a - 0.5) * 0.75 + dot(w, b - 0.5) * 0.45;
    let bite = dot(w, vec4<f32>(1.75, 1.7, 0.75, 1.5));
    c *= clamp(1.0 + h * bite, 0.25, 2.0);

    // Dead straw in the lee of the green, and cool stones among warm ones.
    let thatch = w.x * smoothstep(0.52, 0.72, b.r + (a.r - 0.5) * 0.5);
    c = mix(c, c * vec3<f32>(1.35, 1.08, 0.8), thatch * 0.6);
    c = mix(c, c * vec3<f32>(0.86, 0.96, 1.12), w.y * smoothstep(0.45, 0.65, b.b + (a.g - 0.5) * 0.7));

    let slope = vec3<f32>(dot(w, rx), dot(w, ry), dot(w, rz)) * dot(w, vec4<f32>(0.9, 1.5, 0.8, 1.5));
    // Skimmed by the eye only the tops show, and lamps a hand's breadth up
    // skim everything: full relief there is nothing but black cracks.
    let skim = 0.12 + 1.48 * smoothstep(0.05, 0.5, dot(pbr_input.N, pbr_input.V));
    let relief = skim * mix(0.16, 1.0, air.sun.w * (1.0 - 0.5 * wet));
    let flat_n = pbr_input.N;
    pbr_input.N = normalize(pbr_input.N - slope * relief - vec3<f32>(m.tip.x, 0.0, m.tip.y));
    // Water stands in the low places first.
    pbr_input.material.perceptual_roughness = clamp(pbr_input.material.perceptual_roughness - wet * 0.14 * (w.y + w.z) * (1.0 - smoothstep(0.35, 0.65, a.g)), 0.2, 1.0);

    // Wet blades scatter what bare wet ground would mirror.
    pbr_input.material.reflectance *= 1.0 - 0.8 * w.x;

    if m.water > 0.0 {
        // A puddle is level, dark looked down on, and the sky looked along.
        let level = normalize(mix(flat_n, vec3<f32>(0.0, 1.0, 0.0), 0.8));
        pbr_input.N = normalize(mix(pbr_input.N, level, m.water));
        let along = pow(1.0 - clamp(dot(level, pbr_input.V), 0.0, 1.0), 4.0);
        let sky = vec3<f32>(0.34, 0.41, 0.48) * air.sun.w;
        c = mix(c, mix(c * 0.4, sky, 0.12 + 0.75 * along), m.water);
        pbr_input.material.perceptual_roughness = mix(pbr_input.material.perceptual_roughness, 0.12, m.water);
        pbr_input.material.reflectance = mix(pbr_input.material.reflectance, vec3<f32>(0.5), m.water);
    }

    // Between the tides, wherever the sea has got to. (`Land::stone` is the
    // skerries there: the weed grows on those.)
    if at.y < 1.1 && at.y > -9.0 {
        let sea = air.wind.z;
        let over = at.y - sea;
        let rough = noise(at.xz / 6.5, 71u) + 0.5 * noise(at.xz / 2.1, 72u);
        // Up to the last high water it is still wet, and shines by the edge.
        let damp = 1.0 - smoothstep(0.02, 0.3, at.y + 0.1 * rough);
        c *= 1.0 - 0.34 * damp * (1.0 - 0.8 * wet);
        let sheen = damp * (1.0 - smoothstep(0.02, 0.5, over)) * (1.0 - 0.8 * w.y);
        pbr_input.material.perceptual_roughness = mix(pbr_input.material.perceptual_roughness, 0.3, sheen * 0.8);
        pbr_input.material.reflectance = mix(pbr_input.material.reflectance, vec3<f32>(0.4), sheen * 0.7);
        pbr_input.N = normalize(mix(pbr_input.N, flat_n, sheen * 0.6));
        // Weed on the ledges, thicker the further down they lie.
        let clump = noise(at.xz / 1.3, 73u) + 0.6 * noise(at.xz / 0.45, 74u) * (1.0 - smoothstep(0.1, 0.4, span));
        let hold = smoothstep(0.3, 0.7, stone + (b.r - 0.5) * 0.5) * (1.0 - smoothstep(-0.7, -0.05, at.y + 0.3 * rough));
        let weed = hold * smoothstep(-0.3, 0.25, clump + rough * 0.4 + hold * 0.25);
        c = mix(c, mix(vec3<f32>(0.016, 0.018, 0.006), vec3<f32>(0.062, 0.046, 0.013), clamp(a.r * 0.6 + 0.35 * clump + 0.2, 0.0, 1.0)), weed * 0.88);
        // What the last one left along the top of the beach.
        let line = at.y - 0.13 - 0.07 * rough;
        let left = exp(-line * line / 0.0016) * smoothstep(0.42, 0.62, b.r + (a.r - 0.5) * 0.7);
        c = mix(c, vec3<f32>(0.022, 0.019, 0.010), left * 0.8 * (1.0 - w.y));
        // Foam where the sea laps, about as wide on any slope.
        let steep = clamp(length(flat_n.xz) / max(flat_n.y, 0.2), 0.012, 0.4);
        let lap = sin(air.drift.z * 0.55 + rough * 2.6) * 0.5 + 0.5;
        let edge = (over - 0.02) / steep - lap * 0.9 - rough * 0.35;
        let band = exp(-edge * edge / (0.1 + span * span * 2.0)) + 0.35 * exp(-(edge + 1.6) * (edge + 1.6) / 0.35);
        let foam = band * smoothstep(0.3, 0.62, b.g + (a.b - 0.5) * 0.5 + 0.25 * rough + 0.08);
        // It comes in thick here and thin there, and never all along at once.
        let run = smoothstep(-0.35, 0.4, noise(at.xz / 17.0 + vec2<f32>(air.drift.z * 0.02, 0.0), 75u));
        c = mix(c, vec3<f32>(0.70, 0.76, 0.78), clamp(foam, 0.0, 0.85) * (0.25 + 0.75 * run) / (1.0 + span * 0.8));
    }

    let gloom = shaded(air, at, cover, cover_s, cloud, cloud_s);
    pbr_input.material.base_color = vec4<f32>(c, 1.0);
    var out: FragmentOutput;
    out.color = apply_pbr_lighting(pbr_input);
    out.color = vec4<f32>(out.color.rgb * mix(vec3<f32>(1.0), vec3<f32>(0.60, 0.66, 0.76), gloom * air.sun.w * (1.0 - 0.75 * air.drift.w)), 1.0);
    out.color = main_pass_post_lighting_processing(pbr_input, out.color);
    return out;
}
