// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// Stands the ground up, and the tracks that lie on it. Every point knows how
// the next coarser ring has the ground there. Towards the edge of its own
// ring it goes over to that, so where one ring ends and the next begins the
// two are the same surface, and moving a ring moves nothing on screen.
//
// Used for the picture and for its shadows. The locations are the ones in
// `stood_up` in `terrain.rs`.

#import bevy_pbr::{
    mesh_functions,
    view_transformations::position_world_to_clip,
}
#ifdef PREPASS_PIPELINE
#import bevy_pbr::prepass_io::VertexOutput
#else
#import bevy_pbr::forward_io::VertexOutput
#endif

struct Point {
    @builtin(instance_index) instance_index: u32,
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    // Height, the normal's x and z, and which ring with how near its edge.
    @location(3) coarse: vec4<f32>,
#ifdef DRAPED
    @location(4) tangent: vec4<f32>,
#else
    @location(4) uv_b: vec2<f32>,
    @location(5) color: vec4<f32>,
    @location(6) coarse_color: vec4<f32>,
    @location(7) coarse_stuff: vec4<f32>,
#endif
}

// Cells from the middle of attention at which a ring begins to go over to
// the next, and at which it has (`FROM` and `DONE` in `terrain.rs`).
const FROM: f32 = 52.0;
const DONE: f32 = 74.0;

@vertex
fn vertex(v: Point) -> VertexOutput {
    var out: VertexOutput;
    // `terrain::tag`: what the camera attends to, in quarter metres.
    let tag = mesh_functions::get_tag(v.instance_index);
    let spot = vec2<f32>(f32(tag & 0xffffu), f32(tag >> 16u)) * 0.25 - 1024.0;
    let cell = 0.25 * exp2(2.0 * floor(v.coarse.w));
    let off = abs(v.position.xz - spot) / cell;
    let t = clamp(max((max(off.x, off.y) - FROM) / (DONE - FROM), fract(v.coarse.w) * 2.0), 0.0, 1.0);

    let at = vec3<f32>(v.position.x, mix(v.position.y, v.coarse.x, t), v.position.z);
    out.world_position = vec4<f32>(at, 1.0);
    out.position = position_world_to_clip(at);

#ifdef PREPASS_PIPELINE
#ifdef UNCLIPPED_DEPTH_ORTHO_EMULATION
    out.unclipped_depth = out.position.z;
    out.position.z = min(out.position.z, 1.0);
#endif
#else
    let n = v.coarse.yz;
    out.world_normal = normalize(mix(v.normal, vec3<f32>(n.x, sqrt(max(1.0 - dot(n, n), 0.0)), n.y), t));
#endif

#ifdef DRAPED
    out.uv = v.uv;
#ifndef PREPASS_PIPELINE
    out.world_tangent = v.tangent;
#endif
#else
    out.uv = mix(v.uv, v.coarse_stuff.xy, t);
    out.uv_b = mix(v.uv_b, v.coarse_stuff.zw, t);
    // Kept as the root, so that eight bits do for the dark.
    let c = v.coarse_color;
    out.color = mix(v.color, vec4<f32>(c.rgb * c.rgb, c.a), t);
#endif
#ifdef VERTEX_OUTPUT_INSTANCE_INDEX
    out.instance_index = v.instance_index;
#endif
    return out;
}
