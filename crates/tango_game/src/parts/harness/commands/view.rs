// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Cameras, Cinema Tango, looking closely, and the dashboard.

use super::{Cmd, Reply};
use crate::{CamMode, Play, Shot};
use bevy::prelude::*;

pub fn command(play: &mut Play, cmd: &Cmd) -> Option<Reply> {
    Some(match cmd.verb.as_str() {
        "look" => look(play, cmd),
        "cinema" => cinema(play, cmd),
        "glance" | "damping" | "wipe" => glance(play, cmd),
        "clawcam" if play.cam == CamMode::Chase && play.assist.is_none() => {
            play.chase.close = !play.chase.close;
            Ok(("Toggled claw view.".into(), 0.6))
        }
        "cam" => cam(play, cmd),
        "watch" => watch(play, cmd),
        "lineup" => lineup(play, cmd),
        // A measuring tool: `rest off` re-places everything every frame.
        "rest" => {
            let off = cmd.rest == "off";
            crate::rest::RESTLESS.store(off, std::sync::atomic::Ordering::Relaxed);
            Ok((if off { "Everything is re-placed every frame." } else { "Still things are left alone." }.into(), 0.2))
        }
        "dash" => {
            play.dash.cycle();
            Ok((format!("Dashboard set to {:?}.", play.dash), 0.2))
        }
        _ => return None,
    })
}

/// `look` is the I key; `look off` puts the card away; `look
/// rover|auklet|ferry|truck|ewe|NAME|KIND|FIXTURE` looks at that one.
fn look(play: &mut Play, cmd: &Cmd) -> Reply {
    use tango_core::inspect::Subject;
    use tango_core::world::Look;
    let arg = cmd.rest.to_lowercase();
    let near = play.game.rover.pos;
    let fixture = |look: Look| {
        let obs = &play.game.world.obstacles;
        (0..obs.len()).filter(|&k| obs[k].look == look).min_by(|&a, &b| obs[a].centre.distance(near).total_cmp(&obs[b].centre.distance(near))).map(Subject::Fixture)
    };
    let chosen = match arg.as_str() {
        "" => {
            play.look_closer();
            play.look
        }
        "off" => None,
        "rover" => Some(Subject::Rover),
        "auklet" => Some(Subject::Bot),
        "ferry" => Some(Subject::Ferry),
        "truck" => Some(Subject::Truck),
        "ewe" => play.game.flock.as_ref().and_then(|f| f.sheep.iter().position(|s| s.bold)).map(Subject::Sheep),
        "house" => fixture(Look::House),
        "pub" => tango_core::people::taproom::find(&play.game.world).map(Subject::Fixture),
        "depot" => fixture(Look::Depot),
        "bunker" => fixture(Look::Bunker),
        "charger" => fixture(Look::Charger),
        "jetty charger" => fixture(Look::JettyCharger),
        "skiff" => fixture(Look::Skiff),
        "relay" => fixture(Look::Relay),
        "signpost" => fixture(Look::Signpost),
        "timetable" => fixture(Look::Timetable),
        "shelter" => fixture(Look::Shelter),
        "board" => fixture(Look::JobBoard),
        "store" => fixture(Look::Store),
        "stall" => fixture(Look::Stall),
        "slate" => fixture(Look::TrialSlate),
        tag if tango_core::tries::TAGS.contains(&tag) => tango_core::tries::post_of(&play.game.world, tag),
        "engine" => fixture(Look::Engine),
        "hut" => fixture(Look::Hut),
        "mast" => fixture(Look::Mast),
        "light" => fixture(Look::Light),
        "tide clock" => fixture(Look::TideClock),
        "whale" => fixture(Look::Whale),
        "lean-to" | "leanto" => fixture(Look::Leanto),
        name if name.strip_prefix("card ").is_some_and(|n| n.parse::<usize>().is_ok()) => {
            // A card on the nearest job board, counted from 1 along the rows.
            let nail = name[5..].parse::<usize>().unwrap_or(1).max(1) - 1;
            match fixture(Look::JobBoard) {
                Some(Subject::Fixture(k)) if tango_core::board::job(&play.game, k, nail).is_some() => Some(Subject::Notice(k, nail)),
                _ => return Err("There is no such nail on that board.".into()),
            }
        }
        name => {
            let items = &play.game.items;
            let person = play.game.people.iter().position(|p| p.name.eq_ignore_ascii_case(name)).map(Subject::Person);
            // Or the nearest thing of that kind.
            let item = (0..items.len()).filter(|&i| items[i].kind.name().eq_ignore_ascii_case(name)).min_by(|&a, &b| items[a].pos.distance(near).total_cmp(&items[b].pos.distance(near))).map(Subject::Item);
            Some(person.or(item).ok_or("look takes nothing, off, rover, auklet, ferry, truck, ewe, a resident's name, a kind of cargo, or house, pub, depot, bunker, charger, jetty charger, skiff, relay, signpost, timetable, board, store, engine, hut, mast")?)
        }
    };
    play.look = chosen;
    let said = match play.look {
        Some(s) => format!("Looking closely at {}.", tango_core::inspect::card(&play.game, s).title),
        None => "Nothing being looked at.".into(),
    };
    Ok((said, 0.3))
}

/// Cinema Tango: `cinema` switches it on, `cinema off` goes back to the rover,
/// `cinema next|prev` steps a channel, `cinema auto` lets the island choose,
/// `cinema NAME|auklet|flock|otters|ferry|truck|rover` stays with one subject.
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
        Some("flock") => cinema.follow(Subject::Flock),
        Some("otters") => cinema.follow(Subject::Otters),
        Some("ferry") => cinema.follow(Subject::Ferry),
        Some("truck") => cinema.follow(Subject::Truck),
        Some("rover") => cinema.follow(Subject::Rover),
        Some(name) if name.eq_ignore_ascii_case(tango_core::bot::NAME) => cinema.follow(Subject::Bot),
        Some(name) => {
            let i = game.people.iter().position(|p| p.name.eq_ignore_ascii_case(name)).ok_or("cinema takes off, auto, next, prev, a resident's name, auklet, flock, otters, ferry, truck or rover")?;
            cinema.follow(Subject::Person(i));
        }
    }
    Ok(("Cinema Tango is on.".into(), 1.5))
}

fn glance(play: &mut Play, cmd: &Cmd) -> Reply {
    let chase = play.cam == CamMode::Chase && cmd.verb == "glance";
    if (!chase && play.cam != CamMode::Mount) || play.assist.is_some() {
        return Err("use cam mount first".into());
    }
    if cmd.verb == "wipe" {
        play.game.rover.glass.wipe();
        return Ok(("Wiper started.".into(), 0.2));
    }
    if cmd.verb == "damping" {
        play.cycle_mount();
    } else if cmd.word(1) == Some("off") {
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
    play.assist = None;
    Ok((format!("Camera: {:?}.", play.cam), 0.5))
}

/// A tool: `lineup maro sorrel tove 25 cross` stands those people side by
/// side at the depot and looks at their faces from 25 degrees round,
/// wearing the mood named. With no mood they wear what they feel, and
/// `whole` stands back to take in all of them, down to their feet.
fn lineup(play: &mut Play, cmd: &Cmd) -> Reply {
    let lead = play.game.rover.pos + Vec3::new(6.0, 0.0, 5.0);
    let (mut who, mut round, mut tall, mut whole) = (Vec::new(), 0.0f32, 0.0f32, false);
    play.posed = None;
    for word in &cmd.words[1..] {
        if let Some(i) = play.game.people.iter().position(|p| p.name.eq_ignore_ascii_case(word)) {
            who.push(i);
        } else if let Some((_, mood)) = crate::faces::MOODS.iter().find(|(name, _)| name.eq_ignore_ascii_case(word)) {
            play.posed = Some(*mood);
        } else if *word == "whole" {
            whole = true;
        } else {
            round = word.parse::<f32>().map_err(|_| "lineup takes residents' names, degrees round, whole and a mood")?.to_radians();
        }
    }
    if who.is_empty() {
        return Err("lineup needs somebody's name".into());
    }
    let n = who.len();
    let across = Quat::from_rotation_y(-round) * Vec3::X;
    let middle = Vec3::new(lead.x, play.game.world.height(lead.x, lead.z), lead.z);
    // Whoever stood here for the last picture goes home first.
    for p in play.game.people.iter_mut().filter(|p| p.pos.distance(middle) < 5.0) {
        p.pos = Vec3::new(p.door.x, play.game.world.height(p.door.x, p.door.y), p.door.y);
    }
    for (k, i) in who.into_iter().enumerate() {
        let at = middle + across * (k as f32 - (n - 1) as f32 * 0.5) * if whole { 1.3 } else { 0.85 };
        let p = &mut play.game.people[i];
        p.pos = Vec3::new(at.x, play.game.world.height(at.x, at.z), at.z);
        p.heading = std::f32::consts::PI;
        p.speed = 0.0;
        p.crouch = 0.0;
        p.doing = tango_core::people::Doing::Pause(0.0);
        tall = tall.max(p.build.height);
    }
    let target = middle + Vec3::Y * tall * if whole { 0.55 } else { 0.93 };
    let out = Quat::from_rotation_y(-round) * Vec3::Z;
    play.shot = Some(Shot { eye: target + out * if whole { 3.6 + n as f32 * 0.7 } else { 0.9 + n as f32 } + Vec3::Y * 0.1, target, fov: 0.6 });
    Ok(("Stood them in a row.".into(), 0.05))
}

/// A tool: stand a camera in front of somebody, a little to one side.
fn watch(play: &mut Play, cmd: &Cmd) -> Reply {
    let name = cmd.word(1).unwrap_or_default();
    if name == "off" {
        play.shot = None;
        return Ok(("Back to the rover's camera.".into(), 0.3));
    }
    let (dist, round) = (cmd.number(2).unwrap_or(4.0), cmd.number(3).unwrap_or(35.0).to_radians());
    if name == "hole" {
        // The newest hole in a wall, from in front and a little to one side.
        let hole = *play.game.holes.iter().max_by(|a, b| a.t.total_cmp(&b.t)).ok_or("no wall has a hole in it")?;
        let ob = &play.game.world.obstacles[hole.ob];
        let sill = hole.sill(ob);
        let eye = sill + Quat::from_rotation_y(-round) * hole.facing(ob).0 * dist + Vec3::Y * (0.5 + 0.22 * dist);
        play.shot = Some(Shot { eye, target: sill + Vec3::Y * 0.5, fov: 0.85 });
        return Ok(("Watching the hole in the wall.".into(), 0.5));
    }
    if name.eq_ignore_ascii_case(tango_core::bot::NAME) {
        let r = &play.game.bot.as_ref().ok_or("no such machine here")?.rover;
        let eye = r.pos + Quat::from_rotation_y(-round) * r.forward() * dist + Vec3::Y * (0.25 + 0.3 * dist);
        play.shot = Some(Shot { eye, target: r.pos + Vec3::Y * 0.1, fov: 0.85 });
        return Ok(("Watching the depot's cooler from the front.".into(), 0.5));
    }
    if name == "ferry" {
        // From off its beam, high enough to see the deck.
        let deck = play.game.world.deck.as_ref().ok_or("no ferry here")?;
        let (c, axis) = (deck.centre(), deck.axis());
        let out = Quat::from_rotation_y(-round) * Vec3::new(-axis.y, 0.0, axis.x);
        let dist = cmd.number(2).unwrap_or(22.0);
        let eye = Vec3::new(c.x, deck.height, c.y) + out * dist + Vec3::Y * (2.0 + 0.3 * dist);
        play.shot = Some(Shot { eye, target: Vec3::new(c.x, deck.height + 0.6, c.y), fov: 0.85 });
        return Ok(("Watching the ferry from off its beam.".into(), 0.5));
    }
    if name == "truck" {
        // From ahead of it and to one side. Round to 180 is from astern.
        let truck = play.game.truck.as_ref().ok_or("no truck here")?;
        let target = truck.to_world(Vec3::new(0.0, 1.1, -1.0));
        let dist = cmd.number(2).unwrap_or(7.0);
        let eye = target + Quat::from_rotation_y(-round) * truck.rot * Vec3::NEG_Z * dist + Vec3::Y * (0.2 + 0.22 * dist);
        play.shot = Some(Shot { eye, target, fov: 0.85 });
        return Ok((format!("Watching the truck. It is {}.", tango_core::truck::line(&play.game)), 0.3));
    }
    if name == "otters" {
        // From the beach side, low over the water.
        let raft = play.game.otters.as_ref().ok_or("no otters here")?;
        let c = raft.cove.middle;
        let (target, dist) = (Vec3::new(c.x, raft.cove.level + 0.1, c.y), cmd.number(2).unwrap_or(6.0));
        let out = Quat::from_rotation_y(-round) * Vec3::NEG_Z;
        play.shot = Some(Shot { eye: target + out * dist + Vec3::Y * (0.3 + 0.28 * dist), target, fov: 0.7 });
        return Ok(("Watching the otters.".into(), 0.5));
    }
    if name == "flock" || name == "ewe" {
        // The whole flock from a little above, or the dark ewe from close by.
        let flock = play.game.flock.as_ref().ok_or("no sheep here")?;
        let (target, dist) = match flock.sheep.iter().find(|s| s.bold).filter(|_| name == "ewe") {
            Some(s) => (s.pos + Vec3::Y * 0.5, cmd.number(2).unwrap_or(3.5)),
            None => (flock.centre() + Vec3::Y * 0.5, cmd.number(2).unwrap_or(26.0)),
        };
        let out = Quat::from_rotation_y(-round) * Vec3::Z;
        play.shot = Some(Shot { eye: target + out * dist + Vec3::Y * (0.6 + 0.28 * dist), target, fov: 0.85 });
        return Ok(("Watching the sheep.".into(), 0.5));
    }
    if name == "rover" {
        // From in front of its nose, as somebody it has driven up to would see it.
        let r = &play.game.rover;
        let eye = r.pos + Quat::from_rotation_y(-round) * r.forward() * dist + Vec3::Y * (0.25 + 0.3 * dist);
        play.shot = Some(Shot { eye, target: r.pos + Vec3::Y * 0.1, fov: 0.85 });
        return Ok(("Watching the rover from the front.".into(), 0.5));
    }
    // Out in the open the ground may rise between the camera and its subject.
    let above = |mut eye: Vec3| {
        eye.y = eye.y.max(play.game.world.height(eye.x, eye.z) + 0.8);
        eye
    };
    if name == "smoke" {
        // The stovepipe on the saddle, with room over it for what comes out.
        let ob = play.game.world.obstacles.iter().find(|o| o.look == tango_core::world::Look::Bunker && o.tint == 0).ok_or("no stove here")?;
        let dist = cmd.number(2).unwrap_or(30.0);
        let eye = above(ob.centre + Quat::from_rotation_y(-round) * Vec3::Z * dist + Vec3::Y * 2.0);
        let target = ob.centre + Vec3::Y * (dist * 0.3).min(14.0);
        play.shot = Some(Shot { eye, target, fov: 0.85 });
        return Ok(("Watching Renn's stovepipe.".into(), 0.5));
    }
    let p = play.game.people.iter().find(|p| p.name.eq_ignore_ascii_case(name)).ok_or("watch takes a resident's name, rover, smoke, or off")?;
    let out = Quat::from_rotation_y(-round) * p.forward();
    let eye = above(p.pos + out * dist + Vec3::Y * (p.build.height * 0.7));
    play.shot = Some(Shot { eye, target: p.pos + Vec3::Y * p.build.height * 0.6, fov: 0.85 });
    Ok((format!("Watching {}.", p.name), 0.5))
}
