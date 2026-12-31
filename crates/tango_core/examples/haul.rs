// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! How far up a bank the wheels get by themselves, and how far with Chompy
//! hauling, m in eight seconds flat out from a standstill.

use std::sync::Arc;
use tango_core::game::Game;
use tango_core::glam::{Vec2, Vec3};
use tango_core::rover::Controls;
use tango_core::world::{Surface, World};

fn climbs(surface: Surface, grade: f32, hauls: bool) -> f32 {
    let mut game = Game::in_world(Arc::new(World::bench(surface, 0.0, -grade)), Vec2::splat(1000.0), 0.0);
    let from = game.rover.pos.z;
    for _ in 0..8 * 60 {
        if hauls {
            game.haul(Vec3::NEG_Z, true);
        }
        game.tick(&Controls { throttle: 1.0, ..Default::default() }, 1.0 / 60.0);
    }
    if game.rover.tipped() { f32::NAN } else { from - game.rover.pos.z }
}

fn main() {
    let grades = [0.2, 0.3, 0.4, 0.5, 0.6, 0.7, 0.8, 0.9, 1.0];
    println!("grade           {}", grades.map(|g| format!("{g:>6.1}")).concat());
    for surface in [Surface::Grass, Surface::Dirt, Surface::Gravel, Surface::Rock, Surface::Mud, Surface::Sand, Surface::Snow] {
        for hauls in [false, true] {
            let row = grades.map(|g| format!("{:>6.1}", climbs(surface, g, hauls).max(-99.0))).concat();
            println!("{:<9}{:<7}{row}", format!("{surface:?}"), if hauls { "hauled" } else { "alone" });
        }
    }
}
