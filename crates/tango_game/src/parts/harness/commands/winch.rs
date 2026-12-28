// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The line winch: `winch` fits it as if fetched from the hut, `winch
//! throw` throws the hook off the nose (`winch throw 215` towards that
//! compass bearing, as far round as the thrower swings), `winch in`, `winch out` and `winch
//! hold` move the drum's lever.

use super::{Cmd, Reply};
use crate::Play;
use tango_core::kit::Fitting;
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
            if play.game.kit.has(Fitting::Winch) { Ok(("The line winch is on the front of the lid.".into(), 0.3)) } else { Err("The island has no winch.".into()) }
        }
        "throw" => {
            if play.game.cast_winch(None) {
                Ok(("Threw the hook off the nose.".into(), 2.5))
            } else {
                Err("No winch fitted, or its hook is already out.".into())
            }
        }
        "in" => lever(play, Lever::In),
        "out" => lever(play, Lever::Out),
        "hold" => lever(play, Lever::Hold),
        _ => Err("winch, winch throw, winch in, winch out or winch hold".into()),
    })
}
