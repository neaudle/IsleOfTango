// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Which roads a rover can drive end to end by itself, both ways, as it comes
//! and with some of the parts there are for it (`BUILDS`).
//!
//! cargo run --release --offline -p tango_core --example roads -- [road] [from m] [length m]
//!
//! With a length it prints the profile of that stretch as well.

use std::sync::Arc;
use tango_core::game::{Driver, Game};
use tango_core::glam::{Vec2, Vec3Swizzles};
use tango_core::kit;
use tango_core::weather::Sky;
use tango_core::world::World;

const BUILDS: &[&[&str]] = &[&[], &["front-shafts"], &["balloon-tyres"], &["front-shafts", "balloon-tyres"]];

fn main() {
    let world = Arc::new(World::new(42));
    let arg: Vec<String> = std::env::args().skip(1).collect();
    let only = arg.first().cloned().unwrap_or_default();
    let from: f32 = arg.get(1).map_or(0.0, |a| a.parse().expect("metres from the start"));
    let span: f32 = arg.get(2).map_or(1.0e5, |a| a.parse().expect("metres to drive"));
    std::thread::scope(|scope| {
        let mut runs = Vec::new();
        for road in world.roads.iter().filter(|r| r.pts.len() >= 20 && r.name.contains(&only)) {
            let mut far = 0.0;
            let mut cut: Vec<Vec2> = Vec::new();
            for (i, p) in road.pts.iter().enumerate() {
                if i > 0 {
                    far += p.xz().distance(road.pts[i - 1].xz());
                }
                if far >= from && far < from + span {
                    cut.push(p.xz());
                }
            }
            if cut.len() < 4 {
                eprintln!("{}: too little road in this stretch to start a drive", road.name);
                continue;
            }
            if arg.len() > 2 {
                for w in cut.windows(2) {
                    let (a, b) = (world.height(w[0].x, w[0].y), world.height(w[1].x, w[1].y));
                    println!("{:.0},{:.0}  {a:.2} m  grade {:.2}", w[0].x, w[0].y, (b - a) / w[0].distance(w[1]));
                }
            }
            for back in [false, true] {
                for &build in BUILDS {
                    let world = world.clone();
                    let mut path = cut.clone();
                    if back {
                        path.reverse();
                    }
                    runs.push(scope.spawn(move || drive(world, road.name, path, back, build)));
                }
            }
        }
        for run in runs {
            println!("{}", run.join().unwrap());
        }
    });
}

fn drive(world: Arc<World>, name: &str, path: Vec<Vec2>, back: bool, build: &[&str]) -> String {
    let d = path[3] - path[0];
    let mut game = Game::in_world(world, path[1], d.x.atan2(-d.y));
    game.force_sky(Some(Sky::FAIR));
    game.truck = None;
    game.rig(&build.iter().map(|k| kit::part(k).unwrap()).collect::<Vec<_>>());
    let long: f32 = path.windows(2).map(|p| p[0].distance(p[1])).sum();
    // It starts on the second point: the first is behind it.
    let mut driver = Driver::along(path[2..].to_vec(), 3.0);
    let (mut t, mut still, mut spun) = (0.0, 0.0, 0.0);
    let dt = 1.0 / 60.0;
    while !driver.arrived() && t < 1100.0 && still < 6.0 {
        let input = driver.controls(&game.rover);
        game.tick(&input, dt);
        t += dt;
        still = if game.rover.vel.length() < 0.15 { still + dt } else { 0.0 };
        if game.rover.wheels.iter().any(|w| w.slip > 0.5) {
            spun += dt;
        }
    }
    let here = game.rover.pos;
    let beside: Vec<_> = game.items.iter().filter(|i| i.pos.distance(here) < 2.0).map(|i| i.tag.to_string()).collect();
    format!(
        "{name:<14} {} {:<26} {} {:>4.0} of {long:.0} m in {t:.0} s, spinning {spun:.0} s, at {:.0}, pitch {:.2}, on {:?} {}",
        if back { "back" } else { "out " },
        build.join(" "),
        if driver.arrived() { "ok   " } else { "STUCK" },
        game.rover.odometer,
        here.xz(),
        game.rover.forward().y,
        game.rover.wheels[0].surface,
        beside.join(" "),
    )
}
