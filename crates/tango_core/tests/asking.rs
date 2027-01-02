// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Asking the rover for something (`asking.rs`): who does, what they show it and what comes of it.

use crate::new_game;
use tango_core::asking::Help;
use tango_core::cargo::{ItemKind, on_rack};
use tango_core::game::Game;
use tango_core::glam::{Vec2, Vec3, Vec3Swizzles};
use tango_core::island;
use tango_core::people::ask::Beat;
use tango_core::people::{Doing, heading_to};
use tango_core::rover::Controls;
use tango_core::weather::Sky;

pub(super) fn wait(game: &mut Game, seconds: f32) {
    for _ in 0..(seconds * 60.0) as usize {
        game.tick(&Controls::default(), 1.0 / 60.0);
    }
}

pub(super) fn until(game: &mut Game, seconds: f32, done: impl Fn(&Game) -> bool) -> bool {
    (0..(seconds * 10.0) as usize).any(|_| {
        wait(game, 0.1);
        done(game)
    })
}

/// Mid morning on a dry day with every wall sound but one of this person's, and the board from it
/// lying somewhere down the road. Which board, and where the hole is.
pub(super) fn short(name: &str) -> (Game, usize, usize, Vec3) {
    let mut game = new_game();
    game.force_sky(Some(Sky::FAIR));
    // Nobody is away at the swing, or sitting down somewhere.
    game.swing.hung = None;
    game.sitting.places.iter_mut().for_each(|p| p.seats.clear());
    game.clock = 5.0 * 86_400.0 + 10.0 * 3600.0;
    game.siding.gaps.clear();
    game.gather();
    let who = game.people.iter().position(|p| p.name == name).unwrap();
    let house = game.people[who].house.unwrap();
    // Near the door, where a rover that stops for them is by the hole as well.
    let door = game.people[who].door;
    let bays = game.siding.bays.clone();
    let k = (0..bays.len()).filter(|&k| bays[k].house == house).min_by(|&a, &b| bays[a].put.at.xz().distance(door).total_cmp(&bays[b].put.at.xz().distance(door))).unwrap();
    let board = game.board_off(k, Vec3::ZERO).unwrap();
    // Every board there is, a long way from there.
    let far = Vec2::new(2907.0, 2560.0);
    for (n, i) in (0..game.items.len()).filter(|&i| game.items[i].kind == ItemKind::Plank && !game.items[i].carried).collect::<Vec<_>>().into_iter().enumerate() {
        let at = far + Vec2::new((n % 6) as f32, (n / 6) as f32 * 1.6);
        let y = game.world.height(at.x, at.y) + 0.1;
        game.items[i].stand(at.extend(y).xzy(), Default::default());
    }
    (game, who, board, bays[k].put.at)
}

/// Stood out in front of somebody's gate, looking at the door.
pub(super) fn call_by(game: &mut Game, who: usize) {
    let house = game.people[who].house.unwrap();
    let (door, by) = (game.people[who].door, game.waits_at(house));
    let at = by + (by - door).normalize() * 3.0;
    game.place_rover(at, heading_to(door - at));
}

pub(super) fn ask(game: &mut Game, who: usize) {
    let by = game.waits_at(game.people[who].house.unwrap());
    game.people[who].stand_at(&game.world, by);
    assert_eq!(game.help(who), Help::Needed);
    game.ask_to_help(who);
    assert_eq!(game.help(who), Help::Busy);
}

#[test]
fn somebody_short_of_a_board_shows_what_they_want_only_when_asked() {
    let (mut game, who, _, hole) = short("Greta");
    wait(&mut game, 20.0);
    assert!(game.asking.now.is_none(), "asking nobody");
    call_by(&mut game, who);
    ask(&mut game, who);
    assert!(until(&mut game, 25.0, |g| g.people.iter().any(|p| matches!(p.doing, Doing::Asking(_)))), "nobody came out: {:?}", game.asking.now);
    let asks = game.asking.now.unwrap().who;
    assert_eq!(game.people[asks].house, game.people[who].house);
    let (mut shaped, mut pointed) = (false, false);
    until(&mut game, 14.0, |_| false);
    // Again from the start, a step at a time: once told, it is not told again.
    assert!(game.asking.now.is_none() && !game.people[asks].outdoors() || game.people[asks].plea.is_none());
    wait(&mut game, 30.0);
    assert!(game.asking.now.is_none(), "asked twice over");

    let (mut game, who, _, _) = short("Greta");
    call_by(&mut game, who);
    ask(&mut game, who);
    for _ in 0..400 {
        wait(&mut game, 0.1);
        for p in &game.people {
            match p.beat() {
                Some(Beat::Shape(_)) => shaped = true,
                Some(Beat::Goes) => pointed |= p.points().is_some_and(|at| at.distance(hole) < 0.1),
                _ => {}
            }
        }
    }
    assert!(shaped && pointed, "shaped {shaped}, pointed {pointed}");
}

#[test]
fn asking_someone_with_no_request_is_optional_and_busy_people_are_left_alone() {
    let (mut game, who, ..) = short("Greta");
    game.siding.gaps.clear();
    call_by(&mut game, who);
    let by = game.waits_at(game.people[who].house.unwrap());
    game.people[who].stand_at(&game.world, by);
    assert_eq!(game.help(who), Help::AllGood);
    game.ask_to_help(who);
    assert_eq!(game.talk.now.as_ref().unwrap().who, who);
    assert_eq!(game.help(who), Help::Busy);
    game.ask_to_help(who);
    assert!(game.asking.now.is_none() && game.talk.notes.is_empty());
}

#[test]
fn bringing_one_gets_the_wall_mended() {
    let (mut game, who, board, _) = short("Greta");
    call_by(&mut game, who);
    ask(&mut game, who);
    until(&mut game, 30.0, |g| g.asking.now.is_some_and(|a| a.telling));
    until(&mut game, 14.0, |g| g.asking.now.is_none());
    // Off to get it, and back.
    let half = game.items[board].half;
    let at = on_rack(&game.rover, half);
    let rot = game.rover.rot;
    game.items[board].stand(at, rot);
    assert!(until(&mut game, 120.0, |g| g.siding.open().count() == 0), "still a hole: {:?}", game.asking.now);
    assert!(game.people.iter().any(|p| p.house == game.people[who].house && p.news.rover() == Some(true)), "and no thanks for it");
}

#[test]
fn they_only_know_of_what_they_have_seen() {
    let (mut game, who, board, _) = short("Greta");
    // Let everybody take in what there is, with all of it far off.
    wait(&mut game, 2.0);
    let house = game.people[who].house.unwrap();
    let by = game.waits_at(house);
    call_by(&mut game, who);
    ask(&mut game, who);
    assert!(until(&mut game, 30.0, |g| g.asking.now.is_some_and(|a| a.telling)));
    let asks = game.asking.now.unwrap().who;
    assert_eq!(game.people[asks].plea.unwrap().seen, None);

    // With one in the next street it is another matter.
    let (mut game, ..) = short("Greta");
    let at = next_street(&mut game, board, by);
    wait(&mut game, 2.0);
    call_by(&mut game, who);
    ask(&mut game, who);
    assert!(until(&mut game, 30.0, |g| g.asking.now.is_some_and(|a| a.telling)));
    let asks = game.asking.now.unwrap().who;
    let seen = game.people[asks].plea.unwrap().seen.expect("they walk past it every day");
    assert!(seen.xz().distance(at) < 2.0, "{seen} for {at}");
}

fn next_street(game: &mut Game, board: usize, by: Vec2) -> Vec2 {
    let at = (0..32).map(|k| by + Vec2::from_angle(k as f32 * 0.4) * 45.0).find(|p| game.world.dry(p.x, p.y) && game.world.slope_at(p.x, p.y) < 0.2).unwrap();
    let y = game.world.height(at.x, at.y) + 0.05;
    game.items[board].stand(at.extend(y).xzy(), Default::default());
    at
}

/// Force an update while the rover is away. Even the old gesture is unreadable.
fn updated(game: &Game) -> Game {
    use crate::save::{body, reopen, sealed};
    let saved = tango_core::game::save::snapshot(game).unwrap();
    let old = body(&saved).replace("asking:(now:None", "asking:(now:Some(Waving)");
    let (mut game, exact) = reopen(&sealed(&old)).unwrap();
    assert!(!exact && game.asking.now.is_none());
    // Restore the same quiet morning as in short().
    game.swing.hung = None;
    game.sitting.places.iter_mut().for_each(|p| p.seats.clear());
    game.force_sky(Some(Sky::FAIR));
    game
}

#[test]
fn the_household_remembers_sending_us_for_a_board_after_an_update() {
    let (mut game, who, board, hole) = short("Greta");
    call_by(&mut game, who);
    ask(&mut game, who);
    assert!(until(&mut game, 30.0, |g| g.asking.now.is_some_and(|a| a.telling)));
    assert!(until(&mut game, 14.0, |g| g.asking.now.is_none()));
    let mut game = updated(&game);
    assert!(!until(&mut game, 30.0, |g| g.asking.now.is_some_and(|a| g.people[a.who].house == g.people[who].house)));

    // The gate is beyond the distance at which an unsolicited board would be taken.
    let rack = on_rack(&game.rover, game.items[board].half);
    assert!((6.0..16.0).contains(&rack.distance(hole)));
    game.items[board].stand(rack, game.rover.rot);
    assert!(until(&mut game, 120.0, |g| g.siding.open().count() == 0));
}

#[test]
fn after_an_update_they_still_point_where_the_board_used_to_be() {
    let (mut game, who, board, _) = short("Greta");
    let away = game.items[board].pos;
    let by = game.waits_at(game.people[who].house.unwrap());
    let at = next_street(&mut game, board, by);
    wait(&mut game, 2.0);
    game.items[board].stand(away, Default::default());
    let mut game = updated(&game);
    call_by(&mut game, who);
    ask(&mut game, who);
    assert!(until(&mut game, 40.0, |g| g.people.iter().any(|p| {
        p.beat() == Some(Beat::Seen) && p.points().is_some_and(|seen| seen.xz().distance(at) < 2.0)
    })));
}

#[test]
fn nobody_comes_out_for_a_rover_that_has_done_them_harm() {
    let (mut game, who, board, _) = short("Greta");
    let bays = game.siding.bays.clone();
    let house = game.people[who].house.unwrap();
    // Straight at the same wall, and off with what comes down.
    let k = game.siding.open().next().unwrap().bay;
    let off = bays[k].put.at;
    let k = (0..bays.len()).filter(|&j| bays[j].house == house && bays[j].out.dot(bays[k].out) > 0.9 && j != k).min_by(|&a, &b| bays[a].put.at.y.total_cmp(&bays[b].put.at.y).then(bays[a].put.at.distance(off).total_cmp(&bays[b].put.at.distance(off)))).unwrap();
    let (at, out) = (bays[k].put.at, bays[k].out);
    game.place_rover(at.xz() + out.xz() * 1.5, heading_to(-out.xz()));
    game.rover.vel = -out * 9.0;
    wait(&mut game, 1.0);
    assert!(game.people.iter().any(|p| p.house == Some(house) && p.news.rover() == Some(false)), "nobody minded");
    let aside = game.items[board].pos;
    for i in (0..game.items.len()).filter(|&i| game.items[i].kind == ItemKind::Plank && !game.items[i].carried).collect::<Vec<_>>() {
        if game.items[i].pos.distance(at) < 40.0 {
            game.items[i].stand(aside + Vec3::Y * 0.3, Default::default());
        }
    }
    let minds: Vec<usize> = (0..game.people.len()).filter(|&i| game.people[i].house == Some(house) && game.people[i].news.rover() == Some(false)).collect();
    call_by(&mut game, who);
    for person in &minds { game.ask_to_help(*person); }
    for _ in 0..200 {
        wait(&mut game, 0.1);
        assert!(game.asking.now.is_none_or(|a| !minds.contains(&a.who)));
    }
}

#[test]
fn there_is_room_to_stand_outside_every_door() {
    let game = new_game();
    let broad = game.people.iter().max_by(|a, b| a.build.bulk.total_cmp(&b.build.bulk)).unwrap();
    let houses: std::collections::BTreeSet<usize> = game.people.iter().filter_map(|p| p.house).collect();
    let bad: Vec<&str> = houses.into_iter().filter(|&h| !broad.can_stand(&game.world, game.waits_at(h))).map(|h| game.house_name(h)).collect();
    assert!(bad.is_empty(), "nowhere to stand at {bad:?}");
}

#[test]
fn children_want_their_ball_back() {
    let mut game = new_game();
    game.force_sky(Some(Sky::FAIR));
    game.clock = 5.0 * 86_400.0 + 11.0 * 3600.0;
    game.gather();
    let ball = island::tagged(&game.items, "saltgrass-ball").unwrap();
    let green = island::pitches(&game.world)[0].centre;
    wait(&mut game, 5.0);
    // Two hundred metres up the hill with it.
    let y = game.world.height(2592.0, 2380.0) + 0.2;
    game.items[ball].stand(Vec3::new(2592.0, y, 2380.0), Default::default());
    assert!(game.items[ball].pos.xz().distance(green) > 80.0);
    let at = green + Vec2::new(4.0, 3.0);
    game.place_rover(at, heading_to(green - at));
    assert!(until(&mut game, 30.0, |g| g.kickabouts.all[0].lost()));
    let child = (0..game.people.len()).find(|&i| {
        if !game.people[i].young || game.people[i].door.distance(green) >= 320.0 { return false; }
        game.people[i].stand_at(&game.world, green);
        game.help(i) == Help::Needed
    }).unwrap();
    game.ask_to_help(child);
    assert!(game.asking.now.is_some_and(|a| a.telling));
    let asks = &game.people[game.asking.now.unwrap().who];
    assert!(asks.young && asks.plea.unwrap().what == ItemKind::Ball);
}
