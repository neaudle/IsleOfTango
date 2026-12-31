// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The lie of the land in numbers, for planning a road: how high the ground is
//! on a grid, before fine detail. The bed of the sea is below 0.
//!
//! cargo run --release -p tango_core --example lie X0 Z0 X1 Z1 STEP [island seed]

use tango_core::world::World;

fn main() {
    let n: Vec<f32> = std::env::args().skip(1).map(|a| a.parse().expect("X0 Z0 X1 Z1 STEP")).collect();
    let [x0, z0, x1, z1, step, ref seed @ ..] = n[..] else { panic!("X0 Z0 X1 Z1 STEP") };
    let world = World::new(seed.first().map_or(42, |s| *s as u32));
    let along = |a: f32, b: f32| (0..=((b - a) / step) as usize).map(move |k| a + k as f32 * step);
    print!("z\\x ");
    along(x0, x1).for_each(|x| print!("{x:>5.0}"));
    println!();
    for z in along(z0, z1) {
        print!("{z:>4.0}");
        along(x0, x1).for_each(|x| print!("{:>5.0}", world.landform(x, z)));
        println!();
    }
}
