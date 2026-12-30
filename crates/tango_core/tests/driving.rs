// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What the rover does when you drive it, checked through the same controls
//! the player has. Bench worlds isolate one surface and slope; the island
//! tests make real journeys.

use crate::shared_island as island;
use tango_core::game::events::ExplorationEvent::Found;
use std::sync::Arc;
use tango_core::game::{Driver, Event, Game};
use tango_core::glam::{Vec2, Vec3, Vec3Swizzles};
use tango_core::island;
use tango_core::rover::{Controls, DriveMode, RoverSpec};
use tango_core::world::{Surface, World};

fn bench(surface: Surface, grade_x: f32, grade_z: f32) -> Game {
    // Heading 0 faces north: a negative `grade_z` rises ahead of the nose.
    Game::in_world(Arc::new(World::bench(surface, grade_x, grade_z)), Vec2::new(1000.0, 1000.0), 0.0)
}

fn run(game: &mut Game, input: Controls, seconds: f32) {
    for _ in 0..(seconds * 60.0) as usize {
        game.tick(&input, 1.0 / 60.0);
    }
}

const GO: Controls = Controls { throttle: 1.0, steer: 0.0, handbrake: false, reach: 0.0, wrist: 0.0 };
const IDLE: Controls = Controls { throttle: 0.0, steer: 0.0, handbrake: false, reach: 0.0, wrist: 0.0 };

#[test]
fn parked_rover_sits_still_on_its_wheels() {
    let mut game = Game::in_world(island(), island::START, island::START_HEADING);
    run(&mut game, IDLE, 2.0);
    let settled = game.rover.pos;
    run(&mut game, IDLE, 6.0);
    assert_eq!(game.rover.grounded_wheels(), 4);
    assert!(game.rover.up().y > 0.97, "leaning: {}", game.rover.up().y);
    assert!(game.rover.pos.distance(settled) < 0.02, "crept {} m", game.rover.pos.distance(settled));
}

#[test]
fn parked_rover_holds_on_a_side_slope() {
    // 25 % cross slope on grass: well inside the tyres' grip.
    let mut game = bench(Surface::Grass, 0.25, 0.0);
    run(&mut game, IDLE, 2.0);
    let settled = game.rover.pos;
    run(&mut game, IDLE, 6.0);
    assert!(game.rover.pos.distance(settled) < 0.03, "slid {} m", game.rover.pos.distance(settled));
}

#[test]
fn asphalt_launch_is_brisk_and_straight_and_it_stops_when_released() {
    let mut game = bench(Surface::Asphalt, 0.0, 0.0);
    run(&mut game, IDLE, 1.0);
    let start = game.rover.pos;
    run(&mut game, GO, 4.0);
    let speed = game.rover.speed();
    assert!((5.0..8.5).contains(&speed), "top speed {speed}");
    assert!((game.rover.pos.x - start.x).abs() < 0.3, "wandered sideways");
    assert!(game.rover.battery_wh < game.rover.spec.battery_wh, "driving costs charge");
    run(&mut game, IDLE, 5.0);
    assert!(game.rover.vel.length() < 0.05, "still rolling at {}", game.rover.vel.length());
}

#[test]
fn mud_spins_the_wheels_and_covers_less_ground_than_asphalt() {
    let mut far = Vec::new();
    let mut slipped = Vec::new();
    for surface in [Surface::Asphalt, Surface::Mud] {
        let mut game = bench(surface, 0.0, 0.0);
        run(&mut game, IDLE, 1.0);
        let start = game.rover.pos;
        let mut slip = 0.0f32;
        for _ in 0..90 {
            game.tick(&GO, 1.0 / 60.0);
            slip = slip.max(game.rover.wheels.iter().map(|w| w.slip).fold(0.0, f32::max));
        }
        far.push(game.rover.pos.distance(start));
        slipped.push(slip);
    }
    assert!(slipped[0] < 0.3, "asphalt should hook up, slid {}", slipped[0]);
    assert!(slipped[1] > 1.0, "mud should spin, slid {}", slipped[1]);
    assert!(far[1] < far[0] * 0.6, "mud {} m vs asphalt {} m", far[1], far[0]);
}

#[test]
fn a_hill_the_road_climbs_defeats_the_same_rover_on_snow() {
    // 30 % grade, nose uphill.
    let climb = |surface| {
        let mut game = crate::all_wheels(bench(surface, 0.0, -0.3));
        run(&mut game, IDLE, 1.0);
        let start = game.rover.pos.y;
        run(&mut game, GO, 5.0);
        game.rover.pos.y - start
    };
    let (asphalt, snow) = (climb(Surface::Asphalt), climb(Surface::Snow));
    assert!(asphalt > 2.0, "asphalt climbed only {asphalt} m");
    assert!(snow < 0.3, "snow should not be climbable at 30 %: gained {snow} m");
}

#[test]
fn turning_hard_at_speed_slides_before_it_rolls_but_a_top_heavy_build_goes_over() {
    let swerve = |spec: RoverSpec| {
        let mut game = crate::all_wheels(bench(Surface::Asphalt, 0.0, 0.0));
        game.rover.spec = spec;
        run(&mut game, IDLE, 1.0);
        run(&mut game, GO, 3.0);
        let before = game.rover.heading();
        run(&mut game, Controls { steer: 1.0, ..GO }, 1.5);
        (game.rover.tipped(), (game.rover.heading() - before).abs())
    };
    let (tipped, turned) = swerve(RoverSpec::cooler());
    assert!(!tipped, "the stock cooler should stay on its wheels");
    assert!(turned > 0.5, "it should actually turn: {turned} rad");
    // Stack the load high: the mass sits far above the axles.
    let mut tall = RoverSpec::cooler();
    tall.body_offset.y = -0.55;
    for w in &mut tall.wheels {
        w.attach.y -= 0.62;
    }
    assert!(swerve(tall).0, "a tall, top-heavy build should roll in the same swerve");
}

#[test]
fn the_crane_pushes_a_fallen_rover_back_onto_its_wheels() {
    let mut game = bench(Surface::Grass, 0.0, 0.0);
    run(&mut game, IDLE, 1.0);
    game.rover.rot = tango_core::glam::Quat::from_rotation_z(1.6) * game.rover.rot;
    game.rover.pos.y += 0.2;
    run(&mut game, IDLE, 3.0);
    assert!(game.rover.tipped(), "it should lie where it fell");
    // Boom up and run out, then swung against the ground.
    for swing in [0.0, -0.05] {
        for _ in 0..180 {
            if game.rover.grounded_wheels() < 4 {
                let lift = (1.0 - game.arm.elev).clamp(-0.03, 0.03);
                game.arm.nudge(swing, lift);
            }
            game.tick(&Controls { reach: 1.0, ..IDLE }, 1.0 / 60.0);
        }
    }
    run(&mut game, IDLE, 2.0);
    assert!(game.rover.up().y > 0.9, "still down: up.y {}", game.rover.up().y);
    assert_eq!(game.rover.grounded_wheels(), 4);
}

#[test]
fn the_drive_to_the_jetty_logs_it_and_a_save_brings_the_moment_back() {
    let mut game = Game::in_world(island(), island::START, island::START_HEADING);
    let jetty = game.world.place_named("Saltgrass Jetty").unwrap();
    let mut driver = Driver::to(&game.world, &game.rover, game.world.places[jetty].pos, 4.0);
    let mut seconds = 0.0;
    while !driver.arrived() && seconds < 240.0 {
        let input = driver.controls(&game.rover);
        game.tick(&input, 1.0 / 60.0);
        seconds += 1.0 / 60.0;
    }
    run(&mut game, IDLE, 3.0);
    assert!(
        driver.arrived(),
        "never got there: at {:?} after {seconds} s, up {:?}, speed {}, throttle {}, wheels {:?}, next {:?}",
        game.rover.pos,
        game.rover.up(),
        game.rover.speed(),
        game.rover.throttle,
        game.rover.wheels.iter().map(|w| (w.grounded, w.surface, w.spin)).collect::<Vec<_>>(),
        driver.path.get(driver.next)
    );
    assert!(game.found[jetty].is_some(), "the jetty should count as found");
    assert!(game.events.contains(&Event::Exploration(Found(jetty))));
    assert!(!game.rover.tipped());

    let saved = game.save();
    let (pos, clock, charge) = (game.rover.pos, game.clock, game.rover.battery_wh);
    let mut later = Game::in_world(island(), island::START, island::START_HEADING);
    later.load(&saved).unwrap();
    assert!(later.rover.pos.distance(pos) < 1e-3);
    assert_eq!(later.clock, clock);
    assert_eq!(later.rover.battery_wh, charge);
    assert!(later.found[jetty].is_some());
    assert!(later.load("{}").is_err(), "rubbish must be refused");
    assert!(later.found[jetty].is_some(), "a refused load changes nothing");
}

#[test]
fn deep_water_floods_the_rover_and_recovery_returns_it_to_dry_ground() {
    let mut game = Game::in_world(island(), island::START, island::START_HEADING);
    run(&mut game, IDLE, 2.0);
    let home = game.rover.pos;
    // Dropped off the end of the jetty, well out in the bay.
    game.rover.pos = tango_core::glam::Vec3::new(2646.0, 0.5, 2640.0);
    run(&mut game, IDLE, 12.0);
    assert!(game.rover.flooded, "should have flooded at depth {}", game.rover.pos.y);
    run(&mut game, GO, 2.0);
    assert!(game.rover.wheels.iter().all(|w| w.spin.abs() < 0.5), "flooded motors must not drive");
    let before = game.clock;
    game.recover();
    run(&mut game, IDLE, 2.0);
    assert!(!game.rover.flooded);
    assert!(game.rover.pos.distance(home) < 1.0, "recovered to {:?}", game.rover.pos);
    assert!(game.clock - before >= 1800.0, "recovery costs island time");
}

#[test]
fn the_yard_charger_refills_a_parked_rover() {
    let mut game = Game::in_world(island(), island::START, island::START_HEADING);
    game.rover.battery_wh = 100.0;
    let depot = game.world.place_named("Saltgrass Depot").unwrap();
    let mut driver = Driver::to(&game.world, &game.rover, game.world.places[depot].pos, 2.0);
    for _ in 0..60 * 30 {
        let input = driver.controls(&game.rover);
        game.tick(&input, 1.0 / 60.0);
    }
    assert!(game.charging, "parked at {:?}", game.rover.pos);
    assert!(game.rover.battery_wh > 105.0);
}

#[test]
fn the_saddle_road_carries_a_stock_rover_up_the_mountain_and_costs_battery() {
    let mut game = Game::in_world(island(), island::START, island::START_HEADING);
    let saddle = game.world.place_named("Windy Saddle").unwrap();
    let mut driver = Driver::to(&game.world, &game.rover, game.world.places[saddle].pos, 4.0);
    let (start, full) = (game.rover.pos.y, game.rover.battery_wh);
    let mut seconds = 0.0;
    while !driver.arrived() && seconds < 600.0 {
        let input = driver.controls(&game.rover);
        game.tick(&input, 1.0 / 60.0);
        seconds += 1.0 / 60.0;
    }
    assert!(driver.arrived(), "stopped at {:?} after {seconds} s", game.rover.pos);
    assert!(game.found[saddle].is_some());
    assert!(game.rover.pos.y - start > 100.0, "the saddle is a real climb");
    assert!(!game.rover.tipped());
    let used = full - game.rover.battery_wh;
    assert!(used > 8.0 && used < 60.0, "the climb used {used} Wh");
}

#[test]
fn old_jetty_save_resumes_on_the_raised_deck() {
    let mut game = Game::in_world(island(), island::START, island::START_HEADING);
    let mut old: serde_json::Value = serde_json::from_str(&game.save()).unwrap();
    old.as_object_mut().unwrap().remove("jetty_battery");
    old["version"] = 1.into();
    old["rover"]["pos"] = serde_json::json!([2643.0, 3.0, 2560.0]);
    game.load(&old.to_string()).unwrap();
    run(&mut game, IDLE, 1.0);
    assert!(game.parked());
    assert!(!game.jetty_powered());
    assert!(game.rover.pos.y > game.world.height(2643.0, 2560.0));
}

#[test]
fn tyre_pressure_trades_mud_climbing_for_road_range() {
    let drive = |surface, grade: f32, soft| {
        let mut game = crate::all_wheels(bench(surface, 0.0, -grade));
        if soft {
            game.rover.tyres.service(true);
        }
        run(&mut game, IDLE, 3.2);
        let start = game.rover.pos;
        let charge = game.rover.battery_wh;
        run(&mut game, GO, 12.0);
        let distance = start.z - game.rover.pos.z;
        (distance, (charge - game.rover.battery_wh) / distance)
    };
    let firm = drive(Surface::Mud, 0.19, false);
    let soft = drive(Surface::Mud, 0.19, true);
    let road = drive(Surface::Asphalt, 0.0, false);
    let aired_down = drive(Surface::Asphalt, 0.0, true);
    assert!(soft.0 > 5.0 && soft.0 > firm.0 + 4.0);
    assert!(road.0 > 10.0 && aired_down.0 > 10.0 && aired_down.1 > road.1 * 1.1);
}

#[test]
fn tyre_pump_resumes_after_save_and_recovery() {
    let mut game = Game::in_world(island(), island::START, island::START_HEADING);
    game.fit(tango_core::kit::Fitting::Pump);
    game.rover.tyres.toggle();
    run(&mut game, IDLE, 3.2);
    let low = game.rover.tyres.pressure();
    game.rover.tyres.toggle();
    run(&mut game, IDLE, 2.0);
    let midway = game.rover.tyres.pressure();
    assert!(midway > low && midway < game.rover.tyres.target());
    let saved = game.save();
    game.rover.tyres.toggle();
    run(&mut game, IDLE, 1.5);
    game.load(&saved).unwrap();
    game.recover();
    assert_eq!(game.rover.tyres.pressure(), midway);
    run(&mut game, IDLE, 5.0);
    assert!(game.rover.tyres.pressure() > midway);
    assert_eq!(game.rover.tyres.pressure(), game.rover.tyres.target());
}

#[test]
fn lamps_follow_dusk_and_actual_direction_and_draw_power() {
    use tango_core::game::sun_height;
    let mut game = bench(Surface::Asphalt, 0.0, 0.0);
    let dark = sun_height(0.0);
    let noon = sun_height(780.0);
    game.clock = 0.0;
    let start = game.rover.battery_wh;
    run(&mut game, IDLE, 1.0);
    assert_eq!(game.rover.lamps(dark), (true, false));
    assert_eq!(game.rover.lamps(noon), (false, false));
    assert!((start - game.rover.battery_wh - 21.0 / 3600.0).abs() < 0.0001);
    let reverse = Controls { throttle: -1.0, ..IDLE };
    run(&mut game, GO, 2.0);
    run(&mut game, reverse, 0.2);
    assert!(game.rover.speed() > 0.2 && game.rover.throttle < 0.0);
    assert!(game.rover.brake_lights());
    assert_eq!(game.rover.lamps(dark), (true, false));
    run(&mut game, reverse, 2.0);
    assert_eq!(game.rover.lamps(noon), (false, true));
    assert!(!game.rover.brake_lights());
    run(&mut game, IDLE, 0.25);
    assert!(game.rover.brake_lights() && game.rover.lamps(noon).1);
    game.rover.flooded = true;
    assert!(!game.rover.brake_lights());
    assert_eq!(game.rover.lamps(dark), (false, false));
}

#[test]
fn headlight_switch_survives_loading_until_daylight_changes() {
    let mut game = Game::in_world(island(), island::START, island::START_HEADING);
    game.clock = 0.0;
    game.toggle_lights();
    let saved = game.save();
    game.toggle_lights();
    game.load(&saved).unwrap();
    run(&mut game, IDLE, 0.5);
    assert_eq!(game.rover.power_w, 9.0);
    game.clock = 43200.0;
    run(&mut game, IDLE, 0.5);
    game.clock = 86400.0;
    run(&mut game, IDLE, 0.5);
    assert_eq!(game.rover.power_w, 21.0);
}

#[test]
fn hard_stops_on_a_camber_leave_room_to_steer() {
    for surface in [Surface::Asphalt, Surface::Gravel, Surface::Grass] {
        for brake in [Controls { handbrake: true, ..IDLE }, Controls { throttle: -1.0, ..IDLE }] {
            let mut game = bench(surface, 0.08, 0.0);
            run(&mut game, IDLE, 1.0);
            run(&mut game, GO, 3.0);
            let heading = game.rover.heading();
            let start = game.rover.pos;
            assert!(game.rover.speed() > 4.0);
            for _ in 0..180 {
                game.tick(&brake, 1.0 / 60.0);
                let turn = (game.rover.heading() - heading).to_degrees();
                assert!(turn.abs() < 10.0, "{surface:?} swung {turn} degrees");
                if game.rover.speed() < 0.1 {
                    break;
                }
            }
            assert!(game.rover.vel.length() < 0.3, "{surface:?} still moving");
            assert!(game.rover.pos.distance(start) < 6.0, "{surface:?} ran long");
        }
    }
}

#[test]
fn brake_lights_distinguish_braking_from_parking() {
    let mut game = bench(Surface::Asphalt, 0.0, 0.0);
    run(&mut game, GO, 2.0);
    assert!(!game.rover.brake_lights());
    let stop = Controls { handbrake: true, ..IDLE };
    run(&mut game, stop, 0.1);
    assert!(game.rover.brake_lights());
    run(&mut game, stop, 4.0);
    assert!(!game.rover.brake_lights());
}

#[test]
fn wheelspin_marks_the_camera_until_the_blade_passes() {
    for surface in [Surface::Asphalt, Surface::Mud, Surface::Snow] {
        let mut g = bench(surface, 0.0, 0.0);
        run(&mut g, IDLE, 1.0);
        assert!(g.rover.glass.spots.is_empty());
        run(&mut g, GO, 4.0);
        run(&mut g, IDLE, 5.0);
        let count = g.rover.glass.spots.len();
        if surface == Surface::Asphalt {
            assert_eq!(count, 0);
            continue;
        }
        assert!(count > 2, "{surface:?}: {count}");
        g.rover.glass.wipe();
        run(&mut g, IDLE, 0.20);
        let left = g.rover.glass.spots.len();
        assert!(left > 0 && left < count);
        let save = g.save();
        run(&mut g, IDLE, 1.0);
        assert!(g.rover.glass.spots.is_empty());
        g.load(&save).unwrap();
        assert_eq!(g.rover.glass.spots.len(), left);
        run(&mut g, IDLE, 0.7);
        assert!(g.rover.glass.angle().is_none());
        assert!(g.rover.glass.spots.is_empty());
    }
}

#[test]
fn crawl_parks_within_a_wheel_radius_of_release() {
    let mut game = bench(Surface::Asphalt, 0.0, 0.0);
    game.rover.drive.mode = DriveMode::Crawl;
    for sign in [1.0, -1.0] {
        let start = game.rover.pos;
        run(&mut game, Controls { throttle: sign, ..GO }, 1.0);
        let release = game.rover.pos;
        assert!((0.4..0.65).contains(&((start.z - release.z) * sign)));
        run(&mut game, IDLE, 1.0);
        assert!(release.distance(game.rover.pos) < game.rover.spec.wheel_radius);
    }
}

#[test]
fn a_hot_boost_drive_still_brakes_downhill() {
    let slowing = |hot: bool| {
        let mut game = bench(Surface::Asphalt, 0.0, 0.12);
        game.rover.drive.mode = DriveMode::Boost;
        run(&mut game, GO, 3.0);
        if hot {
            game.rover.drive.heat_to(98.0);
        }
        let before = game.rover.speed();
        run(&mut game, Controls { throttle: -1.0, ..GO }, 0.6);
        before - game.rover.speed()
    };
    let cold = slowing(false);
    assert!(cold > 1.0 && slowing(true) >= cold - 0.1);
}

#[test]
fn boost_buys_height_and_a_hot_drive_cools_when_parked() {
    let mut game = crate::all_wheels(bench(Surface::Asphalt, 0.0, -0.43));
    let mut normal = crate::all_wheels(bench(Surface::Asphalt, 0.0, -0.43));
    game.rover.drive.mode = DriveMode::Boost;
    run(&mut normal, GO, 5.0);
    run(&mut game, GO, 5.0);
    assert!(game.rover.pos.y > normal.rover.pos.y + 1.5);
    assert!(game.rover.battery_wh < normal.rover.battery_wh);
    run(&mut game, GO, 25.0);
    let hot = game.rover.drive;
    assert!(hot.limited());
    let save = game.save();
    game.rover.drive.cycle();
    game.load(&save).unwrap();
    assert_eq!(game.rover.drive.mode, hot.mode);
    assert_eq!(game.rover.drive.temperature(), hot.temperature());
    // Back in the amber band. A restart or turning the knob must
    // not give us boost sooner than waiting for the converter to reset.
    run(&mut game, IDLE, 5.0);
    assert!((70.0..80.0).contains(&game.rover.drive.temperature()), "{} C from {} C", game.rover.drive.temperature(), hot.temperature());
    let cooling = game.save();
    game.rover.drive.heat_to(20.0);
    game.load(&cooling).unwrap();
    game.rover.drive.cycle();
    assert!(game.rover.drive.limited());
    run(&mut game, IDLE, 6.0);
    assert!(game.rover.speed().abs() < 0.1, "rolled away while cooling");
    assert!(!game.rover.drive.limited());
}

#[test]
fn a_dry_landing_below_the_ridge_keeps_the_tow_uphill() {
    let mut game = Game::in_world(island(), Vec2::new(1849.0, 1226.0), 0.0);
    run(&mut game, IDLE, 1.5);
    let ridge = game.rover.pos;
    run(&mut game, GO, 2.6);
    // It slides a long way on the brakes. Let it land.
    run(&mut game, IDLE, 6.0);
    for _ in 0..20 {
        if game.rover.vel.length() < 0.1 {
            break;
        }
        run(&mut game, IDLE, 1.0);
    }
    assert!(game.rover.vel.length() < 0.1, "still sliding: {}", game.rover.vel);
    assert_eq!(game.rover.grounded_wheels(), 4, "up {}, {:?} from the ridge", game.rover.up(), game.rover.pos - ridge);
    assert!(game.rover.pos.y < ridge.y - 12.0);
    assert!(game.uphill_recovery(), "{:?}, up {}, at {}", game.safe, game.rover.up(), game.rover.pos);
    let save = game.save();
    let bottom = game.rover.pos;
    // Farther along the slope, on the levellest ground about there.
    let on = (0..64)
        .map(|k| bottom.xz() + Vec2::from_angle(k as f32 * std::f32::consts::TAU / 64.0) * 42.0)
        .filter(|p| game.world.ground(p.x, p.y).water.is_none())
        .max_by(|a, b| game.world.normal(a.x, a.y).y.total_cmp(&game.world.normal(b.x, b.y).y))
        .unwrap();
    game.rover.pos = Vec3::new(on.x, game.world.height(on.x, on.y) + 0.3, on.y);
    game.rover.rot = tango_core::glam::Quat::from_rotation_y(-game.rover.heading());
    game.rover.vel = Vec3::ZERO;
    run(&mut game, IDLE, 4.0);
    assert!(game.rover.pos.distance(bottom) > 30.0, "{bottom} -> {}, up {}", game.rover.pos, game.rover.up());
    assert!(!game.uphill_recovery());
    let here = game.rover.pos;
    game.recover();
    assert!(game.rover.pos.distance(here) < 1.0);

    // Or come back to that same landing and call the tow.
    game.load(&save).unwrap();
    run(&mut game, IDLE, 4.0);
    assert!(game.uphill_recovery());
    game.recover();
    assert!(!game.uphill_recovery());
    run(&mut game, IDLE, 3.0);
    assert!(game.rover.pos.distance(ridge) < 8.0 && game.rover.pos.y > ridge.y - 4.0, "{ridge:?} -> {:?}", game.rover.pos);
}

#[test]
fn tow_leaves_time_to_choose_another_route_at_the_lip_of_a_drop() {
    let mut game = Game::in_world(island(), Vec2::new(1849.0, 1226.0), 0.0);
    // Pull away just as the survey will catch all four wheels on the lip.
    run(&mut game, IDLE, 1.5);
    let ridge = game.rover.pos;
    run(&mut game, GO, 2.6);
    run(&mut game, IDLE, 6.0);
    assert!(game.uphill_recovery(), "up {}, {:?} from the ridge", game.rover.up(), game.rover.pos - ridge);
    assert!(game.rover.pos.y < ridge.y - 15.0);

    game.recover();
    let unloaded = game.rover.pos;
    assert!(unloaded.distance(ridge) < 4.0);
    run(&mut game, IDLE, 6.0);
    assert!(game.rover.pos.distance(unloaded) < 0.1, "{unloaded:?} -> {:?}", game.rover.pos);
    run(&mut game, Controls { throttle: -1.0, ..IDLE }, 2.5);
    assert!(game.rover.pos.z > unloaded.z + 0.5);
}
