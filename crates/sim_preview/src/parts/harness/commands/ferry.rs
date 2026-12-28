// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Tools for the ferry.

use super::{Cmd, Reply, hands_off};
use crate::Play;

pub fn command(play: &mut Play, cmd: &Cmd) -> Option<Reply> {
    (cmd.verb == "ferry").then(|| aboard(play, cmd))
}

/// The rover set down on its deck, or on the slip it is lying at (or bound
/// for), facing the water.
fn aboard(play: &mut Play, cmd: &Cmd) -> Reply {
    let world = play.game.world.clone();
    let deck = world.deck.as_ref().ok_or("no ferry here")?;
    let slip = cmd.word(1) == Some("slip");
    let east = play.game.ferry.berth.unwrap_or(play.game.ferry.eastbound);
    // On a slip the water is towards the other island; on the deck
    // the way off is the way it is going, or the shore it lies at.
    let to_east = if slip { !east } else { east };
    let course = tango_core::people::heading_to(deck.axis() * if to_east { 1.0 } else { -1.0 });
    hands_off(play);
    if slip {
        play.game.place_rover(tango_core::island::on_slip(east, cmd.number(2).unwrap_or(12.0), 0.0), course);
        Ok((format!("Rover set down on the {} slip, facing the water.", if east { "east" } else { "west" }), 1.0))
    } else {
        play.game.place_rover(deck.centre(), course);
        Ok(("Rover set down on the ferry's deck.".into(), 1.0))
    }
}
