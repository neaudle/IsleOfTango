// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! `listen` parks the rover beside the nearest two who are having a word,
//! facing them. `listen NAME` goes to that person, talking or not.

use super::{Cmd, Reply, hands_off};
use crate::Play;
use bevy::prelude::*;
use tango_core::people::heading_to;

pub fn command(play: &mut Play, cmd: &Cmd) -> Option<Reply> {
    (cmd.verb == "listen").then(|| listen(play, cmd))
}

fn listen(play: &mut Play, cmd: &Cmd) -> Reply {
    let game = &play.game;
    let here = game.rover.pos;
    let named = |name: &str| name.eq_ignore_ascii_case(&cmd.rest);
    let i = (0..game.people.len())
        .filter(|&i| game.people[i].outdoors())
        .filter(|&i| if cmd.rest.is_empty() { game.people[i].talk.is_some_and(|t| t.topic().is_some()) } else { named(game.people[i].name) })
        .min_by(|&a, &b| game.people[a].pos.distance(here).total_cmp(&game.people[b].pos.distance(here)))
        .ok_or("nobody like that is out and talking")?;
    let p = &game.people[i];
    let other = p.talk.and_then(|t| game.people.get(t.with)).map_or(p.at() + Vec2::X, |q| q.at());
    let middle = (p.at() + other) * 0.5;
    // Side on to the pair, on whichever side the view of them is clear.
    let across = (other - p.at()).perp().normalize_or(Vec2::Y);
    let eye = |way: Vec2| {
        let at = middle + way * 8.0;
        Vec3::new(at.x, game.world.height(at.x, at.y) + 2.0, at.y)
    };
    let clear = |way: &Vec2| [p.pos, Vec3::new(other.x, p.pos.y, other.y)].iter().all(|q| tango_core::cinema::sees(&game.world, eye(*way), *q + Vec3::Y * 1.4));
    let ways = (0..12).map(|k| Vec2::from_angle(k as f32 * std::f32::consts::TAU / 12.0).rotate(across));
    let way = ways.into_iter().find(clear).unwrap_or(across);
    let name = p.name;
    hands_off(play);
    play.game.place_rover(middle + way * 4.5, heading_to(-way));
    Ok((format!("Parked beside {name}."), 0.5))
}
