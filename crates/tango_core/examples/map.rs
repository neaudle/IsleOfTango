// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Draws the world from above to a PNG, with no GPU:
//! `cargo run --example map -- OUT.png [X0 Z0 SPAN]`.
//! Handy for shaping terrain and roads.

use tango_core::world::{WORLD_D, WORLD_W, World};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let out = args.get(1).cloned().unwrap_or_else(|| "target/map.png".into());
    let num = |i: usize, d: f32| args.get(i).and_then(|a| a.parse().ok()).unwrap_or(d);
    let (x0, z0, span) = (num(2, 0.0), num(3, 0.0), num(4, WORLD_W));
    let (w, h) = (1600u32, (1600.0 * if args.len() > 4 { 1.0 } else { WORLD_D / WORLD_W }) as u32);
    let t = std::time::Instant::now();
    let world = World::new(42);
    eprintln!("world built in {:?}", t.elapsed());
    let m = span / w as f32;
    if let Some(i) = args.iter().position(|a| a == "probe") {
        for pair in args[i + 1..].chunks(2) {
            let (x, z): (f32, f32) = (pair[0].parse().unwrap(), pair[1].parse().unwrap());
            let g = world.ground(x, z);
            println!("{x} {z}: h {:.1} {:?} slope {:.2} water {:?}", g.height, g.surface, world.slope_at(x, z), g.water);
        }
        return;
    }
    let mut img = image::RgbImage::new(w, h);
    for py in 0..h {
        for px in 0..w {
            let (x, z) = (x0 + px as f32 * m, z0 + py as f32 * m);
            let g = world.ground(x, z);
            let mut c = world.colour(x, z, &g);
            let e = m.max(2.0);
            let shade = (0.75 + ((world.height(x - e, z - e) - world.height(x + e, z + e)) / e) * 0.45).clamp(0.35, 1.3);
            if g.water.is_some() {
                let deep = ((g.water.unwrap() - g.height) / 12.0).clamp(0.0, 1.0);
                c = [0.25 - 0.12 * deep, 0.45 - 0.17 * deep, 0.55 - 0.15 * deep];
            } else {
                for v in &mut c {
                    *v *= shade;
                }
                // Contours every 50 m.
                if (g.height / 50.0).fract() < 0.035 && span > 1500.0 {
                    for v in &mut c {
                        *v *= 0.8;
                    }
                }
            }
            img.put_pixel(px, py, image::Rgb(c.map(|v| (v.clamp(0.0, 1.0) * 255.0) as u8)));
        }
    }
    for p in &world.places {
        let (px, py) = (((p.pos.x - x0) / m) as i32, ((p.pos.y - z0) / m) as i32);
        for d in -3..=3i32 {
            for (qx, qy) in [(px + d, py), (px, py + d)] {
                if qx >= 0 && qy >= 0 && (qx as u32) < w && (qy as u32) < h {
                    img.put_pixel(qx as u32, qy as u32, image::Rgb([255, 40, 40]));
                }
            }
        }
    }
    img.save(&out).unwrap();
    eprintln!("wrote {out} in {:?}", t.elapsed());
}
