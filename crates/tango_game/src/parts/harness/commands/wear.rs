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
        // So much in the depot's stores book.
        "credit" => Some(cmd.number(1).ok_or("credit needs an amount".into()).map(|n| {
            play.game.stores.credit = n.max(0.0) as u32;
            (format!("{} in the stores book.", play.game.stores.credit), 0.1)
        })),
        // `kit bare` leaves the crane and what it runs on; `kit full` puts everything back on;
        // `kit blower`, `kit axle` and `kit pack` add the found fittings.
        "kit" => Some(match cmd.rest.as_str() {
            "bare" => {
                play.game.strip_kit();
                Ok(("The rover's fittings lie in the depot workshop.".into(), 0.5))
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
            // The belts from Gannet Neck.
            "tracks" => {
                play.game.fit(tango_core::kit::Fitting::Tracks);
                Ok(("The tracks are on.".into(), 0.6))
            }
            // The second battery from the jetty.
            "pack" => {
                play.game.fit(tango_core::kit::Fitting::Pack);
                Ok(("The second pack is on the lid.".into(), 0.3))
            }
            // The generator from Ramsfold, paid for.
            "generator" => {
                play.game.own_all();
                play.game.fit(tango_core::kit::Fitting::Generator);
                Ok(("The generator is on the lid.".into(), 0.3))
            }
            // What the depot sells, as if it had been paid for.
            "motors" | "meters" | "rear" | "relays" => {
                use tango_core::kit::Fitting;
                let part = match cmd.rest.as_str() {
                    "motors" => Fitting::Motors,
                    "meters" => Fitting::Meters,
                    "relays" => Fitting::Relays,
                    _ => Fitting::Rear,
                };
                play.game.own_all();
                play.game.fit(part);
                Ok((format!("The {} is on.", part.name()), 0.3))
            }
            // One of the gearboxes or motor controllers, in place of whichever is on.
            what @ ("manual" | "auto" | "field" | "race") => {
                play.game.own_all();
                match play.game.fit_tagged(&format!("kit-{what}")) {
                    true => Ok((format!("The kit-{what} is on."), 0.3)),
                    false => Err("it is not on this island".into()),
                }
            }
            // The locks from Ramsfold.
            "locks" => {
                play.game.fit(tango_core::kit::Fitting::Locks);
                Ok(("The diff locks are on.".into(), 0.3))
            }
            _ => Err("kit bare, kit full, kit blower, kit axle, kit tracks, kit pack, kit generator, kit motors, kit meters, kit relays, kit rear, kit manual, kit auto, kit field, kit race or kit locks".into()),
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
