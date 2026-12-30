// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Gearboxes and motor controllers: what each is good for, and what it costs.

use std::sync::Arc;
use tango_core::game::Game;
use tango_core::gearing::{Controller, Gearbox};
use tango_core::glam::Vec2;
use tango_core::island;
use tango_core::kit::{Fitting, Spot};
use tango_core::rover::{Controls, DriveMode};
use tango_core::world::{Surface, World};

const IDLE: Controls = Controls { throttle: 0.0, steer: 0.0, handbrake: false, reach: 0.0, wrist: 0.0 };
const GO: Controls = Controls { throttle: 1.0, ..IDLE };

/// On a slope with all four wheels pulling, so grip is not what is measured.
fn bench(surface: Surface, grade: f32, tags: &[&str]) -> Game {
    let mut game = crate::all_wheels(Game::in_world(Arc::new(World::bench(surface, 0.0, -grade)), Vec2::splat(1000.0), 0.0));
    game.kit.fitted.extend(tags.iter().map(|t| t.to_string()));
    run(&mut game, IDLE, 1.0);
    game
}

fn run(game: &mut Game, input: Controls, seconds: f32) {
    for _ in 0..(seconds * 60.0) as usize {
        game.tick(&input, 1.0 / 60.0);
    }
}

fn kmh(game: &Game) -> f32 {
    game.rover.speed() * 3.6
}

/// Use the dash's first amber bar to shift up. Wait until only one
/// bar remains before shifting down, even across a wide step.
fn drive(game: &mut Game, seconds: f32) {
    for _ in 0..(seconds * 60.0) as usize {
        let r = &mut game.rover;
        let (gearbox, gears) = (r.spec.gearbox, r.gears);
        if !gears.changing() && gears.revs > 6.5 / 8.0 {
            r.gears.shift(gearbox, true);
        } else if !gears.changing() && gears.revs < 1.5 / 8.0 {
            r.gears.shift(gearbox, false);
        }
        game.tick(&GO, 1.0 / 60.0);
    }
}

/// Speed after `seconds`, metres covered and how hot it is.
fn trial(surface: Surface, grade: f32, tags: &[&str], mode: DriveMode, seconds: f32) -> (f32, f32, f32) {
    let mut game = bench(surface, grade, tags);
    game.rover.drive.mode = mode;
    let from = game.rover.pos;
    drive(&mut game, seconds);
    let out = (kmh(&game), game.rover.pos.distance(from), game.rover.drive.temperature());
    println!("{surface:?} {grade} {tags:?} {mode:?} {seconds} s: {:.1} km/h, {:.1} m, {:.0} C", out.0, out.1, out.2);
    out
}

#[test]
fn gears_are_faster_on_the_road_and_the_manual_box_beats_the_automatic() {
    let [fixed, manual, auto] = [&[][..], &["kit-manual"], &["kit-auto"]].map(|t| trial(Surface::Asphalt, 0.0, t, DriveMode::Normal, 14.0));
    assert!(manual.0 > fixed.0 * 1.15 && auto.0 > fixed.0 * 1.08, "{fixed:?} {manual:?} {auto:?}");
    assert!(manual.0 > auto.0 && manual.1 > auto.1, "{manual:?} {auto:?}");
    let kg = |tag: &str| bench(Surface::Asphalt, 0.0, &[tag]).rover.spec.mass;
    assert!(kg("kit-manual") + 1.0 < kg("kit-auto"));
}

#[test]
fn rear_drive_can_creep_and_cruise_on_either_box() {
    let speeds = |tag: Option<&str>, range: i8, gearing: i8| {
        let mut game = Game::in_world(Arc::new(World::bench(Surface::Asphalt, 0.0, 0.0)), Vec2::splat(1000.0), 0.0);
        game.kit.fitted.extend(tag.map(str::to_owned));
        game.kit.layout.drive = tango_core::kit::End::Tail;
        game.setup.range = range;
        game.setup.gearing = gearing;
        game.rover.spec = game.setup.spec();
        run(&mut game, IDLE, 1.0);
        game.rover.drive.mode = DriveMode::Crawl;
        run(&mut game, GO, 5.0);
        assert!(game.rover.spec.wheels[2].driven && !game.rover.spec.wheels[0].driven);
        let mut low = f32::MAX;
        let mut high = f32::MIN;
        let start = game.rover.pos;
        for _ in 0..120 {
            game.tick(&GO, 1.0 / 60.0);
            low = low.min(kmh(&game));
            high = high.max(kmh(&game));
        }
        let crawl = game.rover.pos.distance(start) * 1.8;
        assert!(high - low < 0.12, "{tag:?} range {range} final {gearing} surges from {low} to {high}");
        game.rover.drive.mode = DriveMode::Normal;
        drive(&mut game, 18.0);
        let road = kmh(&game);
        println!("{tag:?} range {range} final {gearing}: {crawl:.2} / {road:.1} km/h");
        (crawl, road)
    };
    let fixed = speeds(None, 0, 0);
    for tag in ["kit-manual", "kit-auto"] {
        let (crawl, road) = speeds(Some(tag), 0, 0);
        assert!(crawl > 0.2 && crawl < fixed.0 * 0.6 && road > fixed.1 * 1.15);
    }
    let [close, wide] = [-2, 2].map(|range| speeds(Some("kit-auto"), range, 0));
    assert!(wide.0 < close.0 * 0.8 && wide.1 > close.1);
    assert!(speeds(Some("kit-auto"), 2, -2).0 < wide.0);
    let [short, long] = [-2, 2].map(|final_drive| speeds(Some("kit-auto"), 0, final_drive));
    assert!(short.0 < long.0 && short.1 < long.1);
}

#[test]
fn low_gear_climbs_better_and_cooler() {
    let [fixed, manual, auto] = [&[][..], &["kit-manual"], &["kit-auto"]].map(|t| trial(Surface::Rock, 0.4, t, DriveMode::Normal, 20.0));
    // On one gear it cooks itself and stops. On low it walks up.
    for geared in [manual, auto] {
        assert!(geared.1 > fixed.1 * 2.0 && geared.2 < fixed.2 - 20.0, "{fixed:?} {geared:?}");
    }
}

#[test]
fn the_wrong_gear_labours() {
    let climb = |ups: usize| {
        let mut game = bench(Surface::Rock, 0.3, &["kit-manual"]);
        for _ in 0..ups {
            assert!(game.rover.gears.shift(Gearbox::Manual, true));
        }
        let from = game.rover.pos;
        run(&mut game, GO, 15.0);
        (game.rover.pos.distance(from), game.rover.drive.temperature())
    };
    let (low, high) = (climb(0), climb(2));
    assert!(high.0 < low.0 * 0.8 && high.1 > low.1 + 5.0, "low {low:?} high {high:?}");
}

#[test]
fn a_manual_box_waits_to_be_told_until_the_crane_is_in_hand() {
    let mut game = bench(Surface::Asphalt, 0.0, &["kit-manual"]);
    run(&mut game, GO, 6.0);
    let screaming = kmh(&game);
    assert_eq!(game.rover.gears.gear, 0, "nobody touched the lever");
    game.rover.gears.hands_full = true;
    assert!(!game.rover.gears.shift(Gearbox::Manual, true));
    run(&mut game, GO, 6.0);
    assert!(game.rover.gears.gear == 2 && kmh(&game) > screaming * 1.3);
    // Hands free again, it stays where it is and is the driver's to change.
    game.rover.gears.hands_full = false;
    run(&mut game, Controls { handbrake: true, ..IDLE }, 5.0);
    assert_eq!(game.rover.gears.gear, 2);
    assert!(game.rover.gears.shift(Gearbox::Manual, false));
}

#[test]
fn an_automatic_box_does_not_hunt() {
    for (grade, throttle) in [(0.0, 0.3), (0.0, 1.0), (0.12, 0.6), (0.12, 1.0), (0.25, 1.0)] {
        let mut game = bench(Surface::Gravel, grade, &["kit-auto"]);
        run(&mut game, Controls { throttle, ..IDLE }, 12.0);
        let (mut changes, mut was) = (0, game.rover.gears.gear);
        for _ in 0..600 {
            game.tick(&Controls { throttle, ..IDLE }, 1.0 / 60.0);
            changes += usize::from(game.rover.gears.gear != was);
            was = game.rover.gears.gear;
        }
        assert!(changes <= 1, "{changes} changes in ten seconds on {grade} at {throttle}");
    }
}

#[test]
fn the_trailing_axle_does_not_hold_the_rest_back() {
    let six = trial(Surface::Asphalt, 0.0, &["kit-manual", "kit-axle"], DriveMode::Normal, 16.0);
    let fixed = trial(Surface::Asphalt, 0.0, &["kit-axle"], DriveMode::Normal, 16.0);
    assert!(six.0 > fixed.0 * 1.1, "{six:?} {fixed:?}");
}

#[test]
fn each_controller_suits_something_else() {
    // A short burst, and then a long haul.
    let burst = |tags: &[&str]| trial(Surface::Asphalt, 0.0, tags, DriveMode::Boost, 5.0);
    let (own, race, field) = (burst(&[]), burst(&["kit-race"]), burst(&["kit-field"]));
    assert!(race.1 > own.1 * 1.08 && field.1 < own.1, "own {own:?} race {race:?} field {field:?}");
    let haul = |tags: &[&str]| trial(Surface::Rock, 0.3, tags, DriveMode::Normal, 24.0);
    let (own, race, field) = (haul(&["kit-motors"]), haul(&["kit-motors", "kit-race"]), haul(&["kit-motors", "kit-field"]));
    assert!(race.2 > 85.0 && field.2 < own.2 - 25.0, "own {own:?} race {race:?} field {field:?}");
    assert!(field.1 > own.1 * 0.85 && race.1 < own.1 * 0.5, "own {own:?} race {race:?} field {field:?}");
}

/// A steep wet track that two driven wheels cannot hold: they spin, and the
/// box is not to take that for speed.
#[test]
fn an_automatic_box_does_not_change_up_on_spinning_wheels() {
    let mut game = crate::new_game();
    game.kit.fitted.push("kit-auto".into());
    game.place_rover(Vec2::new(2488.8, 2313.5), 5.4f32.to_radians());
    run(&mut game, IDLE, 1.0);
    let mut spun = 0.0f32;
    for _ in 0..240 {
        game.tick(&GO, 1.0 / 60.0);
        spun = spun.max(game.rover.gears.revs);
        assert!(game.rover.gears.gear == 0 || kmh(&game) > 4.0, "changed up at {:.1} km/h", kmh(&game));
    }
    assert!(spun > 0.61, "the wheels never spun: {spun}");
}

/// On a middling hill the automatic finds a gear worth having.
#[test]
fn the_automatic_keeps_up_with_one_gear_on_a_gentle_hill() {
    let [fixed, auto] = [&[][..], &["kit-auto"]].map(|t| trial(Surface::Gravel, 0.12, t, DriveMode::Normal, 14.0));
    assert!(auto.1 > fixed.1 * 0.8 && auto.2 < fixed.2 + 8.0, "{fixed:?} {auto:?}");
}

#[test]
fn one_box_goes_on_in_place_of_the_other_and_is_kept() {
    let mut game = crate::new_game();
    let hall = game.world.plots.halls[0];
    game.place_rover(hall.centre, hall.yaw);
    run(&mut game, IDLE, 1.0);
    let find = |g: &Game, tag: &str| island::tagged(&g.items, tag).unwrap();
    for tag in ["kit-manual", "kit-auto", "kit-race"] {
        let i = find(&game, tag);
        assert!(game.bench_parts().contains(&i), "{tag} is out of reach of the spanners");
        assert!(game.owing(i).is_some());
        assert!(game.bench_put(i, Spot::On).is_err(), "{tag} is not paid for");
    }
    game.stores.credit = 100;
    game.bench_put(find(&game, "kit-manual"), Spot::On).unwrap();
    game.bench_put(find(&game, "kit-race"), Spot::On).unwrap();
    assert_eq!((game.rover.spec.gearbox, game.rover.spec.controller), (Gearbox::Manual, Controller::Race));
    assert!(game.turn_dial(tango_core::setup::Dial::Range, 2));
    assert!(game.rover.gears.shift(Gearbox::Manual, true));
    run(&mut game, IDLE, 0.5);
    let mut later = crate::new_game();
    later.load(&game.save()).unwrap();
    assert_eq!(later.rover.spec.ratios, tango_core::gearing::ratios(2));
    assert_eq!((later.rover.spec.gearbox, later.rover.spec.controller, later.rover.gears.gear), (Gearbox::Manual, Controller::Race, 1));

    game.bench_put(find(&game, "kit-auto"), Spot::On).unwrap();
    let manual = find(&game, "kit-manual");
    assert_eq!(game.rover.spec.gearbox, Gearbox::Auto);
    assert!(game.owing(manual).is_none() && game.in_store(manual));
    let credit = game.stores.credit;
    run(&mut game, IDLE, 1.0);
    game.bench_put(manual, Spot::On).unwrap();
    assert_eq!((game.rover.spec.gearbox, game.stores.credit), (Gearbox::Manual, credit));
    game.bench_put(manual, Spot::Ground).unwrap();
    assert_eq!(game.rover.spec.gearbox, Gearbox::Fixed);
    assert!(!game.kit.has(Fitting::Gearbox));
}

/// Trying stronger motors out changes how it goes, and nothing that is kept.
#[test]
fn the_motor_strength_dial_is_stock_until_turned_and_is_not_saved() {
    let go = |times: Option<f32>| {
        let mut game = bench(Surface::Gravel, 0.12, &[]);
        if let Some(times) = times {
            game.rover.drive.set_strength(times);
        }
        run(&mut game, GO, 6.0);
        (game.rover.pos, kmh(&game))
    };
    let (stock, one, two, half) = (go(None), go(Some(1.0)), go(Some(2.0)), go(Some(0.5)));
    assert_eq!(stock, one);
    assert!(two.1 > stock.1 * 1.15 && half.1 < stock.1 * 0.8, "half {} stock {} double {}", half.1, stock.1, two.1);
    let mut game = crate::new_game();
    game.rover.drive.set_strength(3.0);
    let mut later = crate::new_game();
    later.load(&game.save()).unwrap();
    assert_eq!(later.rover.drive.strength(), 1.0);
}
