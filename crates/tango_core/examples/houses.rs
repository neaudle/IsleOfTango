// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Which houses stand where, who lives in each and what is in its yard:
//! `cargo run -p tango_core --example houses`. For finding somebody a home.

use tango_core::game::{Game, TIME_RATE};
use tango_core::glam::{Vec3, Vec3Swizzles};
use tango_core::world::Look;

fn main() {
    let mut game = Game::new(42);
    let world = game.world.clone();
    for o in world.obstacles.iter().filter(|o| matches!(o.look, Look::House | Look::Bench)) {
        let door = o.centre.xz() + o.dir_to_world(Vec3::Z).xz() * (o.half.z + 0.9);
        let who: Vec<&str> = game.people.iter().filter(|p| p.door.distance(door) < 0.6).map(|p| p.name).collect();
        let yard: Vec<String> = world
            .obstacles
            .iter()
            .filter(|k| !matches!(k.look, Look::House | Look::Rock | Look::Willow | Look::Spruce | Look::Alder | Look::Bench | Look::Fence | Look::StreetLamp))
            .filter(|k| k.centre.xz().distance(o.centre.xz()) < 8.0)
            .map(|k| format!("{:?}", k.look))
            .collect();
        println!("{:?} door {:.1},{:.1} {:?} {}", o.look, door.x, door.y, who, yard.join(" "));
    }
    let start = std::time::Instant::now();
    for _ in 0..3600 {
        game.tick(&Default::default(), 1.0 / 60.0);
    }
    println!("{} people: a minute of play takes {:?}; the clock runs at {TIME_RATE}", game.people.len(), start.elapsed());
}
