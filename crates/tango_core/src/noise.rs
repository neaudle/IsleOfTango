// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Small deterministic noise. Everything the island is shaped from comes
//! through here, so the same seed always gives the same ground.

pub fn hash2(ix: i32, iz: i32, seed: u32) -> u32 {
    let mut h = (ix as u32).wrapping_mul(0x9E37_79B1)
        ^ (iz as u32).wrapping_mul(0x85EB_CA77)
        ^ seed.wrapping_mul(0xC2B2_AE3D);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^= h >> 12;
    h = h.wrapping_mul(0x297A_2D39);
    h ^= h >> 15;
    h
}

/// 0..1 from a lattice point.
pub fn rand01(ix: i32, iz: i32, seed: u32) -> f32 {
    (hash2(ix, iz, seed) >> 8) as f32 / 16_777_216.0
}

fn grad(ix: i32, iz: i32, seed: u32, dx: f32, dz: f32) -> f32 {
    let a = rand01(ix, iz, seed) * std::f32::consts::TAU;
    a.cos() * dx + a.sin() * dz
}

/// Gradient noise, roughly -1..1.
pub fn noise(x: f32, z: f32, seed: u32) -> f32 {
    let (fx, fz) = (x.floor(), z.floor());
    let (ix, iz) = (fx as i32, fz as i32);
    let (dx, dz) = (x - fx, z - fz);
    let u = dx * dx * dx * (dx * (dx * 6.0 - 15.0) + 10.0);
    let v = dz * dz * dz * (dz * (dz * 6.0 - 15.0) + 10.0);
    let a = grad(ix, iz, seed, dx, dz);
    let b = grad(ix + 1, iz, seed, dx - 1.0, dz);
    let c = grad(ix, iz + 1, seed, dx, dz - 1.0);
    let d = grad(ix + 1, iz + 1, seed, dx - 1.0, dz - 1.0);
    (a + (b - a) * u + (c - a + (a - b - c + d) * u) * v) * 1.5
}

pub fn fbm(mut x: f32, mut z: f32, octaves: u32, seed: u32) -> f32 {
    let (mut sum, mut amp, mut norm) = (0.0, 1.0, 0.0);
    for o in 0..octaves {
        sum += noise(x, z, seed.wrapping_add(o * 131)) * amp;
        norm += amp;
        amp *= 0.5;
        // Rotate each octave a little so the lattice never lines up.
        let (nx, nz) = (x * 1.6 - z * 1.2, x * 1.2 + z * 1.6);
        x = nx;
        z = nz;
    }
    sum / norm
}

/// Sharp-crested noise, 0..1, for ridgelines and gullies.
pub fn ridged(mut x: f32, mut z: f32, octaves: u32, seed: u32) -> f32 {
    let (mut sum, mut amp, mut norm) = (0.0, 1.0, 0.0);
    for o in 0..octaves {
        let n = 1.0 - noise(x, z, seed.wrapping_add(o * 977)).abs();
        sum += n * n * amp;
        norm += amp;
        amp *= 0.5;
        let (nx, nz) = (x * 1.6 - z * 1.2, x * 1.2 + z * 1.6);
        x = nx;
        z = nz;
    }
    sum / norm
}

pub fn smoothstep(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

pub fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// Gradient noise that comes round again every `period` lattice cells each
/// way, for pictures laid side by side. Roughly -1..1.
pub fn tiled(x: f32, z: f32, period: i32, seed: u32) -> f32 {
    let (fx, fz) = (x.floor(), z.floor());
    let (dx, dz) = (x - fx, z - fz);
    let u = dx * dx * dx * (dx * (dx * 6.0 - 15.0) + 10.0);
    let v = dz * dz * dz * (dz * (dz * 6.0 - 15.0) + 10.0);
    let at = |i: i32, j: i32| grad((fx as i32 + i).rem_euclid(period), (fz as i32 + j).rem_euclid(period), seed, dx - i as f32, dz - j as f32);
    mix(mix(at(0, 0), at(1, 0), u), mix(at(0, 1), at(1, 1), u), v) * 1.5
}
