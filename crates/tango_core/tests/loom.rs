// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What comes of wiring each part of the rover to one supply or another.

use std::sync::Arc;
use tango_core::cargo::{Item, ItemKind};
use tango_core::game::Game;
use tango_core::gesture::Gesture;
use tango_core::glam::{Vec2, Vec3};
use tango_core::kit::{Fitting, Spot};
use tango_core::loom::{Feed, Loom, Wire};
use tango_core::power::{FOUND_WH, OWN_WH, PACK_WH};
use tango_core::rover::{Controls, DriveMode};
use tango_core::winch::Lever;
use tango_core::world::{Surface, World};

const GO: Controls = Controls { throttle: 1.0, steer: 0.0, handbrake: false, reach: 0.0, wrist: 0.0 };
const IDLE: Controls = Controls { throttle: 0.0, ..GO };

fn run(game: &mut Game, input: Controls, seconds: f32) {
    for _ in 0..(seconds * 60.0) as usize {
        game.tick(&input, 1.0 / 60.0);
    }
}

/// Nose up a grass bank before dawn, with these parts on.
fn bank(charge: f32, parts: &[(ItemKind, &'static str, Fitting)]) -> Game {
    let mut game = crate::all_wheels(Game::in_world(Arc::new(World::bench(Surface::Grass, 0.0, -0.25)), Vec2::splat(1000.0), 0.0));
    game.clock = 0.0;
    for &(kind, tag, fitting) in parts {
        game.items.push(Item::at(kind, game.rover.pos + Vec3::X * 3.0, game.rover.rot).tagged(tag));
        game.fit(fitting);
    }
    game.rover.battery_wh = charge * game.rover.spec.battery_wh;
    game
}

const PACK: (ItemKind, &str, Fitting) = (ItemKind::SparePack, "kit-pack", Fitting::Pack);
const WINCH: (ItemKind, &str, Fitting) = (ItemKind::Winch, "kit-winch", Fitting::Winch);
const PUMP: (ItemKind, &str, Fitting) = (ItemKind::TyrePump, "kit-pump", Fitting::Pump);

fn string(game: &mut Game, wires: &[(Wire, Option<Feed>)]) {
    for &(wire, feed) in wires {
        game.kit.loom.wire(wire, feed).unwrap();
    }
    run(game, IDLE, 0.1);
}

/// Up the bank on its winch: how far it got, and for how long it had no lamps.
fn hauled(game: &mut Game) -> (f32, f32) {
    game.cast_winch(None);
    run(game, Controls { handbrake: true, ..IDLE }, 2.0);
    game.winch_lever(Lever::In);
    let (from, mut dark) = (game.rover.pos.y, 0.0);
    for _ in 0..60 * 20 {
        game.tick(&IDLE, 1.0 / 60.0);
        dark += if game.rover.lamps(game.light()).0 { 0.0 } else { 1.0 / 60.0 };
    }
    (game.rover.pos.y - from, dark)
}

#[test]
fn a_winch_on_the_converter_drops_its_breaker_and_takes_the_lamps_with_it() {
    let mut right = bank(0.9, &[WINCH]);
    let (up, dark) = hauled(&mut right);
    assert!(up > 0.5 && dark == 0.0, "{up} m up, dark for {dark} s");
    let mut wrong = bank(0.9, &[WINCH]);
    string(&mut wrong, &[(Wire::Winch, Some(Feed::Converter))]);
    let (crept, dark) = hauled(&mut wrong);
    assert!(dark > 5.0, "dark for {dark} s");
    // It works, by fits and starts.
    assert!(crept > 0.1 && crept < 0.7 * up, "{crept} m up in place of {up}");
    // Lamps that cut out by themselves are not blinked at anybody.
    assert!(wrong.body.last().is_none_or(|(g, _)| g != Gesture::Flash));
    // Let go of the lever and it all comes back.
    wrong.winch_lever(Lever::In);
    run(&mut wrong, IDLE, 4.0);
    assert!(!wrong.rover.tripped() && wrong.rover.lamps(wrong.light()).0);
}

#[test]
fn everything_the_depot_puts_on_the_converter_can_run_at_once() {
    let mut game = bank(0.9, &[PUMP, (ItemKind::Blower, "kit-blower", Fitting::Blower)]);
    game.rover.drive.heat_to(75.0);
    game.rover.tyres.service(true);
    game.rover.tyres.toggle();
    for _ in 0..60 * 5 {
        game.tick(&GO, 1.0 / 60.0);
        assert!(!game.rover.tripped());
    }
    assert!(game.rover.pumping() && game.rover.drive.fan() > 0.5);
}

#[test]
fn a_pack_wired_apart_keeps_the_lamps_and_picture_steady_and_helps_the_wheels_none() {
    let climb = |loom: &[(Wire, Option<Feed>)]| {
        let mut game = bank(0.12, &[PACK]);
        string(&mut game, loom);
        game.rover.battery_wh = 0.12 * game.rover.spec.battery_wh;
        game.rover.drive.mode = DriveMode::Boost;
        let from = game.rover.pos.y;
        run(&mut game, GO, 6.0);
        (game.rover.pos.y - from, game.rover.volts, game.rover.fed(Wire::Lamps), game)
    };
    let (_, together, _, _) = climb(&[]);
    let (_, alone, steady, mut game) = climb(&[(Wire::Pack, None), (Wire::Converter, Some(Feed::Pack))]);
    assert!(alone < together - 0.5, "{alone} V on its own, {together} V together");
    assert_eq!(steady, 1.0);
    // The battery behind the wheels runs right down, and the lamps burn on.
    game.rover.battery_wh = 0.0;
    run(&mut game, IDLE, 1.0);
    assert!(game.rover.lamps(game.light()).0 && game.rover.fed(Wire::Camera) > 0.99);
    let before = game.kit.pack_wh;
    run(&mut game, IDLE, 10.0);
    let used = before - game.kit.pack_wh;
    assert!((0.04..0.08).contains(&used), "21 W for ten seconds, and {used} Wh gone");
}

#[test]
fn a_camera_on_the_motors_battery_shows_them_working() {
    let mut game = bank(0.9, &[]);
    run(&mut game, GO, 3.0);
    assert_eq!(game.rover.hum, 0.0);
    string(&mut game, &[(Wire::Camera, Some(Feed::Battery))]);
    run(&mut game, GO, 3.0);
    assert!(game.rover.hum > 0.2, "{}", game.rover.hum);
    run(&mut game, IDLE, 5.0);
    assert!(game.rover.hum < 0.1, "{} standing still", game.rover.hum);
}

#[test]
fn straight_off_a_full_battery_small_parts_work_harder_and_draw_more() {
    let on = |feed| {
        let mut game = bank(1.0, &[PUMP]);
        string(&mut game, &[(Wire::Pump, Some(feed)), (Wire::Lamps, Some(feed))]);
        game.rover.tyres.service(true);
        run(&mut game, IDLE, 1.0);
        let drew = game.rover.power_w;
        game.rover.tyres.toggle();
        run(&mut game, IDLE, 3.0);
        (game.rover.tyres.pressure(), game.rover.lamplight(0.0), drew)
    };
    let (raw, steady) = (on(Feed::Battery), on(Feed::Converter));
    assert!(raw.0 > steady.0 + 2.0 && raw.1 > 1.15 && raw.2 > steady.2 + 2.0, "{raw:?} {steady:?}");
}

#[test]
fn what_is_wired_to_nothing_is_dead_and_can_be_told_from_the_wiring() {
    let mut game = bank(0.9, &[PUMP, WINCH]);
    assert!(Wire::ALL.iter().all(|w| game.wire_trouble(*w).is_none()));
    string(&mut game, &[(Wire::Lamps, None), (Wire::Pump, Some(Feed::Pack))]);
    assert!(!game.rover.lamps(game.light()).0 && game.rover.fed(Wire::Pump) == 0.0);
    // Letting the tyres down takes no power.
    game.rover.tyres.toggle();
    run(&mut game, IDLE, 2.0);
    assert!(game.rover.tyres.pressure() < 60.0);
    assert!(game.wire_trouble(Wire::Lamps).is_some_and(|t| t.contains("not wired")));
    assert!(game.wire_trouble(Wire::Pump).is_some_and(|t| t.contains("not there")));
    string(&mut game, &[(Wire::Converter, None)]);
    assert!(game.wire_trouble(Wire::Camera).is_some_and(|t| t.contains("converter")));
    // It can be driven home all the same.
    let from = game.rover.pos;
    run(&mut game, GO, 3.0);
    assert!(game.rover.pos.distance(from) > 1.0);
}

#[test]
fn rewiring_the_pack_loses_no_charge_and_is_saved() {
    let mut game = crate::new_game();
    run(&mut game, IDLE, 1.5);
    let i = tango_core::island::tagged(&game.items, "kit-pack").unwrap();
    game.items[i].pos = game.rover.pos + Vec3::X * 1.5;
    game.rover.battery_wh = 100.0;
    game.bench_put(i, Spot::At(tango_core::kit::Mount::new(0, 0, tango_core::kit::Turn::Nose))).unwrap();
    let all = game.rover.battery_wh;
    assert!((all - 100.0 - FOUND_WH).abs() < 0.1);
    game.route_motor(tango_core::loom::MotorLead::Direct).unwrap();
    game.feed(Wire::Pack, None).unwrap();
    game.feed(Wire::Winch, Some(Feed::Pack)).unwrap();
    assert_eq!(game.rover.spec.battery_wh, OWN_WH);
    assert!((game.rover.battery_wh + game.kit.pack_wh - all).abs() < 0.01);
    assert!((game.kit.pack_wh / PACK_WH - game.rover.charge()).abs() < 0.001);

    let mut later = crate::new_game();
    later.load(&game.save()).unwrap();
    assert_eq!((later.kit.loom, later.kit.pack_wh, later.rover.battery_wh), (game.kit.loom, game.kit.pack_wh, game.rover.battery_wh));
    // Kept apart, it is charged after the other.
    game.rover.battery_wh = OWN_WH;
    let before = game.kit.pack_wh;
    run(&mut game, IDLE, 3.0);
    // The post supplies 1 Wh/s, less what the running rover takes.
    let added = game.kit.pack_wh - before;
    assert!(game.charging && (2.8..3.05).contains(&added), "spare received {added} Wh");
    let all = game.rover.battery_wh + game.kit.pack_wh;
    game.feed(Wire::Pack, Some(Feed::Battery)).unwrap();
    assert!((game.rover.battery_wh - all).abs() < 0.01 && game.kit.pack_wh == 0.0);
    // Away from a post there is nothing to do it with.
    game.place_rover(Vec2::new(2700.0, 2330.0), 0.0);
    assert!(game.feed(Wire::Lamps, None).is_err());
    assert!(game.route_motor(tango_core::loom::MotorLead::Auto).is_err());
}

#[test]
fn a_supply_cannot_feed_itself() {
    let mut loom = Loom::default();
    assert!(loom.wire(Wire::Converter, Some(Feed::Converter)).is_err());
    assert!(loom.wire(Wire::Pack, Some(Feed::Pack)).is_err() && loom.wire(Wire::Pack, Some(Feed::Converter)).is_err());
    assert_eq!(loom, Loom::default());
}
