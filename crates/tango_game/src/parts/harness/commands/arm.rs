// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The arm, the claw and what they pick up.

use super::{Cmd, Reply};
use crate::Play;

pub fn command(play: &mut Play, cmd: &Cmd) -> Option<Reply> {
    Some(match cmd.verb.as_str() {
        "crane" => {
            play.toggle_arm();
            Ok((format!("The crane is {}.", if play.mouse_arm { "in hand" } else { "let go of" }), 0.1))
        }
        // By hand, or Chompy would have it back.
        "arm" | "wrist" | "boom" if !play.mouse_arm => {
            play.mouse_arm = true;
            return command(play, cmd);
        }
        "arm" => aim(play, cmd),
        "wrist" => wrist(play, cmd),
        "boom" => boom(play, cmd),
        "grip" => {
            let took = play.claw(true).map(|i| play.game.items[i].kind.name());
            let what = match play.game.arm.bite {
                Some(b) if b.hold.is_some() => "the ground",
                Some(_) => "something fixed",
                None => "nothing",
            };
            Ok((format!("Claw closed on {}.", took.unwrap_or(what)), 0.6))
        }
        "release" => {
            let dropped = play.claw(false).map(|i| play.game.items[i].kind.name());
            Ok((format!("Claw opened, letting go of {}.", dropped.unwrap_or("nothing")), 1.0))
        }
        _ => return None,
    })
}

fn aim(play: &mut Play, cmd: &Cmd) -> Reply {
    let (swing, lift) = (cmd.number(1).ok_or("arm needs SWING LIFT in degrees")?, cmd.number(2).ok_or("arm needs SWING LIFT in degrees")?);
    play.game.arm.aim(swing.to_radians(), lift.to_radians());
    Ok((format!("Arm aimed {swing:.0} deg round, {lift:.0} deg up."), 1.5))
}

fn wrist(play: &mut Play, cmd: &Cmd) -> Reply {
    play.held.wrist = cmd.number(1).ok_or("wrist needs a number from -1 (left) to 1 (right)")?.clamp(-1.0, 1.0);
    Ok((format!("Wrist control held at {}.", play.held.wrist), 0.2))
}

fn boom(play: &mut Play, cmd: &Cmd) -> Reply {
    play.held.reach = cmd.number(1).ok_or("boom needs a number from -1 (in) to 1 (out)")?.clamp(-1.0, 1.0);
    Ok((format!("Boom control held at {}.", play.held.reach), 0.2))
}
