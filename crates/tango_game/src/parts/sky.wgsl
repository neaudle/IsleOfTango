// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// The sky on the inside of its shell: the blue, the sun, the stars, and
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

// The most looks along the way through the cloud, the furthest that way goes,
// m, and the most `inside` changes over a metre of it.
const STEPS: i32 = 96;
const REACH: f32 = 12000.0;
const STEEP: f32 = 0.004;
// How wide the two sizes of puff are before they repeat, m. Both go into
// `MASS`, where the drift wraps, a whole number of times.
const PUFF: f32 = 1800.0;
const CURL: f32 = 450.0;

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

// How far inside a cloud a point is: more than nothing is cloud. `fine` is the
// smallest shape worth having, m. Nothing much smaller than a step along the
// way is asked for, so there is little to miss between two of them.
fn inside(p: vec3<f32>, fine: f32) -> f32 {
    let much = covered(air, p.xz, cover, cover_s);
    let over = bank(air, p.xz, much, 3.0, cloud, cloud_s);
    let q = vec3<f32>(p.x - air.drift.x, p.y, p.z - air.drift.y);
    let big = textureSampleLevel(puffs, puffs_s, q / PUFF, log2(max(fine * 64.0 / PUFF, 1.0))).r;
    let small = textureSampleLevel(puffs, puffs_s, q / CURL, log2(max(fine * 64.0 / CURL, 1.0))).r;
    let up = (p.y - BASE) / DEEP;
    return over + ((big - 0.5) * 0.62 + (small - 0.5) * 0.16) * smoothstep(0.05, 0.3, much) - up * 0.42;
}

// The colour of a cloud where the eye meets it.
fn lit(p: vec3<f32>, fine: f32, to_sun: f32) -> vec3<f32> {
    let sun = air.sun.xyz;
    let day = air.sun.w;
    let deep = inside(p, fine);
    let e = max(fine, 28.0);
    let falls = deep - vec3<f32>(inside(p + vec3<f32>(e, 0.0, 0.0), fine), inside(p + vec3<f32>(0.0, e, 0.0), fine), inside(p + vec3<f32>(0.0, 0.0, e), fine));
    // The foot of it is flat.
    let up = (p.y - BASE) / DEEP;
    let foot = 1.0 - smoothstep(0.0, 0.1, up);
    let n = normalize(mix(falls / max(length(falls), 0.0001), vec3<f32>(0.0, -1.0, 0.0), 0.8 * foot) + vec3<f32>(0.0, 0.0001, 0.0));
    // What stands between here and the sun.
    let before = max(inside(p + sun * 190.0, max(fine, 60.0)), 0.0);
    let bright = smoothstep(-0.8, 0.6, dot(n, sun)) * exp(-before * 1.8) * (0.4 + 0.6 * smoothstep(0.0, 0.3, up));
    let heavy = smoothstep(0.5, 1.0, covered(air, p.xz, cover, cover_s));
    let sunlit = mix(paint.horizon.rgb * 0.55, mix(vec3<f32>(1.12, 1.09, 1.03), paint.glow.rgb * 1.15, paint.glow.a * 0.8), 0.12 + 0.88 * day);
    // Out of the sun it is lit by all the rest of the sky and the cloud round
    // it, which is paler than the blue. The foot of a thick bank is the dark
    // that means rain.
    let blue = mix(paint.zenith.rgb, paint.horizon.rgb, 0.55 + 0.3 * n.y);
    let shade = mix(blue, vec3<f32>(0.56, 0.61, 0.68), 0.75 * day * (1.0 - 0.7 * paint.glow.a)) * (1.0 - 0.45 * heavy);
    // A bright rim on whatever stands before the sun.
    let rim = paint.glow.rgb * pow(to_sun, 8.0) * exp(-max(deep, 0.0) * 14.0) * 0.4 * day;
    return mix(shade, sunlit, bright * (1.0 - 0.7 * heavy)) + rim;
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

    // Through the cloud from its foot up. The way in is found by looking for
    // where it begins and not by adding up haze, so an edge is an edge, and
    // the same picture comes out however the steps happen to fall.
    let rise = smoothstep(0.012, 0.035, d.y);
    let near = max(BASE - eye.y, 0.0) / max(d.y, 0.012);
    if rise > 0.0 && eye.y < BASE + DEEP && near < 40000.0 {
        let end = near + min((BASE + DEEP - max(eye.y, BASE)) / d.y, REACH);
        // How far in it is before nothing shows through.
        let soft = 0.05;
        var clear = 1.0;
        var light = vec3<f32>(0.0);
        var reached = 0.0;
        var t = near;
        var was = -1.0;
        var pace = 0.0;
        var fine = max(t * 0.008, 14.0);
        var now = inside(eye + d * t, fine);
        for (var i = 0; i < STEPS && t < end; i++) {
            // Long strides through clear air and short ones by a cloud: `STEEP`
            // says how soon one could begin.
            let stride = max(fine * 0.5, -now / STEEP) * (1.0 + f32(i) / 50.0);
            let next = inside(eye + d * (t + stride), fine);
            var here = t;
            var deep = 0.0;
            if now >= soft {
                // Back to where it closed over.
                here -= pace * clamp((now - soft) / max(now - was, 0.0001), 0.0, 1.0);
                deep = soft;
            } else if now >= was && now > next {
                // Only brushed. The deepest of it is somewhere between these three.
                let lean = select(0.0, next - was, i > 0);
                deep = min(now + lean * lean / (8.0 * max(2.0 * now - was - next, 0.0001)), max(now, soft));
            }
            if deep > 0.0 {
                let stop = smoothstep(0.0, soft, deep);
                light += clear * stop * lit(eye + d * here, fine, to_sun);
                reached += clear * stop * here;
                clear *= 1.0 - stop;
                if clear < 0.02 {
                    break;
                }
            }
            was = now;
            now = next;
            pace = stride;
            t += stride;
            fine = max(t * 0.008, 14.0);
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
