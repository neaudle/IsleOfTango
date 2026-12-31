// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// Paint splashed over a machine, on top of what it was painted to begin with.
// Every splash has a place in the frame of the piece it is on, so it goes over
// whatever is there, boards and rails and all, and stays when the piece turns.

#import bevy_pbr::{
    forward_io::{VertexOutput, FragmentOutput},
    mesh_functions::get_world_from_local,
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
}

struct Coat {
    // where each is, and how big
    at: array<vec4<f32>, 24>,
    colour: array<vec4<f32>, 24>,
    // round a tyre: the colour, and how much of it is left
    tread: vec4<f32>,
    // how many there are, and from how far out a tyre has it on
    many: vec4<f32>,
}

@group(#{MATERIAL_BIND_GROUP}) @binding(100) var<uniform> coat: Coat;

fn hash(p: vec3<f32>) -> f32 {
    var q = fract(p * 0.3183099 + vec3<f32>(0.71, 0.113, 0.419));
    q = q * 17.0;
    return fract(q.x * q.y * q.z * (q.x + q.y + q.z));
}

fn lumps(p: vec3<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let e = vec2<f32>(0.0, 1.0);
    let low = mix(mix(hash(i), hash(i + e.yxx), u.x), mix(hash(i + e.xyx), hash(i + e.yyx), u.x), u.y);
    let high = mix(mix(hash(i + e.xxy), hash(i + e.yxy), u.x), mix(hash(i + e.xyy), hash(i + e.yyy), u.x), u.y);
    return mix(low, high, u.z);
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var pbr = pbr_input_from_standard_material(in, is_front);
#ifdef VERTEX_OUTPUT_INSTANCE_INDEX
    let place = get_world_from_local(in.instance_index);
    let p = (in.world_position.xyz - place[3].xyz) * mat3x3<f32>(place[0].xyz, place[1].xyz, place[2].xyz);
    var colour = pbr.material.base_color.rgb;
    var wet = 0.0;
    // Uneven at the size of a hand, and at the size of a drop.
    let hand = lumps(p * 26.0) - 0.5;
    let drop = lumps(p * 95.0);
    for (var k = 0u; k < u32(coat.many.x); k++) {
        let b = coat.at[k];
        var q = p - b.xyz;
        // It runs down before it dries, in streaks.
        if q.y < 0.0 {
            q.y *= mix(1.0, 0.45, smoothstep(0.45, 0.75, lumps(vec3<f32>(p.x, 0.0, p.z) * 60.0)));
        }
        let out = length(q) / b.w + hand * 0.6;
        let blob = 1.0 - smoothstep(0.80, 0.86, out);
        let flecks = (1.0 - smoothstep(1.1, 1.7, out)) * smoothstep(0.76, 0.80, drop);
        let on = max(blob, flecks);
        colour = mix(colour, coat.colour[k].rgb, on);
        wet = max(wet, on);
    }
    if coat.tread.w > 0.0 {
        let far = smoothstep(coat.many.y - 0.012, coat.many.y, length(p.yz));
        let on = far * (1.0 - smoothstep(coat.tread.w - 0.08, coat.tread.w + 0.02, lumps(p * 60.0) * 0.9 + 0.05));
        colour = mix(colour, coat.tread.rgb, on);
        wet = max(wet, on);
    }
    pbr.material.base_color = vec4<f32>(colour, pbr.material.base_color.a);
    pbr.material.perceptual_roughness = mix(pbr.material.perceptual_roughness, 0.42, wet);
#endif
    var out: FragmentOutput;
    out.color = apply_pbr_lighting(pbr);
    out.color = main_pass_post_lighting_processing(pbr, out.color);
    return out;
}
