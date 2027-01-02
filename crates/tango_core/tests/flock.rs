// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The sheep at Woolgather, driven and led with nothing but a rover's pedals and wheel, and the lamb
//! that Chompy has to go and get.

use crate::test_island::{game_at, new_world};
use tango_core::cargo::on_rack;
use tango_core::chompy::Task;
use tango_core::flock::{Doing, KEEPER, LAMB, STRAYS, Sort};
use tango_core::game::{Driver, Game};
use tango_core::glam::{Vec2, Vec3, Vec3Swizzles};
use tango_core::island::woolgather::{FOLD, GRASS, inside, mouth};
use tango_core::island::{self, tagged};
use tango_core::rover::Controls;

fn wait(game: &mut Game, seconds: f32) {
    for _ in 0..(seconds * 60.0) as usize {
        game.tick(&Controls::default(), 1.0 / 60.0);
    }
}

/// On the gas towards a spot, at no more than this, round anything that stands in the way.
fn steer(game: &mut Game, to: Vec2, cruise: f32) {
    let mut driver = Driver::along(vec![to], cruise);
    let input = driver.controls(&game.rover);
    game.tick(&input, 1.0 / 60.0);
}

fn rover(game: &Game) -> Vec2 {
    game.rover.pos.xz()
}

#[test]
fn a_rover_behind_them_drives_them_into_the_fold_and_they_are_shorn() {
    let mut game = game_at(GRASS + Vec2::new(0.0, 32.0), 0.0);
    game.force_sky(Some(tango_core::weather::Sky::FAIR));
    let all = game.flock.as_ref().unwrap().there().count();
    let (mut took, mut round, mut stuck, mut back) = (None, true, 0, 0);
    let gate = mouth() + Vec2::Y * 2.0;
    for frame in 0..60 * 420 {
        let flock = game.flock.as_ref().unwrap();
        if flock.folded.is_some() {
            took = Some(frame as f32 / 60.0);
            break;
        }
        // The way a dog does it: round behind them at a distance, then up behind them slowly.
        // With most of them in, back off and let the rest think of it themselves.
        if flock.inside() * 2 > all {
            steer(&mut game, mouth() + Vec2::new(0.0, 21.0), 3.0);
            continue;
        }
        let out: Vec<Vec2> = flock.there().filter(|(_, s)| !inside(s.pos, 0.0)).map(|(_, s)| s.pos).collect();
        let middle = out.iter().sum::<Vec2>() / out.len() as f32;
        let last = out.iter().copied().max_by(|a, b| a.distance(gate).total_cmp(&b.distance(gate))).unwrap();
        let target = if last.distance(middle) > 9.0 { last } else { middle };
        // At the walls there is only one way to push.
        let down = if target.distance(gate) < 9.0 { Vec2::Y } else { (target - gate).normalize() };
        let at = rover(&game);
        let (behind, aside) = ((at - target).dot(down), (at - target).dot(down.perp()));
        if behind > 7.0 && aside.abs() < behind * 0.4 {
            round = false;
        } else if behind < 1.0 || aside.abs() > behind * 1.3 {
            round = true;
        }
        stuck = if game.rover.vel.length() < 0.15 { stuck + 1 } else { 0 };
        if stuck > 90 {
            (stuck, back) = (0, 100);
        }
        if back > 0 {
            back -= 1;
            game.tick(&Controls { throttle: -0.6, ..Default::default() }, 1.0 / 60.0);
        } else if round {
            let to = if behind < 6.0 && aside.abs() < 9.0 { target + down * 9.0 + down.perp() * 15.0 * aside.signum() } else { target + down * 15.0 };
            steer(&mut game, to, 3.5);
        } else {
            steer(&mut game, at + (target - at).normalize() * 12.0, 1.8);
        }
        if frame % 1800 == 0 {
            let f = game.flock.as_ref().unwrap();
            println!("{} s: {} of {all} in, middle {middle}, rover {at}, round {round}", frame / 60, f.inside());
        }
        assert!(game.flock.as_ref().unwrap().there().all(|(_, s)| s.pos.is_finite() && game.world.dry(s.pos.x, s.pos.y)));
    }
    for (i, s) in game.flock.as_ref().unwrap().there().filter(|(_, s)| !inside(s.pos, 0.0)) {
        println!("{i} {:?} is out at {} doing {:?}", s.sort, s.pos - FOLD, s.doing);
    }
    println!("in after {took:?} s");
    assert!(took.is_some(), "only {} of {all} went in", game.flock.as_ref().unwrap().inside());
    // Left to themselves they stay in, and the keeper gets to them.
    assert_eq!(game.flock.as_ref().unwrap().fleece(game.clock), 1.0);
    game.place_rover(island::START, island::START_HEADING);
    wait(&mut game, 200.0);
    let flock = game.flock.as_ref().unwrap();
    assert!(flock.fleece(game.clock) < 0.05 && flock.inside() == flock.there().count(), "{} in", flock.inside());
}

#[test]
fn a_fast_rover_scatters_them_and_hurts_nobody() {
    let mut game = game_at(GRASS + Vec2::new(0.0, 36.0), 0.0);
    let spread = |game: &Game| {
        let f = game.flock.as_ref().unwrap();
        f.there().map(|(_, s)| s.pos.distance(f.middle())).sum::<f32>()
    };
    let (before, mut ran) = (spread(&game), 0);
    for _ in 0..60 * 9 {
        steer(&mut game, GRASS - Vec2::Y * 25.0, 9.0);
        ran = ran.max(game.flock.as_ref().unwrap().there().filter(|(_, s)| s.doing == Doing::Running).count());
    }
    println!("ran {ran}, spread {before} to {}", spread(&game));
    assert!(ran > 8);
    game.place_rover(island::START, island::START_HEADING);
    wait(&mut game, 60.0);
    assert!(game.flock.as_ref().unwrap().there().all(|(_, s)| s.doing != Doing::Running && !game.rover.pos.xz().abs_diff_eq(s.pos, 1.0)));
}

#[test]
fn the_old_ewe_follows_a_rover_that_creeps_away_and_the_rest_follow_her() {
    let mut game = game_at(GRASS + Vec2::new(0.0, 32.0), 0.0);
    let bell = game.flock.as_ref().unwrap().all[0].pos;
    game.place_rover(bell + Vec2::new(6.0, 0.0), 1.57);
    wait(&mut game, 8.0);
    let near = |game: &Game| game.flock.as_ref().unwrap().all[0].pos.distance(rover(game));
    println!("she came to {} m", near(&game));
    assert!(near(&game) < 3.0);
    let (from, were) = (rover(&game), game.flock.as_ref().unwrap().middle());
    for _ in 0..60 * 30 {
        steer(&mut game, from + Vec2::new(40.0, 4.0), 0.9);
    }
    let middle = game.flock.as_ref().unwrap().middle();
    println!("rover went {}, she is {} m off, flock went {}", rover(&game).distance(from), near(&game), middle.distance(were));
    assert!(near(&game) < 6.0 && middle.x > were.x + 8.0);
}

#[test]
fn the_ram_sees_off_a_rover_that_parks_by_him_once() {
    let mut game = game_at(GRASS + Vec2::new(0.0, 32.0), 0.0);
    let ram = game.flock.as_ref().unwrap().all[1];
    assert_eq!(ram.sort, Sort::Ram);
    game.place_rover(ram.pos + Vec2::new(4.0, 0.5), 0.0);
    let (at, mut shoved, mut knocks) = (rover(&game), 0.0_f32, 0);
    for _ in 0..60 * 40 {
        let was = game.rover.vel;
        wait(&mut game, 1.01 / 60.0);
        if game.rover.vel.distance(was) > 0.8 {
            println!("knock {} up {}", game.rover.vel - was, game.rover.up().y);
        }
        knocks += (game.rover.vel.distance(was) > 0.8) as u32;
        shoved = shoved.max(rover(&game).distance(at));
    }
    println!("shoved {shoved} m, {knocks} knocks, up {}", game.rover.up().y);
    assert!(game.rover.up().y > 0.7, "it turned the rover over");
    assert!(knocks >= 1 && shoved > 0.3 && shoved < 6.0, "{knocks} knocks, {shoved} m");
}

#[test]
fn chompy_takes_the_lamb_home_by_road_and_it_runs_to_the_others() {
    let mut game = game_at(STRAYS[0] + Vec2::new(-0.2, 1.1), 0.0);
    game.force_sky(Some(tango_core::weather::Sky::FAIR));
    let lamb = tagged(&game.items, LAMB).unwrap();
    assert_eq!(game.stray_lamb(), Some(lamb));
    wait(&mut game, 1.0);
    game.arm.chompy.start(Task::Fetch(lamb));
    wait(&mut game, 2.5);
    assert!(game.arm.held.is_some_and(|h| h.item == lamb), "{:?} at {}, rover {}", game.arm.chompy, game.items[lamb].pos, game.rover.pos);
    let at = on_rack(&game.rover, game.items[lamb].half) + Vec3::Y * 0.02;
    game.arm.chompy.start(Task::Lay(at));
    wait(&mut game, 2.5);
    assert!(game.arm.held.is_none() && game.aboard(lamb), "{:?}", game.arm.chompy);
    let mut driver = Driver::to(&game.world, &game.rover, mouth() + Vec2::new(0.0, 9.5), 5.0);
    for _ in 0..60 * 90 {
        let input = driver.controls(&game.rover);
        game.tick(&input, 1.0 / 60.0);
        if driver.arrived() {
            break;
        }
    }
    println!("drove to {}, lamb aboard {}", rover(&game), game.aboard(lamb));
    assert!(driver.arrived() && game.aboard(lamb) && game.stray_lamb().is_some(), "{}", game.items[lamb].pos);
    wait(&mut game, 1.0);
    game.arm.chompy.start(Task::Fetch(lamb));
    wait(&mut game, 2.5);
    let side = game.rover.pos + game.rover.rot * Vec3::new(0.75, 0.0, -0.1);
    let down = Vec3::new(side.x, game.world.height(side.x, side.z) + game.items[lamb].half.y + 0.02, side.z);
    game.arm.chompy.start(Task::Lay(down));
    wait(&mut game, 5.0);
    println!("stray {:?}, lamb item {}, held {:?}", game.stray_lamb(), game.items[lamb].pos, game.arm.held.is_some());
    assert_eq!(game.stray_lamb(), None);
    let flock = game.flock.as_ref().unwrap();
    let (_, me) = flock.there().find(|(_, s)| s.sort == Sort::Biscuit).unwrap();
    assert!(me.pos.distance(FOLD) < 30.0 && game.items[lamb].carried);
    // A day and a bit later it is off again, somewhere new.
    game.place_rover(Vec2::new(2146.0, 2770.0), 0.0);
    game.clock += 1.5 * tango_core::game::DAY;
    wait(&mut game, 1.0);
    assert_eq!(game.stray_lamb(), Some(lamb));
    assert!(game.items[lamb].pos.xz().distance(STRAYS[1]) < 1.0);
}

#[test]
fn hedda_asks_for_her_lamb_and_has_a_word_to_say_when_it_is_home() {
    use crate::asking::{call_by, until};
    let mut game = crate::new_game();
    game.force_sky(Some(tango_core::weather::Sky::FAIR));
    game.swing.hung = None;
    game.sitting.places.iter_mut().for_each(|p| p.seats.clear());
    game.clock = 5.0 * 86_400.0 + 10.0 * 3600.0;
    // Every wall sound: the lamb is all she could be short of, and she has no board to go for.
    game.siding.gaps.clear();
    game.gather();
    let who = game.people.iter().position(|p| p.name == KEEPER).unwrap();
    // Back from whatever she was carrying.
    wait(&mut game, 2.0);
    assert!(until(&mut game, 1200.0, |g| !g.people[who].outdoors()), "{:?} at {}", game.people[who].doing, game.people[who].at());
    println!("home at minute {}", game.minute_of_day());
    call_by(&mut game, who);
    crate::asking::ask(&mut game, who);
    let listed = |g: &Game| g.notebook().into_iter().find(|n| format!("{n:?}").contains("Biscuit"));
    assert!(until(&mut game, 60.0, |g| listed(g).is_some()), "{:?}, {:?}", game.asking.now, game.notebook());
    println!("{:?}", listed(&game));
    until(&mut game, 20.0, |g| g.asking.now.is_none());
    let lamb = game.stray_lamb().unwrap();
    let out = mouth() + Vec2::new(0.0, 9.0);
    game.place_rover(out, 0.0);
    let on = on_rack(&game.rover, game.items[lamb].half) + Vec3::Y * 0.01;
    game.items[lamb].stand(on, game.rover.rot);
    wait(&mut game, 1.5);
    assert!(game.aboard(lamb) && game.stray_lamb().is_some());
    let down = out + Vec2::new(1.2, 0.0);
    game.items[lamb].stand(Vec3::new(down.x, game.world.height(down.x, down.y) + 0.19, down.y), game.rover.rot);
    wait(&mut game, 3.0);
    assert!(game.stray_lamb().is_none());
    println!("{:?}", listed(&game));
    assert!(listed(&game).is_some_and(|n| n.2), "not crossed off");
    call_by(&mut game, who);
    assert!(until(&mut game, 60.0, |g| g.talk.now.as_ref().is_some_and(|s| s.text.contains("Biscuit's home"))), "she had nothing to say");
}

#[test]
fn every_place_a_lamb_gets_to_has_room_and_a_road_by_it() {
    let world = crate::shared_island();
    for at in STRAYS {
        assert!(world.dry(at.x, at.y) && world.slope_at(at.x, at.y) < 0.35, "{at} {}", world.slope_at(at.x, at.y));
        let off = world.roads.iter().flat_map(|r| &r.pts).map(|p| p.xz().distance(at)).fold(f32::MAX, f32::min);
        assert!(off < 30.0, "{at} is {off} m from any road");
        assert!(world.obstacles_near(at.x, at.y).all(|o| tango_core::touch::outside(o, Vec3::new(at.x, world.height(at.x, at.y) + 0.2, at.y)).0 > 0.3), "{at} is in something");
    }
}

#[test]
fn the_flock_is_kept_and_an_island_from_before_it_gets_one() {
    use tango_core::game::save;
    let mut game = game_at(GRASS + Vec2::new(0.0, 32.0), 0.0);
    wait(&mut game, 3.0);
    let data = save::snapshot(&game).unwrap();
    let (again, same) = save::reopen_with(&data, |_| new_world()).unwrap();
    assert!(same);
    let (a, b) = (game.flock.as_ref().unwrap(), again.flock.as_ref().unwrap());
    assert!(a.there().zip(b.there()).all(|((_, a), (_, b))| a.pos == b.pos && a.doing == b.doing));
    game.flock = None;
    game.items.retain(|i| i.tag != LAMB);
    let (old, _) = save::reopen_with(&save::snapshot(&game).unwrap(), |_| new_world()).unwrap();
    assert!(old.flock.is_some() && old.stray_lamb().is_some());
}
