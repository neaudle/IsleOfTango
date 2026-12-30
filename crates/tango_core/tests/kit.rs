// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Parts for the rover: signed out in a workshop, and felt on the road.

use std::sync::Arc;
use tango_core::game::Game;
use tango_core::glam::Vec2;
use tango_core::kit::{PARTS, Part, part};
use tango_core::rover::Controls;
use tango_core::world::{Surface, World};

const IDLE: Controls = Controls { throttle: 0.0, steer: 0.0, handbrake: false, reach: 0.0, wrist: 0.0 };
const FLAT_OUT: Controls = Controls { throttle: 1.0, ..IDLE };

fn run(game: &mut Game, input: Controls, seconds: f32) {
    for _ in 0..(seconds * 60.0) as usize {
        game.tick(&input, 1.0 / 60.0);
    }
}

/// On the depot's floor, with this much in the stores book.
fn in_the_depot(credit: u32) -> Game {
    let mut game = crate::new_game();
    let hall = game.world.plots.halls[0];
    game.place_rover(hall.out(Vec2::new(0.6, 1.5)), 0.0);
    game.stores.credit = credit;
    run(&mut game, IDLE, 1.0);
    assert!(game.in_bay());
    game
}

fn bench(surface: Surface, grade: f32, parts: &[&str]) -> Game {
    let mut game = Game::in_world(Arc::new(World::bench(surface, 0.0, -grade)), Vec2::splat(1000.0), 0.0);
    game.rig(&parts.iter().map(|k| part(k).unwrap()).collect::<Vec<_>>());
    run(&mut game, IDLE, 1.0);
    game
}

/// How far it gets in this long, flat out.
fn run_out(surface: Surface, grade: f32, parts: &[&str], seconds: f32) -> f32 {
    let mut game = bench(surface, grade, parts);
    let from = game.rover.pos;
    run(&mut game, FLAT_OUT, seconds);
    game.rover.pos.distance(from)
}

#[test]
fn a_part_costs_what_is_in_the_book_and_comes_back_for_the_same() {
    let shafts = part("front-shafts").unwrap();
    let mut game = in_the_depot(shafts.price + 1);
    let stock = game.rover.spec.mass;
    assert!(game.fit(shafts) && !game.fit(shafts));
    assert_eq!(game.stores.credit, 1);
    assert!(game.rover.spec.all_driven() && game.rover.spec.mass > stock);
    let dear = part("hot-motor").unwrap();
    assert_eq!(game.short_of(dear), dear.price - 1);
    assert!(!game.fit(dear));
    run(&mut game, IDLE, 1.5);
    assert!(game.take_off(shafts) && !game.take_off(shafts));
    assert_eq!((game.stores.credit, game.rover.spec.mass), (shafts.price + 1, stock));
    assert!(!game.rover.spec.all_driven());
}

/// The rover hops as each part goes on. That must not stop the work, nor
/// carry it off the floor.
#[test]
fn quick_hands_can_change_everything_at_once() {
    let mut game = in_the_depot(50);
    let floor = game.rover.pos.y;
    for _ in 0..6 {
        for p in PARTS {
            assert!(game.in_bay() && game.fit(p), "{}", p.key);
            run(&mut game, IDLE, 0.05);
        }
        for p in PARTS {
            assert!(game.in_bay() && game.take_off(p), "{}", p.key);
            run(&mut game, IDLE, 0.05);
        }
        assert!(game.rover.pos.y < floor + 0.25);
    }
    run(&mut game, IDLE, 1.5);
    assert!(game.parked() && (game.rover.pos.y - floor).abs() < 0.02 && game.stores.credit == 50);
}

#[test]
fn word_of_a_part_comes_with_the_pay_that_reaches_it() {
    let mut game = in_the_depot(3);
    let said = |game: &Game, pay| game.brought_within_reach(pay).map(|p| p.key);
    assert_eq!(said(&game, 3), None);
    game.stores.credit = 6;
    assert_eq!(said(&game, 3), Some("front-shafts"));
    assert_eq!(said(&game, 0), None);
    game.stores.credit = 12;
    assert!(game.fit(part("front-shafts").unwrap()));
    assert_eq!(said(&game, 3), Some("balloon-tyres"));
}

#[test]
fn nothing_is_fitted_out_on_the_road() {
    let mut game = crate::new_game();
    game.stores.credit = 50;
    run(&mut game, IDLE, 1.0);
    assert!(!game.in_bay() && !game.fit(&PARTS[0]) && game.stores.credit == 50);
}

#[test]
fn a_build_is_the_same_machine_after_a_save() {
    let mut game = in_the_depot(50);
    for p in PARTS {
        assert!(game.fit(p), "{}", p.key);
        run(&mut game, IDLE, 1.0);
    }
    let mut again = crate::new_game();
    again.load(&game.save()).unwrap();
    assert_eq!(again.rover.spec.frame, game.rover.spec.frame);
    assert_eq!((again.arm.spec.base, again.stores.credit), (game.arm.spec.base, game.stores.credit));
    // And loading an older one into it leaves nothing of this one behind.
    again.load(&crate::new_game().save()).unwrap();
    assert_eq!(again.rover.spec.frame, Default::default());
}

#[test]
fn a_part_the_depot_no_longer_keeps_is_paid_back() {
    let mut save: serde_json::Value = serde_json::from_str(&in_the_depot(3).save()).unwrap();
    save["parts"] = serde_json::json!({ "steam-whistle": 8, "long-rails": 4 });
    let mut game = crate::new_game();
    game.load(&save.to_string()).unwrap();
    assert_eq!(game.stores.credit, 11);
    assert!(game.parts.has(part("long-rails").unwrap()));
}

/// Whatever is on it, it has to stand, drive off, corner and pull up.
#[test]
fn every_build_there_can_be_is_a_rover_that_drives() {
    for some in 0..1 << PARTS.len() {
        let parts: Vec<&Part> = PARTS.iter().enumerate().filter(|(k, _)| some >> k & 1 == 1).map(|(_, p)| p).collect();
        let name: Vec<_> = parts.iter().map(|p| p.key).collect();
        let mut game = bench(Surface::Asphalt, 0.0, &name);
        assert!(game.parked(), "{name:?} does not settle");
        let spec = &game.rover.spec;
        let belly = game.rover.pos.y - spec.body_half.y - game.world.height(1000.0, 1000.0);
        assert!(belly > 0.05, "{name:?} drags its belly at {belly}");
        run(&mut game, FLAT_OUT, 3.0);
        run(&mut game, Controls { throttle: 1.0, steer: 1.0, ..IDLE }, 2.0);
        assert!(!game.rover.tipped(), "{name:?} goes over in a bend");
        run(&mut game, Controls { handbrake: true, ..IDLE }, 6.0);
        assert!(!game.rover.tipped() && game.rover.vel.length() < 0.3, "{name:?} does not stop: {}", game.rover.vel.length());
    }
}

#[test]
fn each_part_can_be_felt_where_it_should_be() {
    let table = |surface, grade, seconds| {
        let all: Vec<f32> = std::iter::once(&[] as &[&str]).chain([&["front-shafts"] as &[&str], &["balloon-tyres"], &["long-rails"], &["hot-motor"]]).map(|p| run_out(surface, grade, p, seconds)).collect();
        println!("{surface:?} at {grade}: {all:.1?}");
        all
    };
    let climb = table(Surface::Grass, 0.25, 5.0);
    assert!(climb[1] > climb[0] * 2.0, "the front pair helps up a wet bank");
    let soft = table(Surface::Mud, 0.0, 5.0);
    assert!(soft[2] > soft[0] * 1.15, "wide tyres roll over mud");
    let road = table(Surface::Asphalt, 0.0, 5.0);
    assert!(road[4] > road[0] * 1.15, "a strong motor is quicker on the road");
    // What a minute flat out takes from the battery.
    let used = |p: &[&str]| {
        let mut game = bench(Surface::Asphalt, 0.0, p);
        let full = game.rover.charge();
        run(&mut game, FLAT_OUT, 60.0);
        full - game.rover.charge()
    };
    let (stock, hot) = (used(&[]), used(&["hot-motor"]));
    println!("a minute flat out: {stock:.5} and {hot:.5}");
    assert!(hot > stock * 1.3, "a strong motor is thirsty");
    table(Surface::Sand, 0.0, 5.0);
    table(Surface::Gravel, 0.15, 5.0);
    // How wide a circle it takes at a walk.
    let circle = |p: &[&str]| {
        let mut game = bench(Surface::Asphalt, 0.0, p);
        let input = Controls { throttle: 0.15, steer: 1.0, ..IDLE };
        run(&mut game, input, 1.5);
        run(&mut game, input, 0.0);
        game.rover.vel.length() / game.rover.ang.length()
    };
    let (short, long) = (circle(&[]), circle(&["long-rails"]));
    println!("turning circle {short:.2} and {long:.2} m");
    assert!(long > short * 1.2);
}
