// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The height of the land on a grid, for laying a road by:
//! `cargo run -p tango_core --example grid -- X0 Z0 X1 Z1 STEP`.

use tango_core::world::World;

fn main() {
    let world = World::new(42);
    let a: Vec<f32> = std::env::args().skip(1).map(|v| v.parse().expect("a number of metres")).collect();
    let [x0, z0, x1, z1, step] = a[..] else { panic!("X0 Z0 X1 Z1 STEP") };
    let along = |from: f32, to: f32| (0..=((to - from) / step) as usize).map(move |k| from + k as f32 * step);
    print!("      ");
    along(x0, x1).for_each(|x| print!("{x:5.0}"));
    println!();
    for z in along(z0, z1) {
        print!("{z:5.0} ");
        along(x0, x1).for_each(|x| print!("{:5.0}", world.landform(x, z)));
        println!();
    }
}
