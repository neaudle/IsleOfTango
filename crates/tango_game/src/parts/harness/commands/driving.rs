// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The rover's own controls, and a stand-in driver.

use super::{Cmd, Reply, hands_off};
use crate::Play;
use bevy::prelude::*;
use tango_core::game::Driver;

pub fn command(play: &mut Play, cmd: &Cmd) -> Option<Reply> {
    Some(match cmd.verb.as_str() {
        "stop" => {
            hands_off(play);
            Ok(("Controls released.".into(), 0.3))
        }
        "throttle" => throttle(play, cmd),
        "steer" => steer(play, cmd),
        "brake" => {
            play.held.handbrake = true;
            play.held.throttle = 0.0;
            Ok(("Handbrake on.".into(), 0.2))
        }
        "recover" => {
            play.game.recover();
            Ok(("Called for recovery.".into(), 1.0))
        }
        "lights" => {
            play.game.toggle_lights();
            Ok(("Lamp switch pressed.".into(), 0.2))
        }
        "boost" => {
            // Held down, or let go again with `boost off`.
            let held = cmd.word(1) != Some("off");
            play.game.rover.drive.boost = held;
            Ok((format!("Boost {}.", if held { "held" } else { "let go" }), 0.2))
        }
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
        "climb" => climb(play, cmd),
        "charge" => charge(play, cmd),
        "tip" => {
            // A tool: the rover rolled onto its side where it stands.
            hands_off(play);
            let rover = &mut play.game.rover;
            rover.rot = Quat::from_rotation_z(1.5) * rover.rot;
            rover.pos.y += 0.1;
            Ok(("The rover is on its side.".into(), 1.0))
        }
        "heat" => heat(play, cmd),
        "motors" => motors(play, cmd),
        "creep" => creep(play, cmd),
        "drive" => drive(play, cmd),
        "pace" => pace(play, cmd),
        _ => return None,
    })
}

/// `pace KMH`: how fast the stand-in driver goes from here on.
fn pace(play: &mut Play, cmd: &Cmd) -> Reply {
    let kmh = cmd.number(1).ok_or("pace needs a speed in km/h")?.clamp(1.0, 40.0);
    play.driver.as_mut().ok_or("nobody is driving: drive PLACE first")?.cruise = kmh / 3.6;
    Ok((format!("The stand-in driver is keeping to {kmh:.0} km/h."), 0.3))
}

/// A tool: the drive as hot as a hard climb would leave it. `heat C`.
fn heat(play: &mut Play, cmd: &Cmd) -> Reply {
    let celsius = cmd.number(1).ok_or("heat needs a temperature in deg C")?.clamp(20.0, 110.0);
    play.game.rover.drive.heat_to(celsius);
    Ok((format!("The drive is at {celsius:.0} C."), 0.2))
}

/// A tool: the motors this many times as strong as they should be, until the
/// game is loaded again. `motors N`, and `motors 1` puts them back.
fn motors(play: &mut Play, cmd: &Cmd) -> Reply {
    let times = cmd.number(1).ok_or("motors needs how many times as strong, from 0.25 to 4")?;
    let drive = &mut play.game.rover.drive;
    drive.set_strength(times);
    Ok((format!("The motors are {:.2} times as strong as they come.", drive.strength()), 0.2))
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

fn at(play: &mut Play, cmd: &Cmd) -> Reply {
    let (x, z) = (cmd.number(1).ok_or("at needs X Z [HEADING]")?, cmd.number(2).ok_or("at needs X Z [HEADING]")?);
    play.driver = None;
    play.game.place_rover(Vec2::new(x, z), cmd.number(3).unwrap_or(0.0).to_radians());
    Ok((format!("Rover set down at {x:.0},{z:.0}."), 1.0))
}

/// `climb ROAD` sets the rover down on it a little below its steepest part,
/// nose up the hill.
fn climb(play: &mut Play, cmd: &Cmd) -> Reply {
    // In stretches of about 4 m.
    const PART: usize = 8;
    const RUN_UP: usize = 3;
    let road = play.game.world.roads.iter().find(|r| r.name.eq_ignore_ascii_case(&cmd.rest)).ok_or("climb needs the name of a road")?;
    let rise = |k: usize| {
        let (a, b) = (road.pts[k], road.pts[k + PART]);
        (b.y - a.y) / a.xz().distance(b.xz()).max(1.0)
    };
    let k = (0..road.pts.len().saturating_sub(PART)).max_by(|&a, &b| rise(a).abs().total_cmp(&rise(b).abs())).ok_or("that road is too short to climb")?;
    let grade = rise(k);
    let (from, next) = if grade > 0.0 {
        let from = k.saturating_sub(RUN_UP);
        (from, from + 1)
    } else {
        let from = (k + PART + RUN_UP).min(road.pts.len() - 1);
        (from, from - 1)
    };
    let (at, way) = (road.pts[from].xz(), (road.pts[next] - road.pts[from]).xz());
    hands_off(play);
    play.game.place_rover(at, tango_core::people::heading_to(way));
    Ok((format!("Below the steepest 30 m, a {:.0}% climb.", grade.abs() * 100.0), 1.0))
}

/// A tool: `charge NAME KMH [DEGREES] [METRES]` has the rover already going
/// that fast at somebody's shins, from that many degrees round from in front of
/// them. Left at its 1.3 m they have no time to do anything about it.
fn charge(play: &mut Play, cmd: &Cmd) -> Reply {
    let name = cmd.word(1).unwrap_or_default();
    let p = play.game.people.iter().find(|p| p.name.eq_ignore_ascii_case(name)).ok_or("charge needs a resident's name, KMH and DEGREES")?;
    let pace = cmd.number(2).unwrap_or(15.0).clamp(0.0, 40.0) / 3.6;
    let round = p.heading + cmd.number(3).unwrap_or(0.0).to_radians();
    let off = cmd.number(4).unwrap_or(1.3).clamp(1.0, 20.0);
    let (at, name) = (p.at() + Vec2::new(round.sin(), -round.cos()) * off, p.name);
    play.driver = None;
    play.game.place_rover(at, round + std::f32::consts::PI);
    let rover = &mut play.game.rover;
    rover.vel = rover.forward() * pace;
    for w in &mut rover.wheels {
        w.spin = pace / rover.spec.wheel_radius;
    }
    Ok((format!("At {name}, {:.0} km/h.", pace * 3.6), 0.2))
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
        _ => match play.game.people.iter().find(|p| p.name.eq_ignore_ascii_case(rest)) {
            Some(p) => p.at(),
            None => play.game.world.places[play.game.world.place_named(rest).ok_or_else(|| format!("no place called {rest}"))?].pos,
        },
    };
    play.driver = Some(Driver::to(&play.game.world, &play.game.rover, target, 4.5));
    Ok((format!("The stand-in driver is heading for {rest} by road."), 0.3))
}
