// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Putting the rover, and what goes on it, where a playtest wants them.

use super::{Cmd, Reply};
use crate::Play;
use tango_core::glam::{Quat, Vec2, Vec3Swizzles};
use tango_core::weather::Sky;

pub fn command(play: &mut Play, cmd: &Cmd) -> Option<Reply> {
    Some(match cmd.verb.as_str() {
        "at" => at(play, cmd),
        "charge" => charge(play, cmd),
        "bring" => bring(play, cmd),
        "trailer" => trailer(play, cmd),
        "topple" => topple(play, cmd),
        "fit" => fit(play, cmd),
        "weather" => weather(play, cmd),
        "wood" => wood(play, cmd),
        "swap" => swap(play, cmd),
        _ => return None,
    })
}

/// `at X Z [HEADING]` stands the rover there.
fn at(play: &mut Play, cmd: &Cmd) -> Reply {
    let spot = Vec2::new(cmd.number(1).ok_or("at X Z [HEADING]")?, cmd.number(2).ok_or("at X Z [HEADING]")?);
    if !(spot.is_finite() && spot.min_element() > 0.0 && spot.max_element() < 5000.0) {
        return Err("that is off the map".into());
    }
    let heading = cmd.number(3).map_or(play.game.rover.heading(), f32::to_radians);
    play.game.place_rover(spot, heading);
    Ok((format!("Rover at {:.0},{:.0}.", spot.x, spot.y), 1.0))
}

/// `charge NAME [SPEED]` sends the rover at somebody's back from just behind them.
fn charge(play: &mut Play, cmd: &Cmd) -> Reply {
    let name = cmd.word(1).ok_or("charge NAME [SPEED]")?;
    let p = play.game.people.iter().find(|p| p.name.eq_ignore_ascii_case(name)).ok_or("nobody is called that")?;
    if !p.outdoors() {
        return Err(format!("{name} is indoors"));
    }
    let (at, way) = (p.pos.xz(), p.forward().xz());
    let speed = cmd.number(2).unwrap_or(6.0).clamp(0.5, 15.0);
    play.game.place_rover(at - way * 1.8, tango_core::people::heading_to(way));
    play.game.rover.vel = play.game.rover.forward() * speed;
    Ok((format!("At {name}, {speed:.0} m/s."), 0.5))
}

/// `weather rain`, `weather fair` everywhere from now on, or `weather auto`.
fn weather(play: &mut Play, cmd: &Cmd) -> Reply {
    let sky = match cmd.word(1).unwrap_or_default() {
        "rain" => Some(Sky { cover: 1.0, rain: 0.8, fog: 0.2, wet: 1.0, ..Sky::FAIR }),
        "fair" => Some(Sky::FAIR),
        "auto" => None,
        _ => return Err("weather rain, fair or auto".into()),
    };
    play.game.force_sky(sky);
    Ok(("The weather is changed.".into(), 1.0))
}

/// `wood NAME LENGTHS` puts that much on the pile of the house NAME lives in.
fn wood(play: &mut Play, cmd: &Cmd) -> Reply {
    let (name, much) = (cmd.word(1).ok_or("wood NAME LENGTHS")?, cmd.number(2).ok_or("wood NAME LENGTHS")?);
    let game = &mut play.game;
    let p = game.people.iter().find(|p| p.name.eq_ignore_ascii_case(name)).ok_or("nobody is called that")?;
    let door = p.door;
    let k = game.woodpiles.yards.iter().position(|y| Some(y.house) == p.house).ok_or(format!("{name} has no woodpile"))?;
    game.woodpiles.piles[k].wood = much.clamp(0.0, tango_core::woodpiles::FULL);
    let at = game.woodpiles.yards[k].onto.stand;
    game.look_up();
    Ok((format!("{much:.1} by the wall at {:.0},{:.0}, door at {:.0},{:.0}.", at.x, at.y, door.x, door.y), 0.5))
}

/// `swap N` drives the rover up to the N-th crate, from 1, and `swap N bring`
/// lays what its slate asks for beside it.
fn swap(play: &mut Play, cmd: &Cmd) -> Reply {
    use tango_core::glam::Vec3;
    let game = &mut play.game;
    let n = cmd.number(1).ok_or("swap N [bring]")? as usize;
    let site = n.checked_sub(1).and_then(|n| game.swaps.sites.get(n)).ok_or("there is no such crate")?.clone();
    let spot = |x: f32, z: f32| (site.top + site.turn * Vec3::new(x, 0.0, z)).xz();
    if cmd.word(2) != Some("bring") {
        let back = spot(0.0, 0.0) - spot(0.0, 1.0);
        game.place_rover(spot(0.0, 2.2), tango_core::people::heading_to(back));
        return Ok((format!("At the crate by {}.", site.offer().house), 1.0));
    }
    let mut laid = Vec::new();
    for (k, &kind) in site.offer().wants.iter().enumerate().filter(|(k, _)| game.swaps.all[n - 1].wants(*k)) {
        let free = |i: &usize| game.items[*i].kind == kind && !game.items[*i].carried && !laid.contains(i) && !game.swaps.minds(*i);
        let i = (0..game.items.len()).rev().find(free).ok_or("not enough of it lying about")?;
        let at = spot(0.6 * k as f32 - 0.6, 1.0);
        let on = tango_core::cargo::Item::on_ground(kind, &game.world, at.x, at.y, 0.0);
        game.items[i].stand(on.pos, on.rot);
        laid.push(i);
    }
    Ok((format!("{} laid by {}.", laid.len(), site.offer().house), 0.5))
}

/// `topple [DEGREES]` rolls the rover over to the right, onto its side unless told.
fn topple(play: &mut Play, cmd: &Cmd) -> Reply {
    let over = cmd.number(1).unwrap_or(90.0);
    let r = &mut play.game.rover;
    r.rot = Quat::from_axis_angle(r.forward(), over.to_radians()) * r.rot;
    r.pos.y += 0.25;
    Ok((format!("Rolled {over:.0} degrees."), 1.0))
}

fn tagged(play: &Play, cmd: &Cmd) -> Result<usize, String> {
    let tag = cmd.word(1).unwrap_or_default();
    tango_core::island::tagged(&play.game.items, tag).ok_or_else(|| {
        let tags: Vec<_> = play.game.items.iter().filter(|it| !it.fitted).map(|it| it.tag).filter(|tag| !tag.is_empty()).collect();
        format!("name one of {}", tags.join(", "))
    })
}

/// `bring TAG` lays a loose thing on the ground just off the rover's nose.
fn bring(play: &mut Play, cmd: &Cmd) -> Reply {
    let item = tagged(play, cmd)?;
    let game = &mut play.game;
    if game.items[item].carried {
        return Err("somebody has that".into());
    }
    let to = game.rover.pos.xz() + game.rover.forward().xz().normalize_or_zero() * 0.95;
    let laid = tango_core::cargo::Item::on_ground(game.items[item].kind, &game.world, to.x, to.y, game.rover.heading());
    game.items[item].stand(laid.pos, laid.rot);
    Ok((format!("Brought {}.", game.items[item].kind.name()), 0.5))
}

/// `trailer [X Z HEADING]` hitches the trailer on behind with what is in it,
/// or stands it there by itself.
fn trailer(play: &mut Play, cmd: &Cmd) -> Reply {
    use tango_core::trailer::Trailer;
    let game = &mut play.game;
    let Some(old) = game.trailer.as_ref().map(|t| t.body.clone()) else { return Err("there is no trailer here".into()) };
    let new = match (cmd.number(1), cmd.number(2)) {
        (Some(x), Some(z)) => Trailer::parked(&game.world, Vec2::new(x, z), cmd.number(3).unwrap_or(0.0).to_radians()),
        _ => Trailer::behind(&game.world, &game.rover),
    };
    for i in (0..game.items.len()).filter(|&i| game.on_trailer(i)).collect::<Vec<_>>() {
        let it = &mut game.items[i];
        let (at, lie) = (old.rot.inverse() * (it.pos - old.pos), old.rot.inverse() * it.rot);
        it.stand(new.body.pos + new.body.rot * at, new.body.rot * lie);
    }
    game.trailer = Some(new);
    Ok(("The trailer is there.".into(), 1.0))
}

/// `fit TAG` puts a part straight on, wherever the rover is. What comes off is
/// laid beside it.
fn fit(play: &mut Play, cmd: &Cmd) -> Reply {
    let item = tagged(play, cmd)?;
    let game = &mut play.game;
    if game.items[item].kind.slot().is_none() {
        return Err("that does not go on a rover".into());
    }
    if let Some(old) = game.fit(item) {
        let to = game.rover.pos.xz() + (game.rover.rot * tango_core::glam::Vec3::X).xz().normalize_or_zero() * 0.9;
        let laid = tango_core::cargo::Item::on_ground(game.items[old].kind, &game.world, to.x, to.y, 0.0);
        game.items[old].stand(laid.pos, laid.rot);
    }
    Ok((format!("Fitted {}.", game.items[item].kind.name()), 1.0))
}
