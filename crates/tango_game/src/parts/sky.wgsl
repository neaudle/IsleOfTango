// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// The sky, on one triangle behind everything: the blue, the sun, the stars, and
// cloud with depth to it, all in the place the weather says it is.

#import bevy_pbr::{
    forward_io::{VertexOutput, FragmentOutput},
    mesh_view_bindings::view,
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::main_pass_post_lighting_processing,
}
#import tango::air::{Air, BASE, DEEP, bank, covered}

struct Paint {
    zenith: vec4<f32>,
    // alpha: how far fog has closed in
    horizon: vec4<f32>,
    // alpha: how much rain there is
    haze: vec4<f32>,
    // alpha: how near dusk it is
    glow: vec4<f32>,
}

@group(#{MATERIAL_BIND_GROUP}) @binding(99) var<uniform> paint: Paint;
@group(#{MATERIAL_BIND_GROUP}) @binding(100) var<uniform> air: Air;
@group(#{MATERIAL_BIND_GROUP}) @binding(103) var cloud: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(104) var cloud_s: sampler;
@group(#{MATERIAL_BIND_GROUP}) @binding(105) var cover: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(106) var cover_s: sampler;

@group(#{MATERIAL_BIND_GROUP}) @binding(107) var puffs: texture_3d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(108) var puffs_s: sampler;

// The most looks along the way through the cloud, and the furthest that way goes, m.
const STEPS: i32 = 112;
const REACH: f32 = 14000.0;
// The most the lumps change over a metre, and the most everything else does.
const LUMPY: f32 = 0.0075;
const SMOOTH: f32 = 0.0035;
// How wide the two sizes of puff are before they repeat, m. Both go into
// `MASS`, where the drift wraps, a whole number of times.
const PUFF: f32 = 1800.0;
const CURL: f32 = 450.0;
// How far the lumps stand out at the most, and how wide a pixel is a metre off.
const PROUD: f32 = 0.44;
const PIXEL: f32 = 0.0013;

fn hash(p: vec3<f32>) -> f32 {
    var q = fract(p * 0.1031);
    q += dot(q, q.zyx + 31.32);
    return fract((q.x + q.y) * q.z);
}

fn stars(d: vec3<f32>) -> f32 {
    let g = d * 170.0;
    let cell = floor(g);
    let r = hash(cell);
    let off = length(fract(g) - 0.5);
    return step(0.985, r) * (1.0 - smoothstep(0.05, 0.32, off)) * (0.3 + 0.7 * hash(cell + 7.0));
}

// How far inside a cloud a point is, more than nothing being cloud, and how far
// inside it could be with every lump there standing out as far as they do.
// `fine` is the smallest shape worth having, m.
fn inside(p: vec3<f32>, fine: f32) -> vec2<f32> {
    let q = vec3<f32>(p.x - air.drift.x, p.y, p.z - air.drift.y);
    let big = textureSampleLevel(puffs, puffs_s, q / PUFF, log2(max(fine * 64.0 / PUFF, 1.0))).r - 0.5;
    let small = textureSampleLevel(puffs, puffs_s, q / CURL, log2(max(fine * 64.0 / CURL, 1.0))).r - 0.5;
    let much = covered(air, p.xz, cover, cover_s);
    // The lumps push the whole wall about, or it would go straight up from the
    // edge of the shadow like a cut cake.
    let over = bank(air, p.xz + vec2<f32>(big, -big) * 170.0, much, 0.0, cloud, cloud_s);
    // It narrows as it goes up, and no cloud is so big that it reaches the
    // top of the layer and is sliced off there. The foot is tucked in.
    let up = clamp((p.y - BASE) / DEEP, 0.0, 1.0);
    let tuck = max(1.0 - up / 0.13, 0.0);
    let bare = over - up * (0.45 + 1.1 * up * up) - 0.2 * tuck * tuck;
    let lumps = (big * 0.6 + small * 0.28) * smoothstep(0.05, 0.3, much);
    return vec2<f32>(bare + lumps, bare + PROUD);
}

// The colour of a cloud where the eye meets it.
fn lit(p: vec3<f32>, fine: f32, to_sun: f32) -> vec3<f32> {
    let sun = air.sun.xyz;
    let day = air.sun.w;
    let deep = inside(p, fine).x;
    let e = max(fine, 24.0);
    let falls = deep - vec3<f32>(inside(p + vec3<f32>(e, 0.0, 0.0), fine).x, inside(p + vec3<f32>(0.0, e, 0.0), fine).x, inside(p + vec3<f32>(0.0, 0.0, e), fine).x);
    let n = normalize(falls + vec3<f32>(0.0, 0.0001, 0.0));
    let up = clamp((p.y - BASE) / DEEP, 0.0, 1.0);
    // What stands between here and the sun, close by and further on.
    let before = max(inside(p + sun * 90.0, max(fine, 30.0)).x, 0.0) * 1.2 + max(inside(p + sun * 300.0, max(fine, 90.0)).x, 0.0);
    let bright = smoothstep(-0.55, 0.75, dot(n, sun)) * exp(-before * 1.9) * (0.45 + 0.55 * smoothstep(0.0, 0.3, up));
    let heavy = smoothstep(0.5, 1.0, covered(air, p.xz, cover, cover_s));
    let sunlit = mix(paint.horizon.rgb * 0.55, mix(vec3<f32>(1.12, 1.09, 1.03), paint.glow.rgb * 1.15, paint.glow.a * 0.8), 0.05 + 0.95 * day) * mix(vec3<f32>(0.78, 0.92, 1.2), vec3<f32>(1.0), day);
    // Out of the sun it is lit by all the rest of the sky and the cloud round
    // it, which is paler than the blue, and from under it by the sea. The foot
    // of a thick bank is the dark that means rain.
    let blue = mix(paint.zenith.rgb, paint.horizon.rgb, 0.55 + 0.3 * n.y);
    let shade = mix(blue, vec3<f32>(0.56, 0.61, 0.68), 0.7 * day * (1.0 - 0.7 * paint.glow.a)) * (1.0 - 0.45 * heavy) * (0.94 + 0.14 * n.y)
        // Moonlight finds its way round inside one too, or its creases are black.
        + vec3<f32>(0.018, 0.023, 0.034) * (1.0 - day) * (1.0 - 0.7 * heavy);
    // A bright rim on whatever stands before the sun.
    let rim = paint.glow.rgb * pow(to_sun, 8.0) * exp(-max(deep, 0.0) * 14.0) * 0.4 * day * smoothstep(0.35, 0.0, before);
    // Little of the sun comes straight through a thick bank, and the moon only silvers one.
    return mix(shade, sunlit, bright * (1.0 - 0.82 * heavy) * (0.55 + 0.45 * day)) + rim;
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    let pbr_input = pbr_input_from_standard_material(in, is_front);
    let eye = view.world_position.xyz;
    let d = normalize(in.world_position.xyz - eye);
    let sun = air.sun.xyz;
    let day = air.sun.w;
    let to_sun = max(dot(d, sun), 0.0);

    let low = 1.0 - clamp(d.y / 0.55, 0.0, 1.0);
    var c = mix(paint.zenith.rgb, paint.horizon.rgb, low * low);
    // Light gathers round the sun, most of all when it is down on the sea.
    c += paint.glow.rgb * (0.10 * pow(to_sun, 12.0) + 0.28 * pow(to_sun, 90.0)) * (0.35 + 1.3 * paint.glow.a) * day;
    c += paint.glow.rgb * smoothstep(0.99985, 0.99992, to_sun) * 3.0 * day;
    c += vec3<f32>(0.75, 0.82, 1.0) * stars(d) * (1.0 - day) * (1.0 - low * low);

    // Through the cloud from its foot up, until the way goes into some. A way
    // that only just misses takes a share of what it missed, by how many
    // pixels off that was, so that an edge is drawn smooth and not in steps.
    let rise = smoothstep(0.012, 0.035, d.y);
    let near = max(BASE - eye.y, 0.0) / max(d.y, 0.012);
    if rise > 0.0 && eye.y < BASE + DEEP && near < 40000.0 {
        let end = near + min((BASE + DEEP - max(eye.y, BASE)) / d.y, REACH);
        var clear = 1.0;
        var light = vec3<f32>(0.0);
        var reached = 0.0;
        var t = near;
        var was = -1.0;
        var pace = 1.0;
        var fine = max(t * 0.005, 10.0);
        var now = inside(eye + d * t, fine);
        for (var i = 0; i < STEPS && t < end; i++) {
            // As far as there can be nothing, and by a cloud never less than a
            // part of the smallest shape there is.
            let stride = max(fine * 0.45 * (1.0 + f32(i) / 40.0), max(-now.x / LUMPY, -now.y / SMOOTH));
            let next = inside(eye + d * (t + stride), fine);
            if now.x >= 0.0 {
                // Back to where it went in, or the foot of it shows the steps as rings.
                var here = t;
                if i > 0 {
                    var out_ = vec2<f32>(t - pace, was);
                    var in_ = vec2<f32>(t, now.x);
                    for (var k = 0; k < 4; k++) {
                        here = mix(out_.x, in_.x, clamp(out_.y / min(out_.y - in_.y, -0.0001), 0.1, 0.9));
                        let found = inside(eye + d * here, fine).x;
                        if found < 0.0 {
                            out_ = vec2<f32>(here, found);
                        } else {
                            in_ = vec2<f32>(here, found);
                        }
                    }
                }
                light += clear * lit(eye + d * here, fine, to_sun);
                reached += clear * here;
                clear = 0.0;
                break;
            }
            let soft = clamp(t * PIXEL * 0.007, 0.012, 0.09);
            if now.x >= was && now.x > next.x && now.x > -4.0 * soft {
                // The nearest it came is somewhere between these three.
                let lean = select(0.0, next.x - was, i > 0);
                let peak = now.x + lean * lean / (8.0 * max(2.0 * now.x - was - next.x, 0.0001));
                let stop = smoothstep(-soft, 0.0, peak);
                if stop > 0.0 {
                    light += clear * stop * lit(eye + d * t, fine, to_sun);
                    reached += clear * stop * t;
                    clear *= 1.0 - stop;
                    if clear < 0.02 {
                        break;
                    }
                }
            }
            was = now.x;
            now = next;
            pace = stride;
            t += stride;
            fine = max(t * 0.005, 10.0);
        }
        let solid = 1.0 - clear;
        if solid > 0.001 {
            // Far cloud sinks into the haze over the sea.
            let away = 1.0 - exp(-(reached / solid) / 14000.0);
            light = mix(light, mix(c, paint.haze.rgb, 0.5) * solid, away * away);
            c = mix(c, c * clear + light, rise);
        }
    }
    let over = smoothstep(0.55, 1.0, air.drift.w);
    c = mix(c, paint.haze.rgb, max(over * (1.0 - smoothstep(0.0, 0.35, d.y)), max(smoothstep(0.1, 0.75, paint.horizon.a), paint.haze.a * 0.6)));
    c = mix(c, paint.haze.rgb, (1.0 - smoothstep(-0.01, 0.045, d.y)) * 0.85);

    // Rain takes the colour out of any sky.
    c = mix(c, vec3<f32>(dot(c, vec3<f32>(0.25, 0.6, 0.15))) * vec3<f32>(0.94, 1.0, 1.08), min(paint.haze.a * 1.15, 0.92));

    var out: FragmentOutput;
    out.color = main_pass_post_lighting_processing(pbr_input, vec4<f32>(c, 1.0));
    return out;
}
