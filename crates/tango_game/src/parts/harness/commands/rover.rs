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
        "stroll" => stroll(play, cmd),
        "bring" => bring(play, cmd),
        "trailer" => trailer(play, cmd),
        "topple" => topple(play, cmd),
        "fit" => fit(play, cmd),
        "weather" => weather(play, cmd),
        "wood" => wood(play, cmd),
        "fence" => fence(play, cmd),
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

/// `stroll NAME [METRES]` puts somebody out on foot beside the rover, a little
/// behind it, with all the way home to walk.
fn stroll(play: &mut Play, cmd: &Cmd) -> Reply {
    let name = cmd.word(1).ok_or("stroll NAME [METRES]")?;
    let game = &mut play.game;
    let who = game.people.iter().position(|p| p.name.eq_ignore_ascii_case(name)).ok_or("nobody is called that")?;
    let ahead = game.rover.forward().xz().normalize_or_zero();
    let at = game.rover.pos.xz() + ahead.perp() * 2.5 - ahead * cmd.number(2).unwrap_or(1.0);
    let p = &mut game.people[who];
    p.stand_at(&game.world, at);
    let far = p.door.distance(at);
    Ok((format!("{name} is {far:.0} m from home."), 0.5))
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
/// `wood none` has the sea take every length lying on the shore.
fn wood(play: &mut Play, cmd: &Cmd) -> Reply {
    if cmd.word(1) == Some("none") {
        use tango_core::cargo::ItemKind;
        let game = &mut play.game;
        let lying: Vec<usize> = (0..game.items.len()).filter(|&i| game.items[i].kind == ItemKind::Driftwood && !game.items[i].carried && game.items[i].pos.y < 1.0).collect();
        for &i in &lying {
            game.cast_adrift(i, None);
        }
        return Ok((format!("{} lengths gone out to sea.", lying.len()), 0.5));
    }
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
        let tags: Vec<_> = play.game.items.iter().filter(|it| !it.fitted).map(|it| it.tag.as_ref()).filter(|tag| !tag.is_empty()).collect();
        format!("name one of {}", tags.join(", "))
    })
}

/// `fence NAME [METRES]` stands the rover square to the garden fence of whoever that is.
fn fence(play: &mut Play, cmd: &Cmd) -> Reply {
    let name = cmd.words.get(1).ok_or("fence NAME [METRES]")?;
    let game = &mut play.game;
    let p = game.people.iter().find(|p| p.name.eq_ignore_ascii_case(name)).ok_or(format!("nobody is called {name}"))?;
    let metres = cmd.number(2).unwrap_or(5.0);
    // The nearest thing to the middle of the front of it.
    let bays = game.fences.bays.iter().filter(|b| Some(b.house) == p.house && game.world.obstacles[b.ob].tint == 0);
    let put = bays.map(|b| b.put).min_by(|a, b| a.at.xz().distance(p.door).total_cmp(&b.at.xz().distance(p.door))).ok_or(format!("{name} has no fence"))?;
    let out = (put.stand - put.at.xz()).normalize();
    let at = put.at.xz() + out * metres;
    game.place_rover(at, (-out.x).atan2(out.y));
    Ok((format!("Facing the fence at {:.0},{:.0}, {metres} m off.", put.at.x, put.at.z), 0.5))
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
/// or stands it there by itself. `trailer empty` leaves what is in it behind.
fn trailer(play: &mut Play, cmd: &Cmd) -> Reply {
    use tango_core::trailer::Trailer;
    let game = &mut play.game;
    let Some(old) = game.trailer.as_ref().map(|t| t.body.clone()) else { return Err("there is no trailer here".into()) };
    let new = match (cmd.number(1), cmd.number(2)) {
        (Some(x), Some(z)) => Trailer::parked(&game.world, Vec2::new(x, z), cmd.number(3).unwrap_or(0.0).to_radians()),
        _ => Trailer::behind(&game.world, &game.rover),
    };
    let brings = cmd.word(1) != Some("empty");
    for i in (0..game.items.len()).filter(|&i| brings && game.on_trailer(i)).collect::<Vec<_>>() {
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
