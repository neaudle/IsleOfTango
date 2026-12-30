// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Bridges: `bridge` parks at the end of the road to one, `bridge 2` has two
//! loads of timber come for it, `bridge 2 0.4` has that much of the floor
//! laid as well, and `bridge load 1` puts the first load on the rack.

use super::{Cmd, Reply, hands_off};
use crate::Play;
use bevy::prelude::*;
use tango_core::people::heading_to;
use tango_core::works::LOADS;

pub fn command(play: &mut Play, cmd: &Cmd) -> Option<Reply> {
    (cmd.verb == "bridge").then(|| bridge(play, cmd))
}

fn bridge(play: &mut Play, cmd: &Cmd) -> Reply {
    let work = play.game.works.all.first().ok_or("no bridge is wanted here")?;
    let (site, span) = (work.site(), play.game.world.spans[work.span].clone());
    if cmd.word(1) == Some("load") {
        let k = cmd.number(2).unwrap_or(1.0) as usize;
        let load = site.loads.get(k.wrapping_sub(1)).ok_or("the loads are 1 to 3")?;
        let game = &mut play.game;
        let item = tango_core::island::tagged(&game.items, load.tag).filter(|_| game.works.wants(load.tag).is_some()).ok_or("that load is in the bridge")?;
        let (at, rot, vel) = (tango_core::cargo::on_rack(&game.rover, game.items[item].half), game.rover.rot, game.rover.vel);
        let it = &mut game.items[item];
        (it.pos, it.rot, it.vel, it.ang, it.carried) = (at, rot, vel, Vec3::ZERO, false);
        it.wake();
        return Ok((format!("The timber that was {} is on the rack.", load.lies), 0.5));
    }
    let loads = cmd.number(1).unwrap_or(0.0).clamp(0.0, LOADS as f32) as usize;
    hands_off(play);
    if loads > 0 {
        play.game.hurry_works(0, loads, cmd.number(2).unwrap_or(0.0).clamp(0.0, 1.0) as f64);
    }
    play.game.place_rover(span.at(0.0, -7.0), heading_to(span.way()));
    Ok((format!("At the end of the road to {}: {} of {} boards laid.", site.name, span.laid(), span.boards()), 0.5))
}
