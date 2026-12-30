// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The rover's own controls.

use super::{Cmd, Reply, hands_off};
use crate::Play;

pub fn command(play: &mut Play, cmd: &Cmd) -> Option<Reply> {
    Some(match cmd.verb.as_str() {
        "stop" => {
            hands_off(play);
            Ok(("Controls released.".into(), 0.3))
        }
        "throttle" => throttle(play, cmd),
        "steer" => steer(play, cmd),
        "brake" => {
            play.held.handbrake = true;
            play.held.throttle = 0.0;
            Ok(("Handbrake on.".into(), 0.2))
        }
        "recover" => {
            play.game.recover();
            Ok(("Called for recovery.".into(), 1.0))
        }
        "lights" => {
            play.game.toggle_lights();
            Ok(("Lamp switch pressed.".into(), 0.2))
        }
        _ => return None,
    })
}

fn throttle(play: &mut Play, cmd: &Cmd) -> Reply {
    play.held.throttle = cmd.number(1).ok_or("throttle needs a number from -1 to 1")?.clamp(-1.0, 1.0);
    play.held.handbrake = false;
    Ok((format!("Throttle held at {}.", play.held.throttle), 0.2))
}

fn steer(play: &mut Play, cmd: &Cmd) -> Reply {
    play.held.steer = cmd.number(1).ok_or("steer needs a number from -1 (left) to 1 (right)")?.clamp(-1.0, 1.0);
    Ok((format!("Steering held at {}.", play.held.steer), 0.2))
}
