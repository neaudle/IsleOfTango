// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The helper drone: `drone` fits one, `drone up` sends it up and flies it,
//! `drone over TAG [HEIGHT]` takes it over a thing (or `lid`, or the part of
//! the rover the thing on its cord belongs to, `place`), `drone claw` works
//! the claw, `drone tilt DEGREES` looks that far down, `drone home` calls it
//! in and `drone leave` goes back to the rover's view.

use super::{Cmd, Reply};
use crate::{CamMode, Play};
use bevy::math::Vec3;
use tango_core::kit::Fitting;

pub fn command(play: &mut Play, cmd: &Cmd) -> Option<Reply> {
    if cmd.verb != "drone" {
        return None;
    }
    let flying = play.cam == CamMode::Drone;
    Some(match cmd.word(1) {
        None => {
            play.game.own_all();
            play.game.fit(Fitting::Drone);
            Ok(("The helper drone is on its perch.".into(), 0.3))
        }
        Some("up") if !flying => {
            play.drone_key();
            if play.cam == CamMode::Drone { Ok(("It is up.".into(), 1.0)) } else { Err("It will not go up.".into()) }
        }
        Some("home") if play.game.drone.out() => {
            play.game.drone.recall();
            play.leave_drone();
            Ok(("Called in.".into(), 3.0))
        }
        Some("leave") => {
            play.leave_drone();
            Ok(("Back at the rover.".into(), 0.3))
        }
        Some("tilt") => {
            play.flight.pitch = cmd.number(2).unwrap_or(35.0).to_radians().clamp(-0.1, 1.5);
            Ok(("Tilted.".into(), 0.2))
        }
        Some("claw") if flying => match play.drone_claw() {
            Some(i) if play.game.drone.load.is_some() => Ok((format!("It has {}.", play.game.items[i].tag), 0.6)),
            Some(i) => Ok((format!("It let go of {}{}.", play.game.items[i].tag, if play.game.kit.wears(play.game.items[i].tag) { ", which is now on the rover" } else { "" }), 0.6)),
            None => Err("Nothing under the claw.".into()),
        },
        Some("over") if flying => {
            let up = cmd.number(3).unwrap_or(0.4);
            let rover = &play.game.rover;
            let at = match cmd.word(2) {
                Some("lid") => Some(tango_core::cargo::rack_centre(rover)),
                Some("place") => play.game.drone.load.and_then(|l| Fitting::of(play.game.items[l.item].kind)).map(|f| rover.pos + rover.rot * f.room(&rover.spec).0),
                Some(tag) => tango_core::island::tagged(&play.game.items, tag).map(|i| play.game.items[i].pos + Vec3::Y * play.game.items[i].half.y),
                None => None,
            };
            match at {
                Some(at) => {
                    play.flight.to = Some(at + Vec3::Y * up);
                    Ok((format!("Flying over, {:.1} m off.", at.distance(play.game.drone.pos)), 3.0))
                }
                None => Err("drone over TAG, lid or place".into()),
            }
        }
        _ => Err("drone, drone up, drone over TAG [M], drone claw, drone tilt DEG, drone home or drone leave (up first)".into()),
    })
}
