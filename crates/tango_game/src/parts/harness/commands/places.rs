// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A resident's name or a place's sets the rover down there, and `pub` at a
//! window of the Slack Tide. Asked last.

use super::{Cmd, Reply};
use crate::Play;
use bevy::prelude::*;

pub fn command(play: &mut Play, cmd: &Cmd) -> Option<Reply> {
    let text = cmd.text.trim();
    if let Some(p) = play.game.people.iter().find(|p| p.name.eq_ignore_ascii_case(text)) {
        if !p.outdoors() {
            let Some(room) = p.room.as_ref().filter(|r| !r.upstairs) else {
                return Some(Err(format!("{} is indoors.", p.name)));
            };
            // Out in front of the nearer window to them, nose to it.
            let ob = &play.game.world.obstacles[room.house];
            let at = tango_core::people::rooms::outside(ob, p.pos, 3.0);
            let heading = tango_core::people::heading_to(tango_core::people::rooms::outside(ob, p.pos, 0.0) - at);
            let name = p.name;
            play.driver = None;
            play.game.place_rover(at, heading);
            return Some(Ok((format!("Rover set down outside {name}'s window."), 1.0)));
        }
        // Three metres off, to the side they are not facing, nose towards them.
        let off = Vec2::new(-p.forward().z, p.forward().x) * 2.2 - Vec2::new(p.forward().x, p.forward().z) * 2.0;
        let (at, name) = (p.at() + off, p.name);
        play.driver = None;
        play.game.place_rover(at, tango_core::people::heading_to(-off));
        return Some(Ok((format!("Rover set down near {name}."), 1.0)));
    }
    if text.eq_ignore_ascii_case("pub") {
        use tango_core::people::{heading_to, rooms, taproom};
        let Some(k) = taproom::find(&play.game.world) else { return Some(Err("there is no pub here".into())) };
        let ob = play.game.world.obstacles[k];
        let by = rooms::out(&ob, Vec2::X, 0.0);
        let at = rooms::outside(&ob, by, 3.2);
        play.driver = None;
        play.game.place_rover(at, heading_to(rooms::outside(&ob, by, 0.0) - at));
        return Some(Ok(("Rover set down at the pub window.".into(), 1.0)));
    }
    let i = play.game.world.place_named(cmd.text)?;
    let pos = play.game.world.places[i].pos;
    let heading = play.game.rover.heading();
    play.driver = None;
    play.game.place_rover(pos, heading);
    Some(Ok((format!("Rover set down at {}.", play.game.world.places[i].name), 1.0)))
}
