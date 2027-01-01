// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Cameras, Cinema Tango.

use super::{Cmd, Reply};
use crate::{CamMode, Play, Shot};
use bevy::prelude::*;

pub fn command(play: &mut Play, cmd: &Cmd) -> Option<Reply> {
    Some(match cmd.verb.as_str() {
        "pause" | "resume" => {
            play.paused = cmd.verb == "pause";
            Ok((cmd.verb.clone(), 0.2))
        }
        "cinema" => cinema(play, cmd),
        "glance" => glance(play, cmd),
        "cam" => cam(play, cmd),
        "watch" => watch(play, cmd),
        "map" => map(play, cmd),
        // Holds the button down on somebody or something, wherever they are.
        "look" if cmd.rest == "off" => {
            play.look.asked = None;
            Ok(("Looked away.".into(), 0.5))
        }
        "look" => match crate::look::named(&play.game, &cmd.rest) {
            Some(on) => {
                play.look.asked = Some(on);
                Ok((format!("Looking closer at {}.", cmd.rest), 0.5))
            }
            None => Err("look takes a resident, a house, the tag of a thing, rover, trailer or off".into()),
        },
        // A measuring tool: `rest off` re-places everything every frame.
        "rest" => {
            let off = cmd.rest == "off";
            crate::rest::RESTLESS.store(off, std::sync::atomic::Ordering::Relaxed);
            Ok((if off { "Everything is re-placed every frame." } else { "Still things are left alone." }.into(), 0.2))
        }
        _ => return None,
    })
}


/// Cinema Tango: `cinema` switches it on, `cinema off` goes back to the rover,
/// `cinema next|prev` steps a channel, `cinema auto` lets the island choose,
/// `cinema NAME|otters|rover` stays with one subject.
fn cinema(play: &mut Play, cmd: &Cmd) -> Reply {
    use tango_core::cinema::Subject;
    let arg = cmd.word(1).map(|w| w.to_lowercase());
    if arg.as_deref() == Some("off") {
        if play.cam == CamMode::Cinema {
            play.toggle_cinema();
        }
        return Ok(("Cinema Tango off: back with the rover.".into(), 0.5));
    }
    play.shot = None;
    if play.cam != CamMode::Cinema {
        play.toggle_cinema();
    }
    let game = &play.game;
    let cinema = play.cinema.as_mut().ok_or("no set")?;
    match arg.as_deref() {
        None => {}
        Some("auto") => cinema.release(),
        Some("next") => cinema.step_channel(game, 1),
        Some("prev") => cinema.step_channel(game, -1),
        Some("otters") => cinema.follow(Subject::Otters),
        Some("sheep") => cinema.follow(Subject::Flock),
        Some("rover") => cinema.follow(Subject::Rover),
        Some(name) => {
            let i = game.people.iter().position(|p| p.name.eq_ignore_ascii_case(name)).ok_or("cinema takes off, auto, next, prev, a resident's name, otters, sheep or rover")?;
            cinema.follow(Subject::Person(i));
        }
    }
    Ok(("Cinema Tango is on.".into(), 1.5))
}

fn glance(play: &mut Play, cmd: &Cmd) -> Reply {
    let chase = play.cam == CamMode::Chase;
    if !chase && play.cam != CamMode::Mount {
        return Err("use cam mount first".into());
    }
    if cmd.word(1) == Some("off") {
        play.mount.release();
        play.chase.held = false;
    } else {
        let motion = Vec2::new(cmd.number(1).ok_or("glance DX DY [WHEEL]")?, cmd.number(2).ok_or("missing DY")?);
        let scroll = cmd.number(3).unwrap_or_default();
        if !motion.is_finite() || !scroll.is_finite() {
            return Err("invalid glance".into());
        }
        if chase {
            play.chase.adjust(true, motion, scroll);
        } else {
            play.mount.look(motion, scroll);
        }
    }
    Ok(("Adjusted camera.".into(), 0.5))
}

fn cam(play: &mut Play, cmd: &Cmd) -> Reply {
    play.mount.release();
    play.cam = match cmd.word(1) {
        Some("chase") => CamMode::Chase,
        Some("mount") => CamMode::Mount,
        Some("free") => CamMode::Free,
        _ => return Err("cam takes chase, mount or free".into()),
    };
    Ok((format!("Camera: {:?}.", play.cam), 0.5))
}

/// The map: `map` spreads it out, `map off` puts it away, `map at X Z SPAN`
/// looks at a part of it, `map to PLACE` marks a stop there and `map clear`
/// rubs them all out.
fn map(play: &mut Play, cmd: &Cmd) -> Reply {
    let numbers: Vec<f32> = cmd.words.iter().skip(2).filter_map(|w| w.parse().ok()).filter(|v: &f32| v.is_finite()).collect();
    let (game, chart) = (&mut play.game, &mut play.chart);
    match cmd.word(1) {
        Some("off") => {
            chart.put_away();
            return Ok(("Put the map away.".into(), 0.3));
        }
        Some("at") if numbers.len() == 3 => {
            chart.unfold(game);
            chart.look_at(&game.world, Vec2::new(numbers[0], numbers[1]), numbers[2]);
        }
        Some("to") => {
            let place = game.world.place_named(&cmd.words[2..].join(" ")).ok_or("no such place")?;
            game.atlas.stops.push(game.world.places[place].pos);
            chart.unfold(game);
        }
        Some("clear") => game.atlas.stops.clear(),
        None => chart.unfold(game),
        _ => return Err("map takes off, at X Z SPAN, to PLACE or clear".into()),
    }
    Ok(("Looking at the map.".into(), 0.8))
}

/// A tool: stand a camera in front of somebody, a little to one side.
fn watch(play: &mut Play, cmd: &Cmd) -> Reply {
    let name = cmd.word(1).unwrap_or_default();
    if name == "off" {
        play.shot = None;
        return Ok(("Back to the rover's camera.".into(), 0.3));
    }
    let (dist, round) = (cmd.number(2).unwrap_or(4.0), cmd.number(3).unwrap_or(35.0).to_radians());
    if name == "otters" {
        // From the beach side, low over the water.
        let raft = play.game.otters.as_ref().ok_or("no otters here")?;
        let c = raft.cove.middle;
        let (target, dist) = (Vec3::new(c.x, raft.cove.level + 0.1, c.y), cmd.number(2).unwrap_or(6.0));
        let out = Quat::from_rotation_y(-round) * Vec3::NEG_Z;
        play.shot = Some(Shot { eye: target + out * dist + Vec3::Y * (0.3 + 0.28 * dist), target, fov: 0.7 });
        return Ok(("Watching the otters.".into(), 0.5));
    }
    if name == "sheep" {
        let c = play.game.flock.as_ref().ok_or("no sheep here")?.middle();
        let (target, dist) = (Vec3::new(c.x, play.game.world.height(c.x, c.y) + 0.4, c.y), cmd.number(2).unwrap_or(12.0));
        let mut eye = target + Quat::from_rotation_y(-round) * Vec3::NEG_Z * dist + Vec3::Y * (0.4 + 0.3 * dist);
        eye.y = eye.y.max(play.game.world.height(eye.x, eye.z) + 0.5);
        play.shot = Some(Shot { eye, target, fov: 0.8 });
        return Ok(("Watching the sheep.".into(), 0.5));
    }
    if name == "rover" {
        // From in front of its nose, as somebody it has driven up to would see it.
        let r = &play.game.rover;
        let eye = r.pos + Quat::from_rotation_y(-round) * r.forward() * dist + Vec3::Y * (0.25 + 0.3 * dist);
        play.shot = Some(Shot { eye, target: r.pos + Vec3::Y * 0.1, fov: 0.85 });
        return Ok(("Watching the rover from the front.".into(), 0.5));
    }
    if !name.is_empty() && let Some(item) = play.game.items.iter().find(|i| i.tag.eq_ignore_ascii_case(name)) {
        let target = item.pos;
        let out = Quat::from_rotation_y(-round) * Vec3::NEG_Z;
        let eye = target + (out + Vec3::Y * 0.55) * dist;
        play.shot = Some(Shot { eye, target, fov: 0.7 });
        return Ok((format!("Watching {}.", item.tag), 0.5));
    }
    // Out in the open the ground may rise between the camera and its subject.
    let above = |mut eye: Vec3| {
        eye.y = eye.y.max(play.game.world.height(eye.x, eye.z) + 0.8);
        eye
    };
    let p = play.game.people.iter().find(|p| p.name.eq_ignore_ascii_case(name)).ok_or("watch takes an item tag, a resident's name, rover, otters, sheep, or off")?;
    let out = Quat::from_rotation_y(-round) * p.forward();
    // Up close it is the face that is wanted.
    let (high, at) = if dist < 2.5 { (1.05, 1.0) } else { (0.7, 0.6) };
    let eye = above(p.pos + out * dist + Vec3::Y * (p.build.height * high));
    play.shot = Some(Shot { eye, target: p.pos + Vec3::Y * p.build.height * at, fov: 0.85 });
    Ok((format!("Watching {}.", p.name), 0.5))
}
