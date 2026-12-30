// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Somewhere level and clear to leave a thing, by the road but not on it:
//! the best few spots round each place given.
//!
//! cargo run --release --offline -p tango_core --example spots -- X,Z [X,Z ...]

use tango_core::glam::{Vec2, Vec3Swizzles};
use tango_core::world::World;

fn main() {
    let world = World::new(42);
    for arg in std::env::args().skip(1) {
        let (x, z) = arg.split_once(',').expect("X,Z");
        let middle = Vec2::new(x.parse().unwrap(), z.parse().unwrap());
        let mut all = Vec::new();
        for i in -24..=24 {
            for k in -24..=24 {
                let p = middle + Vec2::new(i as f32, k as f32) * 0.75;
                let off = world.roads.iter().flat_map(|r| r.pts.windows(2)).map(|w| to_line(p, w[0].xz(), w[1].xz())).fold(f32::MAX, f32::min);
                let at = p.extend(world.height(p.x, p.y)).xzy();
                let clear = world.solids_near(p.x, p.y).all(|ob| !ob.to_local(at).abs().cmple(ob.half + 0.8).all());
                if off > 2.2 && clear && at.y > 0.4 {
                    // The steepest of it for a rover's length round, so there is room to stand.
                    let steep = (0..8).map(|a| p + Vec2::from_angle(a as f32 * 0.785) * 0.8).chain([p]).map(|q| world.slope_at(q.x, q.y)).fold(0.0, f32::max);
                    all.push((steep + p.distance(middle) * 0.004, p, steep, off));
                }
            }
        }
        all.sort_by(|a, b| a.0.total_cmp(&b.0));
        println!("{middle}:");
        for (_, p, steep, off) in all.iter().take(4) {
            println!("  {:.1}, {:.1}  slope {steep:.2}, road {off:.1} m off, on {:?}, {:.1} m up", p.x, p.y, world.ground(p.x, p.y).surface, world.height(p.x, p.y));
        }
    }
}

fn to_line(p: Vec2, a: Vec2, b: Vec2) -> f32 {
    let t = ((p - a).dot(b - a) / (b - a).length_squared().max(1e-6)).clamp(0.0, 1.0);
    p.distance(a.lerp(b, t))
}
