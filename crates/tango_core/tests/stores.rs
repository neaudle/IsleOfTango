// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Jobs pay into the stores book, and the book buys parts.

use std::sync::Arc;
use tango_core::board::Job;
use tango_core::cargo::{Item, ItemKind};
use tango_core::game::{DAY, Game};
use tango_core::glam::{Vec2, Vec3};
use tango_core::island;
use tango_core::kit::{Fitting, Spot};
use tango_core::panel::{HOLES, Lead};
use tango_core::rover::Controls;
use tango_core::world::{Surface, World};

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

/// Parked in the depot, where what it sells stands on the counter.
fn shop() -> Game {
    let mut game = crate::new_game();
    let hall = game.world.plots.halls[0];
    game.place_rover(hall.centre, hall.yaw);
    run(&mut game, 1.5);
    assert!(game.at_post());
    game
}

fn tagged(game: &Game, tag: &str) -> usize {
    island::tagged(&game.items, tag).unwrap()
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
    // The meter box is a few loads away, and the motors not many more.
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

#[test]
fn a_part_is_paid_for_as_it_goes_on_and_only_once() {
    let mut game = shop();
    let i = tagged(&game, "kit-meters");
    assert!(game.bench_parts().contains(&i), "the spanners reach the counter");
    let price = game.owing(i).unwrap();
    game.stores.credit = price - 1;
    assert!(game.bench_put(i, Spot::On).is_err());
    assert_eq!((game.kit.has(Fitting::Meters), game.stores.credit), (false, price - 1));
    game.stores.credit = price + 2;
    game.bench_put(i, Spot::On).unwrap();
    assert_eq!((game.stores.credit, game.owing(i)), (2, None));
    // Off and on again costs nothing.
    game.bench_put(i, Spot::Ground).unwrap();
    game.bench_put(i, Spot::On).unwrap();
    assert_eq!(game.stores.credit, 2);
}

#[test]
fn a_meter_box_holds_three_more_meters_and_gives_them_up_with_it() {
    let mut game = shop();
    game.own_all();
    let i = tagged(&game, "kit-meters");
    assert!(game.wire(Lead::Watts, Some(HOLES)).is_err());
    game.bench_put(i, Spot::On).unwrap();
    game.wire(Lead::Watts, Some(HOLES)).unwrap();
    assert!(game.wire(Lead::Boost, Some(HOLES + 1)).is_err(), "it takes no switches");
    let mut again = crate::new_game();
    again.load(&game.save()).unwrap();
    run(&mut again, 0.5);
    assert_eq!(again.panel.hole_of(Lead::Watts), Some(HOLES));
    game.bench_put(i, Spot::Ground).unwrap();
    assert_eq!((game.panel.holes.len(), game.panel.hole_of(Lead::Watts)), (HOLES, None));
}

/// How far two seconds flat out from a standstill gets a cooler, and
/// how warm that makes the drive.
fn haul(motors: bool) -> (f32, f32) {
    let mut game = crate::all_wheels(yard());
    game.own_all();
    if motors {
        game.fit(Fitting::Motors);
    }
    let from = game.rover.odometer;
    for _ in 0..120 {
        game.tick(&Controls { throttle: 1.0, ..Default::default() }, 1.0 / 60.0);
    }
    (game.rover.odometer - from, game.rover.drive.temperature())
}

#[test]
fn the_haul_motors_pull_harder_and_run_hotter() {
    let (stock, cool) = haul(false);
    let (strong, hot) = haul(true);
    println!("stock {stock:.2} m {cool:.1} C, haul {strong:.2} m {hot:.1} C");
    assert!(strong > stock * 1.05, "{strong} m, {stock} m");
    assert!(hot > cool + 1.0);
}

/// How far up a paved bank rising `grade` a cooler gets in six seconds.
fn climbed(grade: f32, motors: bool) -> f32 {
    let world = Arc::new(World::bench(Surface::Asphalt, 0.0, -grade));
    let mut game = crate::all_wheels(Game::in_world(world, Vec2::new(1000.0, 1000.0), 0.0));
    if motors {
        game.items.push(Item::at(ItemKind::HaulMotors, game.rover.pos + Vec3::X * 3.0, game.rover.rot).tagged("kit-motors"));
        game.own_all();
        game.fit(Fitting::Motors);
        assert!(game.kit.has(Fitting::Motors));
    }
    run(&mut game, 1.0);
    let from = game.rover.pos.y;
    for _ in 0..360 {
        game.tick(&Controls { throttle: 1.0, ..Default::default() }, 1.0 / 60.0);
    }
    game.rover.pos.y - from
}

#[test]
fn the_haul_motors_walk_up_a_bank_the_old_ones_cannot() {
    let (stock, haul) = (climbed(0.5, false), climbed(0.5, true));
    assert!(stock < 0.0 && haul > 0.5, "stock {stock} m, haul {haul} m");
}

#[test]
fn an_unpaid_part_left_on_the_road_is_fetched_back_overnight() {
    let mut game = yard();
    let i = tagged(&game, "kit-motors");
    let home = game.items[i].home.0;
    let away = Vec2::new(home.x + 40.0, home.z + 90.0);
    game.items[i].pos = Vec3::new(away.x, game.world.height(away.x, away.y) + 0.1, away.y);
    game.place_rover(island::JETTY_CRADLE + Vec2::new(-60.0, 40.0), 0.0);
    game.clock = DAY + 3.0 * 3600.0;
    run(&mut game, 2.5);
    assert!(game.items[i].pos.distance(home) < 0.3);
}
