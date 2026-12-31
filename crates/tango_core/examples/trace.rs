// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What a stretch of ground does to the rover, flat out from one spot
//! towards another: `trace X0 Z0 X1 Z1`. Add `hands-off` to let go of the wheel.

use std::sync::Arc;
use tango_core::game::{Driver, Game};
use tango_core::glam::{Vec2, Vec3Swizzles};
use tango_core::people::heading_to;
use tango_core::rover::Controls;
use tango_core::world::World;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let n: Vec<f32> = args.iter().filter_map(|a| a.parse().ok()).collect();
    let [x0, z0, x1, z1] = n[..] else { panic!("X0 Z0 X1 Z1 [hands-off]") };
    let (from, to) = (Vec2::new(x0, z0), Vec2::new(x1, z1));
    let way = (to - from).normalize();
    let mut game = Game::in_world(Arc::new(World::new(42)), from, heading_to(way));
    let mut driver = Driver::along(vec![to, to + way * 40.0], 20.0);
    let steers = !args.iter().any(|a| a == "hands-off");
    println!(" along  aside      y    m/s  climb   nose  wheels");
    for k in 0..240 * 20 {
        let steer = if steers { driver.controls(&game.rover).steer } else { 0.0 };
        game.tick(&Controls { throttle: 1.0, steer, ..Default::default() }, 1.0 / 240.0);
        let r = &game.rover;
        let gone = r.pos.xz() - from;
        if k % 12 == 0 {
            println!("{:6.1} {:6.2} {:6.2} {:6.1} {:6.2} {:6.2}  {}", gone.dot(way), gone.dot(way.perp()), r.pos.y, r.vel.length(), r.vel.y, r.forward().y, r.grounded_wheels());
        }
        if gone.dot(way) > from.distance(to) {
            break;
        }
    }
}
