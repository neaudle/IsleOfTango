// World-space clouds (clouds.rs): a broken island deck and terrain-following summit caps
// from one density field that drifts downwind. The mesh covers the screen
// and only starts the ray: each pixel walks its own view ray through the
// cloud slab, from the real camera position to the scene depth, so every
// pose (under, inside or over the cloud) sees the same clouds in the same
// places. Presentation only.
#import bevy_pbr::{
    forward_io::{Vertex, VertexOutput},
    mesh_view_bindings::view,
    view_transformations::{frag_coord_to_ndc, position_ndc_to_world},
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
    // xyz toward the sun, w 1 to sample light toward it
    sun: vec4<f32>,
    // min x, min z, max x, max z of the field
    bounds: vec4<f32>,
}
@group(#{MATERIAL_BIND_GROUP}) @binding(0) var<uniform> clouds: Clouds;
@group(#{MATERIAL_BIND_GROUP}) @binding(1) var terrain_height: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(2) var terrain_sampler: sampler;

// Noise period in metres (clouds.rs PERIOD); every octave tiles on it.
const PERIOD: f32 = 16384.0;
const MAX_STEPS: i32 = 48;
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

fn hash(c: vec3<i32>) -> f32 {
    // WGSL needs the brackets: bitwise and arithmetic operators do not mix.
    var h = ((bitcast<u32>(c.x) * 0x8da6b343u) ^ (bitcast<u32>(c.y) * 0xd8163841u))
        ^ (bitcast<u32>(c.z) * 0xcb1ab31fu);
    h = (h ^ (h >> 16u)) * 0x7feb352du;
    h = (h ^ (h >> 15u)) * 0x846ca68bu;
    h = h ^ (h >> 16u);
    return f32(h & 0xffffffu) / 16777215.0;
}

fn wrap(i: i32, n: i32) -> i32 {
    return ((i % n) + n) % n;
}

// Value noise on a lattice of `n` cells per PERIOD across x and z.
fn noise(p: vec3<f32>, n: i32) -> f32 {
    let cell = PERIOD / f32(n);
    let q = p / cell;
    let i = vec3<i32>(floor(q));
    let f = q - floor(q);
    let u = f * f * (3.0 - 2.0 * f);
    let x0 = wrap(i.x, n);
    let x1 = wrap(i.x + 1, n);
    let z0 = wrap(i.z, n);
    let z1 = wrap(i.z + 1, n);
    let y0 = i.y;
    let y1 = i.y + 1;
    let a = mix(hash(vec3(x0, y0, z0)), hash(vec3(x1, y0, z0)), u.x);
    let b = mix(hash(vec3(x0, y0, z1)), hash(vec3(x1, y0, z1)), u.x);
    let c = mix(hash(vec3(x0, y1, z0)), hash(vec3(x1, y1, z0)), u.x);
    let d = mix(hash(vec3(x0, y1, z1)), hash(vec3(x1, y1, z1)), u.x);
    return mix(mix(a, b, u.z), mix(c, d, u.z), u.y);
}

fn fbm(p: vec3<f32>) -> f32 {
    let octaves = i32(clouds.shade.w);
    var sum = 0.55 * noise(p, 12);
    var weight = 0.55;
    if octaves >= 2 {
        sum += 0.3 * noise(p, 29);
        weight += 0.3;
    }
    if octaves >= 3 {
        sum += 0.15 * noise(p, 67);
        weight += 0.15;
    }
    return sum / weight;
}

// Cloud density 0..1 at a world point.
fn density(p: vec3<f32>) -> f32 {
    let base = clouds.shape.x;
    let top = clouds.shape.y;
    let cover = clouds.shape.z;
    // The field moves downwind: sample it where this air came from.
    let q = vec3<f32>(p.x - clouds.drift.x, p.y, p.z - clouds.drift.y);
    let n = fbm(q);
    // Flat bases, heaped tops.
    let h = (p.y - base) / max(top - base, 1.0) + (n - 0.5) * 0.35;
    let profile = smoothstep(0.0, 0.1, h) * (1.0 - smoothstep(0.4, 1.0, h));
    let b = clouds.bounds;
    let inside = min(min(p.x - b.x, b.z - p.x), min(p.z - b.y, b.w - p.z));
    let edge = smoothstep(0.0, EDGE, inside);
    let layer = clamp((n - (1.0 - cover)) * 3.0, 0.0, 1.0) * profile * edge;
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
    let ahead = position_ndc_to_world(vec3<f32>(ndc.xy, 0.5));
    let dir = normalize(ahead - origin);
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
    let t0 = max(min(ta, tb), t_camera);
    // The steps are laid out along the slab alone and merely stop at the
    // scene, so a roof or a ridge behind the cloud leaves no print in it.
    let t1 = min(max(ta, tb), t0 + 9000.0);
    if t1 <= t0 || t_scene <= t0 {
        discard;
    }
    let steps = clamp(i32(clouds.lit.w), 1, MAX_STEPS);
    let dt = (t1 - t0) / f32(steps);
    // Interleaved gradient noise hides the step bands.
    let jitter = fract(52.9829189 * fract(dot(in.position.xy, vec2<f32>(0.06711056, 0.00583715))));
    let k = clouds.shape.w;
    var transmit = 1.0;
    var colour = vec3<f32>(0.0);
    for (var i = 0; i < MAX_STEPS; i++) {
        if i >= steps || transmit < 0.02 {
            break;
        }
        let begin = t0 + f32(i) * dt;
        let span = min(dt, t_scene - begin);
        if span <= 0.0 {
            break;
        }
        let t = begin + jitter * span;
        let p = origin + dir * t;
        // Soften cloud the camera itself stands in, rather than a wall.
        let d = density(p) * smoothstep(0.0, 300.0, t - t_camera);
        if d > 0.003 {
            let a = 1.0 - exp(-d * k * span);
            let rise = clamp((p.y - low) / max(high - low, 1.0), 0.0, 1.0);
            var c = mix(clouds.shade.rgb, clouds.lit.rgb, sqrt(rise));
            if clouds.sun.w > 0.5 {
                let toward = density(p + clouds.sun.xyz * 180.0);
                c = mix(clouds.shade.rgb, c, exp(-toward * k * 220.0));
            }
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
