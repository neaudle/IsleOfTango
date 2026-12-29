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
#import tango::air::{Air, BASE, DEEP, covered, inside}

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

const STEPS: i32 = 30;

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

    // Through the cloud from its foot up.
    let climb = max(d.y, 0.012);
    let near = max((BASE - eye.y) / climb, 0.0);
    let through = min(DEEP / climb, 4200.0);
    var clear = 1.0;
    var light = vec3<f32>(0.0);
    var reached = 0.0;
    if d.y > 0.012 && eye.y < BASE && near < 30000.0 {
        // A little unevenness from pixel to pixel hides the steps.
        let shake = 0.5 + 0.7 * (hash(vec3<f32>(in.position.xy, 3.7)) - 0.5);
        let pace = through / f32(STEPS);
        let sunlit = mix(paint.horizon.rgb * 0.55, mix(vec3<f32>(1.0, 0.985, 0.95), paint.glow.rgb * 1.05, paint.glow.a * 0.75), 0.12 + 0.88 * day);
        let shade = mix(paint.zenith.rgb, paint.horizon.rgb, 0.62) * 0.86;
        for (var i = 0; i < STEPS; i++) {
            let t = near + (f32(i) + shake) * pace;
            let p = eye + d * t;
            let up = clamp((p.y - BASE) / DEEP, 0.0, 1.0);
            let much = covered(air, p.xz, cover, cover_s);
            let deep = inside(air, p.xz, up, much, cloud, cloud_s);
            if deep > 0.0 {
                let thick = smoothstep(0.0, 0.26, deep);
                let stop = 1.0 - exp(-thick * pace * 0.011);
                // One look towards the sun says how much cloud is in the way.
                let q = p + sun * 170.0;
                let ahead = max(inside(air, q.xz, clamp((q.y - BASE) / DEEP, 0.0, 1.0), much, cloud, cloud_s), 0.0);
                let lit = exp(-ahead * 4.2) * (0.42 + 0.58 * smoothstep(0.0, 0.55, up + 0.15));
                // The foot of a thick bank is the dark that means rain.
                let heavy = smoothstep(0.45, 1.0, much);
                var tone = mix(shade * (1.0 - 0.42 * heavy), sunlit, lit * (1.0 - 0.62 * heavy));
                // A bright rim on whatever stands before the sun.
                tone += paint.glow.rgb * pow(to_sun, 8.0) * exp(-deep * 14.0) * 0.45 * day;
                light += clear * stop * tone;
                reached += clear * stop * t;
                clear *= 1.0 - stop;
                if clear < 0.02 {
                    break;
                }
            }
        }
        let solid = 1.0 - clear;
        if solid > 0.001 {
            // Far cloud sinks into the haze over the sea.
            let away = 1.0 - exp(-(reached / solid) / 11000.0);
            light = mix(light, mix(c, paint.haze.rgb, 0.5) * solid, away * away);
            c = c * clear + light;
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
