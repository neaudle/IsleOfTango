// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// The top of the water. It lies flat; all its shape is in which way it
// faces. The wind the weather has blowing is what raises it, the chart says
// where it runs up on a beach, and the ferry says where it has been.

#import bevy_pbr::{
    forward_io::{VertexOutput, FragmentOutput},
    mesh_view_bindings::view,
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
}
#import tango::air::{Air, BASE, covered, inside, shaded}

// The same as in `sky.wgsl`.
struct Paint {
    zenith: vec4<f32>,
    horizon: vec4<f32>,
    haze: vec4<f32>,
    glow: vec4<f32>,
}
// The same as in `sea.rs`.
struct Boat {
    at: vec4<f32>,
    size: vec4<f32>,
}

@group(#{MATERIAL_BIND_GROUP}) @binding(99) var<uniform> paint: Paint;
@group(#{MATERIAL_BIND_GROUP}) @binding(100) var<uniform> air: Air;
@group(#{MATERIAL_BIND_GROUP}) @binding(101) var chart: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(102) var chart_s: sampler;
@group(#{MATERIAL_BIND_GROUP}) @binding(103) var cloud: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(104) var cloud_s: sampler;
@group(#{MATERIAL_BIND_GROUP}) @binding(105) var cover: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(106) var cover_s: sampler;
@group(#{MATERIAL_BIND_GROUP}) @binding(107) var<uniform> boat: Boat;

// The map, m, and the deepest the chart can say (`sea.rs`).
const LAND: vec2<f32> = vec2<f32>(8192.0, 4096.0);
const DEEPEST: f32 = 30.0;

// As light: over sand, over the drop, and white water.
const SHALLOW: vec3<f32> = vec3<f32>(0.026, 0.094, 0.088);
const DEEP: vec3<f32> = vec3<f32>(0.008, 0.029, 0.043);
const MILK: vec3<f32> = vec3<f32>(0.050, 0.300, 0.290);
const FOAM: vec3<f32> = vec3<f32>(0.66, 0.72, 0.74);

// How each train of waves runs: its turn off the wind, its length in
// metres, and how steep it stands in a fresh breeze.
const TRAINS: i32 = 7;
const TRAIN: array<vec3<f32>, 7> = array<vec3<f32>, 7>(
    vec3<f32>(0.10, 34.0, 0.050),
    vec3<f32>(-0.42, 21.0, 0.055),
    vec3<f32>(0.55, 12.5, 0.060),
    vec3<f32>(-0.18, 7.3, 0.070),
    vec3<f32>(0.85, 4.4, 0.065),
    vec3<f32>(-0.75, 2.7, 0.065),
    vec3<f32>(0.30, 1.6, 0.060),
);

fn turned(v: vec2<f32>, a: f32) -> vec2<f32> {
    return vec2<f32>(v.x * cos(a) - v.y * sin(a), v.x * sin(a) + v.y * cos(a));
}

// How much water one pixel takes in, m, the long way.
var<private> span: f32;

// Small billows that come round every `wide` metres, no finer than a pixel.
fn billow(p: vec2<f32>, wide: f32) -> f32 {
    return textureSampleLevel(cloud, cloud_s, p / wide, log2(max(span / wide * 360.0, 1.0))).g;
}

// Lace: broken white water. Where there is much of it it is a sheet with
// holes in; where there is little, only the threads between the holes.
fn lace(p: vec2<f32>, much: f32) -> f32 {
    let patches = billow(p, 6.7) * 0.6 + billow(turned(p, 1.9), 2.9) * 0.4;
    let bent = p + (patches - 0.5) * 1.3;
    let big = 1.0 - abs(billow(turned(bent, 1.1), 3.7) - 0.5) * 7.0;
    let small = 1.0 - abs(billow(turned(bent, 0.4), 1.7) - 0.5) * 5.0;
    let net = max(big, small * 0.8);
    let soft = 0.1 + 0.3 * smoothstep(0.02, 0.6, span);
    let sheet = smoothstep(-soft, soft, patches - 0.98 + much * 0.8);
    let threads = smoothstep(0.1, 0.8, net) * smoothstep(-0.18, 0.2, patches - 0.88 + much * 0.8);
    return max(sheet, threads * 0.8);
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var pbr_input = pbr_input_from_standard_material(in, is_front);
    let at = in.world_position.xyz;
    let p = at.xz;
    let to_eye = view.world_position.xyz - at;
    let far = length(to_eye);
    let v = to_eye / far;
    span = clamp(max(length(dpdx(p)), length(dpdy(p))), 0.0005, 400.0);
    let t = air.drift.z;
    let tarn = at.y > 1.0;

    let read = textureSampleLevel(chart, chart_s, p / LAND, 0.0).r;
    let inland = all(p > vec2<f32>(0.0)) && all(p < LAND);
    let deep = select(DEEPEST, read * read * DEEPEST, inland) + select(air.wind.z, 0.0, tarn);

    // Gusts darken the water in patches and leave slicks between them.
    let blow = length(air.wind.xy);
    let down = select(vec2<f32>(1.0, 0.0), air.wind.xy / max(blow, 0.01), blow > 0.05);
    let gust = textureSampleLevel(cloud, cloud_s, (p - air.wind.xy * t * 0.6) / 620.0, 2.0).r;
    let slick = textureSampleLevel(cloud, cloud_s, vec2<f32>(dot(p, down) / 900.0, dot(p, vec2<f32>(-down.y, down.x)) / 210.0), 1.0).r;
    let stir = (0.35 + 0.9 * gust) * mix(0.45, 1.0, smoothstep(0.12, 0.4, slick));
    let sea = select(clamp(blow / 7.0, 0.22, 1.7), clamp(blow / 26.0, 0.04, 0.3), tarn);

    // The trains of waves, bent a little so that no crest runs straight for
    // ever. What is too fine for a pixel becomes roughness instead.
    let bend = (vec2<f32>(billow(p, 170.0), billow(p.yx + 57.0, 143.0)) - 0.5) * 9.0;
    var tip = vec2<f32>(0.0);
    var high = 0.0;
    var lost = 0.0;
    // They shorten and stand up as the bottom comes to meet them, and lie
    // down in the last of the shallows.
    let shoal = smoothstep(0.15, 2.5, deep);
    var trains = TRAIN;
    for (var i = 0; i < TRAINS; i++) {
        let w = trains[i];
        let way = turned(down, w.x);
        let k = 6.2831853 / w.y;
        let steep = w.z * sea * mix(1.0, stir, smoothstep(14.0, 3.0, w.y)) * shoal;
        let show = 1.0 - smoothstep(0.12, 0.45, span / w.y);
        let phase = k * dot(way, p + bend * (0.3 + w.y / 30.0)) - sqrt(9.81 * k) * t + f32(i) * 1.7;
        tip += way * (steep * show * cos(phase));
        high += steep / k * sin(phase);
        lost += steep * steep * 0.5 * (1.0 - show * show);
    }
    // Ripples on their backs.
    let run = down * t;
    let fine = 1.0 - smoothstep(0.015, 0.12, span);
    let mid = 1.0 - smoothstep(0.05, 0.5, span);
    let ripple = sea * stir * 0.16;
    if mid > 0.0 {
        let e = 0.055;
        let a = p - run * 0.7;
        let a0 = billow(a, 3.1);
        tip -= vec2<f32>(billow(a + vec2<f32>(e, 0.0), 3.1) - a0, billow(a + vec2<f32>(0.0, e), 3.1) - a0) * ripple * 5.0 * mid;
        let b = turned(p - run * 0.35, 0.9);
        let b0 = billow(b, 1.15);
        tip += turned(vec2<f32>(billow(b + vec2<f32>(e * 0.4, 0.0), 1.15) - b0, billow(b + vec2<f32>(0.0, e * 0.4), 1.15) - b0), -0.9) * ripple * 3.0 * fine;
    }
    lost += ripple * ripple * 0.35 * (1.0 - 0.5 * mid - 0.4 * fine);

    // White water, 0..1, before it is broken up.
    var white = 0.0;
    if !tarn {
        // Caps where a tall crest meets a hard gust.
        let cap = smoothstep(0.55, 1.15, high * 1.6 + gust * 0.6) * smoothstep(5.5, 11.0, blow * (0.6 + 0.8 * gust));
        white = max(white, cap * 0.75 * (1.0 - smoothstep(0.5, 6.0, span)));
        // Rollers turn over the bars and run in, a few at a time.
        let ragged = billow(p, 47.0) * 1.3 + billow(p, 13.0) * 0.5;
        let roll = fract(deep * 0.62 + t * 0.085 + ragged);
        let surf = smoothstep(0.0, 0.12, roll) * (1.0 - smoothstep(0.12, 0.62, roll));
        let where_ = smoothstep(0.02, 0.35, deep) * (1.0 - smoothstep(0.7, 1.9 + 0.5 * sea, deep));
        let set_ = smoothstep(0.35, 0.7, billow(p + vec2<f32>(t * 0.36, 0.0), 90.0));
        white = max(white, surf * where_ * (0.35 + 0.65 * set_) * clamp(0.45 + 0.5 * sea, 0.0, 1.0));
        tip *= 1.0 + surf * where_ * 0.6;
    }

    // The ferry. It moves and the foam does not: that is all a wake is.
    let off = p - boat.at.xy;
    if boat.size.z > 0.02 && dot(off, off) < 48400.0 {
        let on = boat.at.zw;
        let ahead = dot(off, on);
        let side = dot(off, vec2<f32>(-on.y, on.x));
        let astern = -ahead - boat.size.y;
        let from_bow = boat.size.y - ahead;
        let way = boat.size.z;
        let wander = (billow(p, 11.0) - 0.5) * 2.2;
        // Churned up by the screws, spreading and dying.
        if astern > -0.6 {
            let back = max(astern, 0.0);
            let wide = boat.size.x * 0.72 + 0.055 * back;
            let lane = 1.0 - smoothstep(wide * 0.25, wide * 1.2, abs(side + wander * min(0.25 + back * 0.03, 1.0)));
            let edge = exp(-pow((abs(side) - wide * 0.85) / (0.5 + back * 0.02), 2.0));
            // It comes up in boils, with green water between them.
            let boil = 0.55 + 0.9 * billow(p, 5.3);
            let churn = lane * boil * (0.62 * exp(-back / 14.0) + 0.42 * exp(-back / 75.0)) + edge * 0.26 * exp(-back / 50.0);
            white = max(white, way * churn * smoothstep(-0.6, 0.8, astern + wander * 0.4));
            // And left smooth behind it, long after the white has gone.
            let calm = lane * way * exp(-astern / 160.0) * 0.75;
            tip *= 1.0 - calm;
            lost *= 1.0 - calm;
        }
        // Along the plates, and off each bow in a widening pair of arms.
        if from_bow > -0.7 {
            let past = abs(side) - boat.size.x;
            // Thick under the bow, thin by the quarter, and gone soon after it.
            let beside = (1.0 - smoothstep(0.0, max(0.4 + 0.035 * from_bow + wander * 0.15, 0.1), past)) * smoothstep(-0.6, 0.2, past);
            white = max(white, way * beside * max(0.85 - 0.045 * from_bow, 0.25) * (1.0 - smoothstep(-0.5, 2.5, astern)));
            let arm = past - 0.34 * from_bow;
            let fade = way * exp(-from_bow / 55.0);
            let wash = exp(-arm * arm / (0.12 + from_bow * 0.03));
            white = max(white, wash * fade * 0.62 * exp(-from_bow / 26.0));
            let crest = sin(arm * 2.6 / (1.0 + from_bow * 0.012)) * exp(-abs(arm) / (1.6 + from_bow * 0.07));
            let throw_ = normalize(vec2<f32>(-on.y, on.x) * sign(side) + on * 0.35);
            tip += throw_ * crest * fade * 0.26 * (1.0 - smoothstep(0.3, 2.0, span));
        }
        // Pushed up ahead of the blunt end.
        if ahead > boat.size.y {
            let push = (ahead - boat.size.y) + max(abs(side) - boat.size.x * 0.8, 0.0) * 1.4;
            white = max(white, way * 0.95 * (1.0 - smoothstep(0.1, 1.5 + wander * 0.3, push)));
        }
    }

    let n = normalize(vec3<f32>(-tip.x, 1.0, -tip.y));
    let sigma = sqrt(max(lost, 0.0) + 0.0004);

    // What comes up out of it.
    let light = max(air.sun.w, 0.0);
    let gloom = shaded(air, at, cover, cover_s, cloud, cloud_s) * light * (1.0 - 0.75 * air.drift.w);
    // A lake high in the rock is full of flour the ice ground off it, and
    // what light goes in comes back out green.
    let milk = smoothstep(200.0, 300.0, at.y);
    var body = mix(mix(SHALLOW, MILK, milk), mix(DEEP, MILK * 0.72, milk), 1.0 - exp(-max(deep, 0.0) / 4.5));
    // Light comes through the thin tops of the waves.
    body += vec3<f32>(0.004, 0.022, 0.020) * clamp(high * 1.4, 0.0, 1.0) * (1.0 - smoothstep(1.0, 20.0, span)) * light;
    var solid = clamp(1.0 - exp(-max(deep, 0.0) * 0.62), 0.16, 0.995);

    // What it gives back of the sky, less the rougher it is.
    let facing = clamp(dot(n, v), 0.02, 1.0);
    let mirror = 0.02 + 0.98 * pow(1.0 - facing, 5.0 * exp(-2.69 * sigma)) / (1.0 + 22.7 * pow(sigma, 1.5));
    var r = reflect(-v, n);
    r.y = abs(r.y) + sigma * 0.55;
    r = normalize(r);
    let low = 1.0 - clamp(r.y / 0.55, 0.0, 1.0);
    var sky = mix(paint.zenith.rgb, paint.horizon.rgb, low * low);
    let climb = max(r.y, 0.06);
    let up = at.xz + r.xz / climb * (BASE + 120.0);
    let bank = smoothstep(-0.05, 0.3, inside(air, up, 0.25, covered(air, up, cover, cover_s), cloud, cloud_s)) * smoothstep(0.03, 0.2, r.y);
    let puff = mix(paint.horizon.rgb * 0.7, vec3<f32>(0.80, 0.82, 0.84), 0.15 + 0.6 * light) * (1.0 - 0.35 * air.drift.w);
    sky = mix(sky, puff, bank * 0.62);
    sky = mix(sky, paint.haze.rgb, clamp(max(paint.horizon.a, paint.haze.a * 0.7) + smoothstep(0.55, 1.0, air.drift.w) * 0.6, 0.0, 1.0));
    // The sun's road: every facet that throws it this way.
    let road = max(dot(r, air.sun.xyz), 0.0);
    let tight = 1.0 / (0.0016 + sigma * sigma * 1.8);
    sky += paint.glow.rgb * light * (1.0 - gloom) * (pow(road, tight) * min(tight * 0.012, 5.0) + pow(road, 7.0) * 0.12 * (0.4 + paint.glow.a));

    // The screen's own sun and lamps do the body and the foam.
    let foam = lace(p + tip * 0.8, clamp(white, 0.0, 1.0)) * smoothstep(0.02, 0.2, white);
    pbr_input.N = normalize(mix(n, vec3<f32>(0.0, 1.0, 0.0), foam * 0.6));
    pbr_input.material.base_color = vec4<f32>(mix(body, FOAM, foam), 1.0);
    pbr_input.material.perceptual_roughness = mix(clamp(0.16 + sigma * 1.3, 0.16, 0.6), 0.95, foam);
    pbr_input.material.reflectance = vec3<f32>(mix(0.2, 0.05, foam));
    var c = apply_pbr_lighting(pbr_input).rgb;
    c *= mix(vec3<f32>(1.0), vec3<f32>(0.62, 0.68, 0.78), gloom);

    let gives = mirror * (1.0 - foam);
    solid = mix(solid, 1.0, foam);
    let all_ = 1.0 - (1.0 - solid) * (1.0 - gives);
    c = (c * solid * (1.0 - gives) + sky * gives) / max(all_, 0.001);

    var out: FragmentOutput;
    // Thin as glass at the very edge, where the land draws its own foam.
    let lip = smoothstep(0.0, 0.06, deep + 0.05);
    out.color = main_pass_post_lighting_processing(pbr_input, vec4<f32>(c, all_ * mix(0.75, 1.0, lip)));
    return out;
}
