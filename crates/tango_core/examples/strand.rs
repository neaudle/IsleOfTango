// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Where the last of the tide would leave something, along a stretch of south
//! shore: just above high water, on ground level enough to lie on.
//!
//! cargo run --release --offline -p tango_core --example strand -- X0 X1 Z0 Z1

use tango_core::glam::{Vec2, Vec3Swizzles};
use tango_core::world::World;

fn main() {
    let world = World::new(42);
    let n: Vec<i32> = std::env::args().skip(1).map(|a| a.parse().expect("X0 X1 Z0 Z1")).collect();
    let [x0, x1, z0, z1] = n[..] else { panic!("X0 X1 Z0 Z1") };
    for x in (x0..=x1).step_by(6) {
        let down = (z0 * 2..z1 * 2).map(|z| Vec2::new(x as f32, z as f32 * 0.5));
        let Some(at) = down.clone().take_while(|p| world.height(p.x, p.y) > 0.0).filter(|p| world.height(p.x, p.y) < 0.6).last() else { continue };
        let road = world.roads.iter().flat_map(|r| r.pts.iter()).map(|p| p.xz().distance(at)).fold(f32::MAX, f32::min);
        println!("{at}  {:.2} m up, slope {:.2}, {:?}, {road:.0} m from a road", world.height(at.x, at.y), world.slope_at(at.x, at.y), world.ground(at.x, at.y).surface);
    }
}
