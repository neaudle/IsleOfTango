// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Which wheels the motor turns, how the differentials share it out, and the
//! two parts that change that: the second drive and the diff locks.

use std::sync::Arc;
use tango_core::cargo::{Item, ItemKind};
use tango_core::game::{Driver, Game};
use tango_core::glam::{Vec2, Vec3, Vec3Swizzles};
use tango_core::island;
use tango_core::kit::{End, Fitting, Spot};
use tango_core::panel::Lead;
use tango_core::rover::{Controls, DriveMode};
use tango_core::weather::Sky;
use tango_core::world::{Surface, World};

const IDLE: Controls = Controls { throttle: 0.0, steer: 0.0, handbrake: false, reach: 0.0, wrist: 0.0 };
const GO: Controls = Controls { throttle: 1.0, ..IDLE };

fn bench(surface: Surface, grade: f32, parts: &[Fitting]) -> Game {
    let mut game = Game::in_world(Arc::new(World::bench(surface, 0.0, -grade)), Vec2::splat(1000.0), 0.0);
    for &part in parts {
        let (kind, tag) = if part == Fitting::Rear { (ItemKind::RearDrive, "kit-rear") } else { (ItemKind::DiffLocks, "kit-locks") };
        game.items.push(Item::at(kind, game.rover.pos + Vec3::X * 3.0, game.rover.rot).tagged(tag));
        game.fit(part);
        assert!(game.kit.has(part));
    }
    run(&mut game, IDLE, 1.0);
    game
}

fn run(game: &mut Game, input: Controls, seconds: f32) {
    for _ in 0..(seconds * 60.0) as usize {
        game.tick(&input, 1.0 / 60.0);
    }
}

#[test]
fn the_standard_rover_pulls_with_its_front_wheels_alone() {
    let game = crate::new_game();
    let pulls = |g: &Game| (0..4).map(|i| g.rover.spec.pull(i) > 0.0).collect::<Vec<_>>();
    assert_eq!(pulls(&game), [true, true, false, false]);
    let mut both = crate::all_wheels(crate::new_game());
    run(&mut both, IDLE, 0.1);
    assert_eq!(pulls(&both), [true; 4]);
    // The same motor, shared out: no more of it altogether than a third.
    let all = |g: &Game| (0..4).map(|i| g.rover.spec.pull(i)).sum::<f32>();
    assert!(all(&both) < all(&game) * 1.35);
}

/// The weight comes off the front going up: the driven wheels spin on a bank
/// four of them walk up.
#[test]
fn the_rear_drive_goes_up_what_the_front_wheels_only_scratch_at() {
    let climb = |parts: &[Fitting]| {
        let mut game = bench(Surface::Grass, 0.2, parts);
        let from = game.rover.pos.y;
        let mut spun = 0;
        for _ in 0..360 {
            game.tick(&Controls { throttle: 0.7, ..IDLE }, 1.0 / 60.0);
            spun += (game.rover.wheels[0].slip > 0.5) as usize;
        }
        (game.rover.pos.y - from, spun)
    };
    let (front, both) = (climb(&[]), climb(&[Fitting::Rear]));
    println!("front {front:?}, both {both:?}");
    assert!(front.0 < 0.3 && both.0 > front.0 * 2.5, "{front:?} against {both:?}");
    assert!(front.1 > both.1, "and it can be seen to spin");
}

/// Lift one driven wheel and an open differential spends it all there.
/// Locked, the one on the ground gets the pull.
#[test]
fn an_open_differential_wastes_it_on_the_light_wheel_and_a_lock_does_not() {
    let pull = |parts: &[Fitting]| {
        let mut game = bench(Surface::Dirt, 0.17, parts);
        game.rover.drive.mode = DriveMode::Crawl;
        let from = game.rover.pos;
        let mut apart = 0.0f32;
        for _ in 0..180 {
            // Somebody has hold of the front left corner.
            let up = game.rover.rot * Vec3::Y;
            let corner = game.rover.pos + game.rover.rot * game.rover.spec.wheels[0].attach;
            game.rover.shove(corner, up * 125.0);
            game.tick(&GO, 1.0 / 60.0);
            apart = apart.max((game.rover.wheels[0].spin - game.rover.wheels[1].spin).abs());
        }
        (game.rover.pos.distance(from), apart, game.rover.locked())
    };
    let (open, locked) = (pull(&[]), pull(&[Fitting::Locks]));
    println!("open {open:?}, locked {locked:?}");
    assert!(!open.2 && locked.2);
    assert!(open.1 > 3.0 && locked.1 < 0.01, "open {open:?}, locked {locked:?}");
    assert!(locked.0 > open.0 * 1.3, "open {open:?}, locked {locked:?}");
}

#[test]
fn the_locks_go_in_with_crawl_until_they_have_a_switch_of_their_own() {
    let mut game = bench(Surface::Asphalt, 0.0, &[Fitting::Locks]);
    run(&mut game, IDLE, 0.2);
    assert!(!game.rover.locked(), "open for the road");
    game.rover.drive.mode = DriveMode::Crawl;
    run(&mut game, IDLE, 0.2);
    assert!(game.rover.locked());
    // On a switch they do as it says, whatever the drive is doing.
    game.panel.wire(Lead::Volts, None).unwrap();
    game.panel.wire(Lead::Lock, Some(1)).unwrap();
    run(&mut game, IDLE, 0.2);
    assert!(!game.rover.locked());
    game.rover.drive.mode = DriveMode::Normal;
    assert!(game.flip_switch(1));
    run(&mut game, IDLE, 0.2);
    assert!(game.rover.locked());
    let saved: serde_json::Value = serde_json::from_str(&game.save()).unwrap();
    assert_eq!(saved["panel"]["lock"], true);
}

#[test]
fn only_the_pair_ready_to_lock_reports_it() {
    let mut game = bench(Surface::Gravel, 0.0, &[Fitting::Rear, Fitting::Locks]);
    game.rover.drive.mode = DriveMode::Crawl;
    game.rover.wheels[0].spin = 60.0;
    game.tick(&IDLE, 1.0 / 60.0);
    assert!(game.rover.wheels[..2].iter().all(|w| !w.locked));
    assert!(game.rover.wheels[2..].iter().all(|w| w.locked));
}

/// Locked, it would sooner go straight on.
#[test]
fn locks_cost_it_the_corner() {
    let turned = |parts: &[Fitting]| {
        let mut game = bench(Surface::Asphalt, 0.0, parts);
        game.rover.drive.mode = DriveMode::Crawl;
        let from = game.rover.heading();
        run(&mut game, Controls { throttle: 0.6, steer: 1.0, ..IDLE }, 1.5);
        (game.rover.heading() - from).abs()
    };
    let (open, locked) = (turned(&[]), turned(&[Fitting::Locks]));
    assert!(open > locked * 1.05, "open {open} rad, locked {locked} rad");
}

#[test]
fn the_modes_go_up_one_at_a_time() {
    let mut drive = crate::new_game().rover.drive;
    drive.mode = DriveMode::Crawl;
    let mut seen = Vec::new();
    for _ in 0..3 {
        drive.cycle();
        seen.push(drive.mode);
    }
    assert_eq!(seen, [DriveMode::Normal, DriveMode::Boost, DriveMode::Crawl]);
}

#[test]
fn both_parts_are_there_to_be_had() {
    let mut game = crate::new_game();
    let find = |g: &Game, tag: &str| island::tagged(&g.items, tag).unwrap();
    // One is paid for out of what the board brings in.
    let rear = find(&game, "kit-rear");
    let price = game.owing(rear).expect("the depot sells it");
    let board: u32 = [island::Town::Saltgrass, island::Town::Ramsfold].into_iter().flat_map(|t| game.nails(t)).map(|j| game.pay(j)).sum();
    assert!(price > 0 && price < board, "{price} of the {board} there is to be earned");
    // The other lies at Ramsfold, for the taking.
    let locks = find(&game, "kit-locks");
    assert!(game.owing(locks).is_none());
    assert!(game.items[locks].pos.xz().distance(island::RAMSFOLD) < 80.0);
    let hall = game.world.plots.halls[0];
    game.place_rover(hall.centre, hall.yaw);
    run(&mut game, IDLE, 1.0);
    game.stores.credit = price;
    game.bench_put(rear, Spot::On).unwrap();
    assert_eq!(game.stores.credit, 0);
    let yard = game.world.places.iter().find(|p| p.name == "Ramsfold").unwrap().pos;
    let at = game.items[locks].pos.xz();
    game.place_rover(at + (yard - at).normalize() * 3.0, 0.0);
    run(&mut game, IDLE, 1.0);
    game.bench_put(locks, Spot::On).unwrap();
    game.rover.drive.cycle();
    game.rover.drive.cycle();
    run(&mut game, IDLE, 0.5);
    assert!(game.rover.spec.all_driven() && game.rover.locked());
}

/// The way up to the spring is what the second drive is for.
#[test]
fn the_spring_track_turns_the_standard_rover_back() {
    let road = crate::shared_island().roads.iter().find(|r| r.name == island::SPRING_TRACK).unwrap().pts.clone();
    let path: Vec<Vec2> = road.iter().map(|p| p.xz()).collect();
    let way = path[3] - path[0];
    // Whichever axle its one drive is bolted to.
    for end in [End::Nose, End::Tail] {
        let mut game = Game::in_world(crate::shared_island(), path[1], way.x.atan2(-way.y));
        game.force_sky(Some(Sky::FAIR));
        game.bot = None;
        game.kit.layout.drive = end;
        let mut driver = Driver::along(path.clone(), 3.0);
        for _ in 0..60 * 20 {
            let input = driver.controls(&game.rover);
            game.tick(&input, 1.0 / 60.0);
        }
        assert!(game.rover.pos.xz().distance(path[0]) < 40.0, "{end:?}: it got {:?}", game.rover.pos.xz() - path[0]);
        assert!(!game.rover.tipped());
    }
}

/// Rovers used to have all four driven. One from then keeps them.
#[test]
fn an_old_save_keeps_its_four_driven_wheels_and_owes_nothing_for_them() {
    let old = include_str!("saves/v5-jetty-evening.json");
    let mut game = crate::new_game();
    game.load(old).unwrap();
    assert!(game.kit.has(Fitting::Rear) && game.rover.spec.all_driven());
    assert!(game.owing(island::tagged(&game.items, "kit-rear").unwrap()).is_none());
    // A new one does not, and is not given them by being saved.
    let mut fresh = crate::new_game();
    let saved = fresh.save();
    fresh.load(&saved).unwrap();
    assert!(!fresh.kit.has(Fitting::Rear) && !fresh.rover.spec.all_driven());
}
