// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What comes of putting a reader on one sensor or another.

use std::sync::Arc;
use tango_core::cargo::{Item, ItemKind};
use tango_core::game::Game;
use tango_core::glam::{Vec2, Vec3};
use tango_core::kit::Fitting;
use tango_core::loom::{Loom, Wire};
use tango_core::rover::Controls;
use tango_core::sense::{Input, Lead, Sense};
use tango_core::world::{Surface, World};

const IDLE: Controls = Controls { throttle: 0.0, steer: 0.0, handbrake: false, reach: 0.0, wrist: 0.0 };
const GO: Controls = Controls { throttle: 1.0, ..IDLE };

fn run(game: &mut Game, input: Controls, seconds: f32) {
    for _ in 0..(seconds * 60.0) as usize {
        game.tick(&input, 1.0 / 60.0);
    }
}

fn on(surface: Surface, slope: f32) -> Game {
    Game::in_world(Arc::new(World::bench(surface, 0.0, slope)), Vec2::splat(1000.0), 0.0)
}

fn wire(game: &mut Game, input: Input, lead: Lead) {
    let mut loom = game.kit.loom;
    loom.connect(input, lead);
    game.kit.loom = loom;
    run(game, IDLE, 0.05);
}

#[test]
fn as_the_depot_wires_it_every_window_tells_the_truth() {
    let mut game = on(Surface::Gravel, 0.0);
    run(&mut game, GO, 4.0);
    let r = &game.rover;
    let near = |input, truth: f32, by: f32| assert!((r.reads(input).unwrap() - truth).abs() < by, "{input:?} {:?} for {truth}", r.reads(input));
    near(Input::Speed, r.speed() * 3.6, 0.5);
    near(Input::Cruise, r.speed() * 3.6, 0.5);
    near(Input::Charge, r.charge() * 100.0, 0.01);
    near(Input::Volts, r.volts, 0.01);
    near(Input::Heat, r.drive.temperature(), 0.01);
    assert!(Input::ALL.into_iter().all(|i| game.sense_trouble(i).is_none()));
}

#[test]
fn a_driven_pair_counts_its_own_spinning_as_speed() {
    let mut game = on(Surface::Mud, -0.7);
    let (driven, idle) = (Sense::FrontWheels, Sense::RearWheels);
    let mut worst = 0.0f32;
    for _ in 0..240 {
        game.tick(&GO, 1.0 / 60.0);
        let r = &game.rover;
        worst = worst.max(r.sensed(driven).unwrap() - r.speed() * 3.6);
        assert!((r.sensed(idle).unwrap() - r.speed() * 3.6).abs() < 3.0);
    }
    assert!(worst > 8.0, "{worst}");
}

#[test]
fn a_reading_on_the_wrong_sensor_is_wrong_and_says_so() {
    let mut game = on(Surface::Gravel, 0.0);
    run(&mut game, IDLE, 0.5);
    wire(&mut game, Input::Heat, Lead::On(Sense::Charge));
    game.rover.battery_wh = 0.5 * game.rover.spec.battery_wh;
    assert!((game.rover.reads(Input::Heat).unwrap() - 60.0).abs() < 0.1);
    assert!(game.sense_trouble(Input::Heat).unwrap().contains("heat window says 60"));
    // The drive itself is as cool as it was, and the rest still reads.
    assert!(game.rover.drive.temperature() < 25.0 && game.sense_trouble(Input::Charge).is_none());
    wire(&mut game, Input::Heat, Lead::Off);
    assert_eq!(game.rover.reading(Input::Heat), None);
}

#[test]
fn the_thermostat_cools_what_it_is_told_is_hot() {
    let fan = |lead: Lead, celsius: f32| {
        let mut game = on(Surface::Gravel, 0.0);
        game.items.push(Item::at(ItemKind::Blower, game.rover.pos + Vec3::X * 3.0, game.rover.rot).tagged("kit-blower"));
        game.fit(Fitting::Blower);
        wire(&mut game, Input::Thermostat, lead);
        game.rover.drive.heat_to(celsius);
        run(&mut game, IDLE, 2.0);
        game.rover.drive.fan()
    };
    assert!(fan(Lead::Auto, 70.0) > 0.3 && fan(Lead::Auto, 20.0) == 0.0);
    // Full of charge is taken for hot, and air at road pressure for hotter.
    assert!(fan(Lead::On(Sense::Charge), 20.0) > 0.3);
    // On a pair of still wheels, or on nothing, a hot drive goes unnoticed.
    assert!(fan(Lead::On(Sense::FrontWheels), 70.0) == 0.0 && fan(Lead::Off, 70.0) == 0.0);
}

#[test]
fn the_spare_window_follows_what_is_fitted_until_it_is_put_somewhere() {
    let mut game = on(Surface::Gravel, 0.0);
    run(&mut game, IDLE, 0.5);
    game.items.retain(|i| i.kind != ItemKind::AirGauge);
    game.items.push(Item::at(ItemKind::AirGauge, game.rover.pos + Vec3::X * 3.0, game.rover.rot).tagged("kit-gauge"));
    game.fit(Fitting::Gauge);
    run(&mut game, IDLE, 0.1);
    assert!(game.rover.reading(Input::Spare).unwrap().ends_with("kPa"));
    wire(&mut game, Input::Spare, Lead::On(Sense::Load));
    assert!(game.rover.reading(Input::Spare).unwrap().ends_with('W'));
    // The gauge is no worse for having nowhere to show.
    assert!(game.rover.sensed(Sense::Tyres).is_some());
}

#[test]
fn all_of_it_comes_off_and_goes_back_in_one_go_and_is_saved() {
    let mut game = crate::new_game();
    run(&mut game, IDLE, 1.5);
    let depot = game.kit.loom;
    game.rewire(Loom::bare()).unwrap();
    run(&mut game, GO, 1.0);
    assert_eq!(game.rover.throttle, 0.0, "nothing tells the motor to turn");
    assert!(Input::ALL.into_iter().all(|i| game.rover.reads(i).is_none()));
    assert!(Wire::ALL.into_iter().all(|w| game.rover.fed(w) == 0.0));
    let mut later = crate::new_game();
    later.load(&game.save()).unwrap();
    assert_eq!(later.kit.loom, Loom::bare());

    game.rewire(depot).unwrap();
    game.connect(Input::Speed, Lead::On(Sense::FrontWheels)).unwrap();
    later.load(&game.save()).unwrap();
    assert_eq!(later.kit.loom, game.kit.loom);
    // It takes the tools off a post.
    game.place_rover(Vec2::new(2700.0, 2330.0), 0.0);
    assert!(game.rewire(Loom::bare()).is_err() && game.connect(Input::Speed, Lead::Off).is_err());
}

#[test]
fn survey_inputs_follow_the_board_and_keep_their_leads_across_saves() {
    let mut game = crate::new_game();
    run(&mut game, IDLE, 1.5);
    assert!(game.connect(Input::SurveyA, Lead::On(Sense::Pitch)).is_err());
    game.fit(Fitting::SurveyOsd);
    game.connect(Input::SurveyA, Lead::On(Sense::Pitch)).unwrap();
    game.connect(Input::SurveyB, Lead::Off).unwrap();

    let mut later = crate::new_game();
    later.load(&game.save()).unwrap();
    assert_eq!(later.kit.loom, game.kit.loom);
    assert_eq!(later.rover.spec.source(Input::SurveyB), None);
    later.rover.rot = tango_core::glam::Quat::from_rotation_x(15_f32.to_radians());
    assert_eq!(later.rover.reading(Input::SurveyA).as_deref(), Some("+15°"));
}
