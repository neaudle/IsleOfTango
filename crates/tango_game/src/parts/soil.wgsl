// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// The ground close to: the world gives each point its colour and what it is
// made of, and this lays the turf, stones, sand or rock over it.

#import bevy_pbr::{
    forward_io::{VertexOutput, FragmentOutput},
    mesh_view_bindings::view,
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
}
#import tango::air::{Air, shaded}

@group(#{MATERIAL_BIND_GROUP}) @binding(100) var<uniform> air: Air;
@group(#{MATERIAL_BIND_GROUP}) @binding(101) var grain: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(102) var grain_s: sampler;
@group(#{MATERIAL_BIND_GROUP}) @binding(103) var cloud: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(104) var cloud_s: sampler;
@group(#{MATERIAL_BIND_GROUP}) @binding(105) var cover: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(106) var cover_s: sampler;

// How wide the grain picture lies on the ground, m.
const TILE: f32 = 4.0;

// What roads are made of (`World::surface_colour`), as light.
const GRAVEL: vec3<f32> = vec3<f32>(0.218, 0.190, 0.148);
const DIRT: vec3<f32> = vec3<f32>(0.112, 0.066, 0.029);
const TAR: vec3<f32> = vec3<f32>(0.041, 0.041, 0.046);

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var pbr_input = pbr_input_from_standard_material(in, is_front);
    let at = in.world_position.xyz;
    let far = distance(at, view.world_position.xyz);

    // turf, gravel, dirt, sand; rock comes with the colour and tar is what is left.
    let turf = in.uv.x;
    let gravel = in.uv.y;
    let dirt = in.uv_b.x;
    let sand = in.uv_b.y;
    let rock = in.color.a;
    let tar = clamp(1.0 - turf - gravel - dirt - sand - rock, 0.0, 1.0);

    // Sheared by height, so that a steep bank is not one long smear.
    let p = at.xz + at.y * vec2<f32>(0.5, 0.35);
    let uv = p / TILE;
    let turned = vec2<f32>(p.x * 0.8 - p.y * 0.6, p.x * 0.6 + p.y * 0.8) / (TILE * 3.7);
    let e = 1.5 / 1024.0;
    let a = textureSample(grain, grain_s, uv);
    let ax = textureSample(grain, grain_s, uv + vec2<f32>(e, 0.0));
    let az = textureSample(grain, grain_s, uv + vec2<f32>(0.0, e));
    // The same again much larger, turned, so that the repeat never shows.
    let b = textureSample(grain, grain_s, turned);

    // Where a road gives way to turf, stones lie among the blades in place
    // of a blur between two colours.
    var c = pbr_input.material.base_color.rgb;
    let made = gravel + dirt + tar;
    // Only where the ground is drawn finely enough to have an edge to fray.
    let near = 1.0 - smoothstep(11.0, 23.0, far);
    let crisp = smoothstep(0.32, 0.68, made + (a.g - a.r) * 0.55 + (b.g - 0.5) * 0.5);
    let road = mix(made, crisp, near);
    let paving = (GRAVEL * gravel + DIRT * dirt + TAR * tar) / max(made, 0.01);
    // The world mixes its colours as the eye sees them, so they have to be
    // taken apart the same way.
    if made > 0.01 && made < 0.99 {
        let seen = pow(c, vec3<f32>(1.0 / 2.2));
        let slab = pow(paving, vec3<f32>(1.0 / 2.2));
        let apart = clamp((road - made) / max(1.0 - made, 0.06), -1.2, 1.0);
        c = pow(max(seen + (slab - seen) * apart, vec3<f32>(0.08)), vec3<f32>(2.2));
    }

    // Each stuff in the share that shows here.
    let share = road / max(made, 0.01);
    let left = (1.0 - road) / max(1.0 - made, 0.01);
    let w = vec4<f32>(turf * left, (gravel + dirt * 0.5) * share, sand * left + (tar * 0.55 + dirt * 0.5) * share, rock * left);
    let h = dot(w, a - 0.5) * 0.75 + dot(w, b - 0.5) * 0.45;
    let bite = dot(w, vec4<f32>(1.75, 1.7, 0.75, 1.5));
    c *= clamp(1.0 + h * bite, 0.25, 2.0);

    // Dead straw in the lee of the green, and cool stones among warm ones.
    let thatch = w.x * smoothstep(0.52, 0.72, b.r + (a.r - 0.5) * 0.5);
    c = mix(c, c * vec3<f32>(1.35, 1.08, 0.8), thatch * 0.6);
    c = mix(c, c * vec3<f32>(0.86, 0.96, 1.12), w.y * smoothstep(0.45, 0.65, b.b + (a.g - 0.5) * 0.7));

    let wet = air.cover.w;
    let slope = vec2<f32>(dot(w, ax - a), dot(w, az - a)) * dot(w, vec4<f32>(0.9, 1.5, 0.8, 1.5));
    // Skimmed by the eye only the tops show, and lamps a hand's breadth up
    // skim everything: full relief there is nothing but black cracks.
    let skim = 0.12 + 1.48 * smoothstep(0.05, 0.5, dot(pbr_input.N, pbr_input.V));
    let relief = skim * mix(0.16, 1.0, air.sun.w * (1.0 - 0.5 * wet));
    pbr_input.N = normalize(pbr_input.N - vec3<f32>(slope.x, 0.0, slope.y) * relief);
    // Water stands in the low places first.
    pbr_input.material.perceptual_roughness = clamp(pbr_input.material.perceptual_roughness - wet * 0.14 * (w.y + w.z) * (1.0 - smoothstep(0.35, 0.65, a.g)), 0.2, 1.0);

    // Wet blades scatter what bare wet ground would mirror.
    pbr_input.material.reflectance *= 1.0 - 0.8 * w.x;

    let gloom = shaded(air, at, cover, cover_s, cloud, cloud_s);
    pbr_input.material.base_color = vec4<f32>(c, 1.0);
    var out: FragmentOutput;
    out.color = apply_pbr_lighting(pbr_input);
    out.color = vec4<f32>(out.color.rgb * mix(vec3<f32>(1.0), vec3<f32>(0.60, 0.66, 0.76), gloom * air.sun.w * (1.0 - 0.75 * air.drift.w)), 1.0);
    out.color = main_pass_post_lighting_processing(pbr_input, out.color);
    return out;
}
