// The island's ground up close (turf.rs). The vertex colour still says what
// grows where and in which season; this adds what the eye expects on maritime
// tundra: straw and moss in drifts, tussocks, combed blades, summer flowers,
// and veined, lichened rock and pebbled shingle where nothing grows.
#import bevy_pbr::{
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
    forward_io::{VertexOutput, FragmentOutput},
}

// Keep in sync with turf.rs's Turf uniform.
struct Turf {
    // x: bloom 0 (no flowers) .. 1 (midsummer).
    v: vec4<f32>,
}
@group(#{MATERIAL_BIND_GROUP}) @binding(100) var<uniform> turf: Turf;

fn hash(p: vec2<f32>) -> f32 {
    let q = fract(p * vec2<f32>(123.34, 456.21));
    let r = q + dot(q, q + 45.32);
    return fract(r.x * r.y);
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
    g *= 1.0 + ((streak - 0.5) * 0.3 + (fleck - 0.5) * 0.25) * near;
    // Flowers keep to their own patches: lupin, buttercup, yarrow.
    let patches = smoothstep(0.5, 0.72, vnoise(p * 0.045 + 3.0));
    let fl = nearest(p / 0.42);
    let fid = vec2<f32>(fl.y, fl.z);
    let kind = vnoise(p * 0.021 + 9.0) + (hash(fid + 5.0) - 0.5) * 0.3;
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

    pbr_input.material.base_color = vec4<f32>(col, 1.0);
    var out: FragmentOutput;
    out.color = apply_pbr_lighting(pbr_input);
    out.color = main_pass_post_lighting_processing(pbr_input, out.color);
    return out;
}
