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

/// How far (dx, dz) lies along the direction a lattice point has been given.
/// Nearly all the time anybody spends on the ground is spent in here, so the
/// sine and cosine are short sums over an eighth of a turn, good to the last
/// digit or two, with the quarter turns put back by swapping and signs.
fn grad(ix: i32, iz: i32, seed: u32, dx: f32, dz: f32) -> f32 {
    let turn = rand01(ix, iz, seed) * 4.0;
    let quarter = (turn + 0.5) as i32;
    let a = (turn - quarter as f32) * std::f32::consts::FRAC_PI_2;
    let q = a * a;
    let sin = a * (1.0 + q * (-1.666_665_5e-1 + q * (8.332_161e-3 - q * 1.951_529_6e-4)));
    let cos = 1.0 + q * (-0.5 + q * (4.166_664_6e-2 + q * (-1.388_731_6e-3 + q * 2.443_315_7e-5)));
    // Which quarter it is comes out at random, so nothing here is an `if`:
    // guessing wrong half the time costs more than all the sums.
    let odd = 0u32.wrapping_sub(quarter as u32 & 1);
    let pick = |even: f32, other: f32| f32::from_bits(even.to_bits() & !odd | other.to_bits() & odd);
    let sum = cos * pick(dx, dz) + sin * pick(dz, -dx);
    f32::from_bits(sum.to_bits() ^ (quarter as u32 & 2) << 30)
}

/// The whole number below, without calling out to the maths library for it.
fn floor(x: f32) -> i32 {
    let cut = x as i32;
    cut.wrapping_sub((x < cut as f32) as i32)
}

/// Gradient noise, roughly -1..1.
pub fn noise(x: f32, z: f32, seed: u32) -> f32 {
    let (ix, iz) = (floor(x), floor(z));
    let (dx, dz) = (x - ix as f32, z - iz as f32);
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

/// Every island there is was shaped by the true sine and cosine, and the
/// ground is still drawn with them (`soil.wgsl`).
#[test]
fn a_lattice_point_still_points_the_way_it_always_has() {
    for i in 0..20_000 {
        let (dx, dz) = (rand01(i, 3, 5) * 2.0 - 1.0, rand01(i, 4, 5) * 2.0 - 1.0);
        let a = rand01(i, -i, 42) as f64 * std::f64::consts::TAU;
        let truly = a.cos() * dx as f64 + a.sin() * dz as f64;
        assert!((grad(i, -i, 42, dx, dz) as f64 - truly).abs() < 6e-7, "point {i}");
    }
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
