// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The voltage under load, and what it does to the rover.

use std::sync::Arc;
use tango_core::game::Game;
use tango_core::glam::Vec2;
use tango_core::power::{OWN_WH, WEAK};
use tango_core::rover::{Controls, DriveMode};
use tango_core::world::{Surface, World};

const GO: Controls = Controls { throttle: 1.0, steer: 0.0, handbrake: false, reach: 0.0, wrist: 0.0 };
const IDLE: Controls = Controls { throttle: 0.0, ..GO };

fn run(game: &mut Game, input: Controls, seconds: f32) {
    for _ in 0..(seconds * 60.0) as usize {
        game.tick(&input, 1.0 / 60.0);
    }
}

/// At the foot of a steep grass bank, nose uphill.
fn hill(charge: f32, mode: DriveMode) -> Game {
    let mut game = crate::all_wheels(Game::in_world(Arc::new(World::bench(Surface::Grass, 0.0, -0.25)), Vec2::splat(1000.0), 0.0));
    game.rover.drive.mode = mode;
    game.rover.battery_wh = charge * game.rover.spec.battery_wh;
    game
}

fn climbed(game: &mut Game) -> f32 {
    let start = game.rover.pos.y;
    run(game, GO, 10.0);
    game.rover.pos.y - start
}

#[test]
fn an_ordinary_drive_on_a_fair_charge_never_notices_the_voltage() {
    let mut full = hill(1.0, DriveMode::Normal);
    let mut half = hill(0.5, DriveMode::Normal);
    let (a, b) = (climbed(&mut full), climbed(&mut half));
    assert!((a - b).abs() < 0.02 * a, "{a} m up on a full battery, {b} on half");
    assert_eq!(half.rover.rail, 1.0);
}

#[test]
fn boost_on_a_low_battery_sags_until_it_eases_off() {
    let mut fresh = hill(1.0, DriveMode::Boost);
    let mut low = hill(0.15, DriveMode::Boost);
    let [best, worst] = [&mut fresh, &mut low].map(climbed);
    assert!(low.rover.volts < WEAK && low.rover.power_w > low.rover.budget(), "{} V", low.rover.volts);
    assert!(worst < 0.8 * best, "{best} m fresh, {worst} low");
    // Easing off is enough to bring it back.
    run(&mut low, IDLE, 1.0);
    assert!(low.rover.volts > WEAK + 1.0 && low.rover.rail > 0.99);
}

#[test]
fn boost_by_lamplight_on_a_low_battery_dims_the_lamps_with_nothing_else_running() {
    let fed = |mode| {
        let mut game = hill(0.12, mode);
        game.clock = 0.0;
        run(&mut game, GO, 3.0);
        assert!(game.rover.lamps(game.light()).0);
        let lit = game.rover.rail;
        game.toggle_lights();
        run(&mut game, GO, 1.0);
        (lit, game.rover.rail)
    };
    let (lit, dark) = fed(DriveMode::Boost);
    assert!(lit < 0.85 && dark > 0.97, "fed {lit} with the lamps on, {dark} off");
    // Crawl leaves enough for both.
    assert_eq!(fed(DriveMode::Crawl), (1.0, 1.0));
}

#[test]
fn a_bigger_battery_from_an_earlier_save_keeps_its_charge_fraction() {
    let mut game = crate::new_game();
    let mut old: serde_json::Value = serde_json::from_str(&game.save()).unwrap();
    old.as_object_mut().unwrap().remove("starter_capacity_wh");
    old["rover"]["battery_wh"] = (0.75 * 240.0).into();
    game.load(&old.to_string()).unwrap();
    assert_eq!((game.rover.charge(), game.rover.spec.battery_wh), (0.75, OWN_WH));
    // One with a second pack on it had more than this holds.
    old["starter_capacity_wh"] = OWN_WH.into();
    old["rover"]["battery_wh"] = 200.0.into();
    game.load(&old.to_string()).unwrap();
    assert_eq!(game.rover.charge(), 1.0);
}
