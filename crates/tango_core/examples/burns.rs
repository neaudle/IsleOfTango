// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Prints each burn's long profile: how far its bed lies under the land
//! either side, and where a road goes through it.
//! `cargo run --example burns`. Handy for laying a new course.

use glam::Vec3Swizzles;
use tango_core::world::World;

fn main() {
    let world = World::new(42);
    // `burns X0 Z0 X1 Z1 STEP` prints the lie of the land instead.
    let args: Vec<f32> = std::env::args().skip(1).filter_map(|a| a.parse().ok()).collect();
    // `burns X Z` walks the nearest road past that spot, half a metre at a time.
    if let [x, z] = args[..] {
        let here = glam::Vec2::new(x, z);
        let (road, i) = world
            .roads
            .iter()
            .flat_map(|r| (0..r.pts.len()).map(move |i| (r, i)))
            .min_by(|a, b| a.0.pts[a.1].xz().distance_squared(here).total_cmp(&b.0.pts[b.1].xz().distance_squared(here)))
            .unwrap();
        println!("{}", road.name);
        for pair in road.pts[i.saturating_sub(8)..(i + 8).min(road.pts.len())].windows(2) {
            for k in 0..8 {
                let p = pair[0].xz().lerp(pair[1].xz(), k as f32 / 8.0);
                let g = world.ground(p.x, p.y);
                println!("  ({:.1}, {:.1}) h {:.2} road line {:.2} {:?} water {:?}", p.x, p.y, g.height, pair[0].y + (pair[1].y - pair[0].y) * k as f32 / 8.0, g.surface, g.water.map(|w| w - g.height));
            }
        }
        return;
    }
    if let [x0, z0, x1, z1, step] = args[..] {
        for l in &world.lakes {
            let rim = (0..72).map(|k| k as f32 / 72.0 * std::f32::consts::TAU).map(|a| (world.landform(l.centre.x + a.cos() * (l.radius + 4.0), l.centre.y + a.sin() * (l.radius + 4.0)), a));
            let (h, a) = rim.min_by(|a, b| a.0.total_cmp(&b.0)).unwrap();
            println!("lake level {:.2}; lowest rim {h:.2} at ({:.0}, {:.0})", l.level, l.centre.x + a.cos() * (l.radius + 4.0), l.centre.y + a.sin() * (l.radius + 4.0));
        }
        print!("        ");
        let cols = ((x1 - x0) / step) as usize;
        for i in 0..=cols {
            print!("{:7.0}", x0 + i as f32 * step);
        }
        println!();
        for j in 0..=((z1 - z0) / step) as usize {
            let z = z0 + j as f32 * step;
            print!("z {z:5.0} ");
            for i in 0..=cols {
                print!("{:7.1}", world.land_height(x0 + i as f32 * step, z));
            }
            println!();
        }
        return;
    }
    for burn in &world.burns {
        println!("== {} ({} points)", burn.name, burn.pts.len());
        for (i, p) in burn.pts.iter().enumerate() {
            let next = burn.pts[(i + 1).min(burn.pts.len() - 1)];
            let prev = burn.pts[i.saturating_sub(1)];
            let dir = (next - prev).normalize_or_zero();
            let side = glam::Vec3::new(-dir.z, 0.0, dir.x);
            let bank = |d: f32| world.land_height(p.x + side.x * d, p.z + side.z * d) - p.y;
            let g = world.land(p.x, p.z);
            if i % 5 == 0 || g.paved > 0.0 && g.surface != tango_core::world::Surface::Gravel {
                println!(
                    "{:5.0} m ({:.0}, {:.0}) bed {:6.2}  banks at 4 m {:5.2} {:5.2}  at 12 m {:5.2} {:5.2}  {:?} water {:?}",
                    i as f32 * 3.0,
                    p.x,
                    p.z,
                    p.y,
                    bank(-4.0),
                    bank(4.0),
                    bank(-12.0),
                    bank(12.0),
                    g.surface,
                    g.water.map(|w| w - g.height)
                );
            }
        }
        for (k, (at, road)) in burn.fords.iter().enumerate() {
            println!("  ford through {} at {at}, {:.2} m deep", world.roads[*road].name, burn.ford_depth(k));
        }
    }
}
