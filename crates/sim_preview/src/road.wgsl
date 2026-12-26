// The island's roads up close (roadbed.rs). The vertex colour carries the
// gravel's tint and, in alpha, what the way is; uv.x is the distance from the
// centreline in metres and uv.y half the gravel's width. This draws the
// stones, the wheel ruts, the grown-over crown of a track and the ragged
// edge where a path gives way to turf.
#import bevy_pbr::{
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
    forward_io::{VertexOutput, FragmentOutput},
}

// Keep in sync with roadbed.rs's RoadSurface uniform.
struct RoadSnow {
    // x: centimetres of snow lying at sea level; y: more per 100 m of height;
    // z: how much of the roadway has been dug out, 0..1; w: the sea's height.
    v: vec4<f32>,
}
@group(#{MATERIAL_BIND_GROUP}) @binding(100) var<uniform> snow: RoadSnow;

// A whole-number hash of a lattice cell; see turf.wgsl for why not fract().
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
    let u = f * f * (3.0 - 2.0 * f);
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

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var pbr_input = pbr_input_from_standard_material(in, is_front);
    let p = in.world_position.xz;
    let tint = in.color.rgb;
    let kind = in.color.a;
    let half = max(in.uv.y, 0.05);
    // Metres one pixel covers: detail finer than this is left out.
    let px = max(fwidth(p.x), fwidth(p.y));
    let near = clamp(1.4 - px * 14.0, 0.0, 1.0);
    let mid = clamp(1.4 - px * 2.2, 0.0, 1.0);

    let n0 = vnoise(p * 0.09 + 3.0);
    let n1 = vnoise(p * 0.37);
    let n2 = vnoise(p * 1.7 + 11.0);
    let n3 = vnoise(p * 6.3 + 5.0);

    let road = kind > 0.8;
    let track = kind > 0.5 && kind <= 0.8;
    let path = kind > 0.2 && kind <= 0.5;
    var shoulder = 0.7;
    if track {
        shoulder = 0.35;
    }
    // The ruts wander a little along the way.
    let across = in.uv.x + (n0 - 0.5) * 0.35 * f32(road || track);
    let edge = abs(in.uv.x) - half;

    // Loose stone: every pebble its own shade, with broader damp patches.
    let peb = nearest(p / 0.055);
    let pid = vec2<f32>(peb.y, peb.z);
    let fine = clamp(1.4 - px * 30.0, 0.0, 1.0);
    var grain = (hash(pid) - 0.5) * 0.3 * fine
        - smoothstep(0.3, 0.5, peb.x) * 0.1 * fine
        + (n3 - 0.5) * 0.14 * mid
        + (n2 - 0.5) * 0.16 * mid
        + (n1 - 0.5) * 0.14;
    var col = tint;

    if path {
        // Trodden earth: firm and dark down the middle, breaking up into
        // the turf at a ragged edge.
        let ragged = edge + (n2 * 0.55 + n1 * 0.45 - 0.42) * min(half, 1.2) * 1.2;
        if ragged > 0.0 {
            discard;
        }
        let trodden = 1.0 - smoothstep(0.0, 0.7, abs(in.uv.x) / half);
        col *= 1.12 - 0.12 * trodden;
        grain *= 0.6;
    } else if edge <= 0.0 {
        if road {
            // Two compacted wheel tracks, loose stone thrown to the crown
            // and the edges.
            let rut = exp(-pow((abs(across) - 0.95) / 0.42, 2.0));
            let loose = smoothstep(0.62, 1.0, abs(across) / half)
                + 0.6 * (1.0 - smoothstep(0.0, 0.5, abs(across)));
            col *= 1.0 - 0.17 * rut + 0.07 * min(loose, 1.0);
            grain *= 1.0 - 0.55 * rut;
            // Potholes hold the damp.
            let hole = smoothstep(0.72, 0.8, vnoise(p * 0.55 + 40.0)) * rut;
            col *= 1.0 - 0.22 * hole;
        } else if track {
            // Two ruts of bare earth and a crown the grass has taken back.
            let rut = exp(-pow((abs(across) - 0.62) / 0.3, 2.0));
            let crown = (1.0 - smoothstep(0.12, 0.42, abs(across)))
                * smoothstep(0.25, 0.6, n2 * 0.6 + n1 * 0.4);
            let verge = smoothstep(0.78, 1.0, abs(across) / half) * smoothstep(0.3, 0.7, n2);
            let grown = vec3<f32>(0.36, 0.37, 0.2) * (0.8 + 0.5 * n3);
            col *= 1.0 - 0.2 * rut;
            col = mix(col, grown, max(crown, verge) * 0.85);
            grain *= 1.0 - 0.4 * rut;
        }
    } else {
        // Shoulder and batter: coarser, earthier, drying grass taking hold
        // further out.
        let out = edge / shoulder;
        let earth = tint * vec3<f32>(0.74, 0.71, 0.63);
        let straw = vec3<f32>(0.39, 0.36, 0.2) * (0.8 + 0.5 * n3);
        let grown = smoothstep(0.35, 1.3, out + (n2 - 0.5) * 0.9);
        col = mix(earth, straw, grown * 0.8);
        // Below the shoulder the bank is turfed over, bare earth showing
        // through in patches.
        let bank = smoothstep(0.0, 0.5, edge - shoulder);
        let sod = vec3<f32>(0.27, 0.29, 0.15) * (0.75 + 0.5 * n1);
        let bare = smoothstep(0.62, 0.8, n2 * 0.5 + n0 * 0.5);
        col = mix(col, mix(sod, earth * 0.8, bare), bank);
        grain *= 1.3;
        // The foot of the batter breaks up into the turf.
        if edge - shoulder > 0.8 + n2 * 0.2 {
            discard;
        }
    }
    col *= 1.06 + grain;

    // Snow on the way. Until it is dug out a road is two packed wheel tracks
    // in the white and a path one trodden line; a cleared road is wet gravel
    // between the banks thrown up on either side.
    let depth = snow.v.x + snow.v.y * max(in.world_position.y - snow.v.w, 0.0) / 100.0;
    if depth > 0.5 {
        let lying = smoothstep(1.0, 7.0, depth + (n1 - 0.5) * 3.0);
        let white = vec3<f32>(0.76, 0.83, 0.90) * (0.93 + 0.1 * n1 + (n2 - 0.5) * 0.08 * mid);
        let packed = vec3<f32>(0.52, 0.56, 0.6) * (0.9 + 0.2 * n2);
        if path {
            let trodden = 1.0 - smoothstep(0.25, 0.95, abs(in.uv.x) / half);
            col = mix(col, mix(white, packed, trodden * 0.85), lying);
        } else {
            // The digging goes along the way a stretch at a time.
            let reach = vnoise(p * 0.03 + 17.0) * 0.8 + n1 * 0.2;
            let dug = smoothstep(reach - 0.08, reach + 0.08, snow.v.z * 1.16 - 0.08);
            var wheels = 0.95;
            if track {
                wheels = 0.62;
            }
            let rut = exp(-pow((abs(across) - wheels) / 0.38, 2.0));
            let buried = mix(white, packed, rut * 0.8);
            // Cleared: bare and wet inside, with the windrow just past the edge.
            let inside = 1.0 - smoothstep(-0.35, 0.1, edge + (n2 - 0.5) * 0.3);
            let windrow = white * (1.02 + 0.1 * n2);
            let cleared = mix(windrow, col * vec3<f32>(0.62, 0.64, 0.68), inside);
            col = mix(col, mix(buried, cleared, dug), lying);
        }
    }

    pbr_input.material.base_color = vec4<f32>(col, 1.0);
    var out: FragmentOutput;
    out.color = apply_pbr_lighting(pbr_input);
    out.color = main_pass_post_lighting_processing(pbr_input, out.color);
    return out;
}
