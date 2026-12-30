// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// Running water. Every pixel knows how many seconds it is from the spring,
// so whatever is drawn by that and the clock goes down with the river, long
// and thin where it is fast. It is glacier water: milky blue, brown when it
// is up, and white where it falls.

#import bevy_pbr::{
    forward_io::{VertexOutput, FragmentOutput},
    mesh_functions,
    mesh_view_bindings::view,
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
    view_transformations::position_world_to_clip,
}
#import tango::air::{Air, shaded}

// The same as in `sky.wgsl`.
struct Paint {
    zenith: vec4<f32>,
    horizon: vec4<f32>,
    haze: vec4<f32>,
    glow: vec4<f32>,
}

@group(#{MATERIAL_BIND_GROUP}) @binding(99) var<uniform> paint: Paint;
@group(#{MATERIAL_BIND_GROUP}) @binding(100) var<uniform> air: Air;
@group(#{MATERIAL_BIND_GROUP}) @binding(103) var cloud: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(104) var cloud_s: sampler;
@group(#{MATERIAL_BIND_GROUP}) @binding(105) var cover: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(106) var cover_s: sampler;

struct Point {
    @builtin(instance_index) instance_index: u32,
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) uv_b: vec2<f32>,
    @location(5) color: vec4<f32>,
}

@vertex
fn vertex(v: Point) -> VertexOutput {
    var out: VertexOutput;
    var at = mesh_functions::mesh_position_local_to_world(mesh_functions::get_world_from_local(v.instance_index), vec4<f32>(v.position, 1.0));
    // The ground gets coarser a long way off and closes over the channel, so
    // the water comes up to meet it.
    let far = distance(at.xyz, view.world_position.xyz);
    at.y += clamp((far - 80.0) * 0.011, 0.0, 7.0) * v.color.w;
    out.world_position = at;
    out.position = position_world_to_clip(at.xyz);
    out.world_normal = v.normal;
    out.uv = v.uv;
    out.uv_b = v.uv_b;
    out.color = v.color;
#ifdef VERTEX_OUTPUT_INSTANCE_INDEX
    out.instance_index = v.instance_index;
#endif
    return out;
}

const SHALLOW: vec3<f32> = vec3<f32>(0.060, 0.185, 0.170);
const DEEP: vec3<f32> = vec3<f32>(0.014, 0.092, 0.104);
const SILT: vec3<f32> = vec3<f32>(0.115, 0.095, 0.058);
const FOAM: vec3<f32> = vec3<f32>(0.70, 0.76, 0.78);

fn billow(p: vec2<f32>, wide: f32, span: f32) -> f32 {
    return textureSampleLevel(cloud, cloud_s, p / wide, log2(max(span / wide * 360.0, 1.0))).g;
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var pbr_input = pbr_input_from_standard_material(in, is_front);
    let at = in.world_position.xyz;
    let to_eye = view.world_position.xyz - at;
    let far = length(to_eye);
    let v = to_eye / far;
    let span = clamp(max(length(dpdx(at)), length(dpdy(at))), 0.0005, 60.0);

    let fall = in.uv_b.y;
    let edge = in.color.y;
    let up = air.wind.z;
    let deep = in.color.x * (1.0 - edge * edge * edge * edge) + up;

    // Down with the water: metres across, and along in the metres that go by
    // in a second and a half.
    let along = (in.uv.y - air.drift.z) * 1.5;
    let bend = (billow(at.xz, 7.0, span) - 0.5) * 0.8;
    let q = vec2<f32>(in.uv.x + bend, along);
    // Two lots of ripples at different speeds, or it would slide like a carpet.
    let q2 = vec2<f32>(in.uv.x - bend * 0.7, along * 0.63 + 40.0);
    let e = 0.05;
    let a = billow(q, 2.3, span);
    let b = billow(q2, 1.1, span);
    let show = 1.0 - smoothstep(0.08, 0.9, span);
    let ruffled = (0.2 + 1.1 * smoothstep(0.02, 0.3, fall)) * show;
    let tip = (vec2<f32>(billow(q + vec2<f32>(e, 0.0), 2.3, span) - a, billow(q + vec2<f32>(0.0, e), 2.3, span) - a) * 5.0
        + vec2<f32>(billow(q2 + vec2<f32>(e, 0.0), 1.1, span) - b, billow(q2 + vec2<f32>(0.0, e), 1.1, span) - b) * 2.4) * ruffled;
    let face = normalize(in.world_normal);
    let n = normalize(face + vec3<f32>(-tip.x, 0.0, -tip.y));

    // White where it is steep, in threads down the fall, and in flecks along
    // the edges and over the shallows.
    let threads = billow(vec2<f32>(in.uv.x * 2.2 + bend, along * 0.35), 3.3, span) * 0.62 + billow(q * vec2<f32>(1.7, 0.6), 1.3, span) * 0.38;
    let shallow = 1.0 - smoothstep(0.05, 0.24, deep);
    let much = max(in.uv_b.x, 0.36 * shallow + 0.18 * smoothstep(0.04, 0.12, fall));
    let soft = 0.09 + 0.25 * smoothstep(0.1, 2.0, span);
    var foam = smoothstep(-soft, soft, threads - 0.80 + much * 0.52);
    // Down the falls it is a curtain in folds, with the rock dark behind the
    // thin of it and ragged at both sides.
    let steep = smoothstep(0.45, 1.0, in.uv_b.x);
    let folds = billow(vec2<f32>(in.uv.x * 3.1 + bend * 1.5, along * 0.16), 5.1, span);
    foam = max(foam * mix(1.0, 0.45 + 1.1 * smoothstep(0.3, 0.62, folds), steep), steep * 0.35);
    foam = clamp(foam, 0.0, 1.0);
    // A thin line where it meets the bank.
    foam = max(foam, 0.5 * (1.0 - smoothstep(0.0, 0.05, abs(deep - 0.035))) * smoothstep(0.35, 0.6, b) * show);

    let light = max(air.sun.w, 0.0);
    let gloom = shaded(air, at, cover, cover_s, cloud, cloud_s) * light * (1.0 - 0.75 * air.drift.w);
    var body = mix(SHALLOW, DEEP, 1.0 - exp(-max(deep, 0.0) * 1.6));
    body = mix(body, SILT, smoothstep(0.03, 0.16, up) * 0.55);
    // Darker and lighter as it heaves.
    body *= 0.75 + 0.5 * a;
    var solid = clamp(1.0 - exp(-max(deep, 0.0) * (2.6 + 12.0 * up)), 0.0, 0.96);
    // From far enough off there is no bottom to be seen.
    solid = max(solid, 0.85 * smoothstep(60.0, 260.0, far) * (1.0 - smoothstep(0.95, 1.1, edge)));

    let facing = clamp(dot(n, v), 0.02, 1.0);
    let mirror = (0.02 + 0.98 * pow(1.0 - facing, 5.0)) * (1.0 - 0.5 * ruffled);
    var r = reflect(-v, n);
    r.y = abs(r.y);
    let low = 1.0 - clamp(r.y / 0.55, 0.0, 1.0);
    var sky = mix(paint.zenith.rgb, paint.horizon.rgb, low * low);
    sky = mix(sky, paint.haze.rgb, clamp(max(paint.horizon.a, paint.haze.a * 0.7) + smoothstep(0.55, 1.0, air.drift.w) * 0.6, 0.0, 1.0));
    let glint = pow(max(dot(r, air.sun.xyz), 0.0), 220.0) * 2.5;
    sky += paint.glow.rgb * light * (1.0 - gloom) * glint;

    pbr_input.N = normalize(mix(n, face, foam * 0.5));
    pbr_input.material.base_color = vec4<f32>(mix(body, FOAM * (0.8 + 0.35 * threads), foam), 1.0);
    pbr_input.material.perceptual_roughness = mix(0.25, 0.95, foam);
    pbr_input.material.reflectance = vec3<f32>(mix(0.2, 0.05, foam));
    var c = apply_pbr_lighting(pbr_input).rgb;
    c *= mix(vec3<f32>(1.0), vec3<f32>(0.62, 0.68, 0.78), gloom);

    let gives = clamp(mirror, 0.0, 1.0) * (1.0 - foam);
    // Nothing at all past the edge of it.
    var there = max(smoothstep(0.0, 0.03, deep), smoothstep(60.0, 260.0, far) * (1.0 - smoothstep(0.95, 1.1, edge)));
    there *= 1.0 - steep * smoothstep(-0.12, 0.12, edge - 0.72 - 0.75 * (folds - 0.35)) * show;
    there *= smoothstep(0.0, 0.7, in.color.w);
    solid = mix(solid, 0.97, foam);
    let all_ = 1.0 - (1.0 - solid) * (1.0 - gives);
    c = (c * solid * (1.0 - gives) + sky * gives) / max(all_, 0.001);

    var out: FragmentOutput;
    out.color = main_pass_post_lighting_processing(pbr_input, vec4<f32>(c, all_ * there));
    return out;
}
