// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What the whole simulation costs to run: `cargo run -p tango_core
//! --example cost`. First what it takes to ask about the ground, which is
//! most of it, then a minute of play here and there on one core. At 60
//! frames a second a minute is 3600 frames.

use std::sync::Arc;
use std::time::Instant;
use tango_core::game::{DAY, Driver, Game};
use tango_core::glam::Vec2;
use tango_core::island;
use tango_core::rover::Controls;
use tango_core::world::World;

fn ms(since: Instant) -> f64 {
    since.elapsed().as_secs_f64() * 1000.0
}

fn main() {
    let start = Instant::now();
    let world = Arc::new(World::new(42));
    println!("making the island: {:.0} ms", ms(start));
    let start = Instant::now();
    drop(Game::in_world(world.clone(), island::START, island::START_HEADING));
    println!("a new game on it: {:.0} ms", ms(start));

    let saddle = world.places[world.place_named("Windy Saddle").unwrap()].pos;
    let holm = island::LIGHT + Vec2::new(12.0, 0.0);
    for (name, at) in [("depot", island::START), ("saddle", saddle), ("moor", Vec2::new(2300.0, 2500.0)), ("Tern Holm", holm)] {
        let time = |f: &dyn Fn(f32, f32) -> f32| {
            let start = Instant::now();
            let sum: f32 = (0..20_000).map(|i| f(at.x + (i % 100) as f32 * 0.01, at.y + (i / 100) as f32 * 0.01)).sum();
            std::hint::black_box(sum);
            ms(start) * 1e6 / 20_000.0
        };
        let (height, ground) = (time(&|x, z| world.height(x, z)), time(&|x, z| world.ground(x, z).height));
        let (footing, normal) = (time(&|x, z| world.footing(x, z).0), time(&|x, z| world.normal(x, z).y));
        println!("ground at the {name}: height {height:.0} ns, ground {ground:.0} ns, footing {footing:.0} ns, normal {normal:.0} ns");
    }

    for (name, at, hour, to) in [
        ("parked at the depot", island::START, 12.0, None),
        ("driving up to the saddle", island::START, 12.0, Some(saddle)),
        ("parked in the hills", saddle, 12.0, None),
        ("parked on Tern Holm", holm, 6.5, None),
        ("parked at the depot at night", island::START, 2.0, None),
    ] {
        let mut game = Game::in_world(world.clone(), at, island::START_HEADING);
        game.clock = 4.0 * DAY + hour * 3600.0;
        let mut driver = to.map(|to| Driver::to(&game.world, &game.rover, to, 5.0));
        // Everybody sets off at once in the first moments, and things settle.
        for _ in 0..180 {
            game.tick(&Controls::default(), 1.0 / 60.0);
        }
        let (mut total, mut worst) = (0.0f64, 0.0f64);
        for _ in 0..3600 {
            let input = driver.as_mut().map_or(Controls::default(), |d| d.controls(&game.rover));
            let start = Instant::now();
            game.tick(&input, 1.0 / 60.0);
            let took = ms(start);
            total += took;
            worst = worst.max(took);
        }
        println!("{name}: {:.2} ms a frame, the worst {worst:.1}", total / 3600.0);
    }
}
