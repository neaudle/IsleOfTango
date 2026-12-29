// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The line winch: `winch` fits it as if fetched from the hut, `winch front`,
//! `winch rear` and `winch lid` put it on that bumper or the lid, `winch
//! throw` throws the hook out of the side it faces (`winch throw 215` towards that
//! compass bearing, as far round as the thrower swings), `winch in`, `winch out` and `winch
//! hold` move the drum's lever.

use super::{Cmd, Reply};
use crate::Play;
use tango_core::kit::{End, Fitting, Mount};
use tango_core::winch::Lever;

pub fn command(play: &mut Play, cmd: &Cmd) -> Option<Reply> {
    if cmd.verb != "winch" {
        return None;
    }
    let lever = |play: &mut Play, to: Lever| {
        if play.game.winch.stowed() {
            return Err("The hook is on the drum.".to_string());
        }
        if play.game.winch.lever != to {
            play.game.winch_lever(if to == Lever::Hold { play.game.winch.lever } else { to });
        }
        Ok((format!("The winch lever stands at {to:?}."), 3.0))
    };
    if cmd.word(1) == Some("throw") && let Some(bearing) = cmd.number(2) {
        let (east, north) = bearing.to_radians().sin_cos();
        return Some(if play.game.cast_winch(Some(bevy::math::Vec2::new(east, -north))) {
            Ok((format!("Threw the hook towards {bearing:.0} degrees."), 2.5))
        } else {
            Err("No winch fitted, or its hook is already out.".into())
        });
    }
    Some(match cmd.rest.as_str() {
        "" => {
            play.game.fit(Fitting::Winch);
            if play.game.kit.has(Fitting::Winch) { Ok((format!("The line winch is on: {}.", play.game.kit.layout.winch.name()), 0.3)) } else { Err("The island has no winch.".into()) }
        }
        "front" | "rear" | "lid" => {
            play.game.fit(Fitting::Winch);
            play.game.winch.stow();
            let to = match cmd.rest.as_str() {
                "front" => Mount::bumper(End::Nose),
                "rear" => Mount::bumper(End::Tail),
                _ => Fitting::Winch.at_end(End::Nose, &play.game.rover.spec),
            };
            play.game.kit.layout.winch = to;
            Ok((format!("The line winch is on: {}.", to.name()), 0.3))
        }
        "throw" => {
            if play.game.cast_winch(None) {
                Ok(("Threw the hook.".into(), 2.5))
            } else {
                Err("No winch fitted, or its hook is already out.".into())
            }
        }
        "in" => lever(play, Lever::In),
        "out" => lever(play, Lever::Out),
        "hold" => lever(play, Lever::Hold),
        _ => Err("winch, winch front, winch rear, winch lid, winch throw, winch in, winch out or winch hold".into()),
    })
}
