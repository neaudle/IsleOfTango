// Stylised sea: depth colour, wind-driven ripples, travelling swell, waves
// that shoal and break along the shore, and wind-streaked whitecaps. Vertex
// colour red carries the water depth in metres at mean sea level (negative
// over land) from the shared seabed; green how open the water is to the
// ocean, which scales swell, chop and surf; blue how steeply the bed falls,
// which is where kelp finds rock to hold.
// Presentation only.
#import bevy_pbr::{
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
    forward_io::{VertexOutput, FragmentOutput},
    mesh_view_bindings::{globals, view},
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
    // Open-ocean colour (rgb).
    abyss: vec4<f32>,
    // The first metre of water over the bed (rgb).
    clear: vec4<f32>,
    // A kelp canopy lying on the surface (rgb).
    kelp: vec4<f32>,
    // Zone centre xz, radius and mean energy; then each rock's position,
    // radius, energy and seaward direction. Unused rocks have zero energy.
    cape: vec4<f32>,
    rocks: array<vec4<f32>, 8>,
    rock_sea: array<vec4<f32>, 8>,
    // x: chart 0 (the sea itself) .. 1 (the island map's drawn sheet).
    // y: the tide over mean sea level, metres. z: rain falling, 0..1.
    chart: vec4<f32>,
}
@group(#{MATERIAL_BIND_GROUP}) @binding(100) var<uniform> sea: SeaParams;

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
// Gradient noise: a slope taken from value noise shows the lattice as
// flat-topped boxes; this has no plateaux to show.
fn lean(i: vec2<f32>) -> vec2<f32> {
    let a = cell(i) * 6.2831853;
    return vec2<f32>(cos(a), sin(a));
}
fn gnoise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    let a = dot(lean(i), f);
    let b = dot(lean(i + vec2<f32>(1.0, 0.0)), f - vec2<f32>(1.0, 0.0));
    let c = dot(lean(i + vec2<f32>(0.0, 1.0)), f - vec2<f32>(0.0, 1.0));
    let d = dot(lean(i + vec2<f32>(1.0, 1.0)), f - vec2<f32>(1.0, 1.0));
    return mix(mix(a, b, u.x), mix(c, d, u.x), u.y);
}
fn noise_slope(a: vec2<f32>, e: f32) -> vec2<f32> {
    return vec2<f32>(gnoise(a + vec2<f32>(e, 0.0)) - gnoise(a - vec2<f32>(e, 0.0)),
                     gnoise(a + vec2<f32>(0.0, e)) - gnoise(a - vec2<f32>(0.0, e)));
}
// Crests a few metres apart and two or three times longer across the wind,
// and an older sea crossing them at about forty degrees. `lean` (0..1)
// says which of the two has this stretch of water, and wanders from place
// to place, so the crests never all lie one way like hatching.
fn crests(q: vec2<f32>, t: f32, lean: f32) -> vec2<f32> {
    let a = vec2<f32>(q.x * 0.23, q.y * 0.1) - vec2<f32>(t * 0.33, t * 0.02);
    let b = vec2<f32>(q.x * 0.11 + q.y * 0.03, q.y * 0.05 - q.x * 0.02) - vec2<f32>(t * 0.17, -t * 0.03);
    let r = vec2<f32>(q.x * 0.77 + q.y * 0.64, q.y * 0.77 - q.x * 0.64);
    let c = vec2<f32>(r.x * 0.18, r.y * 0.085) - vec2<f32>(t * 0.21, -t * 0.015);
    let cs = noise_slope(c, 0.5) * vec2<f32>(0.18, 0.085);
    return noise_slope(a, 0.5) * vec2<f32>(0.23, 0.1) * (0.2 + 0.75 * lean)
        + noise_slope(b, 0.5) * vec2<f32>(0.11, 0.05) * 1.3
        + vec2<f32>(cs.x * 0.77 - cs.y * 0.64, cs.x * 0.64 + cs.y * 0.77) * (0.95 - 0.75 * lean);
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
    // The mesh carries depth at mean sea level; the tide lifts the plane,
    // so the water is that much deeper and the waterline moves up the shore.
    let depth = max(in.color.r + sea.chart.y, 0.0);
    // How open this water is to the ocean (`water::exposure`): 0 in a cove,
    // 1 on a straight ocean coast and offshore. Swell, chop and surf all
    // scale with it, so a harbour lies glassy and a headland works.
    let expo = clamp(in.color.g, 0.0, 1.0);
    let lee = mix(0.3, 1.0, expo);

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
    // Neither is worked out from further off than it can be seen.
    var rough = vec3<f32>(0.0);
    if crest_w > 0.0 {
        rough = vec3<f32>(0.0, crests(q, t, 0.5 + 0.5 * sin(wander * 0.9 + 0.6)) * crest_w);
    }
    if fine_w > 0.0 {
        rough += vec3<f32>(0.0, fine(q, t) * fine_w);
    }
    let surface = (swell * 0.16 + chop_wave * ((0.12 + 0.5 * chop) * far_chop) + ripple * (0.15 * chop)
        + rough) * lee;
    let gradient = surface.y * dw + surface.z * crosswind;
    // Gentle: under a low sun a steep facet falls wholly into shade, and the
    // sea broke into teal and navy blotches.
    let slope = gradient * (0.3 + 0.9 * chop);
    pbr_input.N = normalize(vec3<f32>(-slope.x, 1.0, -slope.y));

    // Depth colour. Over the first metre the water is glass with a green
    // cast and the bed shows through; then jade, teal, the bay's blue, and
    // the darker slate of deep water offshore, so the seabed's shape reads
    // from above as it does from a hill.
    var col = mix(sea.clear.rgb, sea.shallow.rgb, smoothstep(0.3, 4.0, depth));
    col = mix(col, sea.deep.rgb, smoothstep(2.5, sea.shallow.a, depth));
    col = mix(col, sea.abyss.rgb, smoothstep(22.0, 110.0, depth));
    // Cat's-paws: gusts ruffle the open water in drifting patches a little
    // darker than the slicks between them, and wider lanes show from far up.
    let gust = qnoise(q * vec2<f32>(0.021, 0.034) - vec2<f32>(t * 0.11, t * 0.013))
        + 0.6 * qnoise(q * vec2<f32>(0.0043, 0.0071) + vec2<f32>(-t * 0.021, 17.0)) - 0.8;
    col *= 1.0 - 0.085 * gust * expo * smoothstep(1.5, 8.0, depth);
    // Kelp. Off open shores, where the bottom is three to a dozen metres
    // down, the forest reaches the surface and lies along it in ragged
    // olive beds, combed out by the swell. Sheltered sand grows none, and
    // the surf keeps the first few metres clear. The fronds damp the water
    // they lie on, so a bed is also a slick.
    var canopy = 0.0;
    let kelp_zone = smoothstep(2.4, 4.2, depth) * (1.0 - smoothstep(9.0, 15.0, depth))
        * smoothstep(0.32, 0.62, expo) * smoothstep(0.03, 0.075, in.color.b);
    if kelp_zone > 0.0 {
        let sway = 0.22 * vec2<f32>(sin(t * 0.52 + p.x * 0.05), cos(t * 0.43 + p.y * 0.05));
        let bed = gnoise(p * 0.0093 + vec2<f32>(31.7, 4.1)) + 0.55 * gnoise(p * 0.031 + vec2<f32>(5.3, 19.9));
        let ragged = gnoise(p * 0.19 + sway) * 0.3 + (vnoise(p * 0.8 + sway * 2.0) - 0.5) * 0.22;
        canopy = smoothstep(0.14, 0.27, bed + ragged * (1.0 - smoothstep(0.5, 3.0, px))) * kelp_zone;
        // Fronds streaming one way, with water showing between them.
        let strand = vnoise(vec2<f32>(q.x * 0.33 + sway.x, q.y * 1.7 + sway.y * 3.0));
        let gaps = mix(0.5, 1.0, smoothstep(0.3, 0.62, strand));
        let cover = canopy * mix(gaps, 0.8, smoothstep(0.3, 1.5, px));
        col = mix(col, sea.kelp.rgb * (0.85 + 0.3 * strand), cover * 0.78);
    }
    // The hour and the weather: tint the water, then let open water mirror the sky.
    col *= sea.tint.rgb;
    // Windward faces of the waves stand a shade lighter than their backs.
    // Seen from above there is no glint to show them, only this.
    let steep = surface.y * 9.0;
    let emboss = steep / (1.0 + abs(steep));
    col *= 1.0 + 0.15 * emboss * smoothstep(0.6, 3.0, depth) * clamp(0.55 + 0.9 * gust, 0.2, 1.3)
        * (1.0 - 0.7 * canopy);
    // Still water mirrors more than worked water, and all water mirrors the
    // sky when looked along rather than down into.
    let view_dir = normalize(view.world_position.xyz - in.world_position.xyz);
    let grazing = pow(1.0 - clamp(dot(pbr_input.N, view_dir), 0.0, 1.0), 5.0);
    let mirror = sea.sky.a * (0.3 + 0.7 * smoothstep(4.0, 60.0, depth)) * mix(1.25, 1.0, expo)
        + 0.7 * grazing;
    col = mix(col, sea.sky.rgb, clamp(mirror, 0.0, 0.9));

    // Waves feel the bottom. Inside a few metres of water the crests turn
    // to lie along the shore, close up and run in: their phase follows the
    // depth itself (the square root, as shallow-water speed goes), so every
    // line follows the seabed's contours and the lines bunch as they shoal.
    let run = max(length(fwidth(p)), 1e-3);
    let seabed_slope = max(fwidth(depth) / run, 0.03);
    let dist = depth / seabed_slope;
    let wobble = (vnoise(p * 0.045) - 0.5) * 3.2 + (vnoise(p * 0.011 + vec2<f32>(7.0, 3.0)) - 0.5) * 6.0;
    let shoal_phase = 7.5 * sqrt(depth + 0.04) + t * (0.75 + 0.35 * chop) + wobble;
    let shoal_px = wave_filter(fwidth(shoal_phase));
    let roll = sin(shoal_phase);
    // A gale on an open shore breaks in a fathom of water; a calm day in a
    // cove barely wets the stones.
    let energy = (0.18 + 0.82 * expo) * (0.5 + 0.75 * chop);
    let shoaling = (1.0 - smoothstep(2.5, 7.0, depth)) * smoothstep(0.05, 0.5, depth) * shoal_px;
    // A steep bright face, a long dark back.
    col *= 1.0 + shoaling * energy * (0.16 * smoothstep(0.35, 1.0, roll) - 0.05);

    // Surf. A crest breaks where the water is about as deep as the wave is
    // high and runs on in as a line of foam, leaving lace behind it that
    // thins until the next one. On a sheltered shore that is a hand's width
    // of wash at the edge; on an open one, two or three white lines.
    let break_depth = 0.12 + 1.25 * energy;
    let surf_zone = (1.0 - smoothstep(break_depth * 0.55, break_depth, depth)) * step(0.001, depth);
    let lace = vnoise(p * 0.9 + vec2<f32>(t * 0.3, 0.0));
    let lace_wide = vnoise(p * 0.31 - vec2<f32>(0.0, t * 0.17));
    let lace_fine = vnoise(p * 2.3 + vec2<f32>(-t * 0.2, t * 0.25));
    let weave = lace * 0.45 + lace_fine * 0.3 + lace_wide * 0.4;
    let bore = smoothstep(0.45, 0.95, roll) * shoal_px;
    // Behind the bore the foam is torn into holes that widen as it ages.
    let age = 0.5 - 0.5 * cos(shoal_phase - 1.2);
    let torn = smoothstep(0.28 + 0.5 * age, 0.42 + 0.5 * age, weave);
    let spent = torn * (1.0 - 0.75 * age);
    // The last of each wave slides up the sand as a thin bright edge, wider
    // here and narrower there, and gone where the lace has holes.
    let swash_reach = (0.03 + 0.14 * energy * (0.5 + 0.5 * sin(t * (0.75 + 0.35 * chop) + wobble + 1.5)))
        * (0.35 + 1.3 * lace_wide);
    let swash = (1.0 - smoothstep(swash_reach * 0.4, swash_reach, depth)) * step(0.001, depth)
        * smoothstep(0.2, 0.5, weave);
    var foam_band = clamp(max(surf_zone * max(bore * smoothstep(0.25, 0.5, weave + 0.2), spent), swash), 0.0, 1.0);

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

    // Whitecaps. A crest breaks where its lee face is steepest, so each
    // cap is a short ragged line lying across the wind, never longer than
    // the crest it rides, with torn foam trailing off its back. They come
    // in lanes where the gusts are and thin toward sheltered water.
    let cover = sea.v.y;
    var caps = 0.0;
    if cover > 0.0 && crest_w > 0.0 {
        let lanes = smoothstep(-0.25, 0.35, gust);
        let steepness = -rough.y / max(crest_w, 0.05);
        let brink = 0.112 - 0.055 * cover;
        let breaking = smoothstep(brink, brink + 0.02, steepness);
        let trail = smoothstep(brink - 0.025, brink, steepness) * smoothstep(0.5, 0.8, weave) * 0.45;
        caps = expo * lanes * max(breaking, trail) * smoothstep(0.0, 0.2, cover)
            * smoothstep(5.0, 25.0, depth) * crest_w;
    }
    let foam = clamp(foam_band + caps * 0.8, 0.0, 1.0);
    col = mix(col, sea.foam.rgb, foam * (1.0 - sea.v.w * 0.55));

    // Rain: each drop a ring that widens and fades, seen from close to;
    // from further off the rings only dull the water and grey it.
    let rain = sea.chart.z;
    if rain > 0.01 {
        let close = 1.0 - smoothstep(0.03, 0.14, px);
        var rings = 0.0;
        for (var layer = 0; layer < 2; layer++) {
            let g = p * (1.25 + 0.4 * f32(layer)) + vec2<f32>(17.3, 9.1) * f32(layer);
            let i = floor(g);
            let centre = (vec2<f32>(cell(i + vec2<f32>(7.7, 1.3)), cell(i + vec2<f32>(3.1, 8.9))) - 0.5) * 0.5;
            let age = fract(t * 1.15 + cell(i) * 7.0);
            let r = length(fract(g) - 0.5 - centre);
            rings += (1.0 - smoothstep(0.0, 0.045, abs(r - age * 0.4))) * (1.0 - age) * (1.0 - age);
        }
        col += sea.foam.rgb * (0.2 * rings * rain * close * (1.0 - sea.v.w * 0.6));
        col = mix(col, col * 0.9 + vec3<f32>(0.02), rain * (1.0 - close) * 0.8);
    }

    // Glass over the first hand's depth, then quickly the water's own
    // colour: a long fade smeared wet sand far out into the bays.
    let alpha = max(1.0 - 0.82 * exp(-depth * 1.7), foam) * step(0.001, depth);
    pbr_input.material.base_color = vec4<f32>(col, alpha);
    pbr_input.material.perceptual_roughness = mix(0.08 + 0.3 * rain + 0.25 * canopy, 0.7, foam);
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
