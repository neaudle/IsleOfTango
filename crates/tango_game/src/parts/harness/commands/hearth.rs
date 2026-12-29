// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Firewood: `wood NAME` parks beside somebody's woodpile, `wood NAME 0.5`
//! does so with that many evenings left on it (0 to 6), and `wood aboard`
//! puts a bundle on the rack.

use super::{Cmd, Reply, hands_off};
use crate::Play;
use bevy::prelude::*;
use tango_core::hearth::{BUNDLES, FULL};
use tango_core::people::heading_to;

pub fn command(play: &mut Play, cmd: &Cmd) -> Option<Reply> {
    (cmd.verb == "wood").then(|| wood(play, cmd))
}

fn wood(play: &mut Play, cmd: &Cmd) -> Reply {
    let name = cmd.word(1).ok_or("wood needs aboard, or the name of somebody with a woodpile")?;
    let game = &mut play.game;
    if name == "aboard" {
        let item = tango_core::island::tagged(&game.items, BUNDLES[0]).ok_or("there is no firewood here")?;
        let (at, rot, vel) = (tango_core::cargo::on_rack(&game.rover, game.items[item].half), game.rover.rot, game.rover.vel);
        let it = &mut game.items[item];
        (it.pos, it.rot, it.vel, it.ang, it.carried) = (at, rot, vel, Vec3::ZERO, false);
        it.wake();
        return Ok(("A bundle of firewood is on the rack.".into(), 0.5));
    }
    let house = game.people.iter().find(|p| p.name.eq_ignore_ascii_case(name)).and_then(|p| p.house).ok_or("nobody of that name has a house")?;
    let k = game.hearths.of(house).ok_or("they burn oil")?;
    if let Some(left) = cmd.number(2) {
        game.hearths.piles[k].wood = left.clamp(0.0, FULL);
    }
    let (pile, middle) = (game.hearths.piles[k].at, game.world.obstacles[house].centre);
    let out = (pile - Vec2::new(middle.x, middle.z)).normalize_or(Vec2::X);
    let left = game.hearths.piles[k].wood;
    hands_off(play);
    play.game.place_rover(pile + out * 3.2, heading_to(-out));
    Ok((format!("Parked by the woodpile, with {left:.1} evenings left on it."), 0.5))
}
