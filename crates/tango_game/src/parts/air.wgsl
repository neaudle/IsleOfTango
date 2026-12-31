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
const DEEP: f32 = 900.0;
// How wide the pattern of clouds is before it repeats, m. `sky.rs` wraps
// the drift at it.
const MASS: f32 = 7200.0;

// How much of the sky is cloud over a spot, 0..1.
fn covered(air: Air, p: vec2<f32>, cover: texture_2d<f32>, s: sampler) -> f32 {
    return textureSampleLevel(cover, s, (p - air.cover.xy) * air.cover.z, 0.0).r;
}

// How much cloud stands over a spot, seen from straight below: more than
// nothing is cloud. `lod` is how much of the fine shape to leave out. The sky
// builds its clouds up from this, so they stand where their shadows lie.
fn bank(air: Air, p: vec2<f32>, c: f32, lod: f32, cloud: texture_2d<f32>, s: sampler) -> f32 {
    return textureSampleLevel(cloud, s, (p - air.drift.xy) / MASS, lod).b - 1.0 + smoothstep(0.05, 0.85, c);
}

// How much of the sun a cloud keeps off a point on the ground, 0..1.
fn shaded(air: Air, at: vec3<f32>, cover: texture_2d<f32>, cs: sampler, cloud: texture_2d<f32>, s: sampler) -> f32 {
    let p = at.xz + air.sun.xz / max(air.sun.y, 0.2) * max(BASE + 90.0 - at.y, 0.0);
    return smoothstep(-0.03, 0.22, bank(air, p, covered(air, p, cover, cs), 2.0, cloud, s));
}
