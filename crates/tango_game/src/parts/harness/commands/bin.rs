// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The tool bin and its hammer. `bin` bolts it on the lid and lays a bottle
//! beside the rover to put in it. `hammer wall` stops in front of a hole in a
//! lean-to with boards laid at its foot, `hammer wheel` bends a front wheel
//! where the rover is; both take the hammer out. The button is the player's
//! own: `pad hold a`, and `pad rs X Y` to look.

use super::{Cmd, Reply, walls};
use crate::Play;
use bevy::prelude::*;
use tango_core::cargo::{Item, ItemKind};
use tango_core::kit::Fitting;

pub fn command(play: &mut Play, cmd: &Cmd) -> Option<Reply> {
    match cmd.verb.as_str() {
        "bin" => Some(bin(play)),
        "hammer" => Some(hammer(play, cmd)),
        _ => None,
    }
}

fn fit(play: &mut Play) {
    play.game.own_all();
    play.game.fit(Fitting::Bin);
    play.mouse_arm = false;
}

fn bin(play: &mut Play) -> Reply {
    fit(play);
    let game = &mut play.game;
    let i = game.item_of(ItemKind::Bottle).filter(|i| !game.binned(*i)).ok_or("the bottle is in it already")?;
    let r = &game.rover;
    let at = r.pos + r.rot * Vec3::new(0.15, 0.0, -0.75);
    let tag = game.items[i].tag;
    game.items[i] = Item::on_ground(ItemKind::Bottle, &game.world, at.x, at.z, 0.4).tagged(tag);
    Ok(("The tool bin is on the lid, and there is a bottle on the ground ahead.".into(), 0.6))
}

fn hammer(play: &mut Play, cmd: &Cmd) -> Reply {
    let word = match cmd.word(1) {
        Some("wall") => {
            let (h, name) = walls::hole_at(play, "Maro")?;
            let game = &mut play.game;
            let (at, lie) = game.holes[h].lay(&game.world);
            let boards = game.item_of(ItemKind::Boards).ok_or("no boards on this island")?;
            game.items[boards].stand(at + Vec3::Y * 0.01, lie);
            let ob = &game.world.obstacles[game.holes[h].ob];
            let (sill, out) = (game.holes[h].sill(ob), game.holes[h].facing(ob).0);
            game.place_rover((sill + out * 1.1).xz(), tango_core::people::heading_to(-out.xz()));
            format!("A hole in {name} with boards at its foot")
        }
        Some("wheel") => {
            play.game.rover.wheels[1].bent = 0.1;
            "The front right wheel is bent".into()
        }
        _ => return Err("hammer wall or hammer wheel".into()),
    };
    fit(play);
    play.game.arm.chompy.on = true;
    if play.game.washer.out {
        play.game.toggle_wand()?;
    }
    // The bin has yet to come along to where the rover was just put.
    play.game.tick(&play.held.clone(), 1.0 / 60.0);
    let hammer = play.game.item_of(ItemKind::Hammer).ok_or("no hammer on this island")?;
    if play.game.arm.held.map(|h| h.item) != Some(hammer) {
        if play.game.arm.held.is_some() {
            return Err("put down what Chompy is holding first".into());
        }
        let pick = play.game.bin.things().position(|i| i == hammer).ok_or("the hammer is out of the bin")?;
        play.game.bin.pick = pick;
        play.game.work_bin()?;
    }
    Ok((format!("{word}. Chompy has the hammer. Hold the claw's button."), 1.6))
}
