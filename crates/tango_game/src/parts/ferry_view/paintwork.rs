// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What years of salt do to paint on steel: plates that show their welds,
//! rust that starts at a seam and runs, and lettering somebody goes over
//! again every spring.

use crate::grain::picture;
use crate::roadside::glyph;
use bevy::image::ImageAddressMode;
use bevy::prelude::*;
use bevy::render::render_resource::TextureFormat;
use tango_core::noise::{rand01, smoothstep, tiled};

/// Metres across a sheet of plating before it repeats.
pub const SHEET: f32 = 3.2;
/// What is painted on her side, and how deep her side is, m.
const NAME: &str = "KITTIWAKE";
pub const DEPTH: f32 = 3.9;
/// How far below the deck the red lead starts.
const BOOT: f32 = 1.62;

const RUST: Vec3 = Vec3::new(0.42, 0.21, 0.11);
const PRIMER: Vec3 = Vec3::new(0.50, 0.30, 0.23);

fn rgb(hex: u32) -> Vec3 {
    Vec3::new((hex >> 16 & 255) as f32, (hex >> 8 & 255) as f32, (hex & 255) as f32) / 255.0
}

/// Paint each dot of a square `side` across from where it is, 0..1 each way.
fn sheet(side: usize, edge: ImageAddressMode, f: impl Fn(f32, f32) -> Vec3 + Sync) -> Image {
    let mut data = vec![0u8; side * side * 4];
    std::thread::scope(|s| {
        for (band, rows) in data.chunks_mut(side * side / 8 * 4).enumerate() {
            let f = &f;
            s.spawn(move || {
                for (k, dot) in rows.chunks_exact_mut(4).enumerate() {
                    let (x, y) = (k % side, k / side + band * side / 8);
                    let c = f((x as f32 + 0.5) / side as f32, (y as f32 + 0.5) / side as f32).clamp(Vec3::ZERO, Vec3::ONE) * 255.0;
                    dot.copy_from_slice(&[c.x as u8, c.y as u8, c.z as u8, 255]);
                }
            });
        }
    });
    picture(data, side, TextureFormat::Rgba8UnormSrgb, edge)
}

fn clouds(u: f32, v: f32, cells: i32, salt: u32) -> f32 {
    let n = cells as f32;
    0.65 * tiled(u * n, v * n, cells, salt) + 0.35 * tiled(u * n * 2.0, v * n * 2.0, cells * 2, salt + 1)
}

/// How near the edge of its plate a point is, for plates `size` across.
fn seam(at: f32, size: f32) -> f32 {
    let f = (at / size).rem_euclid(1.0);
    f.min(1.0 - f) * size
}

fn bump(d: f32, wide: f32) -> f32 {
    (-(d / wide) * (d / wide)).exp()
}

/// Paint `hex` over plating, `wear` of it gone, 0..1. Down the sheet is down the wall.
pub fn plating(hex: u32, wear: f32, salt: u32) -> Image {
    let paint = rgb(hex);
    sheet(256, ImageAddressMode::Repeat, move |u, v| {
        // Two plates by three, each a shade of its own.
        let own = rand01((u * 2.0) as i32, (v * 3.0) as i32, salt) - 0.5;
        let weld = seam(u * SHEET, SHEET / 2.0).min(seam(v * SHEET, SHEET / 3.0));
        let mut c = paint * (1.0 + 0.05 * own + 0.10 * clouds(u, v, 3, salt + 2) + 0.05 * clouds(u, v, 23, salt + 4));
        // The bead of the weld catches the light, with a shadow under it.
        c *= 1.0 + 0.10 * bump(weld, 0.012) - 0.12 * bump(weld - 0.028, 0.014);
        // Paint lifts at the seams first, primer round the edge of each patch.
        let patch = clouds(u, v, 5, salt + 6) + 0.35 * clouds(u, v, 29, salt + 8) + 0.55 * (-weld / 0.1).exp() - 1.12 + 0.75 * wear;
        c = c.lerp(PRIMER, 0.75 * smoothstep(-0.05, 0.02, patch));
        c = c.lerp(RUST * (0.85 + 0.4 * clouds(u, v, 31, salt + 9)), smoothstep(0.03, 0.10, patch));
        // And runs from there with the rain, further the older it is.
        let strands = tiled(u * 40.0, v * 3.0, 40, salt + 10).max(tiled(u * 80.0, v * 3.0, 80, salt + 11));
        let run = smoothstep(0.32, 0.75, strands + 0.2 * wear);
        c.lerp(RUST * 1.25, 0.42 * run * (1.0 - (v * 3.0).fract()) * (0.25 + wear))
    })
}

/// The deck: grit in grey-green paint, down to bright steel where everybody
/// drives. Runs once across the beam, and as far again along.
pub fn deck() -> Image {
    let (paint, bright, yellow) = (rgb(0x596560), rgb(0x8b8d88), rgb(0xc99a2e));
    sheet(512, ImageAddressMode::Repeat, move |u, v| {
        let x = (u - 0.5) * 5.4;
        let grit = rand01((u * 512.0) as i32, (v * 512.0) as i32, 5) - 0.5;
        let mut c = paint * (1.0 + 0.12 * clouds(u, v, 4, 11) + 0.16 * grit);
        // The edges of the plates, and the rings to lash a load to.
        c *= 1.0 - 0.35 * bump(seam(v * 5.4, 2.7), 0.018);
        let ring = Vec2::new((x.abs() - 1.35).abs(), seam(v * 5.4 + 1.35, 2.7)).length();
        c = c.lerp(rgb(0x24282a), 1.0 - smoothstep(0.085, 0.10, ring));
        c = c.lerp(RUST * 0.9, 0.7 * smoothstep(0.085, 0.10, ring) * (1.0 - smoothstep(0.10, 0.24, ring + 0.08 * clouds(u, v, 17, 12))));
        // A line down each side of the lane, scuffed through.
        let line = 1.0 - smoothstep(0.045, 0.055, (x.abs() - 2.02).abs());
        c = c.lerp(yellow * (1.0 + 0.15 * grit), line * smoothstep(-0.35, 0.05, clouds(u, v, 9, 13) + 0.2 * grit));
        // Two bands gone to bare metal under the wheels.
        let track = bump(x.abs() - 0.78, 0.34);
        c = c.lerp(bright * (1.0 + 0.25 * grit), 0.6 * smoothstep(0.15, 0.9, track + 0.45 * clouds(u, v, 7, 14)));
        let patch = clouds(u, v, 6, 15) + 0.3 * clouds(u, v, 27, 16) - 0.62 + 0.25 * smoothstep(2.1, 2.6, x.abs());
        c.lerp(RUST * (0.9 + 0.3 * grit), 0.6 * smoothstep(-0.02, 0.22, patch))
    })
}

/// Whether the painted letter `c` covers a spot in it, in dots from its corner.
fn lettered(c: char, x: f32, y: f32) -> bool {
    (0.0..5.0).contains(&x) && (0.0..7.0).contains(&y) && glyph(c)[y as usize] >> (4 - x as u8) & 1 == 1
}

/// Her side below the deck, from one end to the other. `ports` are where
/// the water off the deck comes out.
pub fn side(long: f32, ports: &[f32]) -> Image {
    let (navy, white, lead, slime) = (rgb(0x1f3f4d), rgb(0xe6dfcc), rgb(0x8a3b2e), rgb(0x3c4530));
    sheet(1024, ImageAddressMode::ClampToEdge, |u, v| {
        let (x, y) = ((u - 0.5) * long, v * DEPTH);
        let mottle = clouds(u, v, 7, 31);
        let weld = seam(x, 1.62).min(seam(y, 1.05));
        let mut c = if y < BOOT { navy } else { lead };
        c *= 1.0 + 0.07 * (rand01((x / 1.62).floor() as i32, (y / 1.05) as i32, 32) - 0.5) + 0.12 * mottle;
        // Dented in between the frames by every quay she has leant on.
        c *= 1.0 + 0.09 * ((x / 0.54).rem_euclid(1.0) - 0.5) * (1.0 - smoothstep(0.9, 1.7, y));
        c = c.lerp(white, (1.0 - smoothstep(0.03, 0.04, (y - BOOT).abs())) * (0.75 + 0.5 * mottle).clamp(0.0, 1.0));
        c *= 1.0 + 0.14 * bump(weld, 0.012);

        // Weed and slime about the waterline.
        let grown = smoothstep(BOOT + 0.02, BOOT + 0.3, y + 0.12 * clouds(u, v, 40, 33)) * (1.0 - smoothstep(2.4, 3.4, y));
        c = c.lerp(slime, 0.6 * grown * smoothstep(-0.4, 0.3, clouds(u, v * 0.5, 21, 34)));

        // The name amidships, letters a hand and a half high.
        let dot = 0.058;
        let gx = x / dot + (NAME.len() as f32 * 6.0 - 1.0) * 0.5;
        if gx >= 0.0 && NAME.chars().nth((gx / 6.0) as usize).is_some_and(|l| lettered(l, gx % 6.0, (y - 0.62) / dot)) {
            c = c.lerp(white, (0.82 + 0.3 * clouds(u, v, 60, 35)).clamp(0.0, 1.0));
        }
        // Marks at each end for how deep she sits.
        for end in [-1.0f32, 1.0] {
            let my = (y - 1.0) / 0.03;
            let step = (my / 14.0).floor();
            if (0.0..5.0).contains(&step) && lettered(char::from(b'9' - step as u8 * 2), (x - end * long * 0.335) / 0.03 + 2.5, my - step * 14.0) {
                c = c.lerp(white, 0.85);
            }
        }

        // Rust: long runs under the ports, freckles along the welds.
        for (k, port) in ports.iter().enumerate() {
            let off = x - port + 0.05 * tiled(u * 30.0, v * 9.0, 30, 36);
            let strands = 0.55 + 0.6 * tiled(u * 170.0, v * 5.0, 170, 37 + k as u32);
            let far = 0.7 + 0.9 * rand01(k as i32, 1, 38);
            c = c.lerp(RUST * 1.05, 0.72 * (1.0 - smoothstep(0.12, 0.34, off.abs())) * strands.clamp(0.0, 1.0) * (1.0 - smoothstep(0.2, far, y)));
        }
        let patch = clouds(u, v * 0.4, 19, 40) + 0.4 * clouds(u, v * 0.4, 61, 41) + 0.4 * (-weld / 0.07).exp() + 0.45 * smoothstep(0.44, 0.5, (u - 0.5).abs()) - 0.62;
        c = c.lerp(PRIMER, 0.7 * smoothstep(-0.04, 0.01, patch));
        c.lerp(RUST, smoothstep(0.02, 0.10, patch))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plating_joins_up_and_worn_paint_is_rustier() {
        let rusty = |wear: f32| {
            let data = plating(0xe6dfcc, wear, 3).data.unwrap();
            let at = |x: usize, y: usize| data[(y * 256 + x) * 4 + 2] as f32;
            // There is a weld at the edge of the sheet and another down the
            // middle, and nobody should be able to tell which is which.
            let step = |a: usize, b: usize| (0..256).map(|y| (at(a, y) - at(b, y)).abs()).sum::<f32>() / 256.0;
            let (edge, middle) = (step(255, 0), step(127, 128));
            assert!(edge < middle * 1.5 + 2.0, "the sheet shows its edge: {edge} against {middle}");
            data[..256 * 256 * 4].chunks_exact(4).filter(|c| c[0] as i32 - c[2] as i32 > 45).count()
        };
        assert!(rusty(0.7) > rusty(0.1) * 2);
    }
}
