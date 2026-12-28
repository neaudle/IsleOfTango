// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Sends the stand-in driver from the depot to a named place by road and
//! prints how the trip went, with no window:
//! `cargo run --example journey -- "Windy Saddle" [CRUISE_M_S] [FROM_PLACE]`.

use tango_core::game::{Driver, Game};
use tango_core::glam::Vec2;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let to = args.get(1).cloned().unwrap_or_else(|| "Windy Saddle".into());
    let cruise = args.get(2).and_then(|a| a.parse().ok()).unwrap_or(4.5);
    let mut game = Game::new(42);
    if let Some(from) = args.get(3) {
        let i = game.world.place_named(from).expect("unknown starting place");
        let at = game.world.places[i].pos;
        game.place_rover(at, 0.0);
    }
    // Optional: kilograms of load strapped to the frame, and BOOST.
    if let Some(kg) = args.get(4).and_then(|a| a.parse::<f32>().ok()) {
        game.rover.spec.mass += kg;
    }
    if args.get(5).is_some_and(|a| a.eq_ignore_ascii_case("boost")) {
        game.rover.drive.cycle();
        game.rover.drive.cycle();
    }
    let target = game.world.places[game.world.place_named(&to).expect("unknown place")].pos;
    let mut driver = Driver::to(&game.world, &game.rover, target, cruise);
    println!("route: {} points", driver.path.len());
    let mut t = 0.0f32;
    let mut next = 0.0;
    let mut stuck = 0.0;
    while !driver.arrived() && t < 1800.0 {
        let input = driver.controls(&game.rover);
        game.tick(&input, 1.0 / 60.0);
        t += 1.0 / 60.0;
        stuck = if game.rover.vel.length() < 0.15 { stuck + 1.0 / 60.0 } else { 0.0 };
        if t >= next || stuck > 8.0 {
            next += 20.0;
            let r = &game.rover;
            let here = Vec2::new(r.pos.x, r.pos.z);
            println!(
                "{t:6.0}s  at {:6.0},{:6.0} h {:5.1}  {:4.1} m/s  {:?}  slip {:.1}  up {:.2}  batt {:3.0}%  drive {:3.0} C {:4.0} W  to go {:5.0} m",
                r.pos.x,
                r.pos.z,
                r.pos.y,
                r.speed(),
                r.wheels[0].surface,
                r.wheels.iter().map(|w| w.slip).fold(0.0, f32::max),
                r.up().y,
                r.charge() * 100.0,
                r.drive.temperature(),
                r.power_w,
                here.distance(target),
            );
        }
        if stuck > 8.0 || game.rover.tipped() || game.rover.flooded {
            println!("gave up: stuck {stuck:.0}s tipped {} flooded {}", game.rover.tipped(), game.rover.flooded);
            break;
        }
    }
    println!("arrived: {}  after {t:.0} s, {:.0} m driven, found {:?}", driver.arrived(), game.rover.odometer, game.found.iter().flatten().count());
}
