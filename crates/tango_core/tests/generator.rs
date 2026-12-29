// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The generator: what it does for the rover, and who hears about it.

use std::sync::Arc;
use tango_core::cargo::{Item, ItemKind};
use tango_core::engine::{Fault, Lever, TANK_ML};
use tango_core::game::events::RacketEvent;
use tango_core::game::{DAY, Event, Game};
use tango_core::glam::{Vec2, Vec3, Vec3Swizzles};
use tango_core::hearing;
use tango_core::loom::{Feed, Wire};
use tango_core::panel::Lead;
use tango_core::people::{self, heading_to, rooms};
use tango_core::rover::Controls;
use tango_core::world::{Surface, World};

const IDLE: Controls = Controls { throttle: 0.0, steer: 0.0, handbrake: false, reach: 0.0, wrist: 0.0 };
const GO: Controls = Controls { throttle: 1.0, ..IDLE };

fn run(game: &mut Game, input: Controls, seconds: f32) {
    for _ in 0..(seconds * 60.0) as usize {
        game.tick(&input, 1.0 / 60.0);
    }
}

fn add(game: &mut Game, kind: ItemKind, tag: &'static str) {
    game.items.push(Item::at(kind, game.rover.pos + Vec3::X * 3.0, game.rover.rot).tagged(tag));
    assert!(game.fit_tagged(tag));
}

/// On open grass that climbs this steeply, with a generator on the lid.
fn field(grade: f32, charge: f32) -> Game {
    let mut game = Game::in_world(Arc::new(World::bench(Surface::Grass, 0.0, -grade)), Vec2::splat(1000.0), 0.0);
    add(&mut game, ItemKind::Generator, "kit-generator");
    run(&mut game, IDLE, 1.0);
    game.rover.battery_wh = charge * game.rover.spec.battery_wh;
    game
}

#[test]
fn it_turns_fuel_into_charge_faster_and_louder_the_further_the_lever_goes() {
    let filled = |lever| {
        let mut game = field(0.0, 0.3);
        game.rover.engine.set(lever);
        let was = game.rover.battery_wh;
        run(&mut game, IDLE, 60.0);
        (game.rover.battery_wh - was, TANK_ML - game.kit.fuel_ml, game.rover.engine.carries())
    };
    let (off, low, full) = (filled(Lever::Off), filled(Lever::Low), filled(Lever::Full));
    assert!(off.0 < 0.0 && off.1 == 0.0 && off.2 == 0.0, "{off:?}");
    assert!(low.0 > 1.0 && full.0 > 2.0 * low.0, "{low:?} on low, {full:?} on full");
    assert!(full.1 > 2.0 * low.1 && full.2 > 2.0 * low.2);
}

#[test]
fn it_holds_the_voltage_up_on_a_climb_and_a_flat_battery_gets_going_again() {
    let climb = |lever| {
        let mut game = field(0.2, 0.12);
        game.rover.engine.set(lever);
        run(&mut game, IDLE, 3.0);
        run(&mut game, GO, 10.0);
        (game.rover.volts, game.rover.charge())
    };
    let (alone, helped) = (climb(Lever::Off), climb(Lever::Full));
    assert!(helped.0 > alone.0 + 0.4 && helped.1 > alone.1, "{alone:?} alone, {helped:?} with it running");

    let mut flat = field(0.0, 0.0);
    run(&mut flat, GO, 4.0);
    let limp = flat.rover.speed();
    flat.rover.engine.set(Lever::Full);
    run(&mut flat, GO, 8.0);
    assert!(flat.rover.speed() > limp + 0.5, "{limp} m/s flat, {} with it running", flat.rover.speed());
}

#[test]
fn a_full_battery_leaves_it_idling_and_a_dry_tank_stops_it() {
    let mut game = field(0.0, 1.0);
    game.rover.engine.set(Lever::Full);
    run(&mut game, IDLE, 20.0);
    assert!(game.rover.engine.running() && game.rover.engine.gives_w < 60.0, "{} W", game.rover.engine.gives_w);
    assert!(game.rover.battery_wh <= game.rover.spec.battery_wh);
    game.kit.fuel_ml = 0.01;
    run(&mut game, IDLE, 5.0);
    assert!(!game.rover.engine.running() && game.rover.engine.fault() == Some(Fault::Dry), "{:?} {} ml", game.rover.engine, game.kit.fuel_ml);
    assert!(game.wire_trouble(Wire::Generator).is_some());
}

#[test]
fn what_it_feeds_is_what_its_wire_runs_to() {
    let mut game = field(0.0, 0.5);
    add(&mut game, ItemKind::SparePack, "kit-pack");
    game.kit.loom.wire(Wire::Pack, None).unwrap();
    game.kit.loom.wire(Wire::Generator, Some(Feed::Pack)).unwrap();
    assert!(game.kit.loom.wire(Wire::Generator, Some(Feed::Converter)).is_err());
    game.rover.engine.set(Lever::Full);
    run(&mut game, IDLE, 1.0);
    let (own, pack) = (game.rover.battery_wh, game.kit.pack_wh);
    run(&mut game, IDLE, 20.0);
    assert!(game.rover.battery_wh < own && game.kit.pack_wh > pack + 0.5);
    // On nothing at all it burns fuel for no good.
    game.kit.loom.wire(Wire::Generator, None).unwrap();
    run(&mut game, IDLE, 1.0);
    let (pack, fuel) = (game.kit.pack_wh, game.kit.fuel_ml);
    run(&mut game, IDLE, 20.0);
    assert!(game.kit.pack_wh <= pack && game.kit.fuel_ml < fuel);
}

#[test]
fn on_a_relay_it_minds_the_battery_by_itself() {
    let mut game = field(0.0, 0.9);
    add(&mut game, ItemKind::RelayBox, "kit-relays");
    run(&mut game, IDLE, 0.5);
    let (low, high) = Lead::Volts.scale();
    let r = &mut game.panel.relays[0];
    (r.sense, r.below, r.dial) = (Some(Lead::Volts), true, ((22.0 - low) / (high - low) * 20.0).round() as u8);
    game.panel.wire_relay(Lead::Generator, 0).unwrap();
    run(&mut game, IDLE, 4.0);
    assert!(!game.rover.engine.on);
    game.rover.battery_wh = 0.1 * game.rover.spec.battery_wh;
    run(&mut game, IDLE, 4.0);
    assert!(game.rover.engine.running(), "{} V", game.rover.volts);
}

#[test]
fn it_comes_with_a_tank_a_workshop_fills_and_a_save_keeps() {
    let mut game = crate::new_game();
    let hall = game.world.plots.halls[0];
    assert!(game.fit_tagged("kit-generator"));
    game.kit.fuel_ml = 100.0;
    game.place_rover(hall.centre, heading_to(hall.door() - hall.centre));
    game.rover.engine.set(Lever::Low);
    run(&mut game, IDLE, 4.0);
    assert!(game.kit.fuel_ml < 100.0, "nobody fills one that is running");
    let mut kept = crate::new_game();
    kept.load(&game.save()).unwrap();
    assert!((kept.kit.fuel_ml - game.kit.fuel_ml).abs() < 0.01 && kept.rover.engine.on);
    game.rover.engine.set(Lever::Off);
    run(&mut game, IDLE, 14.0);
    assert_eq!(game.kit.fuel_ml, TANK_ML);
}

/// Parked on the road nearest to a house with a grown-up asleep in it, in the
/// small hours.
fn under_a_window(apart: std::ops::Range<f32>) -> (Game, usize) {
    let mut game = crate::new_game();
    game.clock = 2.0 * DAY + 2.0 * 3600.0;
    people::settle(&mut game.people, &game.errands, &game.world, game.clock);
    assert!(game.fit_tagged("kit-generator"));
    for i in 0..game.people.len() {
        let p = &game.people[i];
        let Some(house) = p.house.filter(|_| !p.young && p.room.as_ref().is_some_and(|r| r.upstairs)) else { continue };
        let middle = game.world.obstacles[house].centre;
        let spot = (0..32).map(|k| middle.xz() + Vec2::from_angle(k as f32 * 0.196) * (apart.start + apart.end) * 0.5).find(|at| {
            let level = [Vec2::X, Vec2::Y].iter().all(|d| (game.world.height(at.x + d.x, at.y + d.y) - game.world.height(at.x, at.y)).abs() < 0.12);
            level && !game.world.obstacles_near(at.x, at.y).any(|ob| ob.to_local(Vec3::new(at.x, ob.centre.y, at.y)).xz().abs().cmplt(ob.half.xz() + 0.7).all())
        });
        if let Some(at) = spot {
            game.place_rover(at, 0.0);
            run(&mut game, IDLE, 1.0);
            let far = game.rover.pos.distance(middle);
            if game.parked() && apart.contains(&far) {
                return (game, house);
            }
        }
    }
    panic!("nowhere to park by a house");
}

fn woken(game: &Game, house: usize) -> Option<usize> {
    game.people.iter().position(|p| p.house == Some(house) && p.kept_up())
}

#[test]
fn an_engine_under_the_window_gets_somebody_out_of_bed_and_they_mind() {
    let (mut game, house) = under_a_window(9.0..14.0);
    // Turned down, or not running at all, nobody stirs.
    run(&mut game, IDLE, 12.0);
    game.rover.engine.set(Lever::Low);
    run(&mut game, IDLE, 20.0);
    assert_eq!(woken(&game, house), None);
    game.events.clear();
    game.rover.engine.set(Lever::Full);
    run(&mut game, IDLE, 14.0);
    let who = woken(&game, house).expect("somebody is up");
    assert!(game.events.iter().any(|e| *e == Event::Racket(RacketEvent::Woke(who))));
    assert_eq!(game.people.iter().filter(|p| p.house == Some(house) && p.kept_up()).count(), 1, "one of them goes to look");
    // Down the stair and across to the glass.
    run(&mut game, IDLE, 14.0);
    assert!(game.people[who].in_sight(), "{:?}", game.people[who].home_line());
    // At a window on the side it is coming from, unless the settee is there.
    let ob = &game.world.obstacles[house];
    let (rover, them) = (rooms::within(ob, game.rover.pos), rooms::within(ob, game.people[who].pos));
    let (rover, them) = (rover.xz() / ob.half.xz(), them.xz() / ob.half.xz());
    if rover.x.abs() > rover.y.abs() {
        assert!(rover.x > 0.0 && them.y > 0.5 || rover.x < 0.0 && them.x < -0.5, "{rover} outside, {them} inside");
    } else {
        assert!(rover.y * them.y > 0.0, "{rover} outside, {them} inside");
    }
    // Quiet again, back to bed. It is not forgotten, and a saved game keeps it.
    game.rover.engine.set(Lever::Off);
    run(&mut game, IDLE, 45.0);
    assert!(woken(&game, house).is_none() && !game.people[who].in_sight());
    let mut kept = crate::new_game();
    kept.load(&game.save()).unwrap();
    assert!(game.people[who].lost_sleep() && kept.people[who].lost_sleep());
}

#[test]
fn it_can_be_heard_from_behind_and_through_less_of_a_workshop() {
    let (mut game, _) = under_a_window(9.0..14.0);
    game.rover.engine.set(Lever::Full);
    run(&mut game, IDLE, 3.0);
    let ear = |far: f32| game.rover.pos + Vec3::new(far, 1.2, 0.0);
    assert!(hearing::outside(&game.world, &game.rover, ear(20.0)) && !hearing::outside(&game.world, &game.rover, ear(60.0)));
    assert_eq!(hearing::rolls(&game.rover), 0.0, "all of it is the engine");
    let open = hearing::drones(&game.world, &game.rover);
    let hall = game.world.plots.halls[0];
    game.place_rover(hall.centre, heading_to(hall.door() - hall.centre));
    game.rover.engine.set(Lever::Full);
    run(&mut game, IDLE, 3.0);
    assert!(hearing::drones(&game.world, &game.rover) < 0.6 * open);
}

#[test]
fn sheep_will_not_graze_beside_it() {
    let mut game = crate::new_game();
    game.clock = 2.0 * DAY + 11.0 * 3600.0;
    let (world, minute) = (game.world.clone(), game.minute_of_day());
    game.flock.as_mut().unwrap().settle(&world, minute);
    let middle = game.flock.as_ref().unwrap().centre().xz();
    assert!(game.fit_tagged("kit-generator"));
    game.place_rover(middle + Vec2::X * 9.0, 0.0);
    let nearest = |game: &Game| game.flock.as_ref().unwrap().sheep.iter().filter(|s| !s.bold).map(|s| s.pos.distance(game.rover.pos)).fold(f32::MAX, f32::min);
    run(&mut game, IDLE, 10.0);
    let calm = nearest(&game);
    game.rover.engine.set(Lever::Full);
    run(&mut game, IDLE, 12.0);
    assert!(nearest(&game) > calm + 3.0, "{calm} m off, then {}", nearest(&game));
}
