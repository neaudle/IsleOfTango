// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// Standing grass, flowers and tufts. They lie down where the ground has been
// pressed, part round the rovers, and run before the wind.
//
// `uv` is height above the root and a number of the plant's own, 0..1.
// `uv_b` is where the root is, in the square it grows in. The colour's
// fourth number is how readily it gives: 1 for a blade of grass, next to
// nothing for a cushion of heather. One more than that is leaf on a bough,
// which no wheel presses.

#import bevy_pbr::{
    mesh_functions,
    forward_io::{Vertex, VertexOutput, FragmentOutput},
    mesh_view_bindings::view,
    view_transformations::position_world_to_clip,
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
}
#import tango::air::{Air, shaded}

@group(#{MATERIAL_BIND_GROUP}) @binding(99) var<uniform> bodies: array<vec4<f32>, 2>;
@group(#{MATERIAL_BIND_GROUP}) @binding(100) var<uniform> air: Air;
@group(#{MATERIAL_BIND_GROUP}) @binding(101) var pressed: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(102) var pressed_s: sampler;
@group(#{MATERIAL_BIND_GROUP}) @binding(103) var cloud: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(104) var cloud_s: sampler;
@group(#{MATERIAL_BIND_GROUP}) @binding(105) var cover: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(106) var cover_s: sampler;
// How far off the last of this sort stands, m.
@group(#{MATERIAL_BIND_GROUP}) @binding(107) var<uniform> far: f32;

// How much ground the picture of pressed turf goes round, m (`SQUARES` in
// `turf.rs`).
const WINDOW: f32 = 64.0;

@vertex
fn vertex(v: Vertex) -> VertexOutput {
    var out: VertexOutput;
    let from_local = mesh_functions::get_world_from_local(v.instance_index);
    var at = mesh_functions::mesh_position_local_to_world(from_local, vec4<f32>(v.position, 1.0)).xyz;
    let root = vec2<f32>(from_local[3].x, from_local[3].z) + v.uv_b;
    let own = v.uv.y;
    let tall = v.uv.x;
    let eye = view.world_position.xyz;
    let foot = vec3<f32>(root.x, at.y - tall, root.y);
    let off = distance(foot, eye);

    let aloft = v.color.a > 1.0;
    let limp = select(v.color.a, v.color.a - 1.0, aloft);
    // Each plant has its own distance to sink out of sight at, and none
    // stands right against the lens. Whatever is bigger than grass keeps out
    // from between the chase camera and the rover.
    let room = select(select(vec2<f32>(1.1, 2.3), vec2<f32>(0.25, 0.8), limp > 0.9), vec2<f32>(0.5, 1.3), aloft);
    let reach = far * (0.45 + 0.55 * own);
    let grown = (1.0 - smoothstep(reach * 0.72, reach, off)) * smoothstep(room.x, room.y, off);
    let spin = own * 251.0;
    let side = vec2<f32>(cos(spin), sin(spin));

    // Past the edge of the picture it only comes round again.
    let from_eye = abs(root - eye.xz);
    let known = 1.0 - smoothstep(WINDOW * 0.38, WINDOW * 0.43, max(from_eye.x, from_eye.y));
    let press = textureSampleLevel(pressed, pressed_s, root / WINDOW, 0.0).r;
    var flat = select(smoothstep(0.015, 0.11, press) * 0.9 * known, 0.0, aloft);
    var lean = side * flat;
    for (var i = 0; i < 2; i++) {
        if bodies[i].w == 0.0 || aloft {
            continue;
        }
        let away = root - bodies[i].xy;
        let near = length(away);
        let push = (1.0 - smoothstep(bodies[i].z * 0.7, bodies[i].z * 1.35, near));
        flat = max(flat, push * 0.8);
        lean += away / max(near, 0.05) * push * 0.9;
    }

    flat *= mix(0.4, 1.0, limp);

    // Gusts come across the field one after another.
    let blow = length(air.wind.xy);
    let way = air.wind.xy / max(blow, 0.1);
    let t = air.drift.z;
    let gust = sin(dot(root, way) * 0.55 - t * 2.1 + sin(dot(root, vec2<f32>(-way.y, way.x)) * 0.31) * 1.3);
    let flutter = sin(t * 7.0 + spin) * 0.25;
    let sway = (0.25 + 0.55 * max(gust, 0.0) + flutter * 0.5) * min(blow / 9.0, 1.2);
    lean = (lean + way * sway * (1.0 - flat)) * limp;

    let from_root = (at.xz - root) * grown;
    let h = tall * grown;
    let over = min(length(lean), 1.3);
    let across = root + from_root * (1.0 - 0.3 * flat) + lean * h * 0.8;
    let up = h * max(1.0 - flat, 0.05) * (1.0 - 0.22 * over * over * (1.0 - flat));
    at = vec3<f32>(across.x, foot.y + up, across.y);

    out.world_position = vec4<f32>(at, 1.0);
    out.position = position_world_to_clip(at);
    out.world_normal = v.normal;
    out.uv = vec2<f32>(flat, own);
    out.uv_b = v.uv_b;
    out.color = v.color;
#ifdef VERTEX_OUTPUT_INSTANCE_INDEX
    out.instance_index = v.instance_index;
#endif
    return out;
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var pbr_input = pbr_input_from_standard_material(in, is_front);
    let k = pbr_input.material.base_color.rgb * (1.0 - 0.45 * in.uv.x);
    pbr_input.material.base_color = vec4<f32>(k, 1.0);
    let gloom = shaded(air, in.world_position.xyz, cover, cover_s, cloud, cloud_s);
    var out: FragmentOutput;
    out.color = apply_pbr_lighting(pbr_input);
    // Low sun comes through the blades from behind.
    let through = pow(max(dot(-pbr_input.V, air.sun.xyz), 0.0), 3.0) * air.sun.w * (1.0 - air.drift.w) * (1.0 - gloom);
    out.color = vec4<f32>(out.color.rgb * (1.0 + 0.6 * through) * mix(vec3<f32>(1.0), vec3<f32>(0.60, 0.66, 0.76), gloom * air.sun.w * (1.0 - 0.75 * air.drift.w)), 1.0);
    out.color = main_pass_post_lighting_processing(pbr_input, out.color);
    return out;
}
