// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! How far the rover flies off the heap by the jetty: flat out from further
//! and further back, by somebody who can keep it in the middle.

use std::sync::Arc;
use tango_core::game::{Driver, Game};
use tango_core::people::heading_to;
use tango_core::rover::Controls;
use tango_core::world::World;

fn main() {
    let world = Arc::new(World::new(42));
    let heap = world.heaps[0];
    println!("run up   off the top    up    air      long");
    for run in [8.0, 10.0, 15.0, 20.0, 30.0, 40.0, 50.0] {
        let mut game = Game::in_world(world.clone(), heap.top - heap.way * run, heading_to(heap.way));
        let mut driver = Driver::along(vec![heap.top - heap.way * 4.0, heap.top + heap.way * 60.0], 20.0);
        let (mut pace, mut rise) = (0.0, 0.0);
        for _ in 0..240 * 12 {
            let input = Controls { throttle: 1.0, ..driver.controls(&game.rover) };
            game.tick(&input, 1.0 / 240.0);
            let r = &game.rover;
            if (r.pos.x - heap.top.x) * heap.way.x < 0.3 {
                (pace, rise) = (r.vel.length(), r.vel.y);
            }
            if game.leaps.last.is_some() {
                break;
            }
        }
        match game.leaps.last {
            Some(l) => println!("{run:4.0} m  {pace:5.1} m/s  {rise:5.1}  {:4.2} s  {:5.1} m{}", l.air, l.long, if l.flop { "  and over" } else { "" }),
            None => println!("{run:4.0} m  {pace:5.1} m/s  {rise:5.1}  nothing to speak of"),
        }
    }
}
