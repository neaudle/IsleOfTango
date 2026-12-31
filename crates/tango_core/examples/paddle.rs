// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Over the sound on floats, by way of these points: where it is every ten
//! seconds, and how fast it goes. With none given, from the Nab to the landing.
//!
//! cargo run --release -p tango_core --example paddle [X,Z X,Z ...]

use tango_core::game::{Driver, Game};
use tango_core::glam::Vec2;
use tango_core::island::{sound, tagged};

const FRAME: f32 = 1.0 / 60.0;

fn main() {
    let point = |a: String| {
        let (x, z) = a.split_once(',').expect("X,Z");
        Vec2::new(x.parse().expect("X"), z.parse().expect("Z"))
    };
    let mut way: Vec<Vec2> = std::env::args().skip(1).map(point).collect();
    if way.len() < 2 {
        way = [&sound::FROM[..], &sound::SKERRIES, &[Vec2::new(2952.0, 3552.0), sound::PUT_IN, Vec2::new(2888.0, 3598.0), Vec2::new(2862.0, 3616.0), Vec2::new(2854.0, 3634.0), Vec2::new(2880.0, 3622.0), Vec2::new(2944.0, 3604.0)]].concat();
    }
    let mut game = Game::new(42);
    for tag in ["float-a", "float-b"] {
        let float = tagged(&game.items, tag).unwrap();
        game.fit(float);
    }
    let first = way[1] - way[0];
    game.place_rover(way[0], first.x.atan2(-first.y));
    let mut driver = Driver::along(way, 5.0);
    for tick in 0..60 * 480 {
        if tick % 600 == 0 || driver.arrived() {
            let r = &game.rover;
            println!("{:>4} s  {:>6.0},{:<6.0} {:>5.1} m up  {:.1} m/s  afloat {:.2}  tide {:.2}", tick / 60, r.pos.x, r.pos.z, r.pos.y, r.vel.length(), r.afloat, game.world.tide());
        }
        if driver.arrived() {
            return;
        }
        let input = driver.controls(&game.rover);
        game.tick(&input, FRAME);
    }
    println!("never got there");
}
