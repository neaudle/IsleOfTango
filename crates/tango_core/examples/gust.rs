// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What the rover's umbrella does for it: `gust [WIND]` puts it up and takes it
//! down again parked in that much wind (m/s, 0 unless told), then brakes from 9 m/s
//! under it and lets go of it, and prints how it is held ten times a second.

use tango_core::canopy::{TAG, furled};
use tango_core::chompy::Task;
use tango_core::game::Game;
use tango_core::glam::{Quat, Vec2, Vec3};
use tango_core::rover::Controls;
use tango_core::weather::Sky;

fn go(game: &mut Game, i: usize, seconds: f32, say: bool) {
    for k in 0..(seconds * 60.0) as usize {
        game.tick(&Controls::default(), 1.0 / 60.0);
        if say && k % 6 == 0 {
            let it = &game.items[i];
            let shaft = it.rot * if furled(it) { Vec3::Z } else { Vec3::Y };
            let (up, flip) = game.canopy.cloth();
            println!(
                "{:5.2} s  {:<6} {}  up {up:.2} flip {flip:.2}  shaft {shaft:.2}  at {:.2}  going {:.2}  roof {:.2}  strain {:.2}",
                k as f32 / 60.0,
                format!("{:?}", game.arm.chompy.task).chars().take(6).collect::<String>(),
                if game.arm.held.is_some() { "held" } else { "gone" },
                it.pos - game.rover.pos,
                game.rover.vel.length(),
                game.rover.up().y,
                game.arm.strain,
            );
        }
    }
}

fn main() {
    let wind = std::env::args().nth(1).map_or(0.0, |a| a.parse().expect("wind in m/s"));
    let mut game = Game::new(42);
    game.force_sky(Some(Sky { wind: Vec2::new(wind, 0.0), ..Sky::FAIR }));
    let i = game.items.iter().position(|it| it.tag == TAG).expect("the rover has one");
    go(&mut game, i, 0.5, false);
    let at = game.rover.pos + game.rover.forward() * 0.9;
    let y = game.world.height(at.x, at.z) + 0.06;
    game.items[i].stand(at.with_y(y), Quat::from_rotation_y(0.6));
    go(&mut game, i, 0.3, false);
    game.arm.chompy.start(Task::Fetch(i));
    go(&mut game, i, 3.0, false);
    println!("up");
    game.canopy.open = true;
    go(&mut game, i, 2.0, true);
    println!("down");
    game.canopy.open = false;
    go(&mut game, i, 1.5, true);
    println!("up at 9 m/s");
    let ahead = game.rover.forward() * 9.0;
    (game.rover.vel, game.items[i].vel, game.canopy.open) = (ahead, ahead, true);
    go(&mut game, i, 2.0, true);
    println!("let go of");
    game.claw_open();
    go(&mut game, i, 20.0, true);
}
