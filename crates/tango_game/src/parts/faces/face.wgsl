// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// Eyes and the line of a mouth, drawn as ink on a patch that lies on the
// head. `uv` is in eye widths from the middle of the eye: +x towards the
// outer corner, +y up. For a mouth it is how far round from the nose to the
// cheek (0 to 1, and to -1 on the left), and height.

#import bevy_pbr::{
    forward_io::{VertexOutput, FragmentOutput},
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
}

struct Ink {
    // open, squint, slant, joy; for a mouth curl, weight, how much more it
    // curls on the right than on the left, how far the jaw is down
    lids: vec4<f32>,
    // where the iris sits x y, pupil size, brow lift
    gaze: vec4<f32>,
    // tilt of the whole eye, liner weight, brow weight, 1 for a mouth
    form: vec4<f32>,
    iris: vec4<f32>,
    white: vec4<f32>,
    line: vec4<f32>,
    brow: vec4<f32>,
}

@group(#{MATERIAL_BIND_GROUP}) @binding(100) var<uniform> ink: Ink;

// How much of a pixel lies on the inside of an edge `d` away.
fn cover(d: f32, px: f32) -> f32 {
    return clamp(d / max(px, 1e-5) + 0.5, 0.0, 1.0);
}

fn over(under: vec4<f32>, top: vec3<f32>, a: f32) -> vec4<f32> {
    let k = a + under.a * (1.0 - a);
    return vec4<f32>((top * a + under.rgb * under.a * (1.0 - a)) / max(k, 1e-4), k);
}

fn lid_shut(x: f32) -> f32 {
    let bow = 1.0 - x * x;
    return mix(-0.42 * bow, 0.5 * bow - 0.12, min(ink.lids.w, 1.0));
}

fn upper(x: f32) -> f32 {
    let open = ink.lids.x;
    // Wide open is a round arch. A heavy lid comes down as a nearly straight edge.
    let p = mix(5.0, 2.9, clamp(open, 0.0, 1.0));
    let arch = 0.76 * (1.0 - pow(min(abs(x), 1.0), p)) * mix(0.75, 1.0, clamp(open, 0.0, 1.2));
    let lean = ink.lids.z * x * 0.42 * (1.0 - x * x * 0.55);
    return ink.form.x * x + mix(lid_shut(x), arch, clamp(open, 0.0, 1.35)) + lean * clamp(open * 2.0, 0.0, 1.0);
}

fn lower(x: f32) -> f32 {
    let open = clamp(ink.lids.x * 1.6, 0.0, 1.0) * (1.0 - 0.75 * ink.lids.y);
    let sag = -0.7 * (1.0 - pow(min(abs(x), 1.0), 2.6));
    return ink.form.x * x + mix(lid_shut(x), sag, open);
}

// A tapering dab that carries most of the opinion.
fn brow(c: vec4<f32>, e: vec2<f32>, px: f32) -> vec4<f32> {
    let x = e.x;
    let bx = clamp((x + 0.62) / 1.35, 0.0, 1.0);
    let by = 1.42 + ink.gaze.w * 0.42 + ink.lids.z * x * 0.62 + 0.20 * (1.0 - pow(x * 1.1 - 0.1, 2.0));
    let bw = ink.form.z * (0.16 * sqrt(bx + 0.12) * (1.0 - bx * bx) + 0.035);
    return over(c, ink.brow.rgb, cover(min(bw - abs(e.y - by), min(x + 0.62, 0.73 - x)), px));
}

// Screwed up tight: two strokes that meet in a point next to the nose.
fn screwed(e: vec2<f32>, px: f32) -> vec4<f32> {
    let along = (e.x + 0.72) / 1.6;
    let fork = 0.62 * along;
    let w = ink.form.y * 1.15 * (1.0 - 0.6 * smoothstep(0.45, 1.0, along));
    let off = abs(abs(e.y - 0.05 - ink.form.x * e.x) - fork) * 0.93;
    let c = over(vec4<f32>(0.0), ink.line.rgb, cover(min(w - off, min(e.x + 0.85, 0.88 - e.x)), px));
    return brow(c, e, px);
}

fn eye(e: vec2<f32>, px: f32) -> vec4<f32> {
    if ink.lids.w > 1.5 {
        return screwed(e, px);
    }
    var c = vec4<f32>(0.0);
    let x = e.x;
    let up = upper(x);
    let lo = min(lower(x), up);
    let line = ink.line.rgb;
    let steep = sqrt(1.0 + pow((upper(x + 0.02) - upper(x - 0.02)) / 0.04, 2.0));
    let inside = min((up - e.y) / steep, e.y - lo);
    let ends = 1.0 - abs(x);

    // A soft shade of the coat's own over the lid, deepest against the lashes.
    let over_lid = e.y - up;
    let hood = smoothstep(0.62, 0.0, over_lid) * smoothstep(-0.12, 0.02, over_lid) * (1.0 - smoothstep(0.55, 1.12, abs(x - 0.08)));
    c = over(c, line, 0.34 * hood);

    // White, in the shade of the lid near the top.
    let shade = smoothstep(0.42, 0.02, up - e.y);
    c = over(c, mix(ink.white.rgb, ink.white.rgb * vec3<f32>(0.5, 0.52, 0.66), shade), cover(min(inside, ends), px));

    // Iris: dark rim, light pooled at the bottom, a tall pupil. A real
    // fright leaves it a bead in the middle of the white.
    let start = mix(0.42, 1.0, smoothstep(0.15, 0.75, ink.gaze.z));
    let q = (e - ink.gaze.xy - vec2<f32>(0.0, ink.form.x * ink.gaze.x)) / (vec2<f32>(0.64, 0.80) * start);
    let r = length(q);
    let seen = cover(min(inside, ends), px);
    var tone = mix(ink.iris.rgb * 0.3, ink.iris.rgb * 1.15, smoothstep(0.75, -0.75, q.y));
    tone = mix(tone, ink.iris.rgb * 1.7 + vec3<f32>(0.06), smoothstep(0.5, 0.0, length(q - vec2<f32>(0.0, -0.62))) * 0.75);
    tone = mix(tone, line, smoothstep(0.80, 0.93, r));
    c = over(c, tone, seen * cover((1.0 - r) * 0.5, px));
    let pupil = max(ink.gaze.z, 0.55);
    let pq = q / vec2<f32>(0.36, 0.52) / pupil;
    c = over(c, line * 0.6, seen * cover((1.0 - length(pq)) * 0.18 * pupil, px));
    c = over(c, mix(c.rgb, line, 0.55), seen * shade * cover((1.0 - r) * 0.5, px));
    // Two catchlights, on the same side in both eyes.
    let side = ink.white.a;
    let g1 = length((q - vec2<f32>(-0.34 * side, 0.4)) / vec2<f32>(0.27, 0.23));
    let g2 = length((q - vec2<f32>(0.34 * side, -0.38)) / vec2<f32>(0.13, 0.12));
    let glint = max(cover((1.0 - g1) * 0.12, px), 0.75 * cover((1.0 - g2) * 0.06, px));
    c = over(c, vec3<f32>(1.0), seen * glint);

    // Upper lid: a stroke that swells outwards and flicks past the corner.
    let w = ink.form.y;
    let reach = 1.24;
    let along = clamp((x + 1.0) / (1.0 + reach), 0.0, 1.0);
    let lid = select(up, up + (x - 1.0) * 0.55, x > 1.0);
    let fat = w * (0.42 + 1.25 * along) * (1.0 - smoothstep(0.84, 1.0, along));
    let stroke = fat - abs(e.y - lid - fat * 0.55) / steep;
    c = over(c, line, cover(min(stroke, min(x + 1.03, reach - x)), px));
    // Lower lid: a thin line, only from the middle outwards.
    let thin = w * 0.34 * smoothstep(-0.75, 0.6, x);
    c = over(c, line, 0.85 * cover(min(thin - abs(e.y - lo + thin * 0.5), ends), px));
    // The fold above a heavy lid.
    let fold = up + 0.30 + 0.14 * (1.0 - x * x);
    let crease = 0.032 - abs(e.y - fold);
    c = over(c, line, 0.45 * cover(min(crease, 0.72 - abs(x - 0.08)), px));

    return brow(c, e, px);
}

fn mouth(e: vec2<f32>, px: f32) -> vec4<f32> {
    // From under the nose, a small peak each side of the middle, then along
    // the lip, then up or down into the cheek. At rest it is only the front of
    // it and a tick at the corner; a feeling or a word draws the rest.
    let s = abs(e.x);
    let curl = clamp(ink.lids.x + ink.lids.z * sign(e.x), -1.0, 1.0);
    let cat = 0.10 * exp(-pow(s / 0.035, 2.0)) - 0.07 * exp(-pow((s - 0.15) / 0.09, 2.0));
    let end = 0.80 + 0.12 * abs(curl);
    let whole = max(smoothstep(0.3, 0.75, abs(curl)), smoothstep(0.03, 0.14, ink.lids.w));
    let quiet = smoothstep(0.20, 0.42, s) * (1.0 - smoothstep(0.58, 0.76, s)) * (1.0 - whole);
    let t = smoothstep(0.52, 1.0, s);
    let y = cat + curl * 0.62 * t * t + 0.03 * sin(s * 9.0) * (1.0 - t);
    let slope = curl * 1.24 * t;
    let w = ink.lids.y * (1.0 - quiet) * (0.55 + 0.45 * smoothstep(0.35, 0.75, s)) * (1.0 - 0.6 * smoothstep(end - 0.12, end, s));
    var a = cover(min((w - abs(e.y - y)) / sqrt(1.0 + slope * slope * 0.2), (end - s) * 1.5), px);
    return vec4<f32>(ink.line.rgb, a * (1.0 - smoothstep(0.7, 1.0, quiet)));
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var pbr_input = pbr_input_from_standard_material(in, is_front);
    let e = in.uv;
    let step = fwidth(e);
    let px = max(step.x, step.y);
    var c: vec4<f32>;
    if ink.form.w > 0.5 {
        c = mouth(e, px);
    } else {
        c = eye(e, px);
    }
    if c.a < 0.004 {
        discard;
    }
    pbr_input.material.base_color = c;
    var out: FragmentOutput;
    out.color = apply_pbr_lighting(pbr_input);
    out.color = main_pass_post_lighting_processing(pbr_input, out.color);
    return out;
}
