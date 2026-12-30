// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The voltage under load, and what it does to the rover.

use std::sync::Arc;
use tango_core::game::Game;
use tango_core::glam::Vec2;
use tango_core::kit::part;
use tango_core::rover::power::WEAK;
use tango_core::rover::{Controls, RoverSpec};
use tango_core::world::{Surface, World};

const GO: Controls = Controls { throttle: 1.0, steer: 0.0, handbrake: false, reach: 0.0, wrist: 0.0 };
const IDLE: Controls = Controls { throttle: 0.0, ..GO };

fn run(game: &mut Game, input: Controls, seconds: f32) {
    for _ in 0..(seconds * 60.0) as usize {
        game.tick(&input, 1.0 / 60.0);
    }
}

/// At the foot of a steep grass bank, nose uphill.
fn hill(charge: f32, parts: &[&str]) -> Game {
    let mut game = Game::in_world(Arc::new(World::bench(Surface::Grass, 0.0, -0.25)), Vec2::splat(1000.0), 0.0);
    game.rig(&["front-shafts"].iter().chain(parts).map(|k| part(k).unwrap()).collect::<Vec<_>>());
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
    let mut full = hill(1.0, &[]);
    let mut half = hill(0.5, &[]);
    let (a, b) = (climbed(&mut full), climbed(&mut half));
    assert!((a - b).abs() < 0.02 * a, "{a} m up on a full battery, {b} on half");
    assert_eq!(half.rover.rail, 1.0);
}

#[test]
fn a_hot_motor_on_a_low_battery_sags_until_it_eases_off() {
    let mut fresh = hill(1.0, &["hot-motor"]);
    let mut low = hill(0.1, &["hot-motor"]);
    let [best, worst] = [&mut fresh, &mut low].map(climbed);
    assert!(low.rover.volts < WEAK && low.rover.power_w > low.rover.budget(), "{} V", low.rover.volts);
    assert!(worst < 0.8 * best, "{best} m fresh, {worst} low");
    // Easing off is enough to bring it back.
    run(&mut low, IDLE, 1.0);
    assert!(low.rover.volts > WEAK + 1.0 && low.rover.rail > 0.99);
}

#[test]
fn a_hot_motor_on_a_low_battery_dims_the_lamps() {
    let fed = |parts: &[&str], throttle| {
        let mut game = hill(0.145, parts);
        game.clock = 0.0;
        let go = Controls { throttle, ..GO };
        run(&mut game, go, 3.0);
        assert!(game.rover.lamps(game.light()).0);
        let lit = game.rover.rail;
        game.toggle_lights();
        run(&mut game, go, 1.0);
        (lit, game.rover.rail)
    };
    let (lit, dark) = fed(&["hot-motor"], 1.0);
    assert!(lit < 0.85 && dark > 0.97, "fed {lit} with the lamps on, {dark} off");
    // A light foot leaves enough for both.
    assert_eq!(fed(&[], 0.15), (1.0, 1.0));
}

#[test]
fn a_bigger_battery_from_an_earlier_save_keeps_its_charge_fraction() {
    let mut game = crate::new_game();
    let mut old: serde_json::Value = serde_json::from_str(&game.save()).unwrap();
    old.as_object_mut().unwrap().remove("starter_capacity_wh");
    old["rover"]["battery_wh"] = (0.75 * 240.0).into();
    game.load(&old.to_string()).unwrap();
    let own = RoverSpec::starter().battery_wh;
    assert_eq!((game.rover.charge(), game.rover.spec.battery_wh), (0.75, own));
    // One with a second pack on it had more than this holds.
    old["starter_capacity_wh"] = own.into();
    old["rover"]["battery_wh"] = 200.0.into();
    game.load(&old.to_string()).unwrap();
    assert_eq!(game.rover.charge(), 1.0);
}

#[test]
fn a_lamp_pack_never_runs_short_where_the_day_pack_does() {
    let mut day = hill(0.2, &["hot-motor"]);
    let mut lamp = hill(0.2, &["hot-motor", "big-pack"]);
    let [a, b] = [&mut day, &mut lamp].map(climbed);
    assert!(lamp.rover.volts > day.rover.volts + 0.4 && b > a, "{b} m on the big one, {a} on the small");
}
