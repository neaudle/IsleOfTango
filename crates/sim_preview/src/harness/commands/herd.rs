// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Tools for the flock.

use super::{Cmd, Reply, hands_off};
use crate::Play;
use bevy::prelude::*;

pub fn command(play: &mut Play, cmd: &Cmd) -> Option<Reply> {
    matches!(cmd.verb.as_str(), "flock" | "ewe").then(|| beside(play, cmd))
}

/// Set the rover down below the flock looking up at it, or beside the dark ewe.
fn beside(play: &mut Play, cmd: &Cmd) -> Reply {
    let flock = play.game.flock.as_ref().ok_or("no sheep here")?;
    let south = tango_core::island::FOLD_SOUTH;
    let (at, heading) = match flock.sheep.iter().find(|s| s.bold).filter(|_| cmd.verb == "ewe") {
        Some(s) => (s.at() + south * cmd.number(1).unwrap_or(3.0), tango_core::people::heading_to(south)),
        None => (flock.centre().xz() + south * cmd.number(1).unwrap_or(30.0), tango_core::people::heading_to(-south)),
    };
    hands_off(play);
    play.game.place_rover(at, heading);
    Ok(("Rover set down by the sheep.".into(), 1.0))
}
