// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Tools for reaching the moment somebody has a place to show the rover.

use super::{Cmd, Reply, hands_off};
use crate::Play;
use bevy::prelude::*;
use tango_core::game::Driver;
use tango_core::people::Stage;

pub fn command(play: &mut Play, cmd: &Cmd) -> Option<Reply> {
    Some(match cmd.verb.as_str() {
        "favour" => favour(play, cmd),
        "follow" => follow(play),
        "otters" => otters(play, cmd),
        _ => return None,
    })
}

/// What they were waiting for has reached them, and the rover stands beside
/// them. The rest is up to them.
fn favour(play: &mut Play, cmd: &Cmd) -> Reply {
    let who = play.game.people.iter().position(|p| p.name.eq_ignore_ascii_case(&cmd.rest)).ok_or("favour NAME")?;
    let sight = *play.game.sights.iter().find(|s| s.who == who).ok_or("they have nowhere to show anybody")?;
    let clock = play.game.clock;
    let errand = &mut play.game.errands[sight.errand];
    if errand.stage == Stage::Waiting {
        errand.stage = Stage::Working;
    }
    errand.known = true;
    errand.delivered.get_or_insert(clock);
    hands_off(play);
    // On their side of whatever they are working at, nose the way they will go.
    let her = play.game.people[who].at();
    let way = (sight.stand - her).normalize_or_zero();
    play.game.place_rover(her + way * 7.0, way.x.atan2(-way.y));
    Ok((format!("{} has what they were waiting for.", play.game.people[who].name), 1.0))
}

/// The stand-in driver goes along behind whoever is leading.
fn follow(play: &mut Play) -> Reply {
    use tango_core::people::Doing;
    let leader = play.game.people.iter().position(|p| matches!(p.doing, Doing::Leading(_))).ok_or("nobody is leading the way")?;
    let sight = *play.game.sights.iter().find(|s| s.who == leader).ok_or("nobody is leading the way")?;
    // Round the same corners, and up short of where they stop to look.
    let mut way = vec![play.game.people[leader].at()];
    way.extend(play.game.people[leader].way());
    way.pop_if(|last| last.distance(sight.stand) < 1.0);
    let from = *way.last().unwrap_or(&sight.stand);
    way.push(sight.stand - (sight.stand - from).normalize_or_zero() * 3.5);
    play.driver = Some(Driver::along(way, 1.75));
    Ok((format!("The stand-in driver is going along behind {}.", play.game.people[leader].name), 0.3))
}

/// Set the rover down on the sand above the raft, some metres back from the water.
fn otters(play: &mut Play, cmd: &Cmd) -> Reply {
    let shore = play.game.otters.as_ref().ok_or("no otters here")?.cove.shore;
    hands_off(play);
    play.game.place_rover(shore - Vec2::Y * cmd.number(1).unwrap_or(2.5), std::f32::consts::PI);
    Ok(("Rover set down above the raft.".into(), 1.0))
}
