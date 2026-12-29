// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The drive blower: found at the Halfway Hut, fitted on the back of the
//! lid, and what it buys and costs there.

use std::sync::{Arc, OnceLock};
use tango_core::cargo::{self, Item, ItemKind};
use tango_core::game::events::KitEvent;
use tango_core::game::{Event, Game};
use tango_core::glam::{Vec2, Vec3, Vec3Swizzles};
use tango_core::inspect::{self, Subject};
use tango_core::island;
use tango_core::kit::{Fitting, blower};
use tango_core::rover::Controls;
use tango_core::world::{Look, Surface, World};

const GO: Controls = Controls { throttle: 1.0, steer: 0.0, handbrake: false, right: false, reach: 0.0, wrist: 0.0 };
const IDLE: Controls = Controls { throttle: 0.0, ..GO };

fn island_game() -> Game {
    static WORLD: OnceLock<Arc<World>> = OnceLock::new();
    Game::in_world(WORLD.get_or_init(|| Arc::new(World::new(42))).clone(), island::START, island::START_HEADING)
}

/// A long sandy rise, the slow heavy going that cooks a drive, nose uphill, with or without the blower on.
fn hill(fitted: bool) -> Game {
    let mut game = Game::in_world(Arc::new(World::bench(Surface::Sand, 0.0, -0.15)), Vec2::new(1000.0, 1000.0), 0.0);
    if fitted {
        fit(&mut game);
    }
    game
}

/// A proving ground has no island stock: bring a blower and put it on.
fn fit(game: &mut Game) {
    game.items.push(Item::at(ItemKind::Blower, game.rover.pos + Vec3::X * 3.0, game.rover.rot).tagged("kit-blower"));
    game.fit(Fitting::Blower);
    assert!(game.rover.spec.blower);
}

fn run(game: &mut Game, input: Controls, seconds: f32) {
    for _ in 0..(seconds * 60.0) as usize {
        game.tick(&input, 1.0 / 60.0);
    }
}

#[test]
fn it_lies_by_the_post_at_the_halfway_hut_and_is_nobodys_stock_fitting() {
    let game = island_game();
    let i = island::tagged(&game.items, "kit-blower").unwrap();
    let it = &game.items[i];
    assert!(game.kit.complete() && !game.kit.has(Fitting::Blower) && !game.rover.spec.blower);
    assert!(!it.carried);
    let hut = game.world.places.iter().find(|p| p.name == island::HUT).unwrap();
    assert!(hut.charger && it.pos.xz().distance(hut.pos) < hut.radius, "the blower is not in the hut yard");
    let post = game.world.obstacles.iter().filter(|o| o.look == Look::Charger).map(|o| o.centre.xz().distance(it.pos.xz())).fold(f32::MAX, f32::min);
    assert!((0.4..1.2).contains(&post), "{post} m from the post");
    // Lying on the ground, not inside anything.
    assert!((it.pos.y - it.half.y - game.world.height(it.pos.x, it.pos.z)).abs() < 0.05);
    assert!(game.world.obstacles.iter().all(|o| o.to_local(it.pos).abs().cmpgt(o.half + it.half).any()));
    let card = inspect::card(&game, Subject::Item(i));
    assert_eq!(card.title, "Drive blower");
    assert!(card.about.iter().any(|l| l.contains("Halfway Hut")) && card.about.iter().any(|l| l.contains("lifts it off")));
}

#[test]
fn it_seats_on_the_lid_and_the_claw_lifts_it_off_again() {
    let mut game = island_game();
    let i = island::tagged(&game.items, "kit-blower").unwrap();
    let at = cargo::rack_centre(&game.rover) + game.rover.up() * (game.items[i].half.y + 0.01);
    let rot = game.rover.rot;
    let it = &mut game.items[i];
    (it.pos, it.rot, it.vel, it.ang) = (at, rot, Vec3::ZERO, Vec3::ZERO);
    it.wake();
    run(&mut game, IDLE, 2.0);
    assert!(game.kit.has(Fitting::Blower) && game.rover.spec.blower);
    assert!(game.events.contains(&Event::Kit(KitEvent::Fitted(i))));
    // It rides at the back of the lid, and a save keeps it there.
    let mount = game.rover.pos + game.rover.rot * Fitting::Blower.mount(&game.rover.spec).unwrap();
    assert!(game.items[i].carried && game.items[i].pos.distance(mount) < 0.01);
    let save = game.save();
    let mut later = island_game();
    later.load(&save).unwrap();
    assert!(later.kit.has(Fitting::Blower) && later.rover.spec.blower);
    assert!(inspect::card(&game, Subject::Rover).now.iter().any(|l| l.contains("blower")));

    // The operator reaches back over the rack and takes it by the shroud.
    let mut there = false;
    for _ in 0..60 * 30 {
        let Some(boom) = game.arm.steer_to(&game.rover, mount + game.rover.up() * 0.02) else { break };
        game.tick(&Controls { reach: boom, ..IDLE }, 1.0 / 60.0);
        if game.arm.at(&game.rover, mount + game.rover.up() * 0.02, 0.03) {
            there = true;
            break;
        }
    }
    assert!(there, "the claw cannot reach the blower on the lid");
    assert_eq!(game.claw_close(), Some(i));
    assert!(!game.kit.has(Fitting::Blower) && !game.rover.spec.blower && !game.items[i].carried);
    assert!(game.events.contains(&Event::Kit(KitEvent::Unfitted(i))));
    assert!(game.kit.complete(), "lifting the blower off took something else with it");
    // Held in the claw it does not seat again.
    run(&mut game, IDLE, 2.0);
    assert!(!game.kit.has(Fitting::Blower) && game.arm.held.is_some_and(|h| h.item == i));
}

#[test]
fn it_seats_beside_a_parcel_but_not_on_one() {
    let mut game = island_game();
    run(&mut game, IDLE, 1.0);
    let fan = game.item_of(ItemKind::Blower).unwrap();
    let parcel = game.item_of(ItemKind::Parcel).unwrap();
    let start = game.save();
    let mut set_down = |on_top: bool| {
        game.load(&start).unwrap();
        let lid = game.rover.spec.body_half.y + 0.005;
        let over = if on_top { 2.0 * game.items[parcel].half.y } else { 0.0 };
        for (i, up, z) in [(parcel, 0.0, 0.15), (fan, over, if on_top { 0.15 } else { -0.065 })] {
            let it = &mut game.items[i];
            it.rot = game.rover.rot;
            it.pos = game.rover.pos + it.rot * Vec3::new(0.0, lid + up + it.half.y, z);
            it.wake();
        }
        run(&mut game, IDLE, 2.0);
        assert!(game.aboard(parcel));
        (game.rover.spec.blower, game.kit.layout.blower)
    };
    // It is bolted down where it was put, facing the way it lay.
    assert_eq!(set_down(false), (true, tango_core::kit::Mount { x: 0, z: -3, turn: Default::default() }));
    assert!(!set_down(true).0, "it seated through the parcel under it");
}

#[test]
fn sustained_boost_on_gravel_rewards_fitting_the_blower_or_backing_off() {
    let climb = |boost: bool, blower: bool| {
        let mut game = Game::in_world(Arc::new(World::bench(Surface::Gravel, 0.0, -0.26)), Vec2::splat(1000.0), 0.0);
        if blower {
            fit(&mut game);
        }
        if boost {
            game.rover.drive.cycle();
            game.rover.drive.cycle();
        }
        run(&mut game, GO, 8.0);
        let early = game.rover.speed();
        let mut slowest = early;
        for _ in 0..84 {
            run(&mut game, GO, 0.5);
            slowest = slowest.min(game.rover.speed());
        }
        (game, early - slowest)
    };
    let (normal, _) = climb(false, false);
    let (mut bare, drop) = climb(true, false);
    let (blown, cooled_drop) = climb(true, true);
    // The bare drive cycles in and out of Boost. Compare the whole climb.
    assert!(bare.rover.odometer > normal.rover.odometer);
    assert!(bare.rover.battery_wh < normal.rover.battery_wh);
    assert!(drop > 1.0 && cooled_drop < 0.2);
    assert!(blown.rover.odometer > bare.rover.odometer);
    assert!(blown.rover.drive.fan() > 0.0 && !blown.rover.drive.limited());
    assert!(!normal.rover.drive.limited());
    for _ in 0..40 {
        if bare.rover.drive.limited() {
            break;
        }
        run(&mut bare, GO, 0.5);
    }
    assert!(bare.rover.drive.limited());
    bare.rover.drive.cycle();
    run(&mut bare, GO, 12.0);
    assert!(!bare.rover.drive.limited() && bare.rover.speed() > 1.0);
}

#[test]
fn it_cuts_in_hot_and_keeps_a_slog_through_sand_out_of_the_limiter_for_longer() {
    let (mut bare, mut blown) = (hill(false), hill(true));
    // Cold, it stands still and draws nothing.
    run(&mut blown, IDLE, 1.0);
    assert_eq!(blown.rover.drive.fan(), 0.0);
    let limit = |game: &mut Game| {
        let mut t = 0.0;
        while !game.rover.drive.limited() && t < 240.0 {
            run(game, GO, 0.5);
            t += 0.5;
        }
        t
    };
    let (soon, late) = (limit(&mut bare), limit(&mut blown));
    println!("limiter after {soon} s bare, {late} s with the blower");
    assert!(blown.rover.drive.fan() > 0.5, "still blowing at the end: {}", blown.rover.drive.fan());
    assert!(late > soon * 1.25, "the blower bought no time: {soon} s bare, {late} s blown");
    // Parked hot, it runs on, draws its watts and cools the drive sooner.
    let cool = |game: &mut Game| {
        let mut t = 0.0;
        while game.rover.drive.temperature() > blower::ON && t < 240.0 {
            run(game, Controls { handbrake: true, ..IDLE }, 0.5);
            t += 0.5;
        }
        t
    };
    run(&mut blown, Controls { handbrake: true, ..IDLE }, 1.0);
    run(&mut bare, Controls { handbrake: true, ..IDLE }, 1.0);
    assert!(blown.rover.power_w > bare.rover.power_w + 0.4 * blower::DRAW_W);
    let (slow, quick) = (cool(&mut bare), cool(&mut blown));
    println!("back to {} C in {slow} s bare, {quick} s with the blower", blower::ON);
    assert!(quick < slow * 0.75);
    // And it stops once the drive is cool.
    run(&mut blown, Controls { handbrake: true, ..IDLE }, 60.0);
    assert!(blown.rover.drive.temperature() < blower::OFF + 1.0 && blown.rover.drive.fan() == 0.0);
}

#[test]
fn it_takes_the_back_of_the_rack_and_weighs_on_the_rear_wheels() {
    let flat = |fitted: bool| {
        let mut game = Game::in_world(Arc::new(World::bench(Surface::Asphalt, 0.0, 0.0)), Vec2::new(1000.0, 1000.0), 0.0);
        if fitted {
            fit(&mut game);
        }
        run(&mut game, IDLE, 3.0);
        game
    };
    let (bare, mut blown) = (flat(false), flat(true));
    let rear = |g: &Game| g.rover.wheels[2].load + g.rover.wheels[3].load;
    let front = |g: &Game| g.rover.wheels[0].load + g.rover.wheels[1].load;
    let kg = ItemKind::Blower.build().1;
    assert!(rear(&blown) > rear(&bare) + 0.7 * kg * 9.81, "rear {} against {}", rear(&blown), rear(&bare));
    assert!(front(&blown) < front(&bare) + 0.3 * kg * 9.81);
    // Which is felt where grip is short: it climbs a steep pitch slower.
    let climb = |fitted: bool| {
        let mut game = Game::in_world(Arc::new(World::bench(Surface::Asphalt, 0.0, -0.41)), Vec2::new(1000.0, 1000.0), 0.0);
        if fitted {
            fit(&mut game);
        }
        run(&mut game, GO, 8.0);
        game.rover.speed()
    };
    let (light, laden) = (climb(false), climb(true));
    assert!(laden > 0.2 && laden < light - 0.2, "{light} m/s bare, {laden} m/s with the blower");
    // A parcel set down lapping over the blower is not left lying through it.
    let mount = Fitting::Blower.mount(&blown.rover.spec).unwrap();
    let (half, _) = ItemKind::Parcel.build();
    let lid = blown.rover.spec.body_offset.y + blown.rover.spec.body_half.y;
    let at = blown.rover.pos + blown.rover.rot * Vec3::new(0.0, lid + half.y + 0.002, mount.z - half.z);
    blown.items.push(Item::at(ItemKind::Parcel, at, blown.rover.rot));
    let parcel = blown.items.len() - 1;
    run(&mut blown, IDLE, 2.0);
    let (it, solid) = (&blown.items[parcel], cargo::rover_solids(&blown.rover)[6]);
    assert!(blown.aboard(parcel));
    for corner in 0..8 {
        let sign = Vec3::new(if corner & 1 == 0 { -1.0 } else { 1.0 }, if corner & 2 == 0 { -1.0 } else { 1.0 }, if corner & 4 == 0 { -1.0 } else { 1.0 });
        let deep = solid.hit(it.pos + it.rot * (sign * it.half), 0.0, it.pos).map_or(0.0, |(_, depth)| depth);
        assert!(deep < 0.012, "a corner of the parcel is {deep} m inside the blower");
    }
    assert_eq!(cargo::rover_solids(&bare.rover)[6].half, Vec3::ZERO);
}


