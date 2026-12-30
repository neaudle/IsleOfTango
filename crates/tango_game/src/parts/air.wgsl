// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// Where the cloud is. The sky draws it, the land lies in its shadow.

#define_import_path tango::air

struct Air {
    // towards the sun, daylight
    sun: vec4<f32>,
    // cloud drift x z, seconds of wind, grey overhead
    drift: vec4<f32>,
    // corner of the cover picture x z, one over its width, wet ground
    cover: vec4<f32>,
    // wind x z, height of the sea, and 1 on a lake (`sea.rs`)
    wind: vec4<f32>,
}

// The foot of the cloud, and how deep it stands, m.
const BASE: f32 = 820.0;
const DEEP: f32 = 460.0;
// How wide the two cloud patterns are before they repeat, m. `sky.rs`
// wraps the drift at the wider one.
const MASS: f32 = 7200.0;
const BILLOW: f32 = 1800.0;

// How much of the sky is cloud over a spot, 0..1.
fn covered(air: Air, p: vec2<f32>, cover: texture_2d<f32>, s: sampler) -> f32 {
    return textureSampleLevel(cover, s, (p - air.cover.xy) * air.cover.z, 0.0).r;
}

// How far inside a cloud a point is: above nothing is cloud. `up` is 0 at
// its foot and 1 as high as any of it goes.
fn inside(air: Air, p: vec2<f32>, up: f32, c: f32, cloud: texture_2d<f32>, s: sampler) -> f32 {
    let q = p - air.drift.xy;
    let mass = textureSampleLevel(cloud, s, q / MASS, 1.0).r;
    // One set of billows seen from above and one from the side, or every
    // lump would run the whole height of the cloud like a curtain.
    let plan = textureSampleLevel(cloud, s, (q + vec2<f32>(up * 260.0, up * 170.0)) / BILLOW, 2.6).g;
    let side = textureSampleLevel(cloud, s, vec2<f32>(q.x * 0.8 + q.y * 0.6, up * DEEP * 1.5 + (q.x * 0.6 - q.y * 0.8) * 0.45) / BILLOW, 2.6).g;
    let billow = 0.5 + (plan + side - 1.0) * 0.8;
    let share = smoothstep(0.05, 0.85, c);
    return mass - (1.0 - share) + (billow - 0.5) * (0.35 + 0.5 * up) * (1.0 - 0.6 * share) - up * up * 0.5 * (1.15 - share);
}

// How much of the sun a cloud keeps off a point on the ground, 0..1.
fn shaded(air: Air, at: vec3<f32>, cover: texture_2d<f32>, cs: sampler, cloud: texture_2d<f32>, s: sampler) -> f32 {
    let p = at.xz + air.sun.xz / max(air.sun.y, 0.2) * max(BASE + 90.0 - at.y, 0.0);
    return smoothstep(-0.03, 0.22, inside(air, p, 0.12, covered(air, p, cover, cs), cloud, s));
}
