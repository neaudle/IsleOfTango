// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Tools for the depot's cooler.

use super::{Cmd, Reply};
use crate::Play;
use bevy::prelude::*;

pub fn command(play: &mut Play, cmd: &Cmd) -> Option<Reply> {
    (cmd.verb == "auklet").then(|| auklet(play, cmd))
}

/// Set the rover down beside it, in front of it or behind it, or roll it
/// onto its side.
fn auklet(play: &mut Play, cmd: &Cmd) -> Reply {
    let bot = play.game.bot.as_mut().ok_or("no such machine here")?;
    let (f, at) = (bot.rover.forward(), bot.at());
    let (ahead, right) = (Vec2::new(f.x, f.z).normalize_or_zero(), Vec2::new(-f.z, f.x).normalize_or_zero());
    let heading = bot.rover.heading();
    play.driver = None;
    match cmd.word(1) {
        Some("tip") => {
            bot.rover.rot = Quat::from_rotation_z(1.5) * bot.rover.rot;
            bot.rover.pos.y += 0.1;
            Ok(("The depot's cooler is on its side.".into(), 1.0))
        }
        Some("relay") => {
            // Set down on the Saddle Road a little short of the mast,
            // still on its way up, with whatever rides on its rack.
            let world = play.game.world.clone();
            let route = world.route(tango_core::bot::BAY, tango_core::bot::MAST_STOP);
            let (short, mut left, mut i) = (cmd.number(2).unwrap_or(30.0), 0.0, route.len() - 1);
            while i > 1 && left < short {
                left += route[i].distance(route[i - 1]);
                i -= 1;
            }
            let was = (bot.rover.pos, bot.rover.rot);
            let riding: Vec<usize> = (0..play.game.items.len()).filter(|&k| bot.carries(&play.game.items[k])).collect();
            bot.rover = tango_core::rover::Rover::parked(bot.rover.spec.clone(), &world, route[i], tango_core::people::heading_to(route[i + 1] - route[i]));
            bot.set_out(&world, tango_core::bot::Leg::Up);
            let now = (bot.rover.pos, bot.rover.rot);
            for k in riding {
                let it = &mut play.game.items[k];
                it.pos = now.0 + now.1 * (was.1.inverse() * (it.pos - was.0)) + Vec3::Y * 0.01;
                it.rot = now.1 * was.1.inverse() * it.rot;
                it.vel = Vec3::ZERO;
                it.ang = Vec3::ZERO;
            }
            Ok((format!("The depot's cooler is {left:.0} m short of the relay, on its way up."), 1.0))
        }
        Some("ahead") => {
            // Nose to nose, a few metres up the road from it.
            play.game.place_rover(at + ahead * cmd.number(2).unwrap_or(4.0), heading + std::f32::consts::PI);
            Ok(("Rover set down in front of the depot's cooler, facing it.".into(), 1.0))
        }
        Some("behind") => {
            play.game.place_rover(at - ahead * cmd.number(2).unwrap_or(4.0), heading);
            Ok(("Rover set down behind the depot's cooler.".into(), 1.0))
        }
        _ => {
            play.game.place_rover(at + right * 1.6 - ahead * 0.3, heading);
            Ok(("Rover set down beside the depot's cooler.".into(), 1.0))
        }
    }
}
