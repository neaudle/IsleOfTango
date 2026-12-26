// Painted building surfaces (cladding.rs). Flat paint becomes lapped boards,
// board-and-batten or corrugated panel, with salt fade, peeling and rust.
// Everything is drawn from the world position and the face normal, so any box
// in the scene can wear it without texture coordinates.
#import bevy_pbr::{
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
    forward_io::{VertexOutput, FragmentOutput},
}

// Keep in sync with cladding.rs's Clad uniform.
struct Clad {
    // x: kind (0 plain, 1 lapped boards, 2 corrugated sheet, 3 board and
    // batten, 4 tarred felt), y: wear 0..1.
    v: vec4<f32>,
}
@group(#{MATERIAL_BIND_GROUP}) @binding(100) var<uniform> clad: Clad;

const TAU: f32 = 6.2831853;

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
    return mix(
        mix(hash(i), hash(i + vec2<f32>(1.0, 0.0)), u.x),
        mix(hash(i + vec2<f32>(0.0, 1.0)), hash(i + vec2<f32>(1.0, 1.0)), u.x),
        u.y
    );
}

// Slow patches a few metres across: moss on felt, chalking on paint.
fn blotchy(p: vec3<f32>) -> f32 {
    return vnoise(p.xz * 0.3 + 5.0) * 0.6 + vnoise(p.xz * 1.1) * 0.4;
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var pbr_input = pbr_input_from_standard_material(in, is_front);
    var kind = clad.v.x;
    let wear = clad.v.y;
#ifdef VERTEX_COLORS
    // A mixed mesh tags its clad faces in the colour's alpha (cladding::tag).
    kind = round((1.0 - in.color.a) * 8.0);
#endif
    let p = in.world_position.xyz;
    let n = normalize(in.world_normal);
    let up = vec3<f32>(0.0, 1.0, 0.0);
    var col = pbr_input.material.base_color.rgb;
    var bent = pbr_input.N;
    var rough = pbr_input.material.perceptual_roughness;
    // Sun and salt bleach whole walls unevenly, most where the wear is high.
    let district = vnoise(p.xz * 0.045 + 11.0);
    let bare = vec3<f32>(0.21, 0.19, 0.165);
    // Derivatives are taken here, outside the branches.
    let c = cross(n, up);
    let t = c / max(length(c), 0.0001);
    let d = cross(t, n);
    let across = dot(p, t);
    let along = dot(p, d);
    let wide_y = fwidth(p.y);
    let wide_a = fwidth(across);

    if kind > 0.5 && kind < 1.5 && abs(n.y) < 0.5 {
        // Lapped boards: each course tips out at the foot and shades the
        // top of the one below.
        let a = across;
        let v = p.y / 0.21;
        let row = floor(v);
        let f = fract(v);
        let aa = clamp(1.6 - wide_y / 0.21 * 2.4, 0.0, 1.0);
        let lap = smoothstep(0.74, 0.97, f);
        let seg = a / 3.4 + hash(vec2<f32>(row, 3.1));
        let joint = 1.0 - smoothstep(0.008, 0.022, abs(fract(seg) - 0.5) * 3.4);
        let board = hash(vec2<f32>(row, floor(seg + 0.5)));
        var shade = 1.0 - 0.42 * lap + 0.07 * (1.0 - f);
        shade *= 0.93 + 0.14 * board;
        shade *= 1.0 - 0.45 * joint;
        let stain = vnoise(vec2<f32>(a * 0.4, p.y * 0.9)) * 0.6
            + vnoise(vec2<f32>(a * 2.3, p.y * 5.0)) * 0.4;
        let faded = mix(col, vec3<f32>(dot(col, vec3<f32>(0.3, 0.5, 0.2))) * 1.25 + 0.03, 0.42);
        col = mix(col, faded, smoothstep(0.38, 0.85, stain + (district - 0.5) * 0.5) * (0.35 + 0.65 * wear));
        // Paint lets go along the board edges first.
        let flake = vnoise(vec2<f32>(a * 1.6 + row * 7.3, p.y * 9.0))
            * vnoise(vec2<f32>(a * 0.23 + 7.0, p.y * 0.35 + 2.0));
        let peel = smoothstep(0.5 - 0.15 * wear, 0.56 - 0.15 * wear, flake + 0.1 * lap);
        col = mix(col, bare * (0.8 + 0.4 * board), peel * aa);
        col *= mix(0.9, shade, aa);
        bent = normalize(bent + up * (0.14 - 0.75 * lap) * aa);
    } else if kind > 1.5 && kind < 2.5 && n.y < 0.9995 && n.y > -0.5 {
        // Corrugated panel: ribs wash down the fall of the face.
        let u = across / 0.3;
        let aa = clamp(1.6 - wide_a / 0.3 * 2.4, 0.0, 1.0);
        let ripple = sin(u * TAU);
        let w = along / 2.7;
        let seam = 1.0 - smoothstep(0.0, 0.05, fract(w) * 2.7);
        let panel = hash(vec2<f32>(floor(across / 1.05), floor(w)));
        var shade = 1.0 + 0.2 * ripple * aa;
        shade *= 0.94 + 0.12 * panel;
        shade *= 1.0 - 0.35 * seam * aa;
        // Rust starts at fixings and runs down the furrows.
        let streak = vnoise(vec2<f32>(across * 1.1, along * 0.17 + panel * 1.3));
        let blotch = vnoise(p.xz * 0.21 + 3.0);
        let rust = smoothstep(0.84 - 0.26 * wear, 0.97 - 0.2 * wear, streak * 0.6 + blotch * 0.4 + 0.2 * seam);
        col = mix(col, vec3<f32>(0.2, 0.075, 0.03) * (0.8 + 0.5 * streak), rust * 0.85);
        let chalk = vec3<f32>(dot(col, vec3<f32>(0.3, 0.5, 0.2))) * 1.2 + 0.03;
        col = mix(col, chalk, 0.3 * smoothstep(0.35, 0.8, district) * wear);
        col *= shade;
        bent = normalize(bent + t * cos(u * TAU) * 0.6 * aa);
        rough = mix(0.5, 0.85, rust);
    } else if kind > 2.5 && kind < 3.5 && abs(n.y) < 0.5 {
        // Board and batten: wide upright boards, a narrow strip over each gap.
        let a = across / 0.42;
        let col_i = floor(a);
        let f = fract(a);
        let aa = clamp(1.6 - wide_a / 0.42 * 2.4, 0.0, 1.0);
        let batten = 1.0 - smoothstep(0.17, 0.19, f);
        let crease = smoothstep(0.17, 0.19, f) * (1.0 - smoothstep(0.21, 0.27, f));
        let board = hash(vec2<f32>(col_i, 9.7));
        var shade = 0.92 + 0.16 * board + 0.07 * batten - 0.4 * crease;
        // Rain washes the boards in long upright streaks.
        let wash = vnoise(vec2<f32>(a * 3.1, p.y * 0.45 + board * 9.0));
        let silver = vec3<f32>(dot(col, vec3<f32>(0.3, 0.5, 0.2))) * 1.15 + 0.035;
        col = mix(col, silver, smoothstep(0.3, 0.8, wash + (district - 0.5) * 0.4) * (0.3 + 0.6 * wear));
        let flake = vnoise(vec2<f32>(a * 2.9, p.y * 2.2)) * vnoise(vec2<f32>(a * 0.31 + 5.0, p.y * 0.3));
        let peel = smoothstep(0.47 - 0.2 * wear, 0.53 - 0.2 * wear, flake);
        col = mix(col, bare * (0.8 + 0.4 * board), peel * aa);
        col *= mix(0.95, shade, aa);
        bent = normalize(bent + t * (crease * 0.7 - batten * (f - 0.09) * 2.0) * aa);
    } else if kind > 3.5 && kind < 4.5 && n.y < 0.9995 && n.y > 0.1 {
        // Tarred felt: metre-wide strips down the roof, lapped and patched.
        let u = across / 1.0;
        let aa = clamp(1.6 - wide_a * 2.4, 0.0, 1.0);
        let strip = hash(vec2<f32>(floor(u), 4.2));
        let lap = 1.0 - smoothstep(0.0, 0.05, fract(u));
        let grit = vnoise(vec2<f32>(across * 6.0, along * 6.0));
        let mend = smoothstep(0.72, 0.76, vnoise(vec2<f32>(across * 0.55 + 3.0, along * 0.4)));
        col *= 0.85 + 0.3 * strip + 0.12 * (grit - 0.5) * aa;
        col = mix(col, col * 0.7, mend * 0.5);
        col = mix(col, col * 1.7 + 0.02, lap * aa * 0.6);
        col = mix(col, vec3<f32>(0.11, 0.14, 0.09), 0.35 * wear * smoothstep(0.5, 0.8, blotchy(p)));
        rough = 0.95;
    }

    pbr_input.material.base_color = vec4<f32>(col, 1.0);
    pbr_input.material.perceptual_roughness = rough;
    pbr_input.N = bent;

    var out: FragmentOutput;
    out.color = apply_pbr_lighting(pbr_input);
    out.color = main_pass_post_lighting_processing(pbr_input, out.color);
    return out;
}
