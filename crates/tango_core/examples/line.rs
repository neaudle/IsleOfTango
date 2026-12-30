// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What Chompy's line does to the rover, a tenth of a second at a time.
//!
//! `cargo run -p tango_core --example line -- [SURFACE] EAST NORTH UP [THROTTLE]` sends it
//! at a post that far off, or at the ground when UP is below nothing.

use std::sync::Arc;
use tango_core::game::Game;
use tango_core::glam::{Vec2, Vec3};
use tango_core::rover::Controls;
use tango_core::world::{Look, Obstacle, Surface, World};

fn main() {
    let words: Vec<String> = std::env::args().skip(1).collect();
    let n: Vec<f32> = words.iter().filter_map(|w| w.parse().ok()).collect();
    let surface = match words.first().map(String::as_str) {
        Some("grass") => Surface::Grass,
        Some("snow") => Surface::Snow,
        Some("mud") => Surface::Mud,
        _ => Surface::Asphalt,
    };
    let [east, north, up, ..] = n[..] else { panic!("[SURFACE] EAST NORTH UP [THROTTLE]") };
    let throttle = n.get(3).copied().unwrap_or(0.0);
    let mut world = World::bench(surface, 0.0, 0.0);
    let at = Vec3::new(1000.0 + east, 50.0 + up, 1000.0 - north);
    if up > 0.0 {
        world.add_obstacle(Obstacle { look: Look::Post, centre: at.with_y(50.0 + up * 0.5), half: Vec3::new(0.06, up * 0.5 + 0.1, 0.06), yaw: 0.0, tint: 0 });
    }
    let mut game = Game::in_world(Arc::new(world), Vec2::splat(1000.0), 0.0);
    let hands = Controls { throttle, ..Default::default() };
    for _ in 0..60 {
        game.tick(&Controls::default(), 1.0 / 60.0);
    }
    game.cast(at);
    println!("   s   east  north     up    m/s  heading  level  wheels  pull N  corners");
    for k in 0..60 {
        for _ in 0..6 {
            game.tick(&hands, 1.0 / 60.0);
        }
        let r = &game.rover;
        let (pull, bends) = game.arm.line.as_ref().map_or((0.0, 0), |l| (l.pull, l.bends.len()));
        println!(
            "{:4.1} {:6.2} {:6.2} {:6.2} {:6.2} {:8.0} {:6.2} {:7} {:7.0} {:8}",
            k as f32 * 0.1 + 0.1, r.pos.x - 1000.0, 1000.0 - r.pos.z, r.pos.y - 50.0, r.vel.length(), r.heading().to_degrees(), r.up().y, r.grounded_wheels(), pull, bends
        );
    }
}
