// Stylised sea: depth tint, wind-driven ripples, travelling swell, a narrow
// shoreline foam line and wind-streaked whitecaps. Vertex colour red carries
// the water depth in metres (negative over land); green how far inside a dug
// harbour basin the point is (basin water takes the open-sea colour).
// Presentation only.
#import bevy_pbr::{
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
    forward_io::{VertexOutput, FragmentOutput},
    mesh_view_bindings::{globals, view},
}
#ifdef DEPTH_PREPASS
#import bevy_pbr::prepass_utils::prepass_depth
#endif

struct SeaParams {
    // x: chop (0..1 from wind), y: whitecap cover (0 below 30 km/h),
    // z: downwind heading in the xz plane (radians), w: night 0..1
    v: vec4<f32>,
}
@group(#{MATERIAL_BIND_GROUP}) @binding(100) var<uniform> sea: SeaParams;
// Light on the water (rgb) from the style module's mood.
@group(#{MATERIAL_BIND_GROUP}) @binding(101) var<uniform> sea_tint: vec4<f32>;
// Sky colour the surface mirrors (rgb) and how strongly (a).
@group(#{MATERIAL_BIND_GROUP}) @binding(102) var<uniform> sea_sky: vec4<f32>;
// Palette from style.rs (see `water::base_colour`): shallow tint (rgb) and the
// depth over which it fades (a); open-sea colour (rgb) and open-sea depth (a);
// foam (rgb).
@group(#{MATERIAL_BIND_GROUP}) @binding(103) var<uniform> sea_shallow: vec4<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(104) var<uniform> sea_deep: vec4<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(105) var<uniform> sea_foam: vec4<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(106) var<uniform> bay_shore: vec4<f32>;
// Exposed-coast breakers from `surf.rs`: the zone the rocks share (centre xz,
// radius, mean energy), each rock (x, z, radius, energy) and its seaward
// direction (xy). Energy is 0 for an unused slot.
@group(#{MATERIAL_BIND_GROUP}) @binding(107) var<uniform> cape: vec4<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(108) var<uniform> rocks: array<vec4<f32>, 8>;
@group(#{MATERIAL_BIND_GROUP}) @binding(109) var<uniform> rock_sea: array<vec4<f32>, 8>;

// Foam line width at the waterline, metres.
const FOAM_M: f32 = 3.0;

fn hash(p: vec2<f32>) -> f32 {
    let q = fract(p * vec2<f32>(123.34, 456.21));
    let r = q + dot(q, q + 45.32);
    return fract(r.x * r.y);
}
fn vnoise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    return mix(mix(hash(i), hash(i + vec2<f32>(1.0, 0.0)), u.x),
               mix(hash(i + vec2<f32>(0.0, 1.0)), hash(i + vec2<f32>(1.0, 1.0)), u.x), u.y);
}
fn height(p: vec2<f32>, t: f32, chop: f32) -> f32 {
    var h = 0.0;
    h += sin(dot(p, vec2<f32>(0.021, 0.013)) + t * 0.55) * 0.6;
    h += sin(dot(p, vec2<f32>(-0.034, 0.027)) + t * 0.8) * 0.35;
    h += (vnoise(p * 0.12 + vec2<f32>(t * 0.35, t * 0.2)) - 0.5) * 1.2 * (0.35 + chop);
    h += (vnoise(p * 0.45 - vec2<f32>(t * 0.6, t * 0.1)) - 0.5) * 0.5 * chop;
    return h;
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool, @builtin(sample_index) sample_index: u32) -> FragmentOutput {
    var pbr_input = pbr_input_from_standard_material(in, is_front);
    let t = globals.time;
    let p = in.world_position.xz;
    let chop = sea.v.x;
    // Water depth: the vertex estimate (smooth, coarse) for tint, and, where the
    // depth prepass exists, the exact vertical thickness of water over the
    // ground behind this pixel for foam and transparency.
    let coarse = in.color.r;
    var depth = coarse;
#ifdef DEPTH_PREPASS
    let ground_d = prepass_depth(in.position, sample_index);
    let range = 1.0 / abs(view.clip_from_view[2][2]);
    let vertical = abs(view.world_from_view[2].y);
    depth = max((in.position.z - ground_d) * range * vertical, 0.0);
    // Far from any shore the seabed is clamped flat; trust the vertex depth there.
    depth = max(depth, coarse * smoothstep(3.0, 12.0, coarse));
#endif

    // Ripple normal from finite differences of the height field.
    let e = 1.5;
    let h0 = height(p, t, chop);
    let hx = height(p + vec2<f32>(e, 0.0), t, chop);
    let hz = height(p + vec2<f32>(0.0, e), t, chop);
    let slope = 0.22 + 0.5 * chop;
    pbr_input.N = normalize(vec3<f32>(-(hx - h0) / e * slope * 3.0, 1.0, -(hz - h0) / e * slope * 3.0));

    // Depth colour: a dark, greyed shallow tint at the waterline easing into
    // the open-sea colour. Inside a harbour basin the colour depth is pulled
    // to the open sea's, so the basin matches it (`water::tint_depth`).
    let tint_d = mix(depth, sea_deep.a, clamp(in.color.g, 0.0, 1.0));
    var col = mix(sea_shallow.rgb, sea_deep.rgb, smoothstep(0.0, sea_shallow.a, tint_d));
    // Slow broad patches of lighter and darker water.
    col *= 0.9 + 0.2 * vnoise(p * 0.004 + vec2<f32>(t * 0.01, 0.0));
    // The hour and the weather: tint the water, then let open water mirror the sky.
    col *= sea_tint.rgb;
    col = mix(col, sea_sky.rgb, sea_sky.a * (0.3 + 0.7 * smoothstep(4.0, 60.0, tint_d)));
    // Wave crests catch light.
    col += vec3<f32>(0.05, 0.07, 0.08) * smoothstep(0.55, 1.2, h0) * (0.4 + chop);

    // Shoreline foam: a narrow broken line at most FOAM_M metres out from the
    // waterline, breathing with the surge. Distance from the waterline is the
    // depth over the local seabed slope, so a gentle shelf does not widen it.
    let run = max(length(fwidth(p)), 1e-3);
    let seabed_slope = max(fwidth(depth) / run, 0.03);
    let dist = depth / seabed_slope;
    let surge = 0.5 + 0.5 * sin(t * (0.7 + chop) + vnoise(p * 0.05) * 6.0);
    let width = FOAM_M * (0.45 + 0.55 * surge);
    let edge = (1.0 - smoothstep(0.0, width, dist)) * step(0.0, depth)
        * (1.0 - smoothstep(0.8, 1.6, depth));
    let lace = vnoise(p * 0.9 + vec2<f32>(t * 0.3, 0.0));
    var foam_band = edge * smoothstep(0.35, 0.7, lace + edge * 0.3);

    // Breakers on an exposed coast (Storm Cape Light). Surf gathers on each
    // projecting rock: a white core where the sea bursts on it, then sets of
    // crests rolling in to it, fanned along the shore and out to sea. Energy
    // comes from the rock's exposure and the wind (`surf::breaker_energy`).
    // Between the rocks the ordinary shore foam is held back, so the water
    // there stays dark.
    let zone = step(0.001, cape.z) * (1.0 - smoothstep(cape.z, cape.z + 80.0, distance(p, cape.xy)));
    if zone > 0.0 {
        var surf = 0.0;
        let spray = vnoise(p * 0.6 + vec2<f32>(t * 0.7, -t * 0.4));
        for (var i = 0; i < 8; i++) {
            let r = rocks[i];
            let e = r.w;
            if e <= 0.0 {
                continue;
            }
            let s = rock_sea[i].xy;
            let rel = p - r.xy;
            let across = dot(rel, s);
            let along = dot(rel, vec2<f32>(-s.y, s.x));
            // Edge distance, stretched so the fan runs further along the shore.
            let dd = length(vec2<f32>(along / 1.7, across)) - r.z;
            let fi = f32(i);
            let reach = 5.0 + 17.0 * e;
            let fan = 1.0 - smoothstep(reach * 0.3, reach, dd);
            // Crests travel inwards: phase rises with distance, falls with time.
            let swell = 0.5 + 0.5 * sin(dd * 0.42 - t * (1.3 + chop) + fi * 1.9);
            let rings = smoothstep(0.5, 0.88, swell);
            let burst = pow(0.5 + 0.5 * sin(t * 0.75 + fi * 2.3), 5.0);
            let core = 1.0 - smoothstep(0.0, 1.5 + 6.0 * e * (0.35 + burst), dd);
            let broken = smoothstep(0.2, 0.7, spray + 0.25 * e);
            surf = max(surf, e * max(core, fan * (0.3 + 0.7 * rings) * broken));
        }
        surf = clamp(surf * step(0.0, depth), 0.0, 1.0);
        let gap = zone * clamp(cape.w * 1.6, 0.0, 1.0) * (1.0 - surf);
        foam_band = max(foam_band * (1.0 - 0.88 * gap), surf * zone);
        col *= 1.0 - 0.18 * gap * (1.0 - smoothstep(0.0, 25.0, dist));
    }

    // Sheltered wash on Lantern Bay's natural bank. The blend ends before
    // the worked slip. Keep the gaps fixed to the shore as the wash moves.
    let shelter = bay_shore.z * (1.0 - smoothstep(105.0, 150.0, distance(p, bay_shore.xy)));
    if shelter > 0.0 {
        let q = p - bay_shore.xy;
        let patches = vnoise(q * 0.14) * 0.72 + vnoise(q * 0.39) * 0.28;
        let pulse = 0.5 + 0.5 * sin(t * (0.7 + chop) + patches * 5.0);
        let reach = mix(0.45, 1.65, pulse) * mix(0.65, 1.15, patches);
        let wash = (1.0 - smoothstep(reach * 0.25, reach, dist))
            * (1.0 - smoothstep(0.22, 0.85, depth)) * step(0.0, depth);
        let broken = smoothstep(0.38, 0.65, patches) * mix(0.55, 1.0, lace);
        foam_band = mix(foam_band, wash * broken * 0.60, shelter);
    }

    // Whitecaps: none below 30 km/h (cover 0), then more with the wind,
    // gathered in long streaks that lie along the wind and drift downwind.
    let cover = sea.v.y;
    let dw = vec2<f32>(cos(sea.v.z), sin(sea.v.z));
    let q = vec2<f32>(dot(p, dw), dot(p, vec2<f32>(-dw.y, dw.x)));
    let streak = vnoise(vec2<f32>((q.x - t * 2.0) * 0.006, q.y * 0.05));
    let lanes = smoothstep(0.75 - 0.3 * cover, 0.95 - 0.25 * cover, streak);
    let crest = vnoise(vec2<f32>((q.x - t * 3.0) * 0.12, q.y * 0.3));
    let caps = lanes * smoothstep(1.0 - 0.45 * cover, 1.05 - 0.3 * cover, crest)
        * step(0.001, cover) * smoothstep(8.0, 40.0, depth);
    let foam = clamp(foam_band + caps * 0.8, 0.0, 1.0);
    col = mix(col, sea_foam.rgb, foam * (1.0 - sea.v.w * 0.55));

    var alpha = 1.0;
#ifdef DEPTH_PREPASS
    alpha = clamp(0.2 + 0.8 * smoothstep(0.0, 2.2, depth) + smoothstep(4.0, 14.0, coarse), 0.0, 1.0);
    alpha = max(alpha, foam);
#endif
    pbr_input.material.base_color = vec4<f32>(col, alpha);
    pbr_input.material.perceptual_roughness = mix(0.08, 0.7, foam);
    pbr_input.material.reflectance = vec3<f32>(0.5);

    var out: FragmentOutput;
    out.color = apply_pbr_lighting(pbr_input);
    out.color.a = alpha;
    out.color = main_pass_post_lighting_processing(pbr_input, out.color);
    return out;
}
