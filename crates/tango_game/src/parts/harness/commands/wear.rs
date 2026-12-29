// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Tools for what the rover's body shows.

use super::{Cmd, Reply};
use crate::Play;

pub fn command(play: &mut Play, cmd: &Cmd) -> Option<Reply> {
    match cmd.verb.as_str() {
        "keepsakes" => {
            // Everything anybody could have given it.
            for what in tango_core::wear::KEEPSAKES {
                if !play.game.wear.has(what) {
                    play.game.wear.gifts.push(tango_core::wear::Gift { what, t: play.game.clock });
                }
            }
            Some(Ok(("The rover wears every keepsake.".into(), 0.2)))
        }
        "mud" => Some(mud(play, cmd)),
        // `kit bare` is how a new game starts; `kit full` puts everything back on;
        // `kit blower`, `kit axle` and `kit pack` add the found fittings.
        "kit" => Some(match cmd.rest.as_str() {
            "bare" => {
                play.game.strip_kit();
                Ok(("The rover's fittings lie in the depot yard.".into(), 0.5))
            }
            "full" => {
                for fitting in tango_core::kit::FITTINGS {
                    play.game.fit(fitting);
                }
                Ok(("Everything is on the rover.".into(), 0.2))
            }
            // The drive blower from the Halfway Hut, as if it had been fetched and fitted.
            "blower" => {
                play.game.fit(tango_core::kit::Fitting::Blower);
                Ok(("The drive blower is on the back of the lid.".into(), 0.2))
            }
            // The trailing axle from below the Goat Track, the same way.
            "axle" => {
                play.game.fit(tango_core::kit::Fitting::Axle);
                Ok(("The trailing axle is on: six wheels.".into(), 0.6))
            }
            // The second battery from the jetty.
            "pack" => {
                play.game.fit(tango_core::kit::Fitting::Pack);
                Ok(("The second pack is on the lid.".into(), 0.3))
            }
            _ => Err("kit bare, kit full, kit blower, kit axle or kit pack".into()),
        }),
        _ => None,
    }
}

/// This much road dirt on the rover, 0 clean to 1 caked.
fn mud(play: &mut Play, cmd: &Cmd) -> Reply {
    let mud = cmd.number(1).ok_or("mud needs an amount from 0 to 1")?.clamp(0.0, 1.0);
    play.game.wear.mud = mud;
    Ok((format!("Mud set to {mud:.2}."), 0.2))
}
