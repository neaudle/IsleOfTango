// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! How every road goes up and down, a line for each: how long it is, its
//! height every so many metres, and the steepest of it.
//! `cargo run -p tango_core --example relief -- 100`.

use tango_core::glam::Vec3Swizzles;
use tango_core::world::World;

fn main() {
    let world = World::new(42);
    let every: f32 = std::env::args().nth(1).map_or(100.0, |v| v.parse().expect("a number of metres"));
    for road in &world.roads {
        let (mut gone, mut next, mut worst, mut line) = (0.0, 0.0, (0.0f32, road.pts[0]), String::new());
        for w in road.pts.windows(2) {
            if gone >= next {
                line += &format!(" {:.0}", w[0].y);
                next += every;
            }
            let long = w[0].xz().distance(w[1].xz());
            let grade = (w[1].y - w[0].y) / long;
            if grade.abs() > worst.0.abs() {
                worst = (grade, w[0]);
            }
            gone += long;
        }
        println!("{:<16} {gone:>5.0} m, steepest {:>3.0}% at {:.0},{:.0}:{line}", road.name, worst.0 * 100.0, worst.1.x, worst.1.z);
    }
}
