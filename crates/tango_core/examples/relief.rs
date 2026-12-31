// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A survey sheet of the land, for seeing where there is room for something:
//! shaded, with a contour every 10 m and a dark one every 50, roads in red, a
//! ring round each named place, and the ground tinted by how steep it is. Green
//! is easy, yellow over 0.3, orange over 0.5 and purple over 0.75, rise over run.
//!
//! cargo run --release -p tango_core --example relief X0 Z0 X1 Z1 STEP OUT.ppm

use tango_core::glam::{Vec2, Vec3Swizzles};
use tango_core::world::World;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    assert!(args.len() == 6, "X0 Z0 X1 Z1 STEP OUT.ppm");
    let [x0, z0, x1, z1, step] = std::array::from_fn(|k| args[k].parse::<f32>().expect("X0 Z0 X1 Z1 STEP OUT.ppm"));
    let world = World::new(42);
    let (w, d) = (((x1 - x0) / step) as usize, ((z1 - z0) / step) as usize);
    let mut sheet: Vec<[f32; 3]> = Vec::with_capacity(w * d);
    for iz in 0..d {
        for ix in 0..w {
            let p = Vec2::new(x0 + ix as f32 * step, z0 + iz as f32 * step);
            let h = |dx: f32, dz: f32| world.landform(p.x + dx, p.y + dz);
            let (gx, gz) = ((h(4.0, 0.0) - h(-4.0, 0.0)) / 8.0, (h(0.0, 4.0) - h(0.0, -4.0)) / 8.0);
            let steep = gx.hypot(gz);
            let paint = if world.ground(p.x, p.y).water.is_some() {
                [90.0, 140.0, 190.0]
            } else if steep > 0.75 {
                [150.0, 110.0, 170.0]
            } else if steep > 0.5 {
                [225.0, 150.0, 90.0]
            } else if steep > 0.3 {
                [215.0, 205.0, 120.0]
            } else {
                [150.0, 190.0, 130.0]
            };
            let light = (0.85 + 0.55 * (gx + gz) / (1.0 + steep)).clamp(0.4, 1.25);
            let crosses = |every: f32| {
                let band = |v: f32| (v / every).floor();
                band(h(0.0, 0.0)) != band(h(step, 0.0)) || band(h(0.0, 0.0)) != band(h(0.0, step))
            };
            let line = if crosses(50.0) { 0.45 } else if crosses(10.0) { 0.75 } else { 1.0 };
            sheet.push(paint.map(|v| v * light * line));
        }
    }
    let mut mark = |p: Vec2, paint: [f32; 3]| {
        let q = (p - Vec2::new(x0, z0)) / step;
        if q.x >= 0.0 && q.y >= 0.0 && (q.x as usize) < w && (q.y as usize) < d {
            sheet[q.y as usize * w + q.x as usize] = paint;
        }
    };
    for w in world.roads.iter().flat_map(|r| r.pts.windows(2)) {
        for k in 0..8 {
            mark(w[0].xz().lerp(w[1].xz(), k as f32 / 8.0), [180.0, 30.0, 30.0]);
        }
    }
    for place in &world.places {
        for k in 0..120 {
            mark(place.pos + Vec2::from_angle(k as f32 / 120.0 * std::f32::consts::TAU) * 5.0 * step, [20.0; 3]);
        }
    }
    let mut out = format!("P6 {w} {d} 255\n").into_bytes();
    out.extend(sheet.iter().flatten().map(|v| v.clamp(0.0, 255.0) as u8));
    std::fs::write(&args[5], out).unwrap();
}
