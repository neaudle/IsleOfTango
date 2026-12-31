// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Neighbours going round to see one another (`calls.rs`).

use crate::new_game;
use super::save::resume;
use tango_core::calls::Stage;
use tango_core::game::Game;
use tango_core::game::save::snapshot;
use tango_core::glam::Vec2;
use tango_core::pasts::{Event, Hand};
use tango_core::people::Doing;
use tango_core::people::news::{Deed, News};
use tango_core::rover::Controls;

/// Eleven in the morning, dry, and the rover well out of it.
fn morning() -> Game {
    let mut game = new_game();
    game.place_rover(Vec2::new(2300.0, 2300.0), 0.0);
    game.force_sky(Some(tango_core::weather::Sky::FAIR));
    // Nobody is away at the swing, or sitting down somewhere.
    game.swing.hung = None;
    no_seats(&mut game);
    game.clock = (3.0 * 24.0 + 11.0) * 3600.0;
    game.gather();
    game.look_up();
    game
}

/// Nowhere to go and sit down, until the island is opened again.
fn no_seats(game: &mut Game) {
    game.sitting.places.iter_mut().for_each(|p| p.seats.clear());
}

fn until(game: &mut Game, most: f32, what: &str, so: impl Fn(&Game) -> bool) {
    for _ in 0..(most * 20.0) as usize {
        if so(game) {
            return;
        }
        game.tick(&Controls::default(), 0.05);
    }
    panic!("not {what} after {most} s: {:?}", game.calls);
}

/// The two grown-ups from different houses who live nearest each other, both of them in.
fn neighbours(game: &Game) -> (usize, usize) {
    let fit = |i: &usize| !game.people[*i].young && !game.people[*i].outdoors() && game.people[*i].house.is_some() && !game.engaged(*i);
    let all: Vec<usize> = (0..game.people.len()).filter(fit).collect();
    let pairs = all.iter().flat_map(|&i| all.iter().map(move |&k| (i, k))).filter(|&(i, k)| game.people[i].house != game.people[k].house);
    let far = |(i, k): (usize, usize)| game.people[i].door.distance(game.people[k].door);
    pairs.min_by(|a, b| far(*a).total_cmp(&far(*b))).unwrap()
}

fn tale(game: &Game, who: usize, deed: Deed) -> News {
    News { who, deed, at: game.people[who].pos, when: game.clock }
}

#[test]
fn a_neighbour_knocks_and_hears_all_about_it_and_both_go_in_again() {
    let mut game = morning();
    let (a, b) = neighbours(&game);
    let fell = tale(&game, b, Deed::Fell);
    assert!(game.go_calling(a, b, fell));
    let house = game.people[b].house.unwrap();
    until(&mut game, 120.0, "at the door", |g| g.calls.by(a).is_some_and(|c| c.stage == Stage::Knocking));
    // Closed and opened again on the doorstep, it goes on.
    let mut game = resume(&snapshot(&game).unwrap()).unwrap();
    no_seats(&mut game);
    assert!(!game.people[b].outdoors(), "nobody comes out before there is a knock");
    until(&mut game, 20.0, "talking", |g| g.people[a].talk.is_some_and(|t| t.with == b && !t.mine));
    assert!(game.people[a].pos.distance(game.people[b].pos) < 3.1);
    until(&mut game, 200.0, "over", |g| g.calls.by(a).is_none());
    assert!(game.people[a].news.iter().any(|n| n.who == b && n.deed == Deed::Fell), "they heard it from {}", game.people[b].name);
    assert!(game.people[a].news.words(b) > 0 && game.people[b].news.words(a) > 0);
    assert!(game.pasts.of_house(house).iter().any(|p| p.event == Event::Called && p.by == Hand::Person(a)));
    until(&mut game, 120.0, "home", |g| [a, b].iter().all(|&i| g.people[i].doing == Doing::Indoors || g.engaged(i)));
}

#[test]
fn with_nobody_in_they_wait_a_while_and_go_home_again() {
    let mut game = morning();
    let (a, b) = neighbours(&game);
    let house = game.people[b].house;
    let world = game.world.clone();
    for p in game.people.iter_mut().filter(|p| p.house == house) {
        // A long way off, with all the way home still to walk.
        p.stand_at(&world, Vec2::new(2700.0, 2300.0));
    }
    let own = tale(&game, a, Deed::Blown);
    assert!(game.go_calling(a, b, own));
    until(&mut game, 60.0, "waiting", |g| g.calls.by(a).is_some_and(|c| c.stage == Stage::Waiting));
    until(&mut game, 14.0, "given up", |g| g.calls.by(a).is_none());
    assert!(game.people[a].shrug > 0.0 && game.people[a].drawn.is_none());
}

#[test]
fn word_that_a_neighbour_was_hurt_brings_somebody_round() {
    let mut game = morning();
    let (a, b) = neighbours(&game);
    assert!(game.calls.all.is_empty(), "nobody goes for no reason");
    let hurt = tale(&game, b, Deed::Knocked);
    game.people[a].news.put_about(hurt);
    until(&mut game, 30.0, "on the way", |g| g.calls.by(a).is_some());
    let call = *game.calls.by(a).unwrap();
    assert!(call.worried() && call.on == b, "{} was off to {}", game.people[a].name, game.people[call.on].name);
}

#[test]
fn there_is_room_to_wait_at_every_door() {
    let game = morning();
    let broad = game.people.iter().max_by(|a, b| a.build.bulk.total_cmp(&b.build.bulk)).unwrap();
    let houses: std::collections::BTreeSet<usize> = game.people.iter().filter_map(|p| p.house).collect();
    let bad: Vec<&str> = houses.into_iter().filter(|&h| !broad.can_stand(&game.world, game.waits_at(h))).map(|h| game.house_name(h)).collect();
    assert!(bad.is_empty(), "nowhere to stand at {bad:?}");
}
