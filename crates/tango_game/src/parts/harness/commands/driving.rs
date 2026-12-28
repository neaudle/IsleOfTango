// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The rover's own controls, its setup, and a stand-in driver.

use super::{Cmd, Reply, hands_off};
use crate::Play;
use bevy::prelude::*;
use tango_core::game::Driver;

pub fn command(play: &mut Play, cmd: &Cmd) -> Option<Reply> {
    Some(match cmd.verb.as_str() {
        "stop" => {
            if let Some(a) = &mut play.assist {
                a.active = false;
            }
            hands_off(play);
            play.reach = None;
            Ok(("Controls released.".into(), 0.3))
        }
        "throttle" => throttle(play, cmd),
        "steer" => steer(play, cmd),
        "brake" => {
            play.held.handbrake = true;
            play.held.throttle = 0.0;
            Ok(("Handbrake on.".into(), 0.2))
        }
        "right" => {
            play.held.right = true;
            Ok(("Righting held.".into(), 0.2))
        }
        "recover" => {
            play.game.recover();
            Ok(("Called for recovery.".into(), 1.0))
        }
        "lights" => {
            play.game.toggle_lights();
            Ok(("Headlights switched.".into(), 0.2))
        }
        "gear" => {
            let drive = &mut play.game.rover.drive;
            drive.cycle();
            Ok((format!("Drive set to {:?}.", drive.mode), 0.2))
        }
        "tyres" => {
            let tyres = &mut play.game.rover.tyres;
            tyres.toggle();
            Ok((format!("Tyres set to {} kPa.", tyres.target()), 0.2))
        }
        "setup" => setup(play, cmd),
        "dial" => dial(play, cmd),
        "battery" => {
            // A tool: the pack run down (or up) to this many percent.
            let percent = match cmd.number(1) {
                Some(n) => n.clamp(0.0, 100.0),
                None => return Some(Err("battery needs a percentage".into())),
            };
            let rover = &mut play.game.rover;
            rover.battery_wh = rover.spec.battery_wh * percent / 100.0;
            Ok((format!("Battery at {percent:.0}%."), 0.2))
        }
        "at" => at(play, cmd),
        "tip" => {
            // A tool: the rover rolled onto its side where it stands.
            hands_off(play);
            let rover = &mut play.game.rover;
            rover.rot = Quat::from_rotation_z(1.5) * rover.rot;
            rover.pos.y += 0.1;
            Ok(("The rover is on its side.".into(), 1.0))
        }
        "heat" => heat(play, cmd),
        "creep" => creep(play, cmd),
        "drive" => drive(play, cmd),
        _ => return None,
    })
}

/// A tool: the drive as hot as a hard climb would leave it. `heat C [auklet]`.
fn heat(play: &mut Play, cmd: &Cmd) -> Reply {
    let celsius = cmd.number(1).ok_or("heat needs a temperature in deg C")?.clamp(20.0, 110.0);
    match (cmd.word(2), &mut play.game.bot) {
        (Some("auklet"), Some(bot)) => bot.rover.drive.heat_to(celsius),
        _ => play.game.rover.drive.heat_to(celsius),
    }
    Ok((format!("The drive is at {celsius:.0} C."), 0.2))
}

fn throttle(play: &mut Play, cmd: &Cmd) -> Reply {
    play.driver = None;
    play.held.throttle = cmd.number(1).ok_or("throttle needs a number from -1 to 1")?.clamp(-1.0, 1.0);
    play.held.handbrake = false;
    Ok((format!("Throttle held at {}.", play.held.throttle), 0.2))
}

fn steer(play: &mut Play, cmd: &Cmd) -> Reply {
    play.driver = None;
    play.held.steer = cmd.number(1).ok_or("steer needs a number from -1 (left) to 1 (right)")?.clamp(-1.0, 1.0);
    Ok((format!("Steering held at {}.", play.held.steer), 0.2))
}

/// `setup` is the U key. `setup ride|springs|wheelbase|gearing N` turns one N holes.
fn setup(play: &mut Play, cmd: &Cmd) -> Reply {
    use tango_core::setup::Dial;
    let dial = match cmd.word(1) {
        None => {
            play.toggle_bench();
            return Ok((if play.bench.is_some() { "The spanners are out.".into() } else { "No spanners in hand.".into() }, 0.2));
        }
        Some("ride") => Dial::Ride,
        Some("springs") => Dial::Springs,
        Some("wheelbase") => Dial::Wheelbase,
        Some("gearing") => Dial::Gearing,
        Some(other) => return Err(format!("no setting called {other}")),
    };
    if play.bench.is_none() {
        play.toggle_bench();
    }
    if play.bench.is_none() {
        return Err("the spanners hang on charging posts: park beside one".into());
    }
    play.bench = Dial::ALL.iter().position(|d| *d == dial);
    let holes = cmd.number(2).ok_or("setup needs a number of holes, negative for back")? as i32;
    let moved = (0..holes.abs().min(4)).filter(|_| play.bench_turn(holes.signum() as i8)).count();
    Ok((format!("{} moved {moved} holes: {}.", dial.name(), play.game.setup.word(dial)), 0.2))
}

/// The same clicks the E and G keys give.
fn dial(play: &mut Play, cmd: &Cmd) -> Reply {
    let clicks = cmd.number(1).ok_or("dial needs a number of clicks, negative for back")? as i32;
    for _ in 0..clicks.abs().min(8) {
        play.game.face.turn(clicks.signum());
    }
    Ok((format!("The screen's dial rests on {:?}.", play.game.face.sign), 0.2))
}

fn at(play: &mut Play, cmd: &Cmd) -> Reply {
    let (x, z) = (cmd.number(1).ok_or("at needs X Z [HEADING]")?, cmd.number(2).ok_or("at needs X Z [HEADING]")?);
    play.driver = None;
    play.game.place_rover(Vec2::new(x, z), cmd.number(3).unwrap_or(0.0).to_radians());
    Ok((format!("Rover set down at {x:.0},{z:.0}."), 1.0))
}

fn creep(play: &mut Play, cmd: &Cmd) -> Reply {
    let (x, z) = (cmd.number(1).ok_or("creep needs X Z")?, cmd.number(2).ok_or("creep needs X Z")?);
    hands_off(play);
    play.driver = Some(Driver::creep(Vec2::new(x, z)));
    Ok((format!("The stand-in driver is creeping straight to {x:.1},{z:.1}."), 0.3))
}

fn drive(play: &mut Play, cmd: &Cmd) -> Reply {
    let rest = &cmd.rest;
    let target = match (cmd.number(1), cmd.number(2)) {
        (Some(x), Some(z)) => Vec2::new(x, z),
        _ if rest.eq_ignore_ascii_case(tango_core::bot::NAME) => play.game.bot.as_ref().ok_or("no such machine here")?.at(),
        _ => match play.game.people.iter().find(|p| p.name.eq_ignore_ascii_case(rest)) {
            Some(p) => p.at(),
            None => play.game.world.places[play.game.world.place_named(rest).ok_or_else(|| format!("no place called {rest}"))?].pos,
        },
    };
    play.driver = Some(Driver::to(&play.game.world, &play.game.rover, target, 4.5));
    Ok((format!("The stand-in driver is heading for {rest} by road."), 0.3))
}
