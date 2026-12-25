// The sky behind everything (clouds.rs): one screen-covering triangle pair at
// the far plane, pale at the horizon and deeper overhead, with the sun's
// glow. The horizon colour is the clear colour, so the sea's far edge and
// the sky still meet without a seam. Presentation only.
#import bevy_pbr::{
    forward_io::{Vertex, VertexOutput},
    view_transformations::{frag_coord_to_ndc, position_ndc_to_view, direction_view_to_world},
}

// Keep field order and types in sync with clouds.rs's SkyMaterial.
struct Sky {
    // rgb at the horizon (the clear colour)
    horizon: vec4<f32>,
    // rgb straight up
    zenith: vec4<f32>,
    // xyz toward the sun or moon, w glow strength 0..1
    sun: vec4<f32>,
    // rgb of the glow, w night strength
    glow: vec4<f32>,
}
@group(#{MATERIAL_BIND_GROUP}) @binding(0) var<uniform> sky: Sky;

@vertex
fn vertex(v: Vertex) -> VertexOutput {
    var out: VertexOutput;
    // Reverse depth: 0 is the far plane, behind every drawn thing.
    out.position = vec4<f32>(v.position.xy, 0.0, 1.0);
    return out;
}

// Stereographic projection keeps star discs round all the way to the
// horizon. Seed by direction alone so they stay fixed as the eye moves.
fn stars(dir: vec3<f32>) -> vec3<f32> {
    let p = 68.0 * dir.xz / (1.0 + max(dir.y, 0.0));
    let pixel = length(dpdx(p));
    // An orthographic view has a single direction for the whole sky.
    if pixel < 0.0001 || sky.glow.w == 0.0 || dir.y <= 0.0 {
        return vec3<f32>(0.0);
    }
    let cell = floor(p);
    var h = fract(cell.xyx * vec3<f32>(0.1031, 0.1030, 0.0973));
    h += dot(h, h.yzx + 33.33);
    let seed = fract((h.xxy + h.yzz) * h.zyx);
    let delta = fract(p) - (0.2 + 0.6 * seed.xy);
    let size = clamp((seed.z - 0.78) / 0.22, 0.0, 1.0);
    let radius = clamp(pixel * (0.55 + size), 0.015, 0.20);
    let disc = 1.0 - smoothstep(0.0, radius, length(delta));
    let tint = mix(vec3<f32>(0.6, 0.8, 1.0), vec3<f32>(1.0, 0.86, 0.68), seed.x);
    return tint * disc * size * size * sky.glow.w * smoothstep(0.02, 0.28, dir.y);
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let ndc = frag_coord_to_ndc(in.position);
    // Subtract in view space. At island distances two world positions a
    // near plane apart lose enough precision to make stars crawl in flight.
    let start = position_ndc_to_view(vec3<f32>(ndc.xy, 1.0));
    let ahead = position_ndc_to_view(vec3<f32>(ndc.xy, 0.5));
    let dir = normalize(direction_view_to_world(ahead - start));
    let up = clamp(dir.y, 0.0, 1.0);
    // Most of the change happens in the first hand's breadth over the horizon.
    let rise = 1.0 - pow(1.0 - up, 2.6);
    var colour = mix(sky.horizon.rgb, sky.zenith.rgb, rise);
    colour += stars(dir);
    let s = max(dot(dir, sky.sun.xyz), 0.0);
    let glow = 0.16 * pow(s, 5.0) + 0.3 * pow(s, 60.0) + 1.6 * smoothstep(0.99955, 0.9998, s);
    colour += sky.glow.rgb * glow * sky.sun.w * smoothstep(-0.02, 0.03, dir.y);
    return vec4<f32>(colour, 1.0);
}
