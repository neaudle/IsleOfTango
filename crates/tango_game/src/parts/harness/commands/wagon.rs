// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The wagon: `hitch` works the pin the way the Enter key does. The rest are
//! tools for getting to it and loading it without the long way round.

use super::{Cmd, Reply, hands_off};
use crate::Play;
use bevy::prelude::*;
use tango_core::people::heading_to;
use tango_core::wagon;

pub fn command(play: &mut Play, cmd: &Cmd) -> Option<Reply> {
    match (cmd.verb.as_str(), cmd.rest.as_str()) {
        ("hitch", "") => Some(match (play.game.work_hitch(), play.game.towing()) {
            (true, Some(_)) => Ok(("The bar is on the hook.".into(), 1.0)),
            (true, None) => Ok(("Let the wagon go.".into(), 1.0)),
            _ => Err("No wagon stands where its bar reaches the hook.".into()),
        }),
        ("wagon", "") => Some(ahead(play)),
        ("wagon", "here") => Some(here(play)),
        ("wagon", _) => Some(load(play, cmd)),
        _ => None,
    }
}

fn nearest(play: &Play) -> Result<usize, String> {
    let (at, items) = (play.game.rover.pos, &play.game.items);
    let wagons = (0..items.len()).filter(|&i| wagon::towable(items[i].kind));
    wagons.min_by(|&a, &b| items[a].pos.distance(at).total_cmp(&items[b].pos.distance(at))).ok_or("the island has no wagon".into())
}

/// The rover set down a metre ahead of the wagon's bar, tail to it.
fn ahead(play: &mut Play) -> Reply {
    let it = &play.game.items[nearest(play)?];
    let nose = (it.rot * Vec3::NEG_Z).xz().normalize_or_zero();
    let at = wagon::ring(it).xz() + nose * (1.0 + play.game.rover.spec.body_half.z);
    hands_off(play);
    play.game.place_rover(at, heading_to(nose));
    Ok(("The rover stands a metre ahead of the wagon, tail to it.".into(), 1.0))
}

/// The wagon and what is in it brought up behind the rover, and hitched.
fn here(play: &mut Play) -> Reply {
    let w = nearest(play)?;
    let game = &mut play.game;
    let load = game.wagon_load(w);
    let r = &game.rover;
    let at = wagon::hook(r) + r.rot * Vec3::Z * (wagon::BAR + game.items[w].half.z);
    let to = wagon::standing(&game.world, at.xz(), r.heading());
    let (from, was) = (game.items[w].pos, game.items[w].rot);
    for i in load.into_iter().chain([w]) {
        let it = &mut game.items[i];
        let turn = to.rot * was.inverse();
        (it.pos, it.rot) = (to.pos + turn * (it.pos - from), turn * it.rot);
        (it.vel, it.ang) = (Vec3::ZERO, Vec3::ZERO);
        it.wake();
    }
    if game.towing().is_none() {
        game.work_hitch();
    }
    Ok(("The wagon is behind the rover.".into(), 1.0))
}

/// The nearest loose thing of a kind set down in the wagon's bed.
fn load(play: &mut Play, cmd: &Cmd) -> Reply {
    let w = nearest(play)?;
    let game = &mut play.game;
    let load = game.wagon_load(w);
    let bed = game.items[w].clone();
    let near = |i: &usize| game.items[*i].pos.distance(bed.pos);
    let i = (0..game.items.len())
        .filter(|i| *i != w && !load.contains(i) && !game.items[*i].carried && game.items[*i].kind.name().eq_ignore_ascii_case(&cmd.rest))
        .min_by(|a, b| near(a).total_cmp(&near(b)))
        .ok_or("wagon takes `here` or a kind of cargo")?;
    let half = game.items[i].half;
    // In two rows from the nose back, then on top.
    let n = load.len();
    let room = (bed.half - half - Vec3::splat(wagon::BOARD_T + 0.004)).max(Vec3::ZERO);
    let side = if n % 2 == 0 { -1.0 } else { 1.0 };
    let along = ([-1.0, 0.0, 1.0][(n / 2) % 3] * room.z).clamp(-room.z, room.z);
    let up = bed.half.y + half.y + 0.01 + (n / 6) as f32 * 0.16;
    let it = &mut game.items[i];
    it.pos = bed.pos + bed.rot * Vec3::new(side * room.x.min(half.x + 0.01), up, along);
    (it.rot, it.vel, it.ang) = (bed.rot, bed.vel, Vec3::ZERO);
    it.wake();
    Ok((format!("In the wagon: {}.", cmd.rest.to_lowercase()), 1.0))
}
