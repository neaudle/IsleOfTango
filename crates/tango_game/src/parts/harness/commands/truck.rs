// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Tools for the island truck.

use super::{Cmd, Reply, hands_off};
use crate::Play;
use tango_core::people::heading_to;
use tango_core::truck::{NOSE, TAIL};

pub fn command(play: &mut Play, cmd: &Cmd) -> Option<Reply> {
    (cmd.verb == "truck").then(|| beside(play, cmd))
}

/// The rover set down by it: `truck` behind its tail, `truck ahead 40` that
/// far up the road from it at the right-hand side, facing the way it goes.
fn beside(play: &mut Play, cmd: &Cmd) -> Reply {
    let truck = play.game.truck.as_ref().ok_or("no truck here")?;
    let ahead = cmd.word(1) == Some("ahead");
    let (spot, facing) = if ahead {
        truck.up_the_road(cmd.number(2).unwrap_or(40.0) + NOSE, 2.3).ok_or("it is not on the road")?
    } else {
        use tango_core::glam::{Vec3, Vec3Swizzles};
        let at = truck.to_world(Vec3::new(0.0, 0.0, TAIL + 3.0)).xz();
        (at, truck.pos.xz() - at)
    };
    let place = tango_core::truck::line(&play.game);
    hands_off(play);
    play.game.place_rover(spot, heading_to(facing));
    Ok((format!("Rover set down {}. It is {place}.", if ahead { "at the roadside ahead of the truck" } else { "behind the truck" }), 1.0))
}
