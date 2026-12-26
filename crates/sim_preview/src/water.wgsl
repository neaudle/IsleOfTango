// Stylised sea: depth tint, wind-driven ripples, travelling swell, a narrow
// shoreline foam line and wind-streaked whitecaps. Vertex colour red carries
// the water depth in metres (negative over land) from the shared seabed.
// Presentation only.
#import bevy_pbr::{
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
    forward_io::{VertexOutput, FragmentOutput},
    mesh_view_bindings::globals,
}

// Keep field order and types in sync with water.rs's Sea uniform block.
struct SeaParams {
    // x: chop (0..1 from wind), y: whitecap cover (0 below 30 km/h),
    // z: downwind heading in the xz plane (radians), w: night 0..1
    v: vec4<f32>,
    tint: vec4<f32>,
    sky: vec4<f32>,
    shallow: vec4<f32>,
    deep: vec4<f32>,
    foam: vec4<f32>,
    bay_shore: vec4<f32>,
    // Zone centre xz, radius and mean energy; then each rock's position,
    // radius, energy and seaward direction. Unused rocks have zero energy.
    cape: vec4<f32>,
    rocks: array<vec4<f32>, 8>,
    rock_sea: array<vec4<f32>, 8>,
    // x: chart 0 (the sea itself) .. 1 (the island map's drawn sheet).
    chart: vec4<f32>,
}
@group(#{MATERIAL_BIND_GROUP}) @binding(100) var<uniform> sea: SeaParams;

// Foam line width at the waterline, metres.
const FOAM_M: f32 = 3.0;

// A whole-number hash of a lattice cell; see turf.wgsl for why not fract().
fn hash(p: vec2<f32>) -> f32 {
    let q = bitcast<vec2<u32>>(vec2<i32>(floor(p * 8.0 + 0.5)));
    var h = q.x * 0x27d4eb2du + q.y * 0x165667b1u + 0x9e3779b9u;
    h = (h ^ (h >> 15u)) * 0x2c1b3c6du;
    h = (h ^ (h >> 12u)) * 0x297a2d39u;
    h = h ^ (h >> 15u);
    return f32(h >> 8u) * (1.0 / 16777216.0);
}
fn vnoise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    return mix(mix(hash(i), hash(i + vec2<f32>(1.0, 0.0)), u.x),
               mix(hash(i + vec2<f32>(0.0, 1.0)), hash(i + vec2<f32>(1.0, 1.0)), u.x), u.y);
}
// Fade each component before it becomes too fine for the projected pixel.
fn wave_filter(phase_width: f32) -> f32 {
    return 1.0 - smoothstep(0.65, 2.4, phase_width);
}

// Height and its analytic gradient in wind coordinates. The secondary wave
// bends the crests so crossing wave trains don't read as a regular lattice.
// `drift` is a slow irregular phase offset: it lets crests wander so a wide
// view of open sea is not a repeating zigzag.
fn wave(q: vec2<f32>, t: f32, k: vec2<f32>, rate: f32,
        bend: vec2<f32>, bend_rate: f32, drift: f32) -> vec3<f32> {
    let bend_phase = dot(q, bend) - t * bend_rate;
    let bend_weight = 0.85 * wave_filter(fwidth(bend_phase));
    let carrier = dot(q, k) - t * rate;
    let phase = carrier + bend_weight * sin(bend_phase) + drift;
    let weight = wave_filter(fwidth(carrier) + bend_weight * fwidth(bend_phase));
    let gradient = k + bend_weight * cos(bend_phase) * bend;
    return weight * vec3<f32>(sin(phase), cos(phase) * gradient);
}

// Finite-difference gradient of a drifting noise height, in wind coordinates.
// Quintic interpolation: the slope of the cubic kind creases at cell edges.
// A lattice hash that stays random on cell numbers in the thousands, where
// `hash` above runs out of float precision and speckles.
fn cell(p: vec2<f32>) -> f32 {
    var q = fract(vec3<f32>(p.x, p.y, p.x) * 0.1031);
    q += dot(q, q.yzx + 33.33);
    return fract((q.x + q.y) * q.z);
}
fn qnoise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    return mix(mix(cell(i), cell(i + vec2<f32>(1.0, 0.0)), u.x),
               mix(cell(i + vec2<f32>(0.0, 1.0)), cell(i + vec2<f32>(1.0, 1.0)), u.x), u.y);
}
fn noise_slope(a: vec2<f32>, e: f32) -> vec2<f32> {
    return vec2<f32>(qnoise(a + vec2<f32>(e, 0.0)) - qnoise(a - vec2<f32>(e, 0.0)),
                     qnoise(a + vec2<f32>(0.0, e)) - qnoise(a - vec2<f32>(0.0, e)));
}
// Crests a few metres apart and several times longer across the wind.
fn crests(q: vec2<f32>, t: f32) -> vec2<f32> {
    let a = vec2<f32>(q.x * 0.26, q.y * 0.075) - vec2<f32>(t * 0.33, t * 0.02);
    let b = vec2<f32>(q.x * 0.11 + q.y * 0.03, q.y * 0.05 - q.x * 0.02) - vec2<f32>(t * 0.17, -t * 0.03);
    return noise_slope(a, 0.5) * vec2<f32>(0.26, 0.075) * 0.55
        + noise_slope(b, 0.5) * vec2<f32>(0.11, 0.05) * 1.3;
}
fn fine(q: vec2<f32>, t: f32) -> vec2<f32> {
    let a = q * 0.9 + vec2<f32>(-t * 0.7, t * 0.31);
    let b = vec2<f32>(q.x * 1.7 - q.y * 0.6, q.y * 1.5 + q.x * 0.5) + vec2<f32>(-t * 0.9, -t * 0.44);
    return noise_slope(a, 0.5) * 0.11 + noise_slope(b, 0.5) * 0.08;
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var pbr_input = pbr_input_from_standard_material(in, is_front);
    let t = globals.time;
    let p = in.world_position.xz;
    let chop = sea.v.x;
    // Sample the seabed directly below the water. The prepass measures
    // along the camera ray, which can pick up dry ground at shallow angles.
    let depth = max(in.color.r, 0.0);

    let dw = vec2<f32>(cos(sea.v.z), sin(sea.v.z));
    let crosswind = vec2<f32>(-dw.y, dw.x);
    let q = vec2<f32>(dot(p, dw), dot(p, crosswind));
    // A few long, slow sines at unrelated headings, in radians of swell
    // phase (value noise shows its cell edges here). Waves also come in
    // sets, and from far off the sea flattens instead of drawing stripes.
    let wander = 2.8 * sin(dot(q, vec2<f32>(0.0061, 0.0043))
            + 1.4 * sin(dot(q, vec2<f32>(-0.0037, 0.0052)) + t * 0.011))
        + 2.1 * sin(dot(q, vec2<f32>(-0.0029, 0.0113)) + 1.7 - t * 0.008)
        + 1.3 * sin(dot(q, vec2<f32>(0.0171, -0.0083)) + 4.1);
    let sets = 0.72 + 0.3 * sin(dot(q, vec2<f32>(0.0083, -0.0031)) + 0.9)
        + 0.26 * sin(dot(q, vec2<f32>(-0.0044, -0.0097)) + t * 0.02);
    let far = 1.0 - 0.75 * smoothstep(0.25, 1.6, length(fwidth(p)));
    let swell = wave(q, t, vec2<f32>(0.035, 0.016), 0.63, vec2<f32>(0.013, -0.026), 0.19, wander)
        * (sets * far);
    let chop_wave = wave(q, t, vec2<f32>(0.21, -0.09), 1.48, vec2<f32>(0.036, 0.11), 0.39, wander * 1.7);
    let ripple = wave(q, t, vec2<f32>(0.47, 0.19), 2.72, vec2<f32>(0.12, -0.17), 0.62, wander * 2.3);
    let far_chop = 1.0 - 0.85 * smoothstep(0.15, 1.1, length(fwidth(p)));
    // Irregular water between the trains: short crests lying across the
    // wind and a finer cross ripple, both from drifting noise, so no two
    // patches of sea repeat and the sine trains never show as a lattice.
    let px = length(fwidth(p));
    let crest_w = 1.0 - smoothstep(1.2, 5.0, px);
    let fine_w = (1.0 - smoothstep(0.25, 1.4, px)) * (0.35 + 0.65 * chop);
    let rough = vec3<f32>(0.0, crests(q, t) * crest_w + fine(q, t) * fine_w);
    let surface = swell * 0.16 + chop_wave * ((0.12 + 0.5 * chop) * far_chop) + ripple * (0.15 * chop)
        + rough;
    let gradient = surface.y * dw + surface.z * crosswind;
    // Gentle: under a low sun a steep facet falls wholly into shade, and the
    // sea broke into teal and navy blotches.
    let slope = gradient * (0.3 + 0.9 * chop);
    pbr_input.N = normalize(vec3<f32>(-slope.x, 1.0, -slope.y));

    // Depth colour: a dark, greyed shallow tint at the waterline easing into
    // the open-sea colour, using the same depth inside and outside ports.
    let tint_d = depth;
    var col = mix(sea.shallow.rgb, sea.deep.rgb, smoothstep(0.0, sea.shallow.a, tint_d));
    let patches = vnoise(p * 0.12) - 0.5;
    col *= 1.0 + 0.025 * patches;
    // The hour and the weather: tint the water, then let open water mirror the sky.
    col *= sea.tint.rgb;
    col = mix(col, sea.sky.rgb, sea.sky.a * (0.3 + 0.7 * smoothstep(4.0, 60.0, tint_d)));
    // Wave crests catch light.
    col += vec3<f32>(0.05, 0.07, 0.08) * smoothstep(0.55, 1.2, surface.x) * (0.4 + chop);

    // Shoreline foam: a narrow broken line at most FOAM_M metres out from the
    // waterline, breathing with the surge. Distance from the waterline is the
    // depth over the local seabed slope, so a gentle shelf does not widen it.
    let run = max(length(fwidth(p)), 1e-3);
    let seabed_slope = max(fwidth(depth) / run, 0.03);
    let dist = depth / seabed_slope;
    let surge = 0.5 + 0.5 * sin(t * (0.7 + chop) + vnoise(p * 0.05) * 6.0);
    let width = FOAM_M * (0.45 + 0.55 * surge);
    let edge = (1.0 - smoothstep(0.0, width, dist)) * step(0.001, depth)
        * (1.0 - smoothstep(0.8, 1.6, depth));
    let lace = vnoise(p * 0.9 + vec2<f32>(t * 0.3, 0.0));
    var foam_band = edge * smoothstep(0.35, 0.7, lace + edge * 0.3);

    // Breakers on an exposed coast (Storm Cape Light). Surf gathers on each
    // projecting rock: a white core where the sea bursts on it, then sets of
    // crests rolling in to it, fanned along the shore and out to sea. Energy
    // comes from the rock's exposure and the wind (`surf::breaker_energy`).
    // Between the rocks the ordinary shore foam is held back, so the water
    // there stays dark.
    let zone = step(0.001, sea.cape.z) * (1.0 - smoothstep(sea.cape.z, sea.cape.z + 80.0, distance(p, sea.cape.xy)));
    if zone > 0.0 {
        var surf = 0.0;
        let spray = vnoise(p * 0.6 + vec2<f32>(t * 0.7, -t * 0.4));
        for (var i = 0; i < 8; i++) {
            let r = sea.rocks[i];
            let e = r.w;
            if e <= 0.0 {
                continue;
            }
            let s = sea.rock_sea[i].xy;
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
        surf = clamp(surf * step(0.001, depth), 0.0, 1.0);
        let gap = zone * clamp(sea.cape.w * 1.6, 0.0, 1.0) * (1.0 - surf);
        foam_band = max(foam_band * (1.0 - 0.88 * gap), surf * zone);
        col *= 1.0 - 0.18 * gap * (1.0 - smoothstep(0.0, 25.0, dist));
    }

    // Sheltered wash on Lantern Bay's natural bank. The blend ends before
    // the worked slip. Keep the gaps fixed to the shore as the wash moves.
    let shelter = sea.bay_shore.z * (1.0 - smoothstep(105.0, 150.0, distance(p, sea.bay_shore.xy)));
    if shelter > 0.0 {
        let q = p - sea.bay_shore.xy;
        let patches = vnoise(q * 0.14) * 0.72 + vnoise(q * 0.39) * 0.28;
        let pulse = 0.5 + 0.5 * sin(t * (0.7 + chop) + patches * 5.0);
        let reach = mix(0.45, 1.65, pulse) * mix(0.65, 1.15, patches);
        let wash = (1.0 - smoothstep(reach * 0.25, reach, dist))
            * (1.0 - smoothstep(0.22, 0.85, depth)) * step(0.001, depth);
        let broken = smoothstep(0.38, 0.65, patches) * mix(0.55, 1.0, lace);
        foam_band = mix(foam_band, wash * broken * 0.60, shelter);
    }

    // Whitecaps follow resolved chop crests. Two oblique wave phases
    // break the foam into patches elongated downwind.
    let cover = sea.v.y;
    let streak = wave(q, t, vec2<f32>(0.009, 0.083), 0.29, vec2<f32>(0.025, -0.041), 0.13, wander * 0.4);
    let lanes = smoothstep(0.1, 0.77, streak.x + patches * 0.24);
    let caps = lanes * smoothstep(1.0 - 0.55 * cover, 1.03 - 0.23 * cover, chop_wave.x)
        * cover * smoothstep(8.0, 40.0, depth);
    let foam = clamp(foam_band + caps * 0.8, 0.0, 1.0);
    col = mix(col, sea.foam.rgb, foam * (1.0 - sea.v.w * 0.55));

    // Clear over the first half metre, then the water's own colour: a long
    // fade smeared wet sand far out into the bays.
    let alpha = max(0.35 + 0.65 * smoothstep(0.0, 2.2, depth), foam) * step(0.001, depth);
    pbr_input.material.base_color = vec4<f32>(col, alpha);
    pbr_input.material.perceptual_roughness = mix(0.08, 0.7, foam);
    pbr_input.material.reflectance = vec3<f32>(0.5);

    var out: FragmentOutput;
    out.color = apply_pbr_lighting(pbr_input);
    out.color.a = alpha;
    out.color = main_pass_post_lighting_processing(pbr_input, out.color);
    if sea.chart.x > 0.0 {
        // The island map's sea: flat layer tints stepping down with depth, an
        // inked coast, and a fine line at each step as on a sounding chart.
        var sheet = vec3<f32>(0.740, 0.870, 0.890);
        sheet = mix(sheet, vec3<f32>(0.630, 0.800, 0.850), smoothstep(1.5, 3.0, depth));
        sheet = mix(sheet, vec3<f32>(0.530, 0.730, 0.810), smoothstep(8.0, 11.0, depth));
        sheet = mix(sheet, vec3<f32>(0.460, 0.670, 0.770), smoothstep(26.0, 32.0, depth));
        let dw = max(fwidth(depth), 1e-5);
        let soundings = (1.0 - smoothstep(0.0, 1.2 * dw, abs(depth - 10.0)))
            + (1.0 - smoothstep(0.0, 1.2 * dw, abs(depth - 30.0)));
        sheet = mix(sheet, vec3<f32>(0.160, 0.330, 0.450), clamp(soundings, 0.0, 1.0) * 0.35);
        let coast = (1.0 - smoothstep(0.0, 1.6 * dw, depth)) * step(0.001, depth);
        sheet = mix(sheet, vec3<f32>(0.060, 0.130, 0.200), coast * 0.9);
        out.color = vec4<f32>(mix(out.color.rgb, sheet, sea.chart.x),
            mix(alpha, step(0.001, depth), sea.chart.x));
    }
    return out;
}
