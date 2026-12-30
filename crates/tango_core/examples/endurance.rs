// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Full discharge on a level test road, including voltage sag and heating.
//! Run with cargo run --example endurance.

use std::sync::Arc;
use tango_core::cargo::{Item, ItemKind};
use tango_core::game::Game;
use tango_core::glam::{Vec2, Vec3};
use tango_core::kit::Fitting;
use tango_core::rover::Controls;
use tango_core::world::{Surface, World};

fn main() {
    std::thread::scope(|scope| {
        for surface in [Surface::Asphalt, Surface::Grass] {
            for spare in [false, true] {
                scope.spawn(move || drive(surface, spare));
            }
        }
    });
}

fn drive(surface: Surface, spare: bool) {
    let go = Controls { throttle: 1.0, ..Default::default() };
    let mut game = Game::in_world(Arc::new(World::bench(surface, 0.0, 0.0)), Vec2::splat(1000.0), 0.0);
    if spare {
        game.items.push(Item::at(ItemKind::SparePack, game.rover.pos + Vec3::X * 3.0, game.rover.rot).tagged("kit-pack"));
        game.fit(Fitting::Pack);
        assert!(game.kit.has(Fitting::Pack));
    }
    let wh = game.rover.spec.battery_wh;
    game.rover.battery_wh = wh;
    let mut ticks = 0;
    let mut metres = 0.0_f64;
    while game.rover.battery_wh > 0.0 {
        let start = game.rover.pos;
        game.tick(&go, 1.0 / 60.0);
        let r = &mut game.rover;
        metres += f64::from((r.pos - start).with_y(0.0).length());
        // Repeat the same stretch without resetting motion or heat.
        if (r.pos.z - 1000.0).abs().max((r.pos.x - 1000.0).abs()) > 500.0 {
            r.pos.x = 1000.0;
            r.pos.z = 1000.0;
        }
        ticks += 1;
        assert!(ticks < 60 * 3600 * 8 && !r.tipped(), "{ticks} {:?} {} Wh", r.pos, r.battery_wh);
    }
    let seconds = ticks as f64 / 60.0;
    println!("{} {wh} Wh: {seconds:.1} s, {metres:.0} m, mean {:.2} km/h", surface.name(), metres * 3.6 / seconds);
}
