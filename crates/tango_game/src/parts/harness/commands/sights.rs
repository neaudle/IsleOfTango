// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Tools for reaching the moment somebody has a place to show the rover.

use super::{Cmd, Reply, hands_off};
use crate::Play;
use bevy::prelude::*;
use tango_core::game::Driver;
use tango_core::people::Stage;

pub fn command(play: &mut Play, cmd: &Cmd) -> Option<Reply> {
    Some(match cmd.verb.as_str() {
        "favour" => favour(play, cmd),
        "provoke" => provoke(play, cmd),
        "follow" => follow(play),
        "otters" => otters(play, cmd),
        "football" => football(play, cmd),
        "cabbage" => cabbage(play, cmd),
        "umbrella" => umbrella(play, cmd),
        "whale" => whale(play, cmd),
        "pie" => pie(play, cmd),
        "spring" => spring(play, cmd),
        _ => return None,
    })
}

/// `umbrella NAME` makes it a wet and blowy day and sets the rover down in
/// front of them, out in it with theirs up. `flip` has a gust turn it inside
/// out, `gone` has one take it, `block` stands the rover in its way as well,
/// and `hold` leaves them with the rover to thank for it.
fn umbrella(play: &mut Play, cmd: &Cmd) -> Reply {
    use tango_core::people::{Doing, brolly, heading_to};
    use tango_core::weather::Sky;
    let name = cmd.word(1).ok_or("umbrella NAME [flip | gone | block | hold]")?;
    let (name, tag) = brolly::OWNERS.into_iter().find(|o| o.0.eq_ignore_ascii_case(name)).ok_or("they do not keep one")?;
    let who = play.game.people.iter().position(|p| p.name == name).ok_or("they are not here")?;
    let item = tango_core::island::tagged(&play.game.items, tag).ok_or("there are no umbrellas")?;
    let hold = cmd.word(2) == Some("hold");
    let wind = Vec2::new(0.9, -0.4).normalize() * if hold { 4.0 } else { 7.0 };
    play.game.force_sky(Some(Sky { cover: 1.0, rain: 0.55, wet: 0.8, wind, ..Sky::FAIR }));
    // Some hours they are in whatever the weather.
    for _ in 0..30 {
        if play.game.people[who].outdoors() && !play.game.people[who].travelling() {
            break;
        }
        let on = play.game.clock + 1800.0;
        super::island::set_clock(play, on);
    }
    if !play.game.people[who].outdoors() {
        return Err(format!("{name} is not coming out"));
    }
    play.game.umbrellas.hand(&mut play.game.people[who], item, hold);
    hands_off(play);
    let (at, heading) = before(play, who).ok_or("there is no room beside them")?;
    play.game.place_rover(at, heading);
    match cmd.word(2) {
        None => return Ok((format!("{name} is out in the rain with an umbrella."), 0.3)),
        Some("hold") => return Ok((format!("{name} owes the rover for an umbrella."), 0.3)),
        Some("flip") => play.game.umbrellas.catch_out(&mut play.game.people[who], item, false),
        Some("gone" | "block") => play.game.umbrellas.catch_out(&mut play.game.people[who], item, true),
        Some(_) => return Err("umbrella NAME [flip | gone | block | hold]".into()),
    }
    if cmd.word(2) == Some("block") {
        for _ in 0..600 {
            play.game.tick(&Default::default(), 1.0 / 60.0);
            let it = &play.game.items[item];
            if play.game.people[who].doing == Doing::Chasing && it.pos.y - play.game.world.height(it.pos.x, it.pos.z) < 0.5 {
                break;
            }
        }
        let it = &play.game.items[item];
        let (pos, on) = (it.pos.xz(), it.vel.xz().normalize_or(wind.normalize()));
        play.game.place_rover(pos + on * 2.2, heading_to(on.perp()));
    }
    Ok((format!("The wind has {name}'s umbrella."), 0.05))
}

/// `whale` finishes it and sets the rover down looking at it. `whale 3`
/// leaves the last three pieces out at sea. `whale tide` leaves it as it is
/// and has the next thing on its way in, twenty seconds from landing.
fn whale(play: &mut Play, cmd: &Cmd) -> Reply {
    let yard = play.game.drift.yard.ok_or("no whale here")?;
    hands_off(play);
    if cmd.rest == "tide" {
        let to = play.game.bring_in().ok_or("the sea has nothing to bring")?;
        play.game.clock += 35.0 * 60.0;
        play.game.place_rover(to - Vec2::Y * 5.0, std::f32::consts::PI);
        return Ok(("Something is on its way in.".into(), 1.0));
    }
    play.game.build_whale(cmd.number(1).unwrap_or(0.0) as usize);
    play.game.place_rover(yard.along(-6.0) - Vec2::Y * 2.0, std::f32::consts::FRAC_PI_2 + 0.2);
    Ok(("Rover set down in front of the whale.".into(), 1.0))
}

/// `spring` sets the rover down below the slab in Kettle Spring's runnel.
/// `spring free` has the slab out already and the pool still cold, and
/// `spring warm` has the pool as hot as it gets, with whoever would be in it
/// at this hour.
fn spring(play: &mut Play, cmd: &Cmd) -> Reply {
    use tango_core::people::heading_to;
    let (gap, down, pool) = play.game.world.spring.as_ref().map(|s| (s.plan.gap, s.down(), s.plan.pool)).ok_or("no spring here")?;
    hands_off(play);
    if cmd.rest.is_empty() {
        play.game.place_rover(gap + down * 3.4, heading_to(-down));
        return Ok(("Rover set down below the slab.".into(), 1.0));
    }
    if !matches!(cmd.rest.as_str(), "free" | "warm") {
        return Err("spring [free | warm]".into());
    }
    play.game.free_spring(cmd.rest == "warm").ok_or("the slab is not here")?;
    let from = pool + Vec2::new(9.5, 5.5);
    play.game.place_rover(from, heading_to(pool - from));
    Ok(("The slab is out of the runnel.".into(), 1.0))
}

/// `pie` goes on to the next night somebody comes down for some where a
/// rover can see in, and parks it at the glass. `pie shared` waits for one
/// where they are caught at it by whoever baked it, and `pie alone` for one
/// where they are not. `pie ask` goes on to the morning after, beside whoever
/// wants to know.
fn pie(play: &mut Play, cmd: &Cmd) -> Reply {
    use tango_core::game::DAY;
    use tango_core::people::pantry::{self, Kind, Secret};
    let kind = match cmd.word(1) {
        None | Some("alone" | "ask") => Kind::Alone,
        Some("shared") => Kind::Shared,
        Some(_) => return Err("pie [alone | shared | ask]".into()),
    };
    let tonight = (play.game.clock / DAY).floor();
    let found = (0..60).find_map(|n| {
        let midnight = (tonight + n as f64) * DAY;
        pantry::raids(&play.game.people, midnight).into_iter().filter(|r| r.kind == kind && midnight + r.start as f64 * 60.0 > play.game.clock).find_map(|r| {
            let spot = pantry::vantage(&play.game.world, r.house)?;
            Some((midnight, r, spot))
        })
    });
    let (midnight, r, (at, heading)) = found.ok_or("nobody is after any pie")?;
    let baker = r.baker.ok_or("nobody baked")?;
    let names = [r.thief, baker].map(|i| play.game.people[i].name);
    hands_off(play);
    if cmd.word(1) != Some("ask") {
        super::island::set_clock(play, midnight + (r.start as f64 - 0.5) * 60.0);
        play.game.place_rover(at, heading);
        return Ok((format!("{} is about to come down for some of {}'s pie.", names[0], names[1]), 0.2));
    }
    let outside = |play: &Play| play.game.people[baker].outdoors() && !play.game.people[baker].travelling();
    for half in 15..38 {
        super::island::set_clock(play, midnight + half as f64 * 1800.0);
        if outside(play) {
            break;
        }
    }
    if !outside(play) {
        return Err(format!("{} is in all day", names[1]));
    }
    let (at, heading) = before(play, baker).ok_or("there is no room beside them")?;
    play.game.pantry.secrets = vec![Secret { thief: r.thief, baker, t: midnight + r.start as f64 * 60.0, kept: None }];
    play.game.place_rover(at, heading);
    Ok((format!("{} wants a word about {}.", names[1], names[0]), 0.2))
}

/// In front of somebody and facing them, or as near to that as there is open ground.
fn before(play: &Play, who: usize) -> Option<(Vec2, f32)> {
    let (world, p) = (&play.game.world, &play.game.people[who]);
    let clear = |at: &Vec2| {
        world.obstacles_near(at.x, at.y).all(|ob| {
            let q = ob.to_local(Vec3::new(at.x, ob.centre.y, at.y)).abs();
            q.x > ob.half.x + 1.1 || q.z > ob.half.z + 1.1
        })
    };
    let ways = [0.0, 0.6, -0.6, 1.2, -1.2, 1.8, -1.8, 2.4, -2.4, 3.0];
    let at = ways.into_iter().map(|a| p.at() + Vec2::from_angle(a).rotate(p.forward().xz()) * 4.0).find(clear)?;
    Some((at, tango_core::people::heading_to(p.at() - at)))
}

/// They have had all they are going to take from the rover, which is set
/// down a few metres in front of them. What they do about it is up to them.
fn provoke(play: &mut Play, cmd: &Cmd) -> Reply {
    let name = cmd.word(1).ok_or("provoke NAME [TIMES]")?;
    let who = if name == "anybody" {
        // Whichever grown-up is out and about nearest the rover.
        let far = |i: &usize| play.game.people[*i].at().distance(play.game.rover.pos.xz());
        (0..play.game.people.len()).filter(|&i| {
            let p = &play.game.people[i];
            p.outdoors() && !p.travelling() && !p.young && before(play, i).is_some()
        }).min_by(|a, b| far(a).total_cmp(&far(b))).ok_or("everybody is indoors at this hour")?
    } else {
        play.game.people.iter().position(|p| p.name.eq_ignore_ascii_case(name)).ok_or("provoke NAME [TIMES]")?
    };
    // How often they have already had to get rid of it today.
    let strikes = cmd.number(2).unwrap_or(0.0).clamp(0.0, 4.0);
    if !play.game.people[who].outdoors() {
        return Err("they are indoors at this hour".into());
    }
    if play.game.people[who].young {
        return Err("no child ever lays hands on it".into());
    }
    // In front of them, or as near to that as there is open ground.
    let world = &play.game.world;
    let clear =|at: Vec2| {
        world.obstacles_near(at.x, at.y).all(|ob| {
            let q = ob.to_local(Vec3::new(at.x, ob.centre.y, at.y)).abs();
            q.x > ob.half.x + 0.9 || q.z > ob.half.z + 0.9
        })
    };
    let p = &play.game.people[who];
    let ways = [0.0, 0.6, -0.6, 1.2, -1.2, 1.8, -1.8, 2.4, -2.4, 3.0];
    let spot = ways.into_iter().map(|a| p.at() + Vec2::from_angle(a).rotate(p.forward().xz()) * 3.5).find(|&at| clear(at));
    let (at, heading) = (spot.ok_or("there is no room beside them")?, p.heading + 2.0);
    let p = &mut play.game.people[who];
    p.temper = tango_core::people::enough::nature(p.name).patience + 1.0;
    p.grudge = p.temper;
    p.strikes = strikes;
    let name = p.name;
    hands_off(play);
    play.game.place_rover(at, heading);
    Ok((format!("{name} has had enough."), 0.2))
}

/// What they were waiting for has reached them, and the rover stands beside
/// them. The rest is up to them.
fn favour(play: &mut Play, cmd: &Cmd) -> Reply {
    let who = play.game.people.iter().position(|p| p.name.eq_ignore_ascii_case(&cmd.rest)).ok_or("favour NAME")?;
    let sight = *play.game.sights.iter().find(|s| s.who == who).ok_or("they have nowhere to show anybody")?;
    let clock = play.game.clock;
    let errand = &mut play.game.errands[sight.errand];
    if errand.stage == Stage::Waiting {
        errand.stage = Stage::Working;
    }
    errand.known = true;
    errand.delivered.get_or_insert(clock);
    hands_off(play);
    // On their side of whatever they are working at, nose the way they will go.
    let her = play.game.people[who].at();
    let way = (sight.stand - her).normalize_or_zero();
    play.game.place_rover(her + way * 7.0, way.x.atan2(-way.y));
    Ok((format!("{} has what they were waiting for.", play.game.people[who].name), 1.0))
}

/// The stand-in driver goes along behind whoever is leading.
fn follow(play: &mut Play) -> Reply {
    use tango_core::people::Doing;
    let leader = play.game.people.iter().position(|p| matches!(p.doing, Doing::Leading(_))).ok_or("nobody is leading the way")?;
    let sight = *play.game.sights.iter().find(|s| s.who == leader).ok_or("nobody is leading the way")?;
    // Round the same corners, and up short of where they stop to look.
    let mut way = vec![play.game.people[leader].at()];
    way.extend(play.game.people[leader].way());
    way.pop_if(|last| last.distance(sight.stand) < 1.0);
    let from = *way.last().unwrap_or(&sight.stand);
    way.push(sight.stand - (sight.stand - from).normalize_or_zero() * 3.5);
    play.driver = Some(Driver::along(way, 1.75));
    Ok((format!("The stand-in driver is going along behind {}.", play.game.people[leader].name), 0.3))
}

/// `football` and `football east` set the rover down on a goal line, looking
/// up the pitch. `football ball` puts the ball a metre off its nose.
/// `football kick 0.16` holds two of them still from the side, that many
/// seconds into a kick and into being pleased about it.
fn football(play: &mut Play, cmd: &Cmd) -> Reply {
    use tango_core::people::{Act, Doing, heading_to, kickabout::HALF};
    let east = cmd.word(1) == Some("east");
    let near = |m: &&tango_core::people::kickabout::Match| (m.pitch.centre.x > 4500.0) == east || m.pitch.centre.distance(play.game.rover.pos.xz()) < 40.0;
    let pitch = play.game.kickabouts.all.iter().filter(near).min_by(|a, b| {
        let far = |m: &tango_core::people::kickabout::Match| m.pitch.centre.distance(play.game.rover.pos.xz());
        far(a).total_cmp(&far(b))
    });
    let pitch = pitch.ok_or("no pitch here")?.pitch;
    let ball = tango_core::island::tagged(&play.game.items, pitch.ball).ok_or("the ball is gone")?;
    let on = |world: &tango_core::world::World, at: Vec2, up: f32| Vec3::new(at.x, world.height(at.x, at.y) + up, at.y);
    match cmd.word(1) {
        Some("ball") => {
            let ahead = play.game.rover.forward().xz().normalize_or(Vec2::X);
            let at = on(&play.game.world, play.game.rover.pos.xz() + ahead * 1.2, 0.12);
            play.game.items[ball].pos = at;
            play.game.items[ball].kick(Vec3::ZERO);
            Ok(("The ball is off the nose.".into(), 0.3))
        }
        Some("kick") => {
            let t = cmd.number(2).unwrap_or(0.16);
            let playing = |p: &tango_core::people::Resident| p.game.is_some() || p.doing == Doing::At(Act::Football);
            let two: Vec<usize> = (0..play.game.people.len()).filter(|&i| playing(&play.game.people[i]) && play.game.people[i].at().distance(pitch.centre) < 40.0).take(2).collect();
            let [a, b] = two[..] else { return Err("nobody is playing at this hour".into()) };
            for (i, side, doing) in [(a, -0.8, Doing::Kicking(t)), (b, 0.8, Doing::Cheering(t))] {
                let at = on(&play.game.world, pitch.at(Vec2::new(side, 0.0)), 0.0);
                let p = &mut play.game.people[i];
                (p.pos, p.heading, p.speed, p.doing) = (at, heading_to(pitch.along), 0.0, doing);
            }
            let boot = on(&play.game.world, pitch.at(Vec2::new(-0.45, 0.05)), 0.11);
            play.game.items[ball].pos = boot;
            let target = on(&play.game.world, pitch.centre, 0.6);
            let side = pitch.along.perp() * 3.6;
            play.shot = Some(crate::Shot { eye: target + Vec3::new(side.x, 0.35, side.y), target, fov: 0.6 });
            play.paused = true;
            Ok(("Held it there. `resume` lets them go.".into(), 0.05))
        }
        _ => {
            hands_off(play);
            play.game.place_rover(pitch.at(Vec2::new(-HALF.x - 1.0, 2.6)), heading_to(pitch.along));
            Ok(("Rover set down at the end of the pitch.".into(), 0.5))
        }
    }
}

/// `cabbage NAME` puts them on the slope below the stall on their way home
/// with one. `cabbage NAME drop` does the same, and it gets away from them.
/// Add `block` and the rover is stood across the way it is going.
fn cabbage(play: &mut Play, cmd: &Cmd) -> Reply {
    use tango_core::people::{Doing, heading_to, shopping};
    let name = cmd.word(1).ok_or("cabbage NAME [drop | block]")?;
    let (_, tag, ..) = shopping::SHOPPERS.into_iter().find(|s| s.0.eq_ignore_ascii_case(name)).ok_or("they do not shop")?;
    let who = play.game.people.iter().position(|p| p.name.eq_ignore_ascii_case(name)).ok_or("they are not here")?;
    let item = tango_core::island::tagged(&play.game.items, tag).ok_or("there are no cabbages")?;
    play.game.shopping.hand(&mut play.game.people[who], &mut play.game.items[item], &play.game.world);
    let (at, name) = (play.game.people[who].at(), play.game.people[who].name);
    if !matches!(cmd.word(2), Some("drop" | "block")) {
        return Ok((format!("{name} is on the way home with a cabbage."), 0.3));
    }
    for _ in 0..1200 {
        play.game.people[who].slip();
        play.game.tick(&Default::default(), 1.0 / 60.0);
        if play.game.people[who].doing == Doing::Chasing {
            break;
        }
    }
    hands_off(play);
    let (pos, on) = (play.game.items[item].pos.xz(), play.game.items[item].vel.xz().normalize_or(Vec2::Y));
    if cmd.word(2) == Some("block") {
        play.game.place_rover(pos + on * 4.0, heading_to(on.perp()));
    } else {
        // Beside the way it is going, looking back up at them.
        let stand = pos + on * 9.0 + on.perp() * 3.0;
        play.game.place_rover(stand, heading_to(at - stand));
    }
    Ok((format!("{name}'s cabbage has got away."), 0.05))
}

/// Set the rover down on the sand above the raft, some metres back from the water.
fn otters(play: &mut Play, cmd: &Cmd) -> Reply {
    let shore = play.game.otters.as_ref().ok_or("no otters here")?.cove.shore;
    hands_off(play);
    play.game.place_rover(shore - Vec2::Y * cmd.number(1).unwrap_or(2.5), std::f32::consts::PI);
    Ok(("Rover set down above the raft.".into(), 1.0))
}
