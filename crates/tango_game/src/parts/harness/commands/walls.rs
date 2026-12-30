// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Tools for walls that give way.

use super::{Cmd, Reply, hands_off};
use crate::Play;
use bevy::prelude::*;

pub fn command(play: &mut Play, cmd: &Cmd) -> Option<Reply> {
    match cmd.verb.as_str() {
        "ram" => Some(breach(play, cmd, true)),
        "hole" => Some(breach(play, cmd, false)),
        _ => None,
    }
}

/// `ram NAME` sets the rover down fourteen metres out from a wall of the
/// lean-to NAME minds, facing it, with a clear run; `hole NAME` stoves that wall
/// in as if the rover had and sets it down a few metres off.
fn breach(play: &mut Play, cmd: &Cmd, ram: bool) -> Reply {
    if ram {
        let (ob, _, sill, out) = wall_of(play, &cmd.rest)?;
        hands_off(play);
        play.game.place_rover((sill + out * 14.0).xz(), tango_core::people::heading_to(-out.xz()));
        Ok((format!("Rover set down 14 m out from {}, facing it.", tango_core::walls::name(&play.game, ob)), 1.0))
    } else {
        let (_, name) = hole_at(play, &cmd.rest)?;
        Ok((format!("A hole in {name}."), 1.0))
    }
}

/// Stove that wall in, with the rover a few metres off. Which hole it is,
/// and whose wall.
pub(super) fn hole_at(play: &mut Play, whose: &str) -> Result<(usize, String), String> {
    let (ob, face, sill, out) = wall_of(play, whose)?;
    hands_off(play);
    play.game.place_rover((sill + out * 4.0).xz(), tango_core::people::heading_to(-out.xz()));
    let h = play.game.break_wall(ob, face, 0.0, 20.0).ok_or("that wall is already holed")?;
    Ok((h, tango_core::walls::name(&play.game, ob)))
}

/// A wall of the lean-to somebody minds with a clear run at it: which
/// building, which side, the foot of the wall and the way it faces.
fn wall_of(play: &Play, whose: &str) -> Result<(usize, u8, Vec3, Vec3), String> {
    use tango_core::walls::{self, Fix, Hole};
    use tango_core::world::Look;
    let world = play.game.world.clone();
    let who = play.game.people.iter().position(|p| p.name.eq_ignore_ascii_case(whose)).ok_or("takes the name of somebody with a house")?;
    let door = play.game.people[who].door;
    let ob = (0..world.obstacles.len())
        .filter(|&k| world.obstacles[k].look == Look::Leanto && walls::keeper(&world, &play.game.people, &world.obstacles[k]) == Some(who))
        .min_by(|&a, &b| world.obstacles[a].centre.xz().distance(door).total_cmp(&world.obstacles[b].centre.xz().distance(door)))
        .ok_or("they mind no lean-to")?;
    let o = &world.obstacles[ob];
    let probe = |face: u8| Hole { ob, face, along: 0.0, t: 0.0, kmh: 0.0, keeper: None, seen_by: None, known: None, looked: None, brought: false, fix: Fix::Open, progress: 0.0, times: 1, nailed: 0.0, struck: None };
    let clear = |face: u8| {
        let h = probe(face);
        let (sill, out) = (h.sill(o), h.facing(o).0);
        (2..=30).all(|k| {
            let p = sill + out * (k as f32 * 0.5);
            (world.height(p.x, p.z) - sill.y).abs() < 1.2 && world.ground(p.x, p.z).water.is_none() && world.obstacles_near(p.x, p.z).all(|b| {
                let q = b.to_local(Vec3::new(p.x, b.centre.y, p.z)).abs();
                q.x > b.half.x + 0.6 || q.z > b.half.z + 0.6
            })
        }) && (world.height(sill.x + out.x * 0.6, sill.z + out.z * 0.6) - sill.y) > -0.25
    };
    let face = [3u8, 2, if o.tint == 1 { 0 } else { 1 }].into_iter().find(|&f| clear(f)).ok_or("no wall of it has a clear run")?;
    let h = probe(face);
    Ok((ob, face, h.sill(o), h.facing(o).0))
}
