// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The arm, the claw and what they pick up.

use super::{Cmd, Reply};
use crate::{CamMode, Play};
use bevy::prelude::*;

pub fn command(play: &mut Play, cmd: &Cmd) -> Option<Reply> {
    Some(match cmd.verb.as_str() {
        "assist" => assist(play),
        "point" => point(play, cmd),
        "arm" | "boom" | "reach" if play.assist.is_some() => Err("toggle assist off for manual control".into()),
        "chomp" => chomp(play, cmd),
        // By hand, or Chompy would have it back.
        "arm" | "wrist" | "boom" | "reach" if !play.mouse_arm && play.game.arm.foot.is_some() => {
            play.mouse_arm = true;
            return command(play, cmd);
        }
        "arm" => aim(play, cmd),
        "wrist" => wrist(play, cmd),
        "boom" => boom(play, cmd),
        "reach" => reach(play, cmd),
        "grip" => {
            let took = play.claw(true).map(|i| play.game.items[i].kind.name());
            let what = match play.game.arm.bite {
                Some(b) if b.hold.is_some() => "the ground",
                Some(_) => "something fixed",
                None => "nothing",
            };
            Ok((format!("Claw closed on {}.", took.unwrap_or(what)), 0.6))
        }
        "release" => {
            let dropped = play.claw(false).map(|i| play.game.items[i].kind.name());
            Ok((format!("Claw opened, letting go of {}.", dropped.unwrap_or("nothing")), 1.0))
        }
        "load" => load(play, cmd),
        _ => return None,
    })
}

/// Lay something in front of the rover, a little to one side, for Chompy to
/// go for. Its button is the player's own: `pad tap a`, `pad hold a`.
fn chomp(play: &mut Play, cmd: &Cmd) -> Reply {
    use tango_core::cargo::{Item, ItemKind};
    let word = cmd.rest.to_lowercase();
    let kind = *ItemKind::ALL.iter().find(|k| k.name().to_lowercase() == word).ok_or("chomp takes a kind of cargo")?;
    let r = &play.game.rover;
    let at = r.pos + r.rot * Vec3::new(0.35, 0.0, -r.spec.body_half.z - 0.3);
    let i = play.game.items.iter().position(|it| it.kind == kind && !play.game.kit.wears(it.tag)).ok_or("there is none on the island")?;
    let Item { pos, rot, .. } = Item::on_ground(kind, &play.game.world, at.x, at.z, r.heading() + 0.5);
    // Off the stall, if that is where it was, and not to be put back.
    if let Some(c) = play.game.shopping.all.iter_mut().find(|c| c.item == Some(i)) {
        c.at = tango_core::people::shopping::Whereabouts::Loose;
    }
    play.game.items[i].carried = false;
    play.game.items[i].stand(pos, rot);
    (play.mouse_arm, play.assist, play.reach) = (false, None, None);
    Ok((format!("A {word} is in front of the rover."), 0.5))
}

fn assist(play: &mut Play) -> Reply {
    if matches!(play.cam, CamMode::Free | CamMode::Cinema) {
        return Err("return to the rover first".into());
    }
    play.toggle_assist();
    Ok(("Toggled pointer assist.".into(), 0.1))
}

fn point(play: &mut Play, cmd: &Cmd) -> Reply {
    let a = play.assist.as_mut().ok_or("enable assist first")?;
    let xy = Vec2::new(cmd.number(1).ok_or("point X Y")?, cmd.number(2).ok_or("point X Y")?);
    if !xy.is_finite() {
        return Err("invalid pointer".into());
    }
    a.cursor = xy;
    a.active = true;
    Ok(("Moved the pointer.".into(), 0.2))
}

fn aim(play: &mut Play, cmd: &Cmd) -> Reply {
    let (swing, lift) = (cmd.number(1).ok_or("arm needs SWING LIFT in degrees")?, cmd.number(2).ok_or("arm needs SWING LIFT in degrees")?);
    play.reach = None;
    play.game.arm.aim(swing.to_radians(), lift.to_radians());
    Ok((format!("Arm aimed {swing:.0} deg round, {lift:.0} deg up."), 1.5))
}

fn wrist(play: &mut Play, cmd: &Cmd) -> Reply {
    play.held.wrist = cmd.number(1).ok_or("wrist needs a number from -1 (left) to 1 (right)")?.clamp(-1.0, 1.0);
    Ok((format!("Wrist control held at {}.", play.held.wrist), 0.2))
}

fn boom(play: &mut Play, cmd: &Cmd) -> Reply {
    play.reach = None;
    play.held.reach = cmd.number(1).ok_or("boom needs a number from -1 (in) to 1 (out)")?.clamp(-1.0, 1.0);
    Ok((format!("Boom control held at {}.", play.held.reach), 0.2))
}

fn reach(play: &mut Play, cmd: &Cmd) -> Reply {
    let r = &play.game.rover;
    let target = match (cmd.number(1), cmd.number(2), cmd.number(3)) {
        (Some(x), Some(y), Some(z)) => Vec3::new(x, y, z),
        _ => match cmd.rest.to_lowercase().as_str() {
            "rack" => tango_core::cargo::rack_centre(r) + r.up() * 0.13,
            "cradle" => {
                let c = tango_core::island::JETTY_CRADLE;
                Vec3::new(c.x, play.game.world.height(c.x, c.y) + 0.11, c.y)
            }
            name => {
                let near = |it: &&tango_core::cargo::Item| (it.pos.distance(r.pos) * 1000.0) as i32;
                play.game.items.iter().filter(|it| it.kind.name().to_lowercase() == name).min_by_key(near).map(|it| it.pos).ok_or("reach takes rack, cradle, a kind of cargo or X Y Z")?
            }
        },
    };
    if play.game.arm.solve(r, target).is_none() {
        return Err(format!("That is out of the arm's reach from here ({:.2} m from the rover).", target.distance(r.pos)));
    }
    play.held.reach = 0.0;
    play.reach = Some(target);
    Ok(("Working the claw over there.".into(), 3.0))
}

/// A tool: the nearest loose thing of a kind, set on the rack as if the arm had put it there.
fn load(play: &mut Play, cmd: &Cmd) -> Reply {
    let r = &play.game.rover;
    let spot = tango_core::cargo::rack_centre(r);
    let (up, rot, at) = (r.up(), r.rot, r.pos);
    let item = play.game.items.iter_mut().filter(|it| !it.carried && it.kind.name().eq_ignore_ascii_case(&cmd.rest)).min_by(|a, b| a.pos.distance(at).total_cmp(&b.pos.distance(at))).ok_or("load takes a kind of cargo")?;
    // Anything longer than the rack lies on its rails, a little askew so it stays put.
    let long = item.half.z > 0.2;
    item.pos = spot + up * (item.half.y + if long { tango_core::cargo::RAIL_H + 0.02 } else { 0.01 });
    item.rot = if long { rot * Quat::from_rotation_y(0.7) } else { rot };
    item.vel = Vec3::ZERO;
    item.ang = Vec3::ZERO;
    item.wake();
    Ok((format!("A {} is on the rack.", cmd.rest.to_lowercase()), 1.0))
}
