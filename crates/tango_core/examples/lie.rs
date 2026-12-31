// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The lie of the land in numbers, for planning a road: how high the ground is
//! on a grid, before fine detail. The bed of the sea is below 0.
//!
//! cargo run --release -p tango_core --example lie X0 Z0 X1 Z1 STEP [island seed]
//!
//! `lie road NAME` goes along a finished road instead: how far, where, how high
//! it is, how steep in percent, and how much higher the land is 12 m to the left and right.

use tango_core::glam::Vec3Swizzles;
use tango_core::world::World;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let [what, name] = &args[..] {
        assert_eq!(what, "road", "X0 Z0 X1 Z1 STEP, or road NAME");
        return road(name);
    }
    let n: Vec<f32> = args.iter().map(|a| a.parse().expect("X0 Z0 X1 Z1 STEP")).collect();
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

fn road(name: &str) {
    let world = World::new(42);
    let road = world.roads.iter().find(|r| r.name == name).expect("no such road");
    println!("   m      x      z   high   %   left right");
    for (k, w) in road.pts.windows(2).enumerate().step_by(2) {
        let (a, b) = (w[0], w[1]);
        let way = (b.xz() - a.xz()).normalize_or_zero();
        let here = world.height(a.x, a.z);
        let side = |by: f32| {
            let p = a.xz() + way.perp() * by;
            world.height(p.x, p.y) - here
        };
        // The ground, which a ford has cut into, and not only the plan.
        let grade = (world.height(b.x, b.z) - here) * 100.0 / a.xz().distance(b.xz());
        println!("{:>4} {:>6.0} {:>6.0} {here:>6.1} {grade:>3.0} {:>6.1} {:>5.1}", k * 4, a.x, a.z, side(-12.0), side(12.0));
    }
}
