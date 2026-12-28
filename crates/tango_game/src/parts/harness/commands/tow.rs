// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The tail hook, worked the way the Enter key works it, and tools for
//! getting to a sled and loading it without the long way round.

use super::{Cmd, Reply};
use crate::Play;
use bevy::prelude::*;
use tango_core::tow;

pub fn command(play: &mut Play, cmd: &Cmd) -> Option<Reply> {
    match (cmd.verb.as_str(), cmd.rest.as_str()) {
        ("cast", "off") => Some(if play.game.cast_off() { Ok(("Let the sled go.".into(), 1.0)) } else { Err("Nothing is on the hook.".into()) }),
        ("sled", "") => Some(ahead(play)),
        ("sled", _) => Some(load(play, cmd)),
        _ => None,
    }
}

fn nearest(play: &Play) -> Result<usize, String> {
    let at = play.game.rover.pos;
    (0..play.game.items.len())
        .filter(|&i| tow::towable(play.game.items[i].kind))
        .min_by(|&a, &b| play.game.items[a].pos.distance(at).total_cmp(&play.game.items[b].pos.distance(at)))
        .ok_or("the island has no sled".into())
}

/// A tool: the rover set down a metre ahead of the sled's ring, tail to it.
fn ahead(play: &mut Play) -> Reply {
    let sled = nearest(play)?;
    play.game.cast_off();
    let it = &play.game.items[sled];
    let nose = (it.rot * Vec3::NEG_Z * Vec3::new(1.0, 0.0, 1.0)).normalize_or_zero();
    let at = tow::ring(it) + nose * (1.0 + play.game.rover.spec.body_half.z);
    play.driver = None;
    play.game.place_rover(Vec2::new(at.x, at.z), nose.x.atan2(-nose.z));
    Ok(("The rover stands a metre ahead of the sled's ring, tail to it.".into(), 1.0))
}

/// A tool: the nearest loose thing of a kind, set down on the sled's deck.
fn load(play: &mut Play, cmd: &Cmd) -> Reply {
    let sled = nearest(play)?;
    let (pos, rot, half) = (play.game.items[sled].pos, play.game.items[sled].rot, play.game.items[sled].half);
    let riding = play.game.sled_load(sled).len() as f32;
    let item = play.game.items.iter_mut().enumerate().filter(|(i, it)| *i != sled && !it.carried && it.kind.name().eq_ignore_ascii_case(&cmd.rest) && it.pos.distance(pos) > 0.6).min_by(|a, b| a.1.pos.distance(pos).total_cmp(&b.1.pos.distance(pos))).ok_or("sled takes a kind of cargo")?.1;
    // One after another down the deck from the nose, then on top.
    let room = (half.z - item.half.z - 0.03).max(0.0);
    let along = (-half.z + 0.14 + (riding % 3.0) * 0.2).clamp(-room, room);
    let up = half.y + item.half.y + 0.01 + (riding / 3.0).floor() * 0.12;
    item.pos = pos + rot * Vec3::new(0.0, up, along);
    item.rot = rot;
    item.vel = Vec3::ZERO;
    item.ang = Vec3::ZERO;
    item.wake();
    Ok((format!("A {} is on the sled.", cmd.rest.to_lowercase()), 1.0))
}
