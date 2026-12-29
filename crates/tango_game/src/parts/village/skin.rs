// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Painted boards, sheet and stone, made up as tiling pictures.

use super::Skin;
use bevy::asset::RenderAssetUsages;
use bevy::image::{ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor};
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use std::f32::consts::TAU;

fn hash(x: i32, y: i32, salt: u32) -> f32 {
    let mut n = (x as u32).wrapping_mul(374_761_393) ^ (y as u32).wrapping_mul(668_265_263) ^ salt.wrapping_mul(2_246_822_519);
    n = (n ^ (n >> 13)).wrapping_mul(1_274_126_177);
    ((n ^ (n >> 16)) & 0xffff) as f32 / 65535.0
}

/// Smooth noise that repeats every `px` by `py` cells, so a sheet of it tiles.
fn noise(x: f32, y: f32, px: i32, py: i32, salt: u32) -> f32 {
    let (x0, y0) = (x.floor(), y.floor());
    let (fx, fy) = (x - x0, y - y0);
    let (fx, fy) = (fx * fx * (3.0 - 2.0 * fx), fy * fy * (3.0 - 2.0 * fy));
    let g = |i: i32, j: i32| hash((x0 as i32 + i).rem_euclid(px), (y0 as i32 + j).rem_euclid(py), salt);
    let (a, b) = (g(0, 0) + (g(1, 0) - g(0, 0)) * fx, g(0, 1) + (g(1, 1) - g(0, 1)) * fx);
    a + (b - a) * fy
}

/// A square of painted boards or sheet that tiles, with its smaller
/// copies so it does not shimmer far off. `wear` is how much of the paint
/// has gone, 0..1.
pub(super) fn texture(skin: Skin, hex: u32, wear: f32) -> Image {
    const N: usize = 256;
    let paint = [(hex >> 16 & 255) as f32 / 255.0, (hex >> 8 & 255) as f32 / 255.0, (hex & 255) as f32 / 255.0];
    let (wood, rust) = ([0.55, 0.52, 0.47], [0.47, 0.28, 0.19]);
    let step = |t: f32| {
        let t = t.clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    };
    let mut level: Vec<[f32; 3]> = Vec::with_capacity(N * N);
    for y in 0..N {
        for x in 0..N {
            // Along the board, and across it.
            let (bx, by) = if skin == Skin::Planks { (y, x) } else { (x, y) };
            let (fx, fy) = (bx as f32, by as f32);
            let (under, gone, shade) = match skin {
                Skin::Boards | Skin::Planks => {
                    let (board, within) = ((by / 32) as i32, by % 32);
                    let tone = 0.94 + 0.14 * (hash(board, 3, 7) - 0.5) + 0.06 * (noise(fx / 32.0, fy / 2.0, 8, 128, 11) - 0.5);
                    let lap = match within {
                        30.. => 0.5,
                        29 => 0.78,
                        0..=1 => 1.07,
                        _ => 1.0,
                    };
                    let butt = if bx.abs_diff((hash(board, 9, 5) * 256.0) as usize) < 1 { 0.62 } else { 1.0 };
                    let w = noise(fx / 32.0, fy / 16.0, 8, 16, 21) + 0.35 * noise(fx / 8.0, fy / 4.0, 32, 64, 22);
                    (wood, step((w - (1.22 - wear * 0.95)) / 0.08), tone * lap * butt)
                }
                Skin::Stone => {
                    // Which stone this is part of, and how near the gap
                    // between it and the next. Eight across, eleven up.
                    let p = Vec2::new(fx, fy * 1.375) / 32.0;
                    let mut near = [(f32::MAX, 0.0); 2];
                    for (i, j) in (-1..=1).flat_map(|i| (-1..=1).map(move |j| (i, j))) {
                        let c = p.floor() + Vec2::new(i as f32, j as f32);
                        let (cx, cy) = ((c.x as i32).rem_euclid(8), (c.y as i32).rem_euclid(11));
                        let d = (c + 0.15 + 0.7 * Vec2::new(hash(cx, cy, 41), hash(cx, cy, 42))).distance(p);
                        if d < near[0].0 {
                            near = [(d, hash(cx, cy, 43)), near[0]];
                        } else if d < near[1].0 {
                            near[1] = (d, 0.0);
                        }
                    }
                    let gap = step((near[1].0 - near[0].0) / 0.16);
                    let tone = (0.72 + 0.5 * near[0].1) * (0.92 + 0.16 * noise(fx / 8.0, fy / 8.0, 32, 32, 44));
                    let moss = step((noise(fx / 32.0, fy / 32.0, 8, 8, 45) - 0.62) / 0.2) * wear.max(0.3);
                    ([0.36, 0.38, 0.26], moss, tone * (0.42 + 0.58 * gap))
                }
                Skin::Tin => {
                    let rib = 0.83 + 0.17 * (fx / 32.0 * TAU).cos();
                    let lap = if y % 128 < 2 { 0.7 } else { 1.0 };
                    let w = noise(fx / 16.0, fy / 64.0, 16, 4, 31) + 0.4 * noise(fx / 8.0, fy / 8.0, 32, 32, 32);
                    (rust, step((w - (1.3 - wear * 0.9)) / 0.1), rib * lap * (0.96 + 0.08 * noise(fx / 4.0, fy / 4.0, 64, 64, 33)))
                }
            };
            level.push([0, 1, 2].map(|k| ((paint[k] + (under[k] - paint[k]) * gone) * shade).clamp(0.0, 1.0)));
        }
    }
    let mut data: Vec<u8> = Vec::with_capacity(N * N * 4 * 4 / 3 + 16);
    let (mut size, mut levels) = (N, 0);
    loop {
        for p in &level {
            data.extend([(p[0] * 255.0) as u8, (p[1] * 255.0) as u8, (p[2] * 255.0) as u8, 255]);
        }
        levels += 1;
        if size == 1 {
            break;
        }
        let half = size / 2;
        let mut next = Vec::with_capacity(half * half);
        for y in 0..half {
            for x in 0..half {
                let at = |dx: usize, dy: usize| level[(y * 2 + dy) * size + x * 2 + dx];
                let (a, b, c, d) = (at(0, 0), at(1, 0), at(0, 1), at(1, 1));
                next.push([0, 1, 2].map(|k| (a[k] + b[k] + c[k] + d[k]) * 0.25));
            }
        }
        level = next;
        size = half;
    }
    let first = data[..N * N * 4].to_vec();
    let mut image = Image::new(Extent3d { width: N as u32, height: N as u32, depth_or_array_layers: 1 }, TextureDimension::D2, first, TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::default());
    image.texture_descriptor.mip_level_count = levels;
    image.data = Some(data);
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::Repeat,
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        mipmap_filter: ImageFilterMode::Linear,
        anisotropy_clamp: 8,
        ..default()
    });
    image
}

