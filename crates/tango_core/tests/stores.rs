// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Jobs pay into the stores book.

use tango_core::board::Job;
use tango_core::game::Game;
use tango_core::glam::Vec2;
use tango_core::island;
use tango_core::rover::Controls;

fn run(game: &mut Game, seconds: f32) {
    for _ in 0..(seconds * 60.0) as usize {
        game.tick(&Controls::default(), 1.0 / 60.0);
    }
}

fn yard() -> Game {
    let mut game = crate::new_game();
    run(&mut game, 1.5);
    assert!(game.at_post());
    game
}

#[test]
fn a_harder_job_pays_more_and_every_job_pays() {
    let game = crate::new_game();
    let jobs: Vec<Job> = island::Town::ALL.into_iter().flat_map(|t| game.nails(t)).collect();
    for &job in &jobs {
        println!("{job:?} {:?} {}", game.trip(job), game.pay(job));
        assert!((1..=15).contains(&game.pay(job)));
    }
    let pays = |k: usize| game.pay(Job::Run(k));
    assert!(pays(island::FISH_RUN) < pays(island::FUEL_RUN));
    assert!(pays(island::FISH_RUN) < pays(island::OIL_RUN));
    // A round of everybody's regular loads is worth having.
    let round: u32 = (0..game.runs.all.len()).map(pays).sum();
    assert!(round >= 8, "{round}");
}

#[test]
fn an_errand_is_paid_for_once_even_across_a_save() {
    let mut game = yard();
    let k = (0..game.errands.len()).find(|k| game.errands[*k].sign.is_some()).unwrap();
    let pay = game.pay(Job::Errand(k));
    game.errands[k].delivered = Some(game.clock);
    run(&mut game, 2.5);
    assert_eq!(game.stores.credit, pay);
    let mut again = crate::new_game();
    again.load(&game.save()).unwrap();
    run(&mut again, 2.5);
    assert_eq!(again.stores.credit, pay);
}

#[test]
fn whoever_pays_says_so_if_the_rover_is_there_to_hear() {
    let mut game = yard();
    let k = (0..game.errands.len()).find(|k| game.errands[*k].sign.is_some()).unwrap();
    let who = game.errands[k].who;
    let by = game.people[who].at() + Vec2::new(2.0, 0.0);
    game.place_rover(by, 0.0);
    game.errands[k].delivered = Some(game.clock);
    run(&mut game, 1.5);
    let said = game.aside(who).expect("told as it is paid").words;
    assert!(said.contains(&format!("{} in the stores book", game.stores.credit)), "{said}");
    run(&mut game, 6.0);
    assert!(game.aside(who).is_none_or(|a| a.words != said));
}
