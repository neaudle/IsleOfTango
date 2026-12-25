// World-space clouds (clouds.rs): a broken island deck and terrain-following summit caps
// from one density field that drifts downwind. The mesh covers the screen
// and only starts the ray: each pixel walks its own view ray through the
// cloud slab, from the real camera position to the scene depth, so every
// pose (under, inside or over the cloud) sees the same clouds in the same
// places. Presentation only.
#import bevy_pbr::{
    forward_io::{Vertex, VertexOutput},
    mesh_view_bindings::view,
    view_transformations::{frag_coord_to_ndc, position_ndc_to_world, position_ndc_to_view, direction_view_to_world},
}
#ifdef DEPTH_PREPASS
#import bevy_pbr::prepass_utils::prepass_depth
#endif

// Keep field order and types in sync with clouds.rs's CloudMaterial.
struct Clouds {
    // x base, y top (metres above the sea), z cover 0..1, w density per metre
    shape: vec4<f32>,
    // x cap strength, y highest terrain sample, z height texture scale
    cap: vec4<f32>,
    // xy drift offset (wrapped to PERIOD), zw downwind unit vector
    drift: vec4<f32>,
    // rgb sunlit colour, w ray steps
    lit: vec4<f32>,
    // rgb shaded colour, w noise octaves
    shade: vec4<f32>,
    // xyz toward the sun, w light sample count
    sun: vec4<f32>,
    // min x, min z, max x, max z of the field
    bounds: vec4<f32>,
}
@group(#{MATERIAL_BIND_GROUP}) @binding(0) var<uniform> clouds: Clouds;
@group(#{MATERIAL_BIND_GROUP}) @binding(1) var terrain_height: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(2) var terrain_sampler: sampler;

@group(#{MATERIAL_BIND_GROUP}) @binding(3) var lattice: texture_3d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(4) var lattice_sampler: sampler;

// Noise period in metres (clouds.rs PERIOD); every octave tiles on it.
const PERIOD: f32 = 16384.0;
const MAX_STEPS: i32 = 96;
// Fades the field out this far inside its footprint.
const EDGE: f32 = 3500.0;
const CAP_HEADROOM: f32 = 320.0;
// The most a cloud may hide of ground or sea seen from over the cloud base:
// weather stays a veil over the island, never a lid on it.
const VEIL: f32 = 0.3;

@vertex
fn vertex(v: Vertex) -> VertexOutput {
    var out: VertexOutput;
    out.position = vec4<f32>(v.position.xy, 0.5, 1.0);
    return out;
}

// Integer frequencies keep every scale continuous when the wind wraps.
// Smooth the interpolation within a cell to round off its corners.
fn noise(p: vec3<f32>) -> f32 {
    let q = p * 16.0;
    let f = fract(q);
    let uv = (floor(q) + f * f * (3.0 - 2.0 * f) + 0.5) / 16.0;
    return textureSampleLevel(lattice, lattice_sampler, uv, 0.0).r;
}

fn billows(p: vec3<f32>) -> f32 {
    let q = p / PERIOD;
    let broad = noise(q);
    let mid = noise(q.zxy * 2.0 + 0.37);
    // Push the small lobes around the broad forms to break up grid axes.
    let v = q + vec3<f32>(mid, broad, 1.0 - mid) * 0.018;
    var detail = 0.20 * noise(v.yzx * 5.0) + 0.11 * noise(v * 11.0);
    if clouds.shade.w > 4.0 {
        detail += 0.055 * (noise(v.zxy * 21.0) - 0.5);
    }
    return 0.42 * broad + 0.27 * mid + detail;
}

// Cloud density 0..1 at a world point.
fn density(p: vec3<f32>) -> f32 {
    let base = clouds.shape.x;
    let top = clouds.shape.y;
    let cover = clouds.shape.z;
    // The field moves downwind: sample it where this air came from.
    let q = vec3<f32>(p.x - clouds.drift.x, p.y, p.z - clouds.drift.y);
    let n = billows(q);
    // A shallow ragged underside, then rounded turrets in the wetter air.
    // Keep the deepest trough within the ray slab, even in a storm.
    let h = (p.y - base) / max(top - base, 1.0);
    let bottom = 0.08 - 0.14 * n;
    let profile = smoothstep(bottom, bottom + 0.16, h) * (1.0 - smoothstep(0.55, 1.0, h));
    let threshold = 0.76 - 0.68 * cover + 0.36 * smoothstep(0.26, 1.0, h);
    let b = clouds.bounds;
    let inside = min(min(p.x - b.x, b.z - p.x), min(p.z - b.y, b.w - p.z));
    let edge = smoothstep(0.0, EDGE, inside);
    let layer = smoothstep(threshold - 0.09, threshold + 0.21, n) * smoothstep(0.0, 0.14, cover) * profile * edge;
    // Read the height upwind so the cloud trails over the far side of the ridge.
    let cap_strength = clouds.cap.x;
    let upwind = p.xz - clouds.drift.zw * (350.0 + 300.0 * cap_strength);
    let uv = (upwind - b.xy) / (b.zw - b.xy);
    let ground = textureSampleLevel(terrain_height, terrain_sampler, uv, 0.0).r * clouds.cap.z;
    let lift = smoothstep(base - 100.0, base + 200.0, ground);
    let floor_y = base - 60.0;
    let roof = ground + CAP_HEADROOM;
    let tall = smoothstep(floor_y, floor_y + 160.0, p.y) * (1.0 - smoothstep(roof - 250.0, roof, p.y));
    let cap = cap_strength * lift * tall * (0.45 + 0.8 * n) * edge;
    return clamp(max(layer, cap), 0.0, 1.0);
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let ndc = frag_coord_to_ndc(in.position);
    // Reverse depth: 1 is the near plane. Works for both projections.
    let origin = position_ndc_to_world(vec3<f32>(ndc.xy, 1.0));
    // Subtract in view space. At island distances two world positions a
    // near plane apart lose enough precision to make stars crawl in flight.
    let start = position_ndc_to_view(vec3<f32>(ndc.xy, 1.0));
    let ahead = position_ndc_to_view(vec3<f32>(ndc.xy, 0.5));
    let dir = normalize(direction_view_to_world(ahead - start));
    // Only what lies in front of the camera itself; an orthographic near
    // plane reaches far behind it.
    let t_camera = max(dot(view.world_position - origin, dir), 0.0);
    var t_scene = 1.0e9;
#ifdef DEPTH_PREPASS
    let z = prepass_depth(in.position, 0u);
    if z > 0.0 {
        let hit = position_ndc_to_world(vec3<f32>(ndc.xy, z));
        t_scene = dot(hit - origin, dir);
    }
#endif
    // The sea is not in the depth prepass: a falling ray ends on it.
    var grounded = t_scene < 1.0e8;
    if dir.y < -1.0e-4 && origin.y > 0.0 {
        t_scene = min(t_scene, origin.y / -dir.y);
        grounded = true;
    }
    let low = clouds.shape.x - 80.0;
    let high = select(clouds.shape.y, max(clouds.shape.y, clouds.cap.y + CAP_HEADROOM), clouds.cap.x > 0.0);
    // A level ray is treated as barely rising, not dropped: a dropped row
    // of pixels shows as a line through the cloud at the horizon.
    let climb = select(dir.y, 1.0e-4, abs(dir.y) < 1.0e-4);
    let ta = (low - origin.y) / climb;
    let tb = (high - origin.y) / climb;
    let entry = max(min(ta, tb), t_camera);
    let exit_t = max(ta, tb);
    if exit_t <= entry || t_scene <= entry {
        discard;
    }
    // Anchor samples on concentric shells around the eye. Tying their
    // spacing to pitch or the ground behind them prints stripes on slopes.
    // Radius = 5000u + 7500u², with closer spacing in the foreground.
    // Invert it to skip straight to the first shell that intersects cloud.
    let steps = clamp(i32(clouds.lit.w), 1, MAX_STEPS);
    let first = (sqrt(1.0 + 0.0012 * (entry - t_camera)) - 1.0) / 3.0;
    let start_step = i32(floor(first * f32(steps)));
    let rim = pow(max(dot(dir, clouds.sun.xyz), 0.0), 8.0);
    let k = clouds.shape.w;
    var transmit = 1.0;
    var colour = vec3<f32>(0.0);
    let du = 1.0 / f32(steps);
    for (var i = start_step; i < steps; i++) {
        if transmit < 0.02 {
            break;
        }
        let u = f32(i) * du;
        let begin = t_camera + u * (5000.0 + 7500.0 * u);
        let width = du * (5000.0 + 7500.0 * (2.0 * u + du));
        let end = min(begin + width, min(exit_t, t_scene));
        let span = end - max(begin, entry);
        if span <= 0.0 {
            break;
        }
        let t = end - 0.5 * span;
        let p = origin + dir * t;
        // Soften cloud the camera itself stands in, rather than a wall.
        let fade = 1.0 - smoothstep(8500.0, 12500.0, t - t_camera);
        let d = density(p) * smoothstep(0.0, 300.0, t - t_camera) * fade;
        if d > 0.003 {
            let a = 1.0 - exp(-d * k * span);
            // A thin wisp facing the light glows even low in the deck.
            // The second, longer look on high catches taller neighbours.
            let rise = smoothstep(low, clouds.shape.y, p.y);
            var depth = density(p + clouds.sun.xyz * 155.0) * 240.0;
            if clouds.sun.w > 1.5 {
                depth += density(p + clouds.sun.xyz * 420.0) * 290.0;
            }
            let direct = exp(-depth * k);
            let light = 0.38 * rise + direct * (0.64 + 0.45 * rim);
            let c = mix(clouds.shade.rgb, clouds.lit.rgb, light);
            colour += transmit * a * c;
            transmit *= 1.0 - a;
        }
    }
    let alpha = 1.0 - transmit;
    if alpha < 0.004 {
        discard;
    }
    // Looking down from over the base, what lies below stays readable.
    let over = smoothstep(low - 200.0, low + 100.0, view.world_position.y);
    // Far ground may sink into the weather, and the last of the sea before
    // the horizon then meets the cloud over it without a seam.
    let near = 1.0 - smoothstep(9000.0, 22000.0, t_scene - t_camera);
    let most = select(1.0, mix(1.0, VEIL, over * near), grounded);
    return vec4<f32>(colour / alpha, alpha * most);
}
