// The island's ground up close (turf.rs). The vertex colour still says what
// grows where and in which season; this adds what the eye expects on maritime
// tundra: straw and moss in drifts, tussocks, combed blades, summer flowers,
// and veined, lichened rock and pebbled shingle where nothing grows.
#import bevy_pbr::{
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
    forward_io::{VertexOutput, FragmentOutput},
    mesh_view_bindings::view,
}

// Keep in sync with turf.rs's Turf uniform.
struct Turf {
    // x: bloom 0 (no flowers) .. 1 (midsummer).
    // y: chart 0 (the ground itself) .. 1 (the island map's drawn sheet).
    // z: the height of the sea, which snow is measured above.
    v: vec4<f32>,
}
@group(#{MATERIAL_BIND_GROUP}) @binding(100) var<uniform> turf: Turf;
// Centimetres of lying snow at every 100 m of height, sea level first
// (snow.rs). Keep in sync with bridge::SNOW_LEVELS.
@group(#{MATERIAL_BIND_GROUP}) @binding(101) var<uniform> snow_levels: array<vec4<f32>, 4>;

fn snow_depth(h: f32) -> f32 {
    let l = clamp(h / 100.0, 0.0, 14.999);
    let i = u32(floor(l));
    let a = snow_levels[i / 4u][i % 4u];
    let b = snow_levels[(i + 1u) / 4u][(i + 1u) % 4u];
    return mix(a, b, fract(l));
}

// A whole-number hash of a lattice cell (eighths are kept, for the salts
// added to a cell's id). The usual fract(p * 123.34) runs out of float
// precision a few kilometres from the origin: on the far islands every
// noise built on it collapsed into ruled stripes.
fn hash(p: vec2<f32>) -> f32 {
    let q = bitcast<vec2<u32>>(vec2<i32>(floor(p * 8.0 + 0.5)));
    var h = q.x * 0x27d4eb2du + q.y * 0x165667b1u + 0x9e3779b9u;
    h = (h ^ (h >> 15u)) * 0x2c1b3c6du;
    h = (h ^ (h >> 12u)) * 0x297a2d39u;
    h = h ^ (h >> 15u);
    return f32(h >> 8u) * (1.0 / 16777216.0);
}
fn hash2(p: vec2<f32>) -> vec2<f32> {
    return vec2<f32>(hash(p), hash(p + vec2<f32>(17.3, 91.7)));
}
fn vnoise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    // Quintic: the cubic kind creases along cell edges once thresholded.
    let u = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    return mix(
        mix(hash(i), hash(i + vec2<f32>(1.0, 0.0)), u.x),
        mix(hash(i + vec2<f32>(0.0, 1.0)), hash(i + vec2<f32>(1.0, 1.0)), u.x),
        u.y
    );
}
// Distance to the nearest of one jittered point per cell, and that cell's id.
fn nearest(p: vec2<f32>) -> vec3<f32> {
    let cell = floor(p);
    var best = vec3<f32>(9.0, 0.0, 0.0);
    for (var j = -1; j <= 1; j++) {
        for (var i = -1; i <= 1; i++) {
            let c = cell + vec2<f32>(f32(i), f32(j));
            let at = c + 0.15 + 0.7 * hash2(c);
            let dist = distance(p, at);
            if dist < best.x {
                best = vec3<f32>(dist, c.x, c.y);
            }
        }
    }
    return best;
}

// Height of the tussock cover at a point, 0..1. Only some cells hold one.
fn tussock(q: vec2<f32>) -> f32 {
    let hit = nearest(q);
    let id = vec2<f32>(hit.y, hit.z);
    let size = 0.22 + 0.2 * hash(id);
    return step(0.42, hash(id + 3.0)) * (1.0 - smoothstep(size * 0.2, size, hit.x));
}

// The island map's land: layer tints by height, relief shaded from the
// north-west as on a printed sheet, and contours every 20 m with a heavier
// one each 100 m. Colours are linear.
fn chart_land(h: f32, normal: vec3<f32>, base: vec3<f32>) -> vec3<f32> {
    let low = vec3<f32>(0.640, 0.740, 0.420);
    let mid = vec3<f32>(0.840, 0.800, 0.500);
    let high = vec3<f32>(0.760, 0.600, 0.400);
    let top = vec3<f32>(0.930, 0.920, 0.900);
    var col = mix(low, mid, smoothstep(5.0, 120.0, h));
    col = mix(col, high, smoothstep(120.0, 380.0, h));
    col = mix(col, top, smoothstep(480.0, 700.0, h));
    // What actually covers the ground still shows through a little: bog,
    // bare rock, sand and winter snow.
    let hi = max(base.r, max(base.g, base.b));
    col = mix(col, col * (0.55 + 0.9 * hi) + (base - hi) * 0.35, 0.3);
    // Relief, exaggerated: these hills are gentle from straight above.
    let n = normalize(vec3<f32>(normal.x * 3.5, normal.y, normal.z * 3.5));
    let lit = dot(n, normalize(vec3<f32>(-0.62, 0.55, -0.56)));
    col *= 0.62 + 0.62 * clamp(lit, 0.0, 1.0);
    let c = h / 20.0;
    let w = max(fwidth(c), 1e-5);
    let fine = (1.0 - smoothstep(0.0, 1.3 * w, abs(fract(c - 0.5) - 0.5)))
        * (1.0 - smoothstep(0.07, 0.2, w));
    // Low ground gets a 10 m line once the map is close enough to space them.
    let c1 = h / 10.0;
    let w1 = max(fwidth(c1), 1e-5);
    let close = (1.0 - smoothstep(0.0, 1.2 * w1, abs(fract(c1 - 0.5) - 0.5)))
        * (1.0 - smoothstep(0.03, 0.09, w1));
    let c5 = h / 100.0;
    let w5 = max(fwidth(c5), 1e-5);
    let index = (1.0 - smoothstep(0.0, 2.2 * w5, abs(fract(c5 - 0.5) - 0.5)))
        * (1.0 - smoothstep(0.3, 0.7, w5));
    let ink = vec3<f32>(0.20, 0.11, 0.05);
    return mix(col, ink, clamp(close * 0.16 + fine * 0.3 + index * 0.5, 0.0, 0.7) * step(1.0, h));
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var pbr_input = pbr_input_from_standard_material(in, is_front);
    let p = in.world_position.xz;
    let base = pbr_input.material.base_color.rgb;
    // Metres one pixel covers: detail finer than this is left out.
    let px = max(fwidth(p.x), fwidth(p.y));
    let near = clamp(1.4 - px * 14.0, 0.0, 1.0);
    let mid = clamp(1.4 - px * 2.2, 0.0, 1.0);

    let hi = max(base.r, max(base.g, base.b));
    let lo = min(base.r, min(base.g, base.b));
    let chroma = (hi - lo) / max(hi, 0.001);
    // Growing ground is strongly coloured with blue its weakest channel;
    // rock, shingle, wet ground and snow are close to grey.
    // Pale beach sand is coloured too, but weakly for how bright it is.
    let sand = smoothstep(0.3, 0.4, hi) * (1.0 - smoothstep(0.5, 0.6, chroma));
    let growing = smoothstep(0.28, 0.4, chroma) * smoothstep(0.0, 0.012, min(base.r, base.g) - base.b)
        * (1.0 - sand);
    let stone = (1.0 - smoothstep(0.2, 0.34, chroma)) * (1.0 - smoothstep(0.4, 0.6, hi));

    let n1 = vnoise(p * 0.11);
    let n2 = vnoise(p * 0.47 + 7.0);
    let n3 = vnoise(p * 1.9);

    // Turf: drifts of straw and moss a few metres across.
    var g = base;
    let turned = vec2<f32>(p.x * 0.8 - p.y * 0.6, p.x * 0.6 + p.y * 0.8);
    let straw = smoothstep(0.42, 0.74, n1 * 0.4 + vnoise(turned * 0.23 + 31.0) * 0.35 + n2 * 0.25);
    let moss = smoothstep(0.5, 0.82, vnoise(p * 0.07 + 20.0) * 0.5 + n3 * 0.5);
    g = mix(g, g * vec3<f32>(1.3, 1.2, 0.62), straw * 0.7);
    g = mix(g, g * vec3<f32>(0.5, 0.82, 0.6), moss * 0.6);
    // Seen from a hill or the air: dark crowberry and heather in sweeps a
    // hundred metres across, pale bent grass between them. Without these the
    // whole island was one even green.
    // Warped and summed across turned lattices, so no cell edge shows.
    let bend = vec2<f32>(vnoise(p * 0.013 + 5.0), vnoise(p * 0.013 + 23.0)) - 0.5;
    let sp = p + bend * 42.0;
    let turned2 = vec2<f32>(sp.x * 0.47 + sp.y * 0.88, -sp.x * 0.88 + sp.y * 0.47);
    let sweep = vnoise(sp * 0.0083 + 50.0) * 0.4 + vnoise(turned2 * 0.0127 + 11.0) * 0.35
        + vnoise(turned * 0.031 + 3.0) * 0.25;
    // Ragged at the edge: the patch boundary follows the small drifts.
    let ragged = sweep + (n2 - 0.5) * 0.09 + (n1 - 0.5) * 0.07;
    let heather = smoothstep(0.47, 0.7, ragged);
    let bent = smoothstep(0.5, 0.3, ragged) * smoothstep(0.35, 0.7, vnoise(turned2 * 0.019 + 77.0));
    g = mix(g, g * vec3<f32>(0.66, 0.7, 0.68) + vec3<f32>(0.012, 0.0, 0.008), heather * 0.7);
    g = mix(g, g * vec3<f32>(1.2, 1.15, 0.92), bent * 0.55);
    // Tussocks: a pale crown with a shaded skirt on the lee side.
    let warp = vec2<f32>(n2, n3) * 0.5;
    let lit = tussock(p / 0.95 + warp);
    let lee = tussock((p + vec2<f32>(0.16, 0.12)) / 0.95 + warp);
    g *= 1.0 + (lit * 0.3 - max(lee - lit, 0.0) * 0.4) * mid;
    // Blades combed by the prevailing wind.
    let w = p + vec2<f32>(n2, n3) * 0.22;
    let comb = vnoise(vec2<f32>(dot(w, vec2<f32>(0.8, 0.6)) * 3.6, dot(w, vec2<f32>(-0.6, 0.8)) * 15.0));
    let fleck = vnoise(w * 23.0);
    let streak = smoothstep(0.3, 0.7, comb);
    // Blades are finger-width: once a pixel is wider than two of them they
    // would beat against the screen in ruled rows, like a ploughed field,
    // so they give way to the broader lie of the grass.
    let fine = clamp(1.5 - px * 48.0, 0.0, 1.0);
    let lie_at = p + vec2<f32>(n1, n2) * 2.6;
    let lie = vnoise(vec2<f32>(dot(lie_at, vec2<f32>(0.74, 0.67)) * 0.55, dot(lie_at, vec2<f32>(-0.67, 0.74)) * 1.9) + n3);
    g *= 1.0 + ((streak - 0.5) * 0.3 + (fleck - 0.5) * 0.25) * fine
        + (lie - 0.5) * 0.2 * near * (1.0 - 0.6 * fine);
    // Flowers keep to their own patches: lupin, buttercup, yarrow.
    // Warped and summed over two lattices, so a drift has no square corner.
    let fp = p + bend * 34.0;
    let patches = smoothstep(0.55, 0.7, vnoise(fp * 0.045 + 3.0) * 0.6 + vnoise(turned * 0.07 + 13.0) * 0.4);
    let fl = nearest(p / 0.42);
    let fid = vec2<f32>(fl.y, fl.z);
    let kind = vnoise(fp * 0.021 + 9.0) + (hash(fid + 5.0) - 0.5) * 0.3;
    var petal = vec3<f32>(0.2, 0.13, 0.55);
    if kind > 0.6 {
        petal = vec3<f32>(0.9, 0.62, 0.05);
    } else if kind > 0.42 {
        petal = vec3<f32>(0.85, 0.85, 0.78);
    }
    let blooms = step(hash(fid + 1.0), 0.34 * patches * turf.v.x);
    let dot_r = 0.035 + 0.03 * hash(fid + 2.0);
    let flower = blooms * (1.0 - smoothstep(dot_r * 0.6, dot_r, fl.x * 0.42)) * near;
    g = mix(g, petal, flower);
    // From further off the single flowers merge into drifts of their colour:
    // a lupin haze on one bank, buttercups along another.
    let sort = vnoise(fp * 0.021 + 9.0);
    var drift = mix(vec3<f32>(0.3, 0.2, 0.62), vec3<f32>(0.72, 0.74, 0.62), smoothstep(0.38, 0.46, sort));
    drift = mix(drift, vec3<f32>(0.8, 0.6, 0.1), smoothstep(0.56, 0.64, sort));
    let flecked = smoothstep(0.3, 0.8, n3 * 0.5 + vnoise(p * 3.3 + 2.0) * 0.5);
    // Faded by distance, not by pixel size: that differs from one ground
    // triangle to the next and drew their edges through the drifts.
    let away = distance(view.world_position.xyz, in.world_position.xyz);
    let haze = patches * flecked * turf.v.x * smoothstep(35.0, 115.0, away)
        * (1.0 - smoothstep(1500.0, 4000.0, away));
    g = mix(g, drift, haze * 0.36);

    // Stone: bedding, cracks and lichen; pebbles where it lies flat.
    var s = base;
    let bed = vnoise(vec2<f32>(dot(p, vec2<f32>(0.5, 0.86)) * 0.35, dot(p, vec2<f32>(-0.86, 0.5)) * 3.2));
    s *= 0.82 + 0.36 * bed;
    let vein = abs(vnoise(p * 0.9 + n2) - 0.5);
    s *= 1.0 - 0.45 * (1.0 - smoothstep(0.0, 0.035, vein)) * mid;
    let peb = nearest(p / 0.16);
    let pid = vec2<f32>(peb.y, peb.z);
    s *= 1.0 + ((hash(pid) - 0.5) * 0.5 - smoothstep(0.25, 0.5, peb.x) * 0.25) * near;
    let lichen = step(0.93, hash(pid + 7.0)) * smoothstep(0.45, 0.7, n2) * near;
    s = mix(s, mix(vec3<f32>(0.42, 0.45, 0.3), vec3<f32>(0.55, 0.3, 0.06), step(0.5, hash(pid + 9.0))), lichen * 0.8);

    var col = mix(base, g, growing);
    col = mix(col, s, stone);

    // The shore, drawn from the real height of each pixel above the sea so
    // the tide has a line to keep. From the water up: dark wet sand or
    // cobbles as far as the tide stands now, rockweed on the stones the tide
    // covers, a damp band to the last high water, the wrack the sea left
    // there, then dry beach under a ragged edge of turf. Vertex alpha says
    // where there is a beach at all; elsewhere the turf comes down to high
    // water and only the tidal band below it is bare.
    let sea_h = in.world_position.y - turf.v.z;
    let tide_now = turf.v.w;
    var rough = 0.92;
    // Vertex alpha: 1 turf, 0.5 an ordinary beach, 0 a town's sandy strand.
    let beachy = 1.0 - in.color.a;
    let may = smoothstep(0.12, 0.3, beachy + (vnoise(p * 0.031 + 40.0) - 0.5) * 0.17);
    let strand = smoothstep(0.6, 0.85, beachy + (n1 - 0.5) * 0.1);
    // Ragged where there is a beach; nearly level where streets come close.
    let hr = sea_h + ((n2 - 0.5) * 0.3 + (n1 - 0.5) * 0.45) * (0.35 + 0.65 * may);
    let reach = vnoise(p * 0.017 + 91.0) * 0.6 + vnoise(turned * 0.006 + 51.0) * 0.4;
    let beach_top = 0.72 + may * (0.25 + 3.4 * reach * reach) + strand * 6.0;
    // The fall of the beach, so lines a hand wide in height keep a width on
    // the ground whatever the slope.
    let fall = clamp(length(vec2<f32>(dpdx(sea_h), dpdy(sea_h))) / max(px, 1e-4), 0.03, 1.0);
    let shore = (1.0 - smoothstep(beach_top - 0.1, beach_top + 0.1, hr))
        * (1.0 - smoothstep(2.0, 7.0, -sea_h));
    if shore > 0.0 {
        let steep = 1.0 - clamp(in.world_normal.y, 0.0, 1.0);
        let cobbled = smoothstep(0.42, 0.6,
            vnoise(p * 0.043 + 12.0) * 0.55 + vnoise(turned * 0.11 + 3.0) * 0.3 + n2 * 0.15 + steep * 2.5
                - strand * 0.16);
        // Dark volcanic sand, rippled along the shore.
        var sand = vec3<f32>(0.2, 0.175, 0.14);
        let ripple = vnoise(vec2<f32>(dot(p, vec2<f32>(0.8, 0.6)) * 0.6, dot(p, vec2<f32>(-0.6, 0.8)) * 3.4) + n2 * 2.0);
        sand *= 0.93 + 0.14 * ripple * mid + (fleck - 0.5) * 0.14 * fine + (n1 - 0.5) * 0.16;
        // Cobbles: hand-sized stones among head-sized ones, each its own grey.
        let big = nearest(p / 0.6 + warp);
        let bid = vec2<f32>(big.y, big.z);
        var cobble = vec3<f32>(0.23, 0.225, 0.21) * (0.74 + 0.5 * hash(bid + 4.0));
        cobble = mix(cobble, cobble * vec3<f32>(1.12, 0.96, 0.84), step(0.7, hash(bid + 6.0)));
        cobble *= 1.0 - smoothstep(0.3, 0.52, big.x) * 0.5 * mid;
        cobble *= 1.0 + ((hash(pid) - 0.5) * 0.4 - smoothstep(0.25, 0.5, peb.x) * 0.2) * near;
        cobble = mix(vec3<f32>(0.2, 0.196, 0.185) * (0.9 + 0.2 * n2), cobble, mid);
        var b = mix(sand, cobble, cobbled);
        // Rockweed where the tide covers and uncovers the stones.
        let tidal = smoothstep(-1.1, -0.5, sea_h) * (1.0 - smoothstep(0.3, 0.62, hr));
        let weed = tidal * smoothstep(0.42, 0.62, vnoise(p * 0.37 + 3.0) * 0.6 + n3 * 0.4)
            * (0.25 + 0.75 * cobbled);
        b = mix(b, vec3<f32>(0.06, 0.05, 0.014) * (0.7 + 0.6 * fleck), weed * 0.85);
        // Wet as far as the water stands, damp as far as it last came.
        let wet = 1.0 - smoothstep(tide_now + 0.06, tide_now + 0.3, hr);
        let damp = 1.0 - smoothstep(0.5, 0.74, hr);
        b *= mix(1.0, 0.52, max(wet, damp * 0.5));
        // The wrack line at high water, and an older one from the last gale.
        let hw = sea_h + (vnoise(p * 0.19 + 70.0) - 0.5) * 0.34 + (n3 - 0.5) * 0.08;
        // Heaps where the last tide dropped them, not a ruled line.
        let heap = vnoise(p * 0.23 + 5.0) * 0.6 + n3 * 0.4;
        let wrack = (1.0 - smoothstep(0.1, 0.3 + 0.9 * heap, abs(hw - 0.76) / fall))
            * smoothstep(0.4, 0.58, heap);
        let gale = (1.0 - smoothstep(0.1, 0.45, abs(hw - 1.4) / fall))
            * smoothstep(0.56, 0.7, vnoise(p * 0.27 + 25.0) * 0.7 + n3 * 0.3) * may;
        let strand = 0.7 + 0.8 * vnoise(vec2<f32>(dot(p, vec2<f32>(0.6, -0.8)) * 9.0, dot(p, vec2<f32>(0.8, 0.6)) * 2.2)) * fine;
        b = mix(b, vec3<f32>(0.085, 0.062, 0.028) * strand, clamp(wrack + gale * 0.7, 0.0, 1.0) * 0.8);
        // Bleached shell and driftwood chips on the dry beach.
        let chip = step(0.985, hash(pid + 13.0)) * (1.0 - smoothstep(0.1, 0.2, peb.x))
            * smoothstep(0.8, 1.1, hr) * near;
        b = mix(b, vec3<f32>(0.5, 0.47, 0.4), chip * 0.6);
        col = mix(col, b, shore);
        rough = mix(rough, mix(0.34, 0.6, cobbled), wet * shore);
    }

    // Lying snow. It needs a few centimetres before the turf is hidden, it
    // goes first from steep ground and wind-scoured patches and last from
    // the hollows, and the tide keeps the foreshore bare. Thin snow lets the
    // straw stand through it; deep snow is drifted across the wind.
    let land_h = in.world_position.y - turf.v.z;
    let depth = snow_depth(max(land_h - 2.7, 0.0));
    var chart_base = base;
    if depth > 0.3 {
        let steep = 1.0 - clamp(in.world_normal.y, 0.0, 1.0);
        // Warped and summed over turned lattices, like the heath: one lattice
        // alone thaws in squares.
        let scour = vnoise(sp * 0.029 + 61.0) * 0.36 + vnoise(turned2 * 0.047 + 5.0) * 0.3
            + vnoise(turned * 0.13 + 9.0) * 0.22 + n2 * 0.12;
        // Only real slopes shed it: the small tilt of each ground facet would
        // otherwise show through a thaw as squares.
        let need = 13.0 * scour - 0.5 + smoothstep(0.12, 0.4, steep) * 60.0;
        // Just the wet strand: the towns stand barely a metre above the sea.
        let tide = smoothstep(0.6, 0.8, hr);
        let cover = smoothstep(0.0, 1.0, (depth - need) / (2.0 + depth * 0.12)) * tide;
        let across = vec2<f32>(dot(p, vec2<f32>(0.8, 0.6)), dot(p, vec2<f32>(-0.6, 0.8)));
        let drift = vnoise(vec2<f32>(across.x * 0.16, across.y * 0.55) + n1 * 1.5);
        let ripple = vnoise(vec2<f32>(across.x * 1.1, across.y * 4.2) + n2);
        var white = vec3<f32>(0.76, 0.83, 0.90)
            * (0.94 + 0.07 * drift + (ripple - 0.5) * 0.08 * mid + (n3 - 0.5) * 0.05 * near);
        // Blue in the lee of each drift.
        white = mix(white, white * vec3<f32>(0.93, 0.96, 1.01), smoothstep(0.55, 0.3, drift));
        let tips = (1.0 - smoothstep(5.0, 24.0, depth)) * streak * growing
            * (0.25 + 0.45 * near) * smoothstep(0.35, 0.75, n2 * 0.6 + n3 * 0.4);
        let lying = cover * (1.0 - tips);
        col = mix(col, white, lying);
        chart_base = mix(base, white, lying);
    }

    pbr_input.material.base_color = vec4<f32>(col, 1.0);
    pbr_input.material.perceptual_roughness = rough;
    var out: FragmentOutput;
    out.color = apply_pbr_lighting(pbr_input);
    out.color = main_pass_post_lighting_processing(pbr_input, out.color);
    // After tone mapping: a sheet is printed in its own colours, not lit.
    if turf.v.y > 0.0 {
        let sheet = chart_land(in.world_position.y, in.world_normal, chart_base);
        out.color = vec4<f32>(mix(out.color.rgb, sheet, turf.v.y), 1.0);
    }
    return out;
}
