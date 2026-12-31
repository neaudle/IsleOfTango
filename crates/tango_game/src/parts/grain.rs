// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The close-up texture of the island, drawn once when the game starts:
//! matted turf, loose stones, blown sand and bare rock on one repeating
//! picture, where clouds stand on another, and the lumps they are built of
//! in a cube. `terrain`, `turf` and `sky` all draw from these and share
//! `air.wgsl`, so a cloud, its shadow and the grass under it are one and the
//! same weather.

use bevy::asset::RenderAssetUsages;
use bevy::image::{ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor};
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, ShaderType, TextureDimension, TextureFormat};
use tango_core::noise::{rand01, smoothstep, tiled};

const AIR: Handle<Shader> = bevy::asset::uuid_handle!("51c9e2a4-7f0b-4d0e-9a53-2f6b8c1d7e40");

/// Pixels along a side of each picture. The ground repeats every 4 m
/// (`TILE` in `soil.wgsl`), so one of its pixels is 4 mm.
const GROUND: usize = 1024;
const CLOUD: usize = 512;
const PUFFS: usize = 64;

#[derive(Resource)]
pub struct Grain {
    /// Heights 0..1: red turf, green stones, blue sand, alpha rock.
    pub ground: Handle<Image>,
    /// Red: patches of every size, spread so that a quarter of them is above 0.75,
    /// half above 0.5 and so on, which the wind on the water goes by. Green: small
    /// billows, for its waves. Blue: only the largest of the patches, which is where
    /// cloud stands. Its lumps come from `puffs`.
    pub cloud: Handle<Image>,
    /// Lumps in all three directions, for the sides and tops of clouds.
    pub puffs: Handle<Image>,
    /// How much cloud there is where, kept by `sky`.
    pub cover: Handle<Image>,
}

/// What every shader that knows about the weather is told. The fields are
/// the ones in `air.wgsl`, in the same order.
#[derive(Clone, Copy, Debug, Default, Reflect, ShaderType, Resource)]
pub struct Air {
    /// Towards the sun, and how much daylight there is.
    pub sun: Vec4,
    /// How far the cloud has drifted x z, seconds of wind, how grey it is overhead.
    pub drift: Vec4,
    /// Corner of the cover picture x z, one over its width, how wet the ground is.
    pub cover: Vec4,
    /// Wind x z, m/s, and how high the sea stands, m.
    pub wind: Vec4,
}

pub fn plugin(app: &mut App) {
    let _ = app.world_mut().resource_mut::<Assets<Shader>>().insert(AIR.id(), Shader::from_wgsl(include_str!("air.wgsl"), "air.wgsl"));
    app.init_resource::<Air>().add_systems(PreStartup, setup);
}

fn setup(mut commands: Commands, mut images: ResMut<Assets<Image>>) {
    let (ground, cloud) = std::thread::scope(|s| {
        let ground = s.spawn(ground);
        let cloud = cloud();
        (ground.join().unwrap(), cloud)
    });
    let n = crate::sky::COVER as u32;
    let mut cover = Image::new_fill(Extent3d { width: n, height: n, depth_or_array_layers: 1 }, TextureDimension::D2, &[0], TextureFormat::R8Unorm, RenderAssetUsages::default());
    cover.sampler = ImageSampler::linear();
    commands.insert_resource(Grain {
        ground: images.add(picture(ground, GROUND, TextureFormat::Rgba8Unorm, ImageAddressMode::Repeat)),
        cloud: images.add(picture(cloud, CLOUD, TextureFormat::Rgba8Unorm, ImageAddressMode::Repeat)),
        puffs: images.add(puffs()),
        cover: images.add(cover),
    });
}

/// An image with every smaller size of itself, so that fine detail far away
/// fades instead of breaking up. Four bytes a pixel, `side` a power of two.
pub fn picture(mut data: Vec<u8>, side: usize, format: TextureFormat, edge: ImageAddressMode) -> Image {
    let size = Extent3d { width: side as u32, height: side as u32, depth_or_array_layers: 1 };
    let mut image = Image::new(size, TextureDimension::D2, data.clone(), format, RenderAssetUsages::RENDER_WORLD);
    let (mut side, mut from, mut levels) = (side, 0, 1);
    while side > 1 {
        let half = side / 2;
        let next = data.len();
        for z in 0..half {
            for x in 0..half {
                let tap = |dx: usize, dz: usize, c: usize| data[from + ((z * 2 + dz) * side + x * 2 + dx) * 4 + c] as u32;
                let mean = std::array::from_fn::<u8, 4, _>(|c| ((tap(0, 0, c) + tap(1, 0, c) + tap(0, 1, c) + tap(1, 1, c) + 2) / 4) as u8);
                data.extend(mean);
            }
        }
        (side, from, levels) = (half, next, levels + 1);
    }
    image.texture_descriptor.mip_level_count = levels;
    image.data = Some(data);
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: edge,
        address_mode_v: edge,
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        mipmap_filter: ImageFilterMode::Linear,
        anisotropy_clamp: 8,
        ..default()
    });
    image
}

/// Works out one number for every pixel, a band of rows to a thread.
fn field(side: usize, f: impl Fn(f32, f32, usize, usize) -> f32 + Sync) -> Vec<f32> {
    let mut out = vec![0.0; side * side];
    std::thread::scope(|s| {
        for (band, rows) in out.chunks_mut(side * side / 8).enumerate() {
            let f = &f;
            s.spawn(move || {
                for (k, v) in rows.iter_mut().enumerate() {
                    let (x, z) = (k % side, k / side + band * side / 8);
                    *v = f(x as f32 / side as f32, z as f32 / side as f32, x, z);
                }
            });
        }
    });
    out
}

/// Moves the middle of a picture to one half, so that seen from far off it
/// neither lightens nor darkens what it lies on.
fn level(mut v: Vec<f32>) -> Vec<f32> {
    let mean = v.iter().sum::<f32>() / v.len() as f32;
    v.iter_mut().for_each(|x| *x = (*x - mean + 0.5).clamp(0.0, 1.0));
    v
}

fn turf(side: usize) -> Vec<f32> {
    let mut v = field(side, |u, w, _, _| 0.12 + 0.1 * tiled(u * 24.0, w * 24.0, 24, 3));
    let n = side as i32;
    // Blade over blade, the last on top and the lightest.
    let blades = 78_000;
    for k in 0..blades {
        let r = |salt: u32| rand01(k, 11, 600 + salt);
        let (x, z) = (r(0) * side as f32, r(1) * side as f32);
        let way = Vec2::from_angle(r(2) * std::f32::consts::TAU);
        let long = 9.0 + 20.0 * r(3);
        let bend = way.perp() * (r(4) - 0.5) * 0.5;
        let top = 0.3 + 0.35 * (k as f32 / blades as f32) + 0.3 * r(5);
        for i in 0..long as i32 {
            let t = i as f32 / long;
            let p = Vec2::new(x, z) + (way + bend * t) * i as f32;
            let tone = top * (0.35 + 0.65 * t);
            for d in 0..if t < 0.6 { 2 } else { 1 } {
                let q = (p + way.perp() * d as f32).floor().as_ivec2();
                v[(q.y.rem_euclid(n) * n + q.x.rem_euclid(n)) as usize] = tone * (1.0 - 0.18 * d as f32);
            }
        }
    }
    level(v)
}

fn stones(side: usize) -> Vec<f32> {
    let mut v = field(side, |u, w, x, z| 0.2 + 0.12 * rand01(x as i32, z as i32, 31) + 0.08 * tiled(u * 32.0, w * 32.0, 32, 4));
    let n = side as i32;
    for k in 0..36_000 {
        let r = |salt: u32| rand01(k, 12, 700 + salt);
        // Mostly grit, now and then a proper pebble.
        let size = 1.5 + 6.5 * r(0).powi(5);
        let (long, turn) = (size * (1.0 + 0.6 * r(1)), Vec2::from_angle(r(2) * 6.3));
        let c = Vec2::new(r(3), r(4)) * side as f32;
        let tone = 0.42 + 0.58 * r(5);
        let reach = long.ceil() as i32;
        for dz in -reach..=reach {
            for dx in -reach..=reach {
                let d = turn.rotate(Vec2::new(dx as f32, dz as f32)) / Vec2::new(long, size);
                let round = 1.0 - d.length_squared();
                if round > 0.0 {
                    let at = &mut v[((c.y as i32 + dz).rem_euclid(n) * n + (c.x as i32 + dx).rem_euclid(n)) as usize];
                    *at = at.max(tone * (0.35 + 0.65 * round.sqrt()));
                }
            }
        }
    }
    level(v)
}

fn ground() -> Vec<u8> {
    let n = GROUND;
    let (turf, stones, sand, rock) = std::thread::scope(|s| {
        let turf = s.spawn(move || turf(n));
        let stones = s.spawn(move || stones(n));
        let sand = field(n, |u, w, x, z| {
            // Ripples across the wind, wandering, with loose grains over them.
            let wander = tiled(u * 5.0, w * 5.0, 5, 5) * 0.9 + tiled(u * 13.0, w * 13.0, 13, 6) * 0.25;
            let ripple = ((w * 26.0 + u * 7.0 + wander * 2.0) * std::f32::consts::TAU).sin();
            0.5 + 0.17 * ripple * (0.55 + 0.45 * tiled(u * 7.0, w * 7.0, 7, 7)) + 0.34 * (rand01(x as i32, z as i32, 32) - 0.5)
        });
        let rock = field(n, |u, w, x, z| {
            let (mut sum, mut amp, mut p) = (0.0, 0.5, 6);
            for o in 0..5 {
                sum += amp * tiled(u * p as f32, w * p as f32, p, 40 + o);
                (amp, p) = (amp * 0.55, p * 2);
            }
            let split = |p: i32, seed: u32| smoothstep(0.0, 0.05, tiled(u * p as f32, w * p as f32, p, seed).abs());
            let crack = split(9, 50).min(split(17, 51));
            0.58 + 0.5 * sum - 0.28 * (1.0 - crack) + 0.08 * (rand01(x as i32, z as i32, 33) - 0.5)
        });
        (turf.join().unwrap(), stones.join().unwrap(), level(sand), level(rock))
    });
    (0..n * n).flat_map(|k| [turf[k], stones[k], sand[k], rock[k]].map(|v| (v * 255.0) as u8)).collect()
}

fn cloud() -> Vec<u8> {
    let n = CLOUD;
    let mass = |octaves: u32| field(n, move |u, w, _, _| {
        let (mut sum, mut amp, mut p) = (0.0, 0.5, 5);
        for o in 0..octaves {
            sum += amp * tiled(u * p as f32, w * p as f32, p, 60 + o);
            (amp, p) = (amp * 0.52, p * 2);
        }
        sum
    });
    let billow = field(n, |u, w, _, _| {
        let (mut sum, mut amp, mut p) = (0.0, 0.5, 8);
        for o in 0..5 {
            sum += amp * (1.0 - 1.6 * tiled(u * p as f32, w * p as f32, p, 70 + o).abs());
            (amp, p) = (amp * 0.5, p * 2);
        }
        sum
    });
    let (mass, body, billow) = (spread(&mass(6)), spread(&mass(3)), level(billow));
    (0..n * n).flat_map(|k| [(mass[k] * 255.0) as u8, (billow[k] * 255.0) as u8, (body[k] * 255.0) as u8, 255]).collect()
}

/// A cube of round lumps on round lumps, with every smaller size of itself.
/// It repeats all ways.
fn puffs() -> Image {
    let n = PUFFS;
    // How near the closest of the points strewn about is, one to a cell.
    let lump = |p: Vec3, cells: i32, seed: u32| {
        let p = p * cells as f32;
        let mut near = 1.0f32;
        for k in 0..27 {
            let c = p.floor().as_ivec3() + IVec3::new(k % 3, k / 3 % 3, k / 9) - 1;
            let w = c.rem_euclid(IVec3::splat(cells));
            let r = |salt: u32| rand01(w.x + w.y * cells, w.z, seed + salt);
            near = near.min((c.as_vec3() + Vec3::new(r(0), r(1), r(2))).distance_squared(p));
        }
        1.0 - near
    };
    let mut data = vec![0u8; n * n * n];
    std::thread::scope(|s| {
        for (band, sheets) in data.chunks_mut(n * n * n / 8).enumerate() {
            s.spawn(move || {
                for (k, v) in sheets.iter_mut().enumerate() {
                    let k = k + band * n * n * n / 8;
                    let p = Vec3::new((k % n) as f32, (k / n % n) as f32, (k / n / n) as f32) / n as f32;
                    let sum = 0.6 * lump(p, 4, 80) + 0.27 * lump(p, 8, 90) + 0.13 * lump(p, 16, 100);
                    *v = ((sum * 1.5 - 0.65).clamp(0.0, 1.0) * 255.0) as u8;
                }
            });
        }
    });
    let size = Extent3d { width: n as u32, height: n as u32, depth_or_array_layers: n as u32 };
    let mut image = Image::new(size, TextureDimension::D3, data.clone(), TextureFormat::R8Unorm, RenderAssetUsages::RENDER_WORLD);
    let (mut side, mut from, mut levels) = (n, 0, 1);
    while side > 1 {
        let (half, next) = (side / 2, data.len());
        for k in 0..half * half * half {
            let [x, y, z] = [k % half, k / half % half, k / half / half].map(|v| v * 2);
            let sum: u32 = (0..8).map(|c| data[from + ((z + c / 4) * side + y + c / 2 % 2) * side + x + c % 2] as u32).sum();
            data.push(((sum + 4) / 8) as u8);
        }
        (side, from, levels) = (half, next, levels + 1);
    }
    image.texture_descriptor.mip_level_count = levels;
    image.data = Some(data);
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::Repeat,
        address_mode_w: ImageAddressMode::Repeat,
        ..ImageSamplerDescriptor::linear()
    });
    image
}

/// Every value's place in the order of them all, 0 the least .. 1 the most.
fn spread(v: &[f32]) -> Vec<f32> {
    let mut order: Vec<usize> = (0..v.len()).collect();
    order.sort_unstable_by(|&a, &b| v[a].total_cmp(&v[b]));
    let mut out = vec![0.0; v.len()];
    for (place, k) in order.into_iter().enumerate() {
        out[k] = place as f32 / (v.len() - 1) as f32;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ground_picture_joins_up_and_keeps_its_tone_far_away() {
        let data = ground();
        let at = |x: usize, z: usize, c: usize| data[(z * GROUND + x) * 4 + c] as f32;
        for c in 0..4 {
            let step = |a: usize, b: usize| (0..GROUND).map(|z| (at(a, z, c) - at(b, z, c)).abs()).sum::<f32>() / GROUND as f32;
            assert!(step(GROUND - 1, 0) < 1.6 * step(400, 401) + 2.0, "layer {c} shows its edge");
            let mean = (0..GROUND * GROUND).map(|k| data[k * 4 + c] as f32).sum::<f32>() / (GROUND * GROUND) as f32;
            assert!((mean - 127.0).abs() < 6.0, "layer {c} tints the land: {mean}");
        }
    }
}
