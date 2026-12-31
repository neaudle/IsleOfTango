// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Putting the rover, and what goes on it, where a playtest wants them.

use super::{Cmd, Reply};
use crate::Play;
use tango_core::glam::{Quat, Vec2, Vec3, Vec3Swizzles};
use tango_core::weather::Sky;

pub fn command(play: &mut Play, cmd: &Cmd) -> Option<Reply> {
    Some(match cmd.verb.as_str() {
        "at" => at(play, cmd),
        "charge" => charge(play, cmd),
        "leap" => leap(play, cmd),
        "stroll" => stroll(play, cmd),
        "bring" => bring(play, cmd),
        "load" => load(play, cmd),
        "short" => short(play, cmd),
        "stickers" => stickers(play, cmd),
        "trailer" => trailer(play, cmd),
        "topple" => topple(play, cmd),
        "fit" => fit(play, cmd),
        "weather" => weather(play, cmd),
        "wood" => wood(play, cmd),
        "fish" => fish(play, cmd),
        "outside" => outside(play, cmd),
        "board" => board(play, cmd),
        "berries" => berries(play, cmd),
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

/// `leap [METRES]` lines the rover up with the heap by the jetty, that far back from the edge of it.
fn leap(play: &mut Play, cmd: &Cmd) -> Reply {
    let heap = *play.game.world.heaps.first().ok_or("there is nothing to leap off")?;
    let back = cmd.number(1).unwrap_or(40.0).clamp(9.0, 55.0);
    let at = heap.top - heap.way * back;
    play.game.place_rover(at, tango_core::people::heading_to(heap.way));
    Ok((format!("{back:.0} m back from the edge, at {:.0},{:.0}.", at.x, at.y), 1.0))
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
            game.cast_adrift(i);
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

/// `fish NAME` has somebody already stood at the nearest water to their door with a rod and an empty
/// larder, `fish NAME bite` has something take the bait, and `fish here KG` puts a fish of that size on the ground by the rover's nose.
/// The rover is left where it is, so `at` can put it wherever they are.
fn fish(play: &mut Play, cmd: &Cmd) -> Reply {
    use tango_core::cargo::{Item, ItemKind};
    let name = cmd.word(1).ok_or("fish NAME, or fish here KG")?;
    let game = &mut play.game;
    if let Some(kg) = cmd.number(2) {
        let i = game.items.iter().position(|it| it.kind == ItemKind::Fish && it.carried && it.pos.y < -20.0).ok_or("every fish is out of the sea")?;
        let at = game.rover.pos + game.rover.forward() * 0.8;
        let kg = kg.clamp(1.0, 10.0);
        let lies = Item::on_ground(ItemKind::Fish, &game.world, at.x, at.z, 1.2);
        let it = &mut game.items[i];
        (it.half, it.mass, it.carried) = (tango_core::fishing::sized(kg), kg, false);
        it.stand(lies.pos + Vec3::Y * 0.05, lies.rot);
        return Ok((format!("A fish of {kg:.1} kg by its nose."), 1.0));
    }
    let who = game.people.iter().position(|p| p.name.eq_ignore_ascii_case(name)).ok_or("nobody is called that")?;
    if cmd.word(2) == Some("bite") {
        let out = game.people[who].rod.as_mut().is_some_and(|r| r.hurry());
        return if out { Ok((format!("Something takes {name}'s bait."), 2.0)) } else { Err("their float is not in the water".into()) };
    }
    let door = game.people[who].door;
    let kitchen = game.supper.kitchens.iter().position(|k| Some(k.house) == game.people[who].house).ok_or("nobody eats there")?;
    let near = |m: &&tango_core::fishing::Mark| m.at.distance(door);
    let mark = *game.supper.marks.iter().filter(|m| !game.people.iter().any(|p| p.at().distance(m.at) < 1.0)).min_by(|a, b| near(a).total_cmp(&near(b))).ok_or("there is no water")?;
    game.supper.larders[kitchen] = 0.0;
    game.supper.out.retain(|o| o.who != who);
    game.go_fishing(who, kitchen, &mark);
    let p = &mut game.people[who];
    p.stand_at(&game.world, mark.at);
    p.heading = tango_core::people::heading_to(mark.out - mark.at);
    Ok((format!("{name} is at {:.0},{:.0}, casting to {:.0},{:.0}. Their door is at {:.0},{:.0}.", mark.at.x, mark.at.y, mark.out.x, mark.out.y, door.x, door.y), 0.5))
}

/// `berries NAME` has somebody, and a child of theirs who is in, already at the
/// thicket nearest their door with a basket, and `berries NAME KG` with that
/// much in it. `berries here KG` puts such a basket on the rack.
fn berries(play: &mut Play, cmd: &Cmd) -> Reply {
    use tango_core::berries::{EMPTY, HEAPED, STOWED};
    let name = cmd.word(1).ok_or("berries NAME [KG], or berries here KG")?;
    let kg = cmd.number(2).unwrap_or(0.0).clamp(0.0, HEAPED);
    let game = &mut play.game;
    let spare = |game: &tango_core::game::Game| game.berries.baskets.iter().map(|b| b.item).find(|&i| game.items[i].pos == STOWED).ok_or("every basket is out");
    if name == "here" {
        let i = spare(game)?;
        let (at, rot) = (tango_core::cargo::on_rack(&game.rover, game.items[i].half), game.rover.rot);
        let it = &mut game.items[i];
        (it.carried, it.mass) = (false, EMPTY + kg);
        it.stand(at, rot);
        return Ok((format!("{kg:.1} kg of berries on the rack."), 1.0));
    }
    let who = game.people.iter().position(|p| p.name.eq_ignore_ascii_case(name)).ok_or("nobody is called that")?;
    if game.engaged(who) || game.people[who].carrying.is_some() {
        return Err(format!("{name} has something else on, or is out for berries already"));
    }
    let house = game.people[who].house.ok_or("they have no house")?;
    let own = game.berries.baskets.iter().find(|b| b.house == house && game.items[b.item].pos == STOWED).map(|b| b.item);
    let basket = own.map_or_else(|| spare(game), Ok)?;
    let door = game.people[who].door;
    let far = |t: &tango_core::berries::Thicket| t.at.distance(door);
    let k = (0..game.berries.thickets.len()).min_by(|a, b| far(&game.berries.thickets[*a]).total_cmp(&far(&game.berries.thickets[*b]))).ok_or("there are none")?;
    game.go_picking(who, basket, k);
    let trip = *game.berries.trips.last().ok_or("they would not go")?;
    let there = game.berries.thickets[k].clone();
    let spot = there.spots.iter().min_by(|a, b| a.at.distance(door).total_cmp(&b.at.distance(door))).ok_or("nowhere to stand")?.at;
    let from = spot + (spot - there.at).normalize_or_zero() * 2.0;
    game.people[who].stand_at(&game.world, from);
    (game.people[who].carrying, game.people[who].doing) = (Some(basket), tango_core::people::Doing::Carrying);
    if let Some(child) = trip.with {
        game.people[child].stand_at(&game.world, from + Vec2::new(0.7, 0.5));
    }
    game.items[basket].mass = EMPTY + kg;
    Ok((format!("{name} is at the thicket at {:.0},{:.0}. Their door is at {:.0},{:.0}.", there.at.x, there.at.y, door.x, door.y), 0.5))
}

/// `outside NAME` parks the rover in front of the house somebody lives in.
fn outside(play: &mut Play, cmd: &Cmd) -> Reply {
    let game = &mut play.game;
    let name = cmd.word(1).ok_or("outside NAME")?;
    let house = game.people.iter().find(|p| p.name.eq_ignore_ascii_case(name)).and_then(|p| p.house).ok_or("nobody is called that")?;
    let at = game.world.obstacles[house].centre.xz();
    let plot = *game.world.plots.all.iter().find(|p| p.centre.distance(at) < 0.5).ok_or("that is no house")?;
    let out = (plot.gate() - plot.centre).normalize_or_zero();
    let spot = plot.gate() + out * 1.8;
    game.place_rover(spot, tango_core::people::heading_to(out.perp()));
    Ok((format!("Outside {}, {:.0},{:.0}.", plot.name, spot.x, spot.y), 1.0))
}

/// `board NAME` has a board off the house somebody lives in and parks the rover facing the hole.
/// `board NAME SPEED` drives it at the same wall instead.
fn board(play: &mut Play, cmd: &Cmd) -> Reply {
    let game = &mut play.game;
    let name = cmd.word(1).ok_or("board NAME [SPEED]")?;
    let house = game.people.iter().find(|p| p.name.eq_ignore_ascii_case(name)).and_then(|p| p.house).ok_or("nobody is called that")?;
    let open: Vec<usize> = game.siding.open().map(|g| g.bay).collect();
    let k = (0..game.siding.bays.len()).find(|k| game.siding.bays[*k].house == house && !open.contains(k)).ok_or("that house has no boards to lose")?;
    let (at, out) = (game.siding.bays[k].put.at, game.siding.bays[k].out);
    let facing = tango_core::people::heading_to(-out.xz());
    if let Some(speed) = cmd.number(2) {
        game.place_rover(at.xz() + out.xz() * 2.0, facing);
        game.rover.vel = -out * speed.clamp(0.5, 15.0);
        return Ok((format!("At the wall by {:.0},{:.0}.", at.x, at.z), 1.0));
    }
    game.place_rover(at.xz() + out.xz() * 4.0, facing);
    game.board_off(k, out * 0.8);
    Ok((format!("A board off at {:.0},{:.0}.", at.x, at.z), 1.0))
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

/// `load TAG` puts a loose thing on the rack.
fn load(play: &mut Play, cmd: &Cmd) -> Reply {
    let item = tagged(play, cmd)?;
    let game = &mut play.game;
    if game.items[item].carried {
        return Err("somebody has that".into());
    }
    let (at, rot) = (tango_core::cargo::on_rack(&game.rover, game.items[item].half), game.rover.rot);
    game.items[item].stand(at, rot);
    Ok((format!("{} on the rack.", game.items[item].kind.name()), 1.0))
}

/// `stickers N` has the first so many houses' stickers on the rover, and no others.
fn stickers(play: &mut Play, cmd: &Cmd) -> Reply {
    let much = cmd.number(1).ok_or("stickers N")?.max(0.0) as usize;
    let game = &mut play.game;
    let when = game.clock;
    game.slates.stuck = game.slates.all.iter().take(much).map(|s| tango_core::slates::Sticker { house: s.house, when }).collect();
    Ok((format!("{} on the rover.", game.slates.stuck.len()), 0.5))
}

/// `short NAME wood` or `short NAME food` leaves the house somebody lives in with none, and it chalked up already.
fn short(play: &mut Play, cmd: &Cmd) -> Reply {
    use tango_core::slates::Want;
    const HOW: &str = "short NAME wood, or short NAME food";
    let game = &mut play.game;
    let name = cmd.word(1).ok_or(HOW)?;
    let house = game.people.iter().find(|p| p.name.eq_ignore_ascii_case(name)).and_then(|p| p.house).ok_or("nobody is called that")?;
    let want = match cmd.word(2) {
        Some("wood") => {
            let k = game.woodpiles.yards.iter().position(|y| y.house == house).ok_or(format!("{name} has no woodpile"))?;
            game.woodpiles.piles[k].wood = 0.0;
            Want::Wood
        }
        Some("food") => {
            let k = game.supper.kitchens.iter().position(|k| k.house == house).ok_or("nobody eats there")?;
            game.supper.larders[k] = 0.0;
            Want::Food
        }
        _ => return Err(HOW.into()),
    };
    game.slates.asks.insert(house, want);
    game.look_up();
    Ok((format!("{} asks for {want:?}.", game.house_name(house)), 0.5))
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
