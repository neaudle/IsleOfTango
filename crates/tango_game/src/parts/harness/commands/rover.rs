// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Putting the rover, and what goes on it, where a playtest wants them.

use super::{Cmd, Reply};
use crate::Play;
use tango_core::glam::{Quat, Vec2, Vec3, Vec3Swizzles};
use tango_core::sitting::Kind;
use tango_core::weather::Sky;
use tango_core::world::{WORLD_D, WORLD_W};

pub fn command(play: &mut Play, cmd: &Cmd) -> Option<Reply> {
    Some(match cmd.verb.as_str() {
        "at" => at(play, cmd),
        "charge" => charge(play, cmd),
        "leap" => leap(play, cmd),
        "stroll" => stroll(play, cmd),
        "splash" => splash(play, cmd),
        "yawn" => yawn(play, cmd),
        "goal" => goal(play, cmd),
        "bring" => bring(play, cmd),
        "load" => load(play, cmd),
        "trailer" => trailer(play, cmd),
        "topple" => topple(play, cmd),
        "fit" => fit(play, cmd),
        "unfit" => unfit(play, cmd),
        "outfit" => outfit(play, cmd),
        "weather" => weather(play, cmd),
        "fish" => fish(play, cmd),
        "supper" => supper(play, cmd),
        "outside" => outside(play, cmd),
        "board" => board(play, cmd),
        "short" => short(play, cmd),
        "swing" => swing(play, cmd),
        "fling" => fling(play, cmd),
        "making" => making(play, cmd),
        "boat" => boat(play, cmd),
        "soak" => soak(play, cmd),
        "bench" => bench(play, cmd),
        "outing" => outing(play, cmd),
        _ => return None,
    })
}

/// `outing NAME` parks outside with the empty trailer on, and they come out to be taken somewhere.
/// `outing NAME there` has the rover and them already at the end of the road to it. `outing stones N`
/// puts N people's stones by the bench nearest the rover.
fn outing(play: &mut Play, cmd: &Cmd) -> Reply {
    let how = "outing NAME [there], or outing stones N";
    if cmd.word(1) == Some("stones") {
        let game = &mut play.game;
        let here = game.rover.pos.xz();
        let bench = game.world.views().iter().map(|v| v.seat.xz()).min_by(|a, b| a.distance(here).total_cmp(&b.distance(here))).ok_or("there are no benches")?;
        let grown: Vec<usize> = (0..game.people.len()).filter(|&i| !game.people[i].young).take(cmd.number(2).unwrap_or(5.0).max(0.0) as usize).collect();
        for who in grown {
            game.lay_stone(who, bench);
        }
        return Ok((format!("By the bench at {:.0},{:.0}.", bench.x, bench.y), 0.5));
    }
    let name = cmd.word(1).ok_or(how)?.to_owned();
    let who = play.game.people.iter().position(|p| p.name.eq_ignore_ascii_case(&name)).ok_or("nobody is called that")?;
    let view = play.game.would_see(who).ok_or("they have seen it all")?;
    if play.game.engaged(who) || play.game.outings.now.is_some() {
        return Err("somebody has something else on".into());
    }
    if cmd.word(2) == Some("there") {
        let game = &mut play.game;
        // Short of the bench itself, which is where the way ends.
        let way: Vec<_> = game.world.route(tango_core::island::START, view.stand).into_iter().filter(|p| p.distance(view.stand) > 12.0).collect();
        let [.., before, end] = way[..] else { return Err("there is no road".into()) };
        game.place_rover(end, tango_core::people::heading_to(end - before));
        game.trailer = Some(tango_core::trailer::Trailer::behind(&game.world, &game.rover));
        let out = (end - before).normalize_or_zero().perp();
        game.people[who].stand_at(&game.world, end + out * 2.4);
    } else {
        outside(play, cmd)?;
        play.game.trailer = Some(tango_core::trailer::Trailer::behind(&play.game.world, &play.game.rover));
    }
    play.game.send_out(who, view);
    Ok((format!("{name} would like to see {}, at {:.0},{:.0}.", view.name, view.seat.x, view.seat.z), 0.5))
}

/// `at X Z [HEADING]` stands the rover there.
fn at(play: &mut Play, cmd: &Cmd) -> Reply {
    let spot = Vec2::new(cmd.number(1).ok_or("at X Z [HEADING]")?, cmd.number(2).ok_or("at X Z [HEADING]")?);
    if !(spot.is_finite() && spot.min_element() > 0.0 && spot.x < WORLD_W && spot.y < WORLD_D) {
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

/// `splash NAME [HUE]` has half a tin of paint come down on somebody who is out, from the
/// side the rover is on. `HUE` counts from 1, as in `tango_core::paint::COLOURS`.
fn splash(play: &mut Play, cmd: &Cmd) -> Reply {
    let name = cmd.word(1).ok_or("splash NAME [HUE]")?;
    let hue = cmd.number(2).unwrap_or(1.0) as usize;
    if !(1..=tango_core::paint::COLOURS.len()).contains(&hue) {
        return Err("there is no such paint".into());
    }
    let game = &mut play.game;
    let p = game.people.iter().find(|p| p.name.eq_ignore_ascii_case(name)).ok_or("nobody is called that")?;
    if !p.outdoors() {
        return Err(format!("{} is indoors.", p.name));
    }
    let way = (game.rover.pos - p.pos).with_y(0.0).normalize_or(Vec3::X);
    let from = p.pos + way * 0.35 + Vec3::Y * p.build.height * 0.6;
    let name = p.name;
    game.splash(hue as u8, 0.5, from, -way);
    Ok((format!("{name} has it all over them."), 0.5))
}

/// `yawn NAME` has somebody yawn, for whoever is looking to catch.
fn yawn(play: &mut Play, cmd: &Cmd) -> Reply {
    let name = cmd.word(1).ok_or("yawn NAME")?;
    let p = play.game.people.iter_mut().find(|p| p.name.eq_ignore_ascii_case(name)).ok_or("nobody is called that")?;
    if !p.outdoors() || !p.yawn() {
        return Err(format!("{} has something else on: {:?}.", p.name, p.doing));
    }
    Ok((format!("{} yawns.", p.name), 0.1))
}

/// `goal NAME` rolls the ball over the line for the side NAME is on.
fn goal(play: &mut Play, cmd: &Cmd) -> Reply {
    use tango_core::people::kickabout::HALF;
    let name = cmd.word(1).ok_or("goal NAME")?;
    let game = &mut play.game;
    let p = game.people.iter().find(|p| p.name.eq_ignore_ascii_case(name)).ok_or("nobody is called that")?;
    let go = p.game.ok_or("they are not in a game")?;
    let pitch = game.kickabouts.round(p.at()).ok_or("they are not on a pitch")?.pitch;
    game.kickabouts.all.iter_mut().filter(|m| m.pitch.ball == pitch.ball).for_each(|m| m.play_on());
    let ball = game.items.iter_mut().find(|it| it.tag == pitch.ball).ok_or("there is no ball")?;
    let way = if go.side == 0 { 1.0 } else { -1.0 };
    let (at, along) = (pitch.at(Vec2::new(way * (HALF.x - 0.35), 0.0)), pitch.along * way * 5.0);
    ball.wake();
    ball.pos = Vec3::new(at.x, game.world.height(at.x, at.y) + ball.half.y, at.y);
    ball.vel = Vec3::new(along.x, 0.0, along.y);
    Ok((format!("One for {}'s side.", p.name), 0.1))
}

/// `weather rain`, `weather fair` everywhere from now on, or `weather auto`. `weather gale` goes on to
/// the height of the next gale, and `weather wrack` to the first light after it.
fn weather(play: &mut Play, cmd: &Cmd) -> Reply {
    let game = &mut play.game;
    if let Some(what @ ("gale" | "wrack")) = cmd.word(1) {
        game.force_sky(None);
        let gale = game.weather.gale_next(game.clock).ok_or("there is no gale coming")?;
        game.clock = (gale.from + gale.to) * 0.5;
        if what == "wrack" {
            game.clock = gale.to + 60.0;
            while tango_core::game::sun_height((game.clock / 60.0).rem_euclid(1440.0) as f32) < 0.1 {
                game.clock += 600.0;
            }
        }
        game.look_up();
        game.gather();
        return Ok((format!("It is {what}."), 1.0));
    }
    let sky = match cmd.word(1).unwrap_or_default() {
        "rain" => Some(Sky { cover: 1.0, rain: 0.8, fog: 0.2, wet: 1.0, ..Sky::FAIR }),
        "fair" => Some(Sky::FAIR),
        "auto" => None,
        _ => return Err("weather rain, fair or auto".into()),
    };
    play.game.force_sky(sky);
    Ok(("The weather is changed.".into(), 1.0))
}

/// `fish NAME` has something take the bait of somebody out in a boat (`boat go` sends one), and
/// `fish here KG` puts a fish of that size on the ground by the rover's nose.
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
    let out = game.people[who].rod.as_mut().is_some_and(|r| r.hurry());
    if out { Ok((format!("Something takes {name}'s bait."), 2.0)) } else { Err("their float is not in the water".into()) }
}

/// `supper NAME KG` has that much fish in where somebody lives, on a dry evening just before
/// anybody sets off to it, with the rover outside. `supper late` is when they go home.
fn supper(play: &mut Play, cmd: &Cmd) -> Reply {
    const DAY: f64 = 86_400.0;
    let name = cmd.word(1).ok_or("supper NAME KG, or supper late")?;
    let late = name == "late";
    if !late {
        let house = play.game.people.iter().find(|p| p.name.eq_ignore_ascii_case(name)).and_then(|p| p.lives_at()).ok_or("nobody is called that")?;
        outside(play, cmd)?;
        let kg = cmd.number(2).unwrap_or(5.0).clamp(1.0, 12.0);
        play.game.supper.pots.insert(house, tango_core::supper::Pot::of(kg));
    }
    let game = &mut play.game;
    game.force_sky(Some(Sky::FAIR));
    let to = if late { 21.4 } else { 16.95 } * 3600.0;
    game.clock += (to - game.clock.rem_euclid(DAY)).rem_euclid(DAY);
    game.look_up();
    Ok((if late { "It is getting late.".into() } else { format!("There is fish in at {name}'s.") }, 1.0))
}

/// `swing [NAME...]` stands everybody named beside the Long Swing for a go.
fn swing(play: &mut Play, cmd: &Cmd) -> Reply {
    use tango_core::island::swing::{OUT, UNDER};
    let game = &mut play.game;
    for name in (1..).map_while(|n| cmd.word(n)) {
        let who = game.people.iter().position(|p| p.name.eq_ignore_ascii_case(name)).ok_or("nobody is called that")?;
        if game.engaged(who) || !game.go_swinging(who) {
            return Err(format!("{name} has something else on, or there is no room"));
        }
        let at = game.people[who].drawn.ok_or("they would not go")?.at;
        game.people[who].stand_at(&game.world, at - OUT.xz() * 0.8);
    }
    Ok((format!("The swing is at {:.0},{:.0}.", UNDER.x, UNDER.y), 0.5))
}

/// `fling [TAG]` parks the rover at the lever of the Fling, with that on the platform if anything is
/// named, and `fling on` parks the rover on the platform itself.
fn fling(play: &mut Play, cmd: &Cmd) -> Reply {
    use tango_core::island::fling::{FACES, MIDDLE};
    let rig = play.game.fling.rig.ok_or("there is no Fling here")?;
    let on = cmd.word(1) == Some("on");
    let thing = if on || cmd.word(1).is_none() { None } else { Some(tagged(play, cmd)?) };
    let game = &mut play.game;
    if on || thing.is_some() {
        for it in game.items.iter_mut().filter(|it| !it.carried && it.pos.distance(rig.floor) < 1.6) {
            let to = tango_core::cargo::Item::on_ground(it.kind, &game.world, MIDDLE.x + 1.0, MIDDLE.y - 3.4, 0.0);
            it.stand(to.pos, to.rot);
        }
    }
    if on {
        game.place_rover(MIDDLE, FACES);
        return Ok(("On the platform.".into(), 1.0));
    }
    if let Some(i) = thing {
        if game.items[i].carried {
            return Err("somebody has that".into());
        }
        let to = tango_core::cargo::Item::on_ground(game.items[i].kind, &game.world, MIDDLE.x, MIDDLE.y, 0.0);
        game.items[i].stand(to.pos, to.rot);
    }
    let ahead = tango_core::glam::Vec2::new(FACES.sin(), -FACES.cos());
    let at = rig.post().xz() - ahead * 0.85;
    game.place_rover(at, FACES);
    Ok((format!("At the lever, {:.0},{:.0}.", at.x, at.y), 1.0))
}

/// `making [PIECES] [NAME...]` has that many pieces on the Long Table, or all of them, and
/// everybody named beside it, about to sit down.
fn making(play: &mut Play, cmd: &Cmd) -> Reply {
    let table = play.game.sitting.find(Kind::Table(0)).ok_or("nobody is making anything")?;
    let at = play.game.sitting.places[table].at;
    let pieces = cmd.number(1).map(|n| n.max(0.0) as usize);
    play.game.get_made(0, pieces.unwrap_or(usize::MAX));
    for name in (if pieces.is_some() { 2 } else { 1 }..).map_while(|n| cmd.word(n)) {
        if !play.game.makings.all[0].done() {
            return Err("it is not finished".into());
        }
        to_seat(play, table, name, 0.5)?;
    }
    Ok((format!("The table is at {:.0},{:.0}.", at.x, at.y), 0.5))
}

/// Somebody with a seat in this place, so far off it and worn out.
fn to_seat(play: &mut Play, place: usize, name: &str, off: f32) -> Result<(), String> {
    let game = &mut play.game;
    let who = game.people.iter().position(|p| p.name.eq_ignore_ascii_case(name)).ok_or("nobody is called that")?;
    if game.engaged(who) || !game.go_and_sit(place, who) {
        return Err(format!("{name} has something else on, or there is no room"));
    }
    let (at, middle) = (game.people[who].drawn.ok_or("they would not go")?.at, game.sitting.places[place].at);
    game.people[who].stand_at(&game.world, at + (at - middle).normalize() * off);
    game.sitting.weary[who] = 1.0;
    Ok(())
}

/// `bench NAME...` has the first of them about to sit down on the bench nearest the rover, and the
/// next coming to join them. `bench` alone says where that is.
fn bench(play: &mut Play, cmd: &Cmd) -> Reply {
    let (here, places) = (play.game.rover.pos.xz(), &play.game.sitting.places);
    let benches = (0..places.len()).filter(|&n| places[n].kind == Kind::Bench);
    let n = benches.min_by(|&a, &b| places[a].at.distance(here).total_cmp(&places[b].at.distance(here))).ok_or("there are no benches")?;
    let at = places[n].at;
    for (k, name) in (1..).map_while(|k| cmd.word(k)).enumerate() {
        to_seat(play, n, name, 0.5 + 9.0 * k as f32)?;
    }
    Ok((format!("The bench is at {:.0},{:.0}.", at.x, at.y), 0.5))
}

/// `boat [BOARDS [PAINT]]` has that many boards back on the boat ashore and that much of its
/// bottom painted, 0 to 1. `boat go` has all of both, and its owner there to take it out.
/// `boat sound` has it out once already and wanting an engine, and `boat over` has that on it
/// and sets off for the other island, with NAME along if one is given.
fn boat(play: &mut Play, cmd: &Cmd) -> Reply {
    use tango_core::boats::HOLES;
    let game = &mut play.game;
    let at = game.boats.all.first().ok_or("there is no boat")?.pos;
    let there = format!("The boat is at {:.0},{:.0}.", at.x, at.z);
    if let Some(how @ ("sound" | "over")) = cmd.word(1) {
        let who = game.skipper(0).ok_or("it is nobody's")?;
        if game.boats.all[0].crew.is_some() || game.people[who].carrying.is_some() {
            return Err("they have something else on".into());
        }
        game.engine_the_boat(0, how == "over");
        if how == "over" {
            let mate = match cmd.word(2) {
                Some(name) => Some(game.people.iter().position(|p| p.name.eq_ignore_ascii_case(name)).ok_or("nobody is called that")?),
                None => None,
            };
            game.go_over(0, who, mate);
            for i in [Some(who), mate].into_iter().flatten() {
                let to = game.people[i].drawn.ok_or("they would not go")?.at;
                game.people[i].stand_at(&game.world, to + Vec2::new(0.6, 0.0));
            }
        }
        return Ok((there, 1.0));
    }
    if cmd.word(1) != Some("go") {
        game.mend_the_boat(0, cmd.number(1).map_or(0, |n| n.max(0.0) as usize), cmd.number(2).unwrap_or(0.0).clamp(0.0, 1.0));
        return Ok((there, 0.5));
    }
    let who = game.skipper(0).ok_or("it is nobody's")?;
    if game.boats.all[0].crew.is_some() || game.people[who].carrying.is_some() {
        return Err("they have something else on".into());
    }
    game.mend_the_boat(0, HOLES.len(), 1.0);
    game.take_boat(0, who);
    let to = game.people[who].drawn.ok_or("they would not go")?.at;
    game.people[who].stand_at(&game.world, to + Vec2::new(0.6, 0.0));
    Ok((there, 1.0))
}

/// `soak NAME` has somebody at the Simmer, about to get their feet in.
fn soak(play: &mut Play, cmd: &Cmd) -> Reply {
    let name = cmd.word(1).ok_or("soak NAME")?;
    let bath = play.game.sitting.find(Kind::Bath).ok_or("there is no bath")?;
    to_seat(play, bath, name, 0.5)?;
    Ok((format!("{name} is by the bath."), 4.0))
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

/// `short NAME` has a board off the house somebody lives in, and parks outside.
fn short(play: &mut Play, cmd: &Cmd) -> Reply {
    board(play, cmd)?;
    outside(play, cmd)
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
        let tags: Vec<_> = play.game.items.iter().filter(|it| it.fitted.is_none()).map(|it| it.tag.as_ref()).filter(|tag| !tag.is_empty()).collect();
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
    // What would have its near end under the rover lies across its nose instead.
    let long = game.items[item].half.z > 0.7;
    let (ahead, turn) = if long { (0.85, std::f32::consts::FRAC_PI_2) } else { (0.95, 0.0) };
    let to = game.rover.pos.xz() + game.rover.forward().xz().normalize_or_zero() * ahead;
    let laid = tango_core::cargo::Item::on_ground(game.items[item].kind, &game.world, to.x, to.y, game.rover.heading() + turn);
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
    if new.hitched && game.rover.spec.bolts().any(|(slot, _)| slot == tango_core::rover::parts::Slot::Tail) {
        return Err("there is something on the tail".into());
    }
    let brings = cmd.word(1) != Some("empty");
    for i in (0..game.items.len()).filter(|&i| brings && game.on_trailer(i)).collect::<Vec<_>>() {
        let it = &mut game.items[i];
        let (at, lie) = (old.rot.inverse() * (it.pos - old.pos), old.rot.inverse() * it.rot);
        it.stand(new.body.pos + new.body.rot * at, new.body.rot * lie);
    }
    game.trailer = Some(new);
    Ok(("The trailer is there.".into(), 1.0))
}

/// `unfit TAG` takes a part off and lays it beside the rover.
fn unfit(play: &mut Play, cmd: &Cmd) -> Reply {
    let item = tagged(play, cmd)?;
    if !play.game.remove(item) {
        return Err("that is not on the rover".into());
    }
    Ok((format!("Took off {}.", play.game.items[item].kind.name()), 1.0))
}

/// `outfit [KIND]...` makes the rover over with these: `outfit BushWheel RallyMotor` has four bush
/// wheels and that motor on it, and `outfit` alone is a new one.
fn outfit(play: &mut Play, cmd: &Cmd) -> Reply {
    let mut kinds = Vec::new();
    while let Some(word) = cmd.word(kinds.len() + 1) {
        let kind = tango_core::cargo::ItemKind::ALL.iter().find(|k| k.is_part() && format!("{k:?}").eq_ignore_ascii_case(word));
        kinds.push(*kind.ok_or_else(|| format!("no part is called {word}"))?);
    }
    play.game.outfit(&kinds);
    Ok(("Made it over.".into(), 1.0))
}

/// `fit TAG [left|right|tail|behind|front-left|...]` puts a part straight on, wherever the rover is, in the next
/// place for it unless told. What comes off is laid beside it.
fn fit(play: &mut Play, cmd: &Cmd) -> Reply {
    let item = tagged(play, cmd)?;
    let game = &mut play.game;
    if !game.items[item].kind.is_part() {
        return Err("that does not go on a rover".into());
    }
    let slot = match cmd.word(2) {
        // A wing's "left" is the left wing mount.
        Some(place) => game.slots_for(item).find(|slot| slot.name().split(' ').next() == Some(place)),
        None => game.next_slot(item),
    };
    let Some(slot) = slot else { return Err("it cannot go there as things are".into()) };
    if let Some(old) = game.fit_at(item, slot) {
        let to = game.rover.pos.xz() + (game.rover.rot * tango_core::glam::Vec3::X).xz().normalize_or_zero() * 0.9;
        let laid = tango_core::cargo::Item::on_ground(game.items[old].kind, &game.world, to.x, to.y, 0.0);
        game.items[old].stand(laid.pos, laid.rot);
    }
    Ok((format!("Fitted {}.", game.items[item].kind.name()), 1.0))
}
