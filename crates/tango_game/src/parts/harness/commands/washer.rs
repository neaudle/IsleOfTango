// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The pressure washer: `wash` fits it full, parks in front of the nearest
//! filthy wall and takes the wand out; `wash bunker` does the same at the old
//! bunker; `wash wand` takes the wand out or puts it away where the rover is;
//! `wash water 40` leaves that much in the tank, in percent. The trigger is
//! the player's own: `pad hold a`, and `pad rs X Y` to look.

use super::{Cmd, Reply};
use crate::Play;
use tango_core::grime;
use tango_core::kit::Fitting;
use tango_core::people::heading_to;
use bevy::math::Vec3Swizzles;

pub fn command(play: &mut Play, cmd: &Cmd) -> Option<Reply> {
    (cmd.verb == "wash").then(|| wash(play, cmd))
}

fn wash(play: &mut Play, cmd: &Cmd) -> Reply {
    match cmd.word(1) {
        None | Some("bunker") => {
            play.game.own_all();
            play.game.fit(Fitting::Washer);
            play.mouse_arm = false;
            play.game.washer.water = tango_core::game::washer::TANK;
            if cmd.word(1).is_some() {
                let wall = grime::sign_wall(&play.game.world).ok_or("no bunker on this island")?;
                let (at, _) = grime::stand(&play.game.world, wall).ok_or("nowhere to stop beside it")?;
                let ob = &play.game.world.obstacles[wall.ob];
                let sign = ob.centre + ob.dir_to_world(wall.local(ob, grime::sign().0));
                play.game.place_rover(at, heading_to(sign.xz() - at));
            } else {
                play.game.go_to_dirt().ok_or("no dirty wall to be got at")?;
            }
            play.game.arm.chompy.on = true;
            if !play.game.washer.out {
                play.game.toggle_wand()?;
            }
            Ok(("Chompy has the wand. The claw's button sprays.".into(), 1.0))
        }
        Some("wand") => {
            play.game.toggle_wand()?;
            Ok((format!("The wand is {}.", if play.game.washer.out { "out" } else { "in its clip" }), 0.6))
        }
        Some("water") => {
            let share = cmd.number(2).ok_or("wash water needs a percentage")?.clamp(0.0, 100.0);
            play.game.washer.water = share * 0.01 * tango_core::game::washer::TANK;
            Ok((format!("The washer's tank is at {share:.0}%."), 0.1))
        }
        _ => Err("wash, wash bunker, wash wand or wash water PERCENT".into()),
    }
}
