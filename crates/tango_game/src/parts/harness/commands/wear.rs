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
        _ => None,
    }
}

/// This much road dirt on the rover, 0 clean to 1 caked.
fn mud(play: &mut Play, cmd: &Cmd) -> Reply {
    let mud = cmd.number(1).ok_or("mud needs an amount from 0 to 1")?.clamp(0.0, 1.0);
    play.game.wear.mud = mud;
    Ok((format!("Mud set to {mud:.2}."), 0.2))
}
