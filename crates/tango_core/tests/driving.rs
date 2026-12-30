// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What the rover does when you drive it, checked through the same controls
//! the player has. Bench worlds isolate one surface and slope; the island
//! tests make real journeys.

use crate::shared_island as island;
use std::sync::Arc;
use tango_core::game::{Driver, Game};
use tango_core::glam::Vec2;
use tango_core::island;
use tango_core::rover::{Controls, RoverSpec};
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
    assert!((8.0..11.0).contains(&speed), "top speed {speed}");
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
    // A chirp as it leaves the line, and then it is away.
    assert!(slipped[0] < 1.5, "asphalt should hook up, slid {}", slipped[0]);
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
        // Eased up to speed, or the tall one goes over backwards on the spot.
        for step in 1..=20 {
            run(&mut game, Controls { throttle: step as f32 / 20.0, ..GO }, 0.25);
        }
        let before = game.rover.heading();
        let mut over = false;
        for _ in 0..90 {
            run(&mut game, Controls { steer: 1.0, ..GO }, 1.0 / 60.0);
            over |= game.rover.up().y < 0.7;
        }
        (over,(game.rover.heading() - before).abs())
    };
    let (tipped, turned) = swerve(RoverSpec::starter());
    assert!(!tipped, "the stock rover should stay on its wheels");
    assert!(turned > 0.5, "it should actually turn: {turned} rad");
    // Stack the load high: the mass sits far above the axles.
    let mut tall = RoverSpec::starter();
    tall.body_offset.y = -0.55;
    for w in &mut tall.wheels {
        // Driven by all four, or it would rear up before it got going.
        w.driven = true;
        w.attach.y -= 0.62;
    }
    let (tipped, turned) = swerve(tall);
    assert!(tipped, "a tall, top-heavy build should roll in the same swerve, and it turned {turned} rad");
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
fn the_drive_to_the_jetty_and_a_save_brings_the_moment_back() {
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
    assert!(!game.rover.tipped());

    let saved = game.save();
    let (pos, clock, charge) = (game.rover.pos, game.clock, game.rover.battery_wh);
    let mut later = Game::in_world(island(), island::START, island::START_HEADING);
    later.load(&saved).unwrap();
    assert!(later.rover.pos.distance(pos) < 1e-3);
    assert_eq!(later.clock, clock);
    assert_eq!(later.rover.battery_wh, charge);
    assert!(later.load("{}").is_err(), "rubbish must be refused");
    assert_eq!(later.clock, clock, "a refused load changes nothing");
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
    assert!(game.rover.pos.y - start > 100.0, "the saddle is a real climb");
    assert!(!game.rover.tipped());
    let used = full - game.rover.battery_wh;
    assert!(used > 8.0 && used < 60.0, "the climb used {used} Wh");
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
            assert!(game.rover.pos.distance(start) < 7.0, "{surface:?} ran long: {} m", game.rover.pos.distance(start));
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
        // It is the front pair that throws it up there.
        let mut g = crate::all_wheels(bench(surface, 0.0, 0.0));
        run(&mut g, IDLE, 1.0);
        assert!(g.rover.glass.spots.is_empty());
        run(&mut g, GO, 8.0);
        run(&mut g, IDLE, 5.0);
        let count = g.rover.glass.spots.len();
        if surface == Surface::Asphalt {
            assert_eq!(count, 0);
            continue;
        }
        assert!(count > 2, "{surface:?}: {count}");
        g.rover.glass.wipe();
        run(&mut g, IDLE, 0.30);
        let left = g.rover.glass.spots.len();
        assert!(left < count, "{surface:?}: {left} of {count} left");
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
fn a_light_foot_parks_within_a_wheel_radius_of_release() {
    let mut game = bench(Surface::Asphalt, 0.0, 0.0);
    for sign in [1.0, -1.0] {
        let start = game.rover.pos;
        run(&mut game, Controls { throttle: 0.08 * sign, ..GO }, 1.0);
        let release = game.rover.pos;
        assert!((0.4..0.65).contains(&((start.z - release.z) * sign)));
        run(&mut game, IDLE, 1.0);
        assert!(release.distance(game.rover.pos) < game.rover.spec.wheel_radius);
    }
}

/// Heat takes the pull out of the motor. The brakes are not the motor.
#[test]
fn a_hot_motor_still_brakes_downhill() {
    let slowing = |hot: bool| {
        let mut game = bench(Surface::Asphalt, 0.0, 0.12);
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

/// It goes weak a little at a time, and comes back the same way.
#[test]
fn a_motor_kept_at_it_goes_weak_and_cools_when_parked() {
    let climb = |celsius: f32| {
        let mut game = crate::all_wheels(bench(Surface::Asphalt, 0.0, -0.43));
        game.rover.drive.heat_to(celsius);
        let from = game.rover.pos.y;
        run(&mut game, GO, 4.0);
        (game.rover.pos.y - from, game)
    };
    let [cold, warm, hot] = [climb(20.0), climb(95.0), climb(110.0)];
    println!("{:.1} m cold, {:.1} at 95 and {:.1} at 110", cold.0, warm.0, hot.0);
    assert!(cold.0 > warm.0 && warm.0 > hot.0);
    let mut game = hot.1;
    assert!(game.rover.drive.limited());
    let was = game.rover.drive.temperature();
    let save = game.save();
    game.rover.drive.heat_to(20.0);
    game.load(&save).unwrap();
    assert_eq!(game.rover.drive.temperature(), was);
    run(&mut game, IDLE, 30.0);
    assert!(game.rover.speed().abs() < 0.1, "rolled away while cooling");
    assert!(!game.rover.drive.limited());
}

/// How far the nose is from the way it is going, degrees.
fn slide(game: &Game) -> f32 {
    let r = &game.rover;
    if r.vel.length() < 1.5 { 0.0 } else { r.vel.angle_between(r.forward()).to_degrees() }
}

/// Paving holds, and gravel lets the tail out as far as the driver asks and
/// keeps it there. Let go of the wheel and it straightens up by itself.
#[test]
fn gravel_drifts_and_holds_the_drift_and_gives_it_back() {
    let bend = |surface| {
        let mut game = bench(surface, 0.0, 0.0);
        run(&mut game, IDLE, 1.0);
        run(&mut game, GO, 3.0);
        let mut most = 0.0f32;
        for _ in 0..240 {
            game.tick(&Controls { steer: 1.0, ..GO }, 1.0 / 60.0);
            most = most.max(slide(&game));
        }
        run(&mut game, Controls { throttle: 0.6, ..GO }, 1.5);
        (most, slide(&game))
    };
    let (paving, gravel) = (bend(Surface::Asphalt), bend(Surface::Gravel));
    println!("paving {paving:?}, gravel {gravel:?}");
    assert!(paving.0 < 12.0, "on paving it stays behind the nose: {paving:?}");
    assert!((15.0..45.0).contains(&gravel.0), "a slide and not a spin: {gravel:?}");
    assert!(gravel.1 < 5.0, "it does not come straight again: {gravel:?}");
}

#[test]
fn the_handbrake_brings_the_tail_round_but_not_right_round() {
    for surface in [Surface::Asphalt, Surface::Gravel, Surface::Dirt] {
        let mut game = bench(surface, 0.0, 0.0);
        run(&mut game, IDLE, 1.0);
        run(&mut game, GO, 3.0);
        run(&mut game, Controls { handbrake: true, steer: 1.0, throttle: 0.5, ..IDLE }, 0.6);
        let mut most = slide(&game);
        for _ in 0..150 {
            game.tick(&Controls { throttle: 0.6, ..GO }, 1.0 / 60.0);
            most = most.max(slide(&game));
        }
        assert!((20.0..75.0).contains(&most), "{surface:?}: {most}");
        assert!(slide(&game) < 6.0, "{surface:?} is still sideways: {}", slide(&game));
    }
}
