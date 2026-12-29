// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Regular work: `run fish aboard` sets a load on the rack, `run fish 0.4`
//! says how much they have left, `run fish there` parks where it is wanted,
//! `board`, `board east` and `board stavewick` park in front of a job board.

use super::{Cmd, Reply, hands_off};
use crate::Play;
use bevy::prelude::*;
use tango_core::{island::Town, people::heading_to};

pub fn command(play: &mut Play, cmd: &Cmd) -> Option<Reply> {
    match cmd.verb.as_str() {
        "run" => Some(run(play, cmd)),
        "board" => {
            let town = match cmd.rest.as_str() {
                "east" => Town::Ramsfold,
                name => Town::ALL.into_iter().find(|t| t.name().eq_ignore_ascii_case(name)).unwrap_or(Town::Saltgrass),
            };
            let at = town.board().0;
            let ob = play.game.world.obstacles.iter().find(|o| o.look == tango_core::world::Look::JobBoard && Town::numbered(o.tint) == town)?;
            let out = ob.dir_to_world(Vec3::Z);
            hands_off(play);
            play.game.place_rover(at + Vec2::new(out.x, out.z) * 2.6, heading_to(-Vec2::new(out.x, out.z)));
            Some(Ok(("Parked in front of the job board.".into(), 1.0)))
        }
        _ => None,
    }
}

fn run(play: &mut Play, cmd: &Cmd) -> Reply {
    const HOW: &str = "run needs fish, fuel, feed, flour, oil, planks or wool, then aboard, there or an amount from 0 to 1";
    let name = cmd.word(1).ok_or(HOW)?;
    let k = play.game.runs.all.iter().position(|r| r.route.tag.split('-').next() == Some(name)).ok_or(HOW)?;
    if let Some(left) = cmd.number(2) {
        play.game.runs.all[k].store = left.clamp(0.0, 1.0);
        return Ok((format!("They have {left:.2} of the last load of {name} left."), 0.5));
    }
    let item = play.game.runs.all[k].item;
    match cmd.word(2) {
        Some("aboard") => {
            load(play, item);
            Ok((format!("The {name} is on the rack."), 0.5))
        }
        Some("there") => {
            let aboard = play.game.aboard(item);
            let spot = play.game.runs.all[k].route.into;
            let away = (spot.stand - Vec2::new(spot.at.x, spot.at.z)).normalize_or(Vec2::X);
            hands_off(play);
            play.game.place_rover(spot.stand + away * 2.2, heading_to(-away));
            if aboard {
                load(play, item);
            }
            Ok((format!("Parked where the {name} is wanted."), 0.5))
        }
        _ => Err(HOW.into()),
    }
}

/// Set a thing down on the rover's rack.
fn load(play: &mut Play, item: usize) {
    let r = &play.game.rover;
    let (at, rot, vel) = (tango_core::cargo::on_rack(r, play.game.items[item].half), r.rot, r.vel);
    let it = &mut play.game.items[item];
    (it.pos, it.rot, it.vel, it.ang, it.carried) = (at, rot, vel, Vec3::ZERO, false);
    it.wake();
}
