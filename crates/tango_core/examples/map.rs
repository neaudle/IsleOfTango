// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Draws the world from above to a PNG, with no GPU:
//! `cargo run --example map -- OUT.png [X0 Z0 SPAN]`.
//! Handy for shaping terrain and roads.

use tango_core::world::{Look, WORLD_D, WORLD_W, World};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let out = args.get(1).cloned().unwrap_or_else(|| "target/map.png".into());
    let num = |i: usize, d: f32| args.get(i).and_then(|a| a.parse().ok()).unwrap_or(d);
    let (x0, z0, span) = (num(2, 0.0), num(3, 0.0), num(4, WORLD_W));
    let (w, h) = (1600u32, (1600.0 * if args.len() > 4 { 1.0 } else { WORLD_D / WORLD_W }) as u32);
    let t = std::time::Instant::now();
    let world = World::new(42);
    eprintln!("world built in {:?}", t.elapsed());
    let count = |look: Look| world.obstacles.iter().filter(|o| o.look == look).count();
    eprintln!("{} rocks, {} willows, {} spruce, {} alder", count(Look::Rock), count(Look::Willow), count(Look::Spruce), count(Look::Alder));
    let m = span / w as f32;
    if let Some(i) = args.iter().position(|a| a == "probe") {
        for pair in args[i + 1..].chunks(2) {
            let (x, z): (f32, f32) = (pair[0].parse().unwrap(), pair[1].parse().unwrap());
            let g = world.land(x, z);
            println!("{x} {z}: h {:.1} {:?} slope {:.2} water {:?} {:.2?}", g.height, g.surface, world.slope_at(x, z), g.water, world.habitat(x, z));
            for o in world.obstacles.iter().filter(|o| (o.centre.x - x).hypot(o.centre.z - z) < 4.0) {
                println!("    {:?} at {:.1} half {:.2}", o.look, o.centre, o.half);
            }
        }
        return;
    }
    let paint = |px: u32, py: u32| {
        let (x, z) = (x0 + px as f32 * m, z0 + py as f32 * m);
        let g = world.land(x, z);
        if let Some(water) = g.water {
            let deep = ((water - g.height) / 12.0).clamp(0.0, 1.0);
            return [0.25 - 0.12 * deep, 0.45 - 0.17 * deep, 0.55 - 0.15 * deep];
        }
        let e = m.max(2.0);
        let shade = (0.75 + ((world.height(x - e, z - e) - world.height(x + e, z + e)) / e) * 0.45).clamp(0.35, 1.3);
        // Contours every 50 m.
        let line = if (g.height / 50.0).fract() < 0.035 && span > 1500.0 { 0.8 } else { 1.0 };
        world.colour(x, z, &g).map(|v| v * shade * line)
    };
    // Each row stands by itself, so they are shared out.
    let mut raw = vec![0u8; (w * h * 3) as usize];
    let hands = std::thread::available_parallelism().map_or(4, |n| n.get()).min(16);
    let share = (h as usize).div_ceil(hands);
    std::thread::scope(|all| {
        for (part, rows) in raw.chunks_mut(share * w as usize * 3).enumerate() {
            let paint = &paint;
            all.spawn(move || {
                for (k, pixel) in rows.as_chunks_mut::<3>().0.iter_mut().enumerate() {
                    *pixel = paint(k as u32 % w, (part * share) as u32 + k as u32 / w).map(|v| (v.clamp(0.0, 1.0) * 255.0) as u8);
                }
            });
        }
    });
    let mut img = image::RgbImage::from_raw(w, h, raw).unwrap();
    // Trees and thickets, as wide as they are.
    for o in &world.obstacles {
        let (wide, ink) = match o.look {
            Look::Spruce => (o.half.y * 0.4, [34, 52, 34]),
            Look::Alder => (o.half.y * 0.8, [70, 92, 40]),
            Look::Willow => (o.half.x, [92, 112, 62]),
            _ => continue,
        };
        let (cx, cy, r) = ((o.centre.x - x0) / m, (o.centre.z - z0) / m, (wide / m).max(0.6));
        for py in (cy - r).ceil() as i32..=(cy + r) as i32 {
            for px in (cx - r).ceil() as i32..=(cx + r) as i32 {
                let inside = (0..w as i32).contains(&px) && (0..h as i32).contains(&py);
                if inside && (px as f32 - cx).hypot(py as f32 - cy) <= r {
                    img.put_pixel(px as u32, py as u32, image::Rgb(ink));
                }
            }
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
