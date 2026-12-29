// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What ten seconds flat out draws and how far the voltage falls, on
//! different ground, charges and kit. Run it after changing `power.rs`, the
//! motors or anything that weighs.

use std::sync::Arc;
use tango_core::cargo::{Item, ItemKind};
use tango_core::game::Game;
use tango_core::glam::{Vec2, Vec3};
use tango_core::kit::Fitting;
use tango_core::rover::{Controls, DriveMode};
use tango_core::world::{Surface, World};

const KITS: [(&str, &[(ItemKind, &str, Fitting)]); 4] = [
    ("stock", &[]),
    ("pack", &[(ItemKind::SparePack, "kit-pack", Fitting::Pack)]),
    ("axle", &[(ItemKind::Axle, "kit-axle", Fitting::Axle)]),
    ("axle, pack", &[(ItemKind::Axle, "kit-axle", Fitting::Axle), (ItemKind::SparePack, "kit-pack", Fitting::Pack)]),
];

fn main() {
    let go = Controls { throttle: 1.0, ..Default::default() };
    println!("{:<22}{:<12}{:>7}{:>8}{:>7}{:>7}{:>8}", "", "", "charge", "W", "V", "fed", "km/h");
    for (surface, grade, mode) in [
        (Surface::Asphalt, 0.0, DriveMode::Normal),
        (Surface::Grass, 0.25, DriveMode::Normal),
        (Surface::Gravel, 0.12, DriveMode::Boost),
        (Surface::Grass, 0.25, DriveMode::Boost),
    ] {
        for (name, parts) in KITS {
            for charge in [1.0, 0.5, 0.2, 0.08] {
                let mut game = Game::in_world(Arc::new(World::bench(surface, 0.0, -grade)), Vec2::new(1000.0, 1000.0), 0.0);
                for &(kind, tag, fitting) in parts {
                    game.items.push(Item::at(kind, game.rover.pos + Vec3::X * 3.0, game.rover.rot).tagged(tag));
                    game.fit(fitting);
                }
                game.rover.drive.mode = mode;
                game.rover.battery_wh = charge * game.rover.spec.battery_wh;
                for _ in 0..600 {
                    game.tick(&go, 1.0 / 60.0);
                }
                let r = &game.rover;
                let on = format!("{} {grade:.2} {mode:?}", surface.name());
                println!("{on:<22}{name:<12}{:>6.0}%{:>8.0}{:>7.1}{:>7.2}{:>8.1}", charge * 100.0, r.power_w, r.volts, r.rail, r.speed() * 3.6);
            }
        }
    }
}
