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
    // Pigment and pupil half-width in iris radii.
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
    // A low, off-centre arch at rest. Round it out on a double take.
    let wide = smoothstep(0.85, 1.25, open);
    let bow = max(1.0 - x * x, 0.0);
    let arch = mix(0.53 * bow * (1.0 - 0.30 * x), 0.8 * bow, wide);
    let lean = ink.lids.z * x * 0.48 * bow;
    return ink.form.x * x + mix(lid_shut(x), arch, open) + lean * min(open * 2.0, 1.0);
}

fn lower(x: f32) -> f32 {
    let open = min(ink.lids.x * 1.6, 1.0) * (1.0 - 0.75 * ink.lids.y);
    let sag = -0.51 * max(1.0 - x * x, 0.0) * (1.0 + 0.28 * x);
    return ink.form.x * x + mix(lid_shut(x), sag, open);
}

// A tapering dab that carries most of the opinion.
fn brow(c: vec4<f32>, e: vec2<f32>, px: f32) -> vec4<f32> {
    let x = e.x;
    let bx = clamp((x + 0.62) / 1.35, 0.0, 1.0);
    let by = 1.20 + ink.gaze.w * 0.42 + ink.lids.z * x * 0.62 + 0.20 * (1.0 - pow(abs(x * 1.1 - 0.1), 2.0));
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
    let line = ink.line.rgb + vec3<f32>(0.012, 0.006, 0.018);
    let ends = 1.0 - abs(x);
    let depth = up - e.y;
    let seen = cover(min(min(depth, e.y - lo), ends), px) * min((up - lo) / px, 1.0);

    // One continuous cast shadow across white and iris. Keep its edge
    // visible even under sleepy lids, and let the iris slide behind it.
    let shade = 1.0 - smoothstep(0.42 - px, 0.49 + px, depth / max(up - lo, 0.24));
    let white = mix(ink.white.rgb, vec3<f32>(0.43, 0.41, 0.58), shade);

    // The eye sheets wrap away from the nose. Bias both irises inwards
    // so a straight look has a common focus. Leave room for a side glance.
    let start = mix(0.44, 1.0, smoothstep(0.15, 0.75, ink.gaze.z));
    let center = vec2<f32>(ink.gaze.x - 0.21, ink.gaze.y - 0.035 + ink.form.x * ink.gaze.x);
    let q = (e - center) / (vec2<f32>(0.60, 0.64) * start);
    let r = length(q);
    let iris = ink.iris.rgb;
    let light = 1.0 - smoothstep(0.1, 0.76, length(q - vec2<f32>(0.0, -0.42)));
    let pool = iris * (1.12 + 1.3 * light) + vec3<f32>(0.085, 0.09, 0.12) * light;
    var tone = mix(pool, iris * 0.25 + vec3<f32>(0.012, 0.018, 0.045), shade);
    tone = mix(tone, mix(line, iris, 0.13), smoothstep(0.83, 0.97, r));
    let pupil = max(ink.gaze.z, 0.6);
    let pq = (q - vec2<f32>(0.0, 0.13)) / vec2<f32>(ink.iris.w, 0.42) / pupil;
    tone = mix(tone, line * 0.55, cover((1.0 - length(pq)) * 0.15 * pupil * start, px));

    // A single fleck of sky on the same side in both eyes.
    let spot = (q - vec2<f32>(-0.41 * ink.white.a, -0.01)) / vec2<f32>(0.17, 0.13);
    tone = mix(tone, vec3<f32>(2.5), cover((1.0 - length(spot)) * 0.09 * start, px));
    c = over(c, mix(white, tone, cover((1.0 - r) * 0.6 * start, px)), seen);

    // Carry the arch out to a tapered tip instead of hooking down at
    // the temple. A blink keeps the weight of the upper stroke.
    let w = ink.form.y;
    let lid = mix(up, upper(0.86) + (x - 0.86) * 0.22, smoothstep(0.74, 1.07, x));
    let fat = w * (0.46 + 0.62 * smoothstep(-1.03, 0.68, x))
        * (1.0 - smoothstep(0.73, 1.23, x));
    let stroke = fat - abs(e.y - lid - fat * 0.36);
    c = over(c, line, cover(min(stroke, min(x + 1.03, 1.23 - x)), px));
    // Lower lid: a thin line, only from the middle outwards.
    let thin = w * 0.34 * smoothstep(-0.75, 0.6, x);
    c = over(c, line, 0.85 * cover(min(thin - abs(e.y - lo + thin * 0.5), ends), px));
    // The fold above a heavy lid.
    let fold = up + 0.20 + 0.09 * (1.0 - x * x);
    let crease = 0.022 - abs(e.y - fold);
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
