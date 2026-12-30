// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Jobs pay into the stores book, the book buys parts, and every workshop has
//! the same stores.

use std::sync::Arc;
use tango_core::board::Job;
use tango_core::cargo::{Item, ItemKind};
use tango_core::frame::Frame;
use tango_core::game::Game;
use tango_core::glam::{Vec2, Vec3};
use tango_core::island;
use tango_core::kit::{Fitting, Spot};
use tango_core::people::heading_to;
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

/// Parked in the depot, where the stores are.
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
    // Most parts are a few loads away, and the motors not many more.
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
    let i = tagged(&game, "kit-pump");
    assert!(game.bench_parts().contains(&i), "the spanners reach what is for sale");
    let price = game.owing(i).unwrap();
    game.stores.credit = price - 1;
    assert!(game.bench_put(i, Spot::On).is_err());
    assert_eq!((game.kit.has(Fitting::Pump), game.stores.credit), (false, price - 1));
    game.stores.credit = price + 2;
    game.bench_put(i, Spot::On).unwrap();
    assert_eq!((game.stores.credit, game.owing(i)), (2, None));
    // Off and on again costs nothing.
    game.bench_put(i, Spot::Ground).unwrap();
    game.bench_put(i, Spot::On).unwrap();
    assert_eq!(game.stores.credit, 2);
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

fn go_to(game: &mut Game, hall: usize) {
    let hall = game.world.plots.halls[hall];
    game.place_rover(hall.centre, heading_to(hall.door() - hall.centre));
    run(game, 1.5);
    assert!(game.at_post() && game.at_welder());
}

fn reloaded(text: &str) -> Game {
    let mut later = crate::new_game();
    later.load(text).unwrap();
    later
}

#[test]
fn what_comes_off_at_one_workshop_goes_back_on_at_the_other() {
    let mut game = crate::new_game();
    go_to(&mut game, 0);
    let parts = ["kit-lamps", "kit-rack", "kit-crane"].map(|t| tagged(&game, t));
    for i in parts {
        game.bench_put(i, Spot::Ground).unwrap();
        assert!(game.in_store(i) && game.bench_parts().contains(&i));
    }
    // Across a save, and across the water. In between they are out of reach.
    let mut game = reloaded(&game.save());
    game.place_rover(island::START, 0.0);
    run(&mut game, 1.5);
    assert!(game.at_post() && parts.iter().all(|i| game.in_store(*i) && !game.bench_parts().contains(i)));
    go_to(&mut game, 1);
    for i in parts {
        let f = Fitting::of(game.items[i].kind).unwrap();
        let spot = if f.movable() { Spot::At(game.kit.layout.mount(f).unwrap()) } else { Spot::On };
        game.bench_put(i, spot).unwrap();
        assert!(!game.in_store(i));
    }
    assert!(game.kit.has(Fitting::Lamps) && game.kit.has(Fitting::Crane));
}

#[test]
fn dispensing_takes_one_owned_part_out_of_both_workshops() {
    let mut game = crate::new_game();
    go_to(&mut game, 0);
    let lamps = tagged(&game, "kit-lamps");
    let pump = tagged(&game, "kit-pump");
    assert!(game.dispense(pump).is_err() && game.in_store(pump));
    game.bench_put(lamps, Spot::Ground).unwrap();
    go_to(&mut game, 1);
    game.dispense(lamps).unwrap();
    assert!(game.dispense(lamps).is_err());
    run(&mut game, 1.0);
    let floor = game.items[lamps].pos;
    assert!(!game.items[lamps].carried && floor.distance(game.rover.pos) < 1.5);
    let mut game = reloaded(&game.save());
    go_to(&mut game, 0);
    assert!(!game.bench_parts().contains(&lamps) && game.dispense(lamps).is_err());
    assert!(floor.distance(game.items[lamps].pos) < 0.1);
    go_to(&mut game, 1);
    game.bench_put(lamps, Spot::Ground).unwrap();
    go_to(&mut game, 0);
    game.bench_put(lamps, Spot::On).unwrap();
    assert!(game.kit.has(Fitting::Lamps) && game.dispense(lamps).is_err());
}

#[test]
fn a_crowded_floor_leaves_the_part_in_stores() {
    let mut game = shop();
    let lamps = tagged(&game, "kit-lamps");
    game.bench_put(lamps, Spot::Ground).unwrap();
    // Fill both aisles with parcels.
    let count = game.items.len();
    for side in [-1.0, 1.0] {
        for row in -4..=4 {
            for column in 2..=6 {
                let offset = Vec3::new(side * column as f32, 0.0, row as f32) * 0.24;
                let at = game.rover.pos + game.rover.rot * offset;
                game.items.push(Item::on_ground(ItemKind::Parcel, &game.world, at.x, at.z, 0.0));
            }
        }
    }
    assert!(game.dispense(lamps).is_err() && game.in_store(lamps));
    game.items.truncate(count);
    game.dispense(lamps).unwrap();
}

#[test]
fn a_post_has_no_stores_and_a_loose_part_is_put_away_when_asked() {
    let mut game = yard();
    let lamps = tagged(&game, "kit-lamps");
    game.bench_put(lamps, Spot::Ground).unwrap();
    assert!(!game.in_store(lamps) && game.items[lamps].pos.distance(game.rover.pos) < 2.0);
    // Left lying, it stays there across a save, and is a thing like any other.
    let mut game = reloaded(&game.save());
    assert!(!game.in_store(lamps) && !game.items[lamps].carried);
    // On a workshop's floor it is put away only when the spanners do it.
    go_to(&mut game, 0);
    let at = game.world.plots.halls[0].out(Vec2::new(-1.0, 3.0));
    game.items[lamps] = Item::on_ground(game.items[lamps].kind, &game.world, at.x, at.y, 0.0).tagged("kit-lamps");
    run(&mut game, 1.5);
    assert!(!game.in_store(lamps));
    game.bench_put(lamps, Spot::Ground).unwrap();
    assert!(game.in_store(lamps));
}

#[test]
fn a_save_from_when_parts_stood_about_has_them_in_the_stores() {
    let mut game = crate::new_game();
    go_to(&mut game, 0);
    let (lamps, pump) = (tagged(&game, "kit-lamps"), tagged(&game, "kit-pump"));
    game.bench_put(lamps, Spot::Ground).unwrap();
    let floor = game.rover.pos + Vec3::new(1.0, 0.0, 1.0);
    for i in [lamps, pump] {
        game.items[i] = Item::on_ground(game.items[i].kind, &game.world, floor.x, floor.z, 0.0).tagged(game.items[i].tag);
    }
    let mut old: serde_json::Value = serde_json::from_str(&game.save()).unwrap();
    old["stores"]["shelved"] = serde_json::json!(["kit-lamps"]);
    let again = reloaded(&old.to_string());
    assert!(again.in_store(lamps) && again.in_store(pump));
    assert!(again.owing(lamps).is_none() && again.owing(pump).is_some());
}

#[test]
fn the_works_sells_the_heavy_parts_and_welds_what_the_depot_cannot() {
    let mut game = crate::new_game();
    let big = Frame { long: 5, wide: 1 };
    go_to(&mut game, 0);
    game.stores.credit = 200;
    let motor = tagged(&game, "kit-motors");
    assert!(!game.bench_parts().contains(&motor));
    assert!(game.weld(big).unwrap_err().contains("Ramsfold Works") && game.stores.credit == 200);
    go_to(&mut game, 1);
    game.bench_put(motor, Spot::On).unwrap();
    game.weld(big).unwrap();
    run(&mut game, 1.0);
    // Cutting it down again is work the depot can do.
    go_to(&mut game, 0);
    game.weld(Frame { long: 4, wide: 1 }).unwrap();
}
