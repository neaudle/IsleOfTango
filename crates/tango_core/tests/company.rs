// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Neighbours round for supper (`supper.rs`), and what they go home knowing.

use crate::new_game;
use tango_core::game::Game;
use tango_core::game::save::{resume, snapshot};
use tango_core::glam::Vec2;
use tango_core::pasts::Event;
use tango_core::people::Doing;
use tango_core::people::news::{Deed, News};
use tango_core::rover::Controls;
use tango_core::supper::Pot;
use tango_core::weather::Sky;

/// Just before supper on a dry day, everybody at home, and this much fish in at Orla's.
fn dusk(kg: f32) -> (Game, usize) {
    let mut game = new_game();
    game.place_rover(Vec2::new(2300.0, 2300.0), 0.0);
    game.force_sky(Some(Sky::FAIR));
    game.clock = (3.0 * 24.0 + 16.95) * 3600.0;
    game.gather();
    game.look_up();
    let house = game.people.iter().find(|p| p.name == "Orla").unwrap().house.unwrap();
    game.supper.pots.insert(house, Pot::of(kg));
    (game, house)
}

fn run(game: &mut Game, seconds: f32) {
    for _ in 0..(seconds * 20.0) as usize {
        game.tick(&Controls::default(), 0.05);
    }
}

fn until(game: &mut Game, most: f32, what: &str, so: impl Fn(&Game) -> bool) {
    for _ in 0..(most * 2.0) as usize {
        if so(game) {
            return;
        }
        run(game, 0.5);
    }
    let out: Vec<_> = (0..game.people.len()).filter(|&i| game.round(i)).map(|i| (game.people[i].name, game.people[i].doing)).collect();
    panic!("not {what} after {most} s: {out:?}, {:?}", game.supper.pots);
}

fn at_table(game: &Game, house: usize) -> Vec<usize> {
    game.guests(house).filter(|&i| game.people[i].doing == Doing::Indoors).collect()
}

#[test]
fn fish_enough_for_company_brings_the_neighbours_round_and_they_go_home_friends() {
    let (mut game, house) = dusk(6.0);
    let orla = game.people.iter().position(|p| p.name == "Orla").unwrap();
    let good = News { who: orla, deed: Deed::Helped, at: game.people[orla].pos, when: game.clock };
    game.people[orla].news.put_about(good);
    until(&mut game, 240.0, "at the table", |g| !at_table(g, house).is_empty() && at_table(g, house).len() == g.guests(house).count());
    let came = at_table(&game, house);
    assert!(came.len() <= Pot::of(6.0).seats());
    let words = |g: &Game, i: usize| g.people[i].news.words(orla);
    let before: Vec<u32> = came.iter().map(|&i| words(&game, i)).collect();
    // What the rover did for one house is known in another by morning.
    assert!(came.iter().all(|&i| game.people[i].news.rover() == Some(true)));
    game.clock = (3.0 * 24.0 + 21.6) * 3600.0;
    until(&mut game, 240.0, "gone home", |g| came.iter().all(|&i| g.people[i].guest.is_none() && g.people[i].doing == Doing::Indoors));
    assert!(came.iter().zip(before).all(|(&i, was)| words(&game, i) == was + 1));
    assert!(game.supper.pots.is_empty(), "and it is all gone");
    assert_eq!(game.pasts.of_house(house).last().unwrap().event, Event::CameRound { more: came.len() - 1 });
}

#[test]
fn nobody_goes_round_without_a_supper_to_go_to_or_in_the_rain() {
    let (mut game, _) = dusk(6.0);
    game.supper.pots.clear();
    run(&mut game, 40.0);
    assert!((0..game.people.len()).all(|i| !game.round(i)));
    let (mut game, house) = dusk(6.0);
    game.force_sky(Some(Sky { rain: 0.8, ..Sky::FAIR }));
    run(&mut game, 40.0);
    assert_eq!(game.guests(house).count(), 0);
}

#[test]
fn a_supper_goes_on_where_it_was_saved() {
    let (mut game, house) = dusk(6.0);
    until(&mut game, 240.0, "on their way", |g| g.guests(house).next().is_some());
    let mut again = resume(&snapshot(&game).unwrap()).unwrap();
    assert_eq!(again.guests(house).collect::<Vec<_>>(), game.guests(house).collect::<Vec<_>>());
    run(&mut game, 5.0);
    run(&mut again, 5.0);
    assert!(snapshot(&game).unwrap() == snapshot(&again).unwrap());
}
