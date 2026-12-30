// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The tide table: `tides [DAYS]` prints when the road to the holm lies
//! bare. `tides line X Z X Z` prints the ground from one spot to another,
//! and `tides chart X Z X Z [STEP]` the heights over a stretch of shore.

use tango_core::glam::Vec2;
use tango_core::tide;
use tango_core::world::{STRAND_CROWN, World};

fn stamp(t: f64) -> String {
    let minute = (t.rem_euclid(tango_core::game::DAY) / 60.0) as u32;
    format!("DAY {} {:02}:{:02}", (t / tango_core::game::DAY) as u32, minute / 60, minute % 60)
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let n: Vec<f32> = args.iter().skip(1).filter_map(|a| a.parse().ok()).collect();
    if args.first().is_some_and(|a| a == "line") {
        let [x0, z0, x1, z1] = n[..] else { return eprintln!("tides line X Z X Z") };
        let (a, b) = (Vec2::new(x0, z0), Vec2::new(x1, z1));
        let world = World::new(42);
        for k in 0..=40 {
            let p = a.lerp(b, k as f32 / 40.0);
            let g = world.land(p.x, p.y);
            println!("{:7.1} {:7.1}  {:6.2}  {:?}", p.x, p.y, g.height, g.surface);
        }
        return;
    }
    if args.first().is_some_and(|a| a == "chart") {
        let &[x0, z0, x1, z1, ref step @ ..] = &n[..] else { return eprintln!("tides chart X Z X Z [STEP]") };
        let step = step.first().copied().unwrap_or(8.0).max(1.0);
        let world = World::new(42);
        let columns = ((x1 - x0) / step) as usize;
        print!("       ");
        (0..=columns).for_each(|k| print!("{:6.0}", x0 + k as f32 * step));
        println!();
        for row in 0..=((z1 - z0) / step) as usize {
            let z = z0 + row as f32 * step;
            print!("{z:6.0} ");
            for k in 0..=columns {
                let g = world.land(x0 + k as f32 * step, z);
                print!("{:5.1}{}", g.height, if g.surface != g.beside { '=' } else { ' ' });
            }
            println!();
        }
        return;
    }
    let days: u32 = args.first().and_then(|a| a.parse().ok()).unwrap_or(4);
    let mut clock = 3.0 * tango_core::game::DAY;
    while clock < (3 + days) as f64 * tango_core::game::DAY {
        let (from, to) = tide::bare(clock, STRAND_CROWN);
        println!("bare {} to {}", stamp(from), stamp(to));
        clock = to + 60.0;
    }
}
