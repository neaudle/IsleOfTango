// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Hot water down the hill, and the neighbours it brings
//! (`simmer.rs`, `island/simmer.rs`).

use crate::new_game;
use super::save::resume;
use tango_core::game::Game;
use tango_core::game::save::snapshot;
use tango_core::glam::{Vec2, Vec3Swizzles};
use tango_core::island::simmer::{BATH, SEATS, seat};
use tango_core::people::Act;
use tango_core::people::news::Deed;
use tango_core::rover::Controls;
use tango_core::simmer::soaking;

/// The rover well out of it, and the weather holding.
fn at_hour(hour: f64) -> Game {
    let mut game = new_game();
    game.place_rover(Vec2::new(2300.0, 2300.0), 0.0);
    game.force_sky(Some(tango_core::weather::Sky::FAIR));
    game.clock = (3.0 * 24.0 + hour) * 3600.0;
    game.gather();
    game.look_up();
    game
}

fn wait(game: &mut Game, seconds: f32) {
    for _ in 0..(seconds * 20.0) as usize {
        game.tick(&Controls::default(), 0.05);
    }
}

fn until(game: &mut Game, most: f32, what: &str, so: impl Fn(&Game) -> bool) {
    for _ in 0..(most * 2.0) as usize {
        if so(game) {
            return;
        }
        wait(game, 0.5);
    }
    let going: Vec<_> = game.simmer.bathers.iter().map(|b| (game.people[b.who].name, game.people[b.who].doing, game.people[b.who].at(), b.since)).collect();
    panic!("not {what} after {most} s: {going:?}");
}

#[test]
fn neighbours_who_see_the_steam_come_up_and_sit_round_it_and_tell_the_rest() {
    let mut game = at_hour(17.5);
    until(&mut game, 240.0, "in it", |g| g.simmer.bathers.iter().any(|b| b.since.is_some()));
    until(&mut game, 240.0, "company", |g| g.simmer.bathers.iter().filter(|b| b.since.is_some()).count() >= 2);
    let sat: Vec<usize> = game.simmer.bathers.iter().filter(|b| b.since.is_some()).map(|b| b.who).collect();
    for &i in &sat {
        let p = &game.people[i];
        let body = p.sat(0.0).unwrap();
        assert!((1.2..1.75).contains(&p.at().distance(BATH)), "{} sits at {}", p.name, p.at());
        assert!(body.head().y > game.world.height(BATH.x, BATH.y) + 0.6, "{}", p.name);
    }
    until(&mut game, 200.0, "told", |g| {
        let by = |i: &usize| g.people[*i].news.iter().any(|n| n.deed == Deed::Soaked && sat.contains(&n.who) && n.who != *i);
        (0..g.people.len()).any(|i| by(&i))
    });
    // They go home in the end, and not one of them stays the night.
    until(&mut game, 700.0, "gone home", |g| g.simmer.bathers.is_empty() && (g.minute_of_day() > 1385.0 || g.minute_of_day() < 330.0));
    assert!(sat.iter().all(|&i| game.simmer.been.contains(&i)));
}

#[test]
fn hot_water_does_tired_feet_good() {
    let mut game = at_hour(14.0);
    let oskar = game.people.iter().position(|p| !p.young && p.house.is_some()).unwrap();
    let sit = |game: &mut Game| {
        assert!(game.go_bathing(oskar));
        let k = game.simmer.bathers.iter().find(|b| b.who == oskar).unwrap().seat;
        let at = seat(k).0 + (seat(k).0 - BATH).normalize() * 0.4;
        let world = game.world.apart();
        game.people[oskar].stand_at(&world, at);
        game.simmer.weary[oskar] = 1.0;
    };
    sit(&mut game);
    until(&mut game, 12.0, "in it", |g| soaking(&g.people[oskar]));
    wait(&mut game, 30.0);
    assert!(game.simmer.weary[oskar] < 0.75, "{}", game.simmer.weary[oskar]);
    // Half way through, it is all still there after a night's sleep of ours.
    let back = resume(&snapshot(&game).unwrap()).unwrap();
    assert!(soaking(&back.people[oskar]) && back.simmer.flume.is_some() && back.simmer.busy(oskar));
    until(&mut game, 200.0, "done", |g| !g.simmer.busy(oskar));
    until(&mut game, 5.0, "out of it", |g| g.people[oskar].act() != Some(Act::Soak));
}


#[test]
fn nobody_shares_a_seat_or_sits_under_the_spout() {
    let mut game = at_hour(15.0);
    let grown: Vec<usize> = (0..game.people.len()).filter(|&i| !game.people[i].young).take(SEATS + 1).collect();
    let took: Vec<bool> = grown.iter().map(|&i| game.go_bathing(i)).collect();
    assert_eq!(took.iter().filter(|t| **t).count(), SEATS);
    let flume = game.simmer.flume.unwrap();
    let spout = flume.at(flume.long, 0.0, 0.0);
    for k in 0..SEATS {
        assert!(seat(k).1.distance(Vec2::new(spout.x, spout.z)) > 0.7, "seat {k}");
        assert!((0..k).all(|j| seat(k).1.distance(seat(j).1) > 0.9));
        let stand = seat(k).0;
        assert!(!game.world.obstacles.iter().any(|o| o.centre.xz().distance(stand) < 0.5), "seat {k}");
    }
}
