// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Loose cargo and the arm, worked through the controls a player has.

use tango_core::game::events::CargoEvent::{FishedOut, Released, Took};
use tango_core::game::events::ServiceEvent::JettyPower;
use std::sync::{Arc, OnceLock};
use tango_core::cargo::{self, Item, ItemKind};
use tango_core::game::{Driver, Event, Game};
use tango_core::glam::{Quat, Vec2, Vec3};
use tango_core::island;
use tango_core::rover::Controls;
use tango_core::world::{Surface, World};

fn island() -> Arc<World> {
    static WORLD: OnceLock<Arc<World>> = OnceLock::new();
    WORLD.get_or_init(|| Arc::new(World::new(42))).clone()
}

fn bench(surface: Surface, grade_x: f32, grade_z: f32) -> Game {
    Game::in_world(Arc::new(World::bench(surface, grade_x, grade_z)), Vec2::new(1000.0, 1000.0), 0.0)
}

fn idle() -> Controls {
    Controls::default()
}

fn run(game: &mut Game, input: Controls, seconds: f32) {
    for _ in 0..(seconds * 60.0) as usize {
        game.tick(&input, 1.0 / 60.0);
    }
}

/// Work the arm until the claw is on `target`, as an operator would.
/// Returns how far the rover leaned at worst (1 is level), or `None` if
/// the claw never got there.
fn reach(game: &mut Game, target: Vec3) -> Option<f32> {
    let mut lean = 1.0f32;
    for _ in 0..60 * 30 {
        let boom = game.arm.steer_to(&game.rover, target)?;
        game.tick(&Controls { reach: boom, ..idle() }, 1.0 / 60.0);
        lean = lean.min(game.rover.up().y);
        if game.arm.at(&game.rover, target, 0.02) {
            return Some(lean);
        }
    }
    None
}

fn set_on_rack(game: &mut Game, kind: ItemKind) -> usize {
    let (half, _) = kind.build();
    let pos = cargo::rack_centre(&game.rover) + game.rover.up() * (half.y + 0.01);
    game.items.push(Item::at(kind, pos, game.rover.rot));
    game.items.len() - 1
}

fn beside(game: &mut Game, kind: ItemKind, right: f32, ahead: f32) -> usize {
    let spot = game.rover.pos + game.rover.rot * Vec3::new(right, 0.0, -ahead);
    game.items.push(Item::on_ground(kind, &game.world, spot.x, spot.z, 0.3));
    game.items.len() - 1
}

/// Creep along a path and stop where the arm is nearest to `target`.
fn pull_up_to(game: &mut Game, mut driver: Driver, target: Vec3) -> bool {
    let mut nearest = f32::MAX;
    for _ in 0..60 * 40 {
        let input = driver.controls(&game.rover);
        game.tick(&input, 1.0 / 60.0);
        let boom = game.arm.solve(&game.rover, target).map_or(9.0, |s| s.2);
        nearest = nearest.min(boom);
        if boom < 0.56 || (boom < 0.72 && boom > nearest + 0.004) {
            run(game, Controls { handbrake: true, ..idle() }, 1.5);
            return game.arm.solve(&game.rover, target).is_some();
        }
    }
    false
}

fn drive(game: &mut Game, mut driver: Driver, seconds: f32) -> bool {
    for _ in 0..(seconds * 60.0) as usize {
        let input = driver.controls(&game.rover);
        game.tick(&input, 1.0 / 60.0);
        if driver.arrived() {
            run(game, idle(), 2.0);
            return true;
        }
    }
    false
}

#[test]
fn a_battery_on_the_rack_weighs_on_the_wheels_and_rides_through_a_drive() {
    let mut game = bench(Surface::Asphalt, 0.0, 0.0);
    run(&mut game, idle(), 1.0);
    let empty: f32 = game.rover.wheels.iter().map(|w| w.load).sum();
    let height = game.rover.pos.y;
    let pack = set_on_rack(&mut game, ItemKind::Battery);
    run(&mut game, idle(), 2.0);
    let laden: f32 = game.rover.wheels.iter().map(|w| w.load).sum();
    let weight = game.items[pack].mass * 9.81;
    assert!((laden - empty - weight).abs() < 6.0, "wheels carry {empty} N empty and {laden} N laden");
    assert!(game.rover.pos.y < height - 0.005, "the springs did not sink under the load");
    // Away, round a bend and braked to a stop on the motors.
    run(&mut game, Controls { throttle: 1.0, ..idle() }, 3.0);
    run(&mut game, Controls { throttle: 0.6, steer: 0.4, ..idle() }, 4.0);
    run(&mut game, Controls { throttle: -1.0, ..idle() }, 1.0);
    run(&mut game, idle(), 2.0);
    println!("A: aboard {} up {}", game.aboard(pack), game.rover.up().y);
    assert!(game.aboard(pack), "the battery left the rack: {:?}", game.items[pack].pos - game.rover.pos);
}

#[test]
fn the_handbrake_stops_a_laden_rover_without_putting_it_on_its_nose() {
    for (surface, grade) in [(Surface::Asphalt, 0.0), (Surface::Gravel, 0.12)] {
        // Heading north with the ground falling away ahead.
        let mut game = bench(surface, 0.0, grade);
        run(&mut game, idle(), 1.0);
        let pack = set_on_rack(&mut game, ItemKind::Battery);
        run(&mut game, Controls { throttle: 1.0, ..idle() }, 3.0);
        let fast = game.rover.speed();
        let mut pitch = 1.0f32;
        for _ in 0..60 * 6 {
            game.tick(&Controls { handbrake: true, ..idle() }, 1.0 / 60.0);
            pitch = pitch.min(game.rover.up().y);
        }
        assert!(fast > 4.0 && game.rover.vel.length() < 0.2, "{surface:?}: from {fast} m/s to {} m/s", game.rover.vel.length());
        assert!(pitch > 0.9 && game.aboard(pack), "{surface:?}: pitched to {pitch}, battery aboard: {}", game.aboard(pack));
    }
}

#[test]
fn full_lock_at_full_speed_is_survivable_empty_and_a_spill_with_a_battery_up_top() {
    let mut upright = Vec::new();
    for laden in [false, true] {
        let mut game = bench(Surface::Asphalt, 0.0, 0.0);
        run(&mut game, idle(), 1.0);
        let pack = laden.then(|| set_on_rack(&mut game, ItemKind::Battery));
        run(&mut game, Controls { throttle: 1.0, ..idle() }, 3.0);
        run(&mut game, Controls { throttle: 1.0, steer: 1.0, ..idle() }, 1.5);
        let spilled = pack.is_some_and(|i| !game.aboard(i));
        println!("A2: laden {laden} up {} spilled {spilled}", game.rover.up().y);
        upright.push(game.rover.up().y > 0.8 && !spilled);
    }
    assert!(upright[0], "the empty rover went over");
    assert!(!upright[1], "a battery on the lid made no difference to a violent turn");
}

#[test]
fn the_bumper_shoves_a_parcel_along_the_ground() {
    let mut game = bench(Surface::Asphalt, 0.0, 0.0);
    run(&mut game, idle(), 1.0);
    let parcel = beside(&mut game, ItemKind::Parcel, 0.0, 1.2);
    let start = game.items[parcel].pos;
    run(&mut game, Controls { throttle: 0.5, ..idle() }, 2.5);
    let moved = start.z - game.items[parcel].pos.z;
    let gap = game.rover.pos.z - game.items[parcel].pos.z;
    println!("C: moved {moved} gap {gap} speed {}", game.rover.speed());
    assert!(moved > 1.0, "the parcel only moved {moved} m");
    assert!(gap > 0.3, "the rover drove through the parcel: {gap}");
}

#[test]
fn at_road_speed_the_bumper_catches_a_parcel_even_across_a_corner() {
    for yaw in [0.3, std::f32::consts::FRAC_PI_2] {
        let mut game = bench(Surface::Asphalt, 0.0, 0.0);
        let i = beside(&mut game, ItemKind::Parcel, 0.0, 8.0);
        game.items[i].rot = Quat::from_rotation_y(yaw);
        run(&mut game, idle(), 0.8);
        let start = game.items[i].pos;
        let mut rise = 0.0f32;
        for _ in 0..165 {
            game.tick(&Controls { throttle: 1.0, ..idle() }, 1.0 / 60.0);
            let parcel = &game.items[i];
            rise = rise.max(parcel.pos.y - start.y);
            let gap = game.rover.pos - parcel.pos;
            assert!(gap.z > 0.32 || gap.x.abs() > 0.2, "parcel went under bumper at {yaw}: {gap}");
        }
        let ahead = start.z - game.items[i].pos.z;
        assert!(ahead > 1.0 && rise < 0.12, "at {yaw}: {ahead} m forward, {rise} m up");
    }
}

#[test]
fn a_close_pass_clears_the_battery_or_brushes_it_aside() {
    // The straight tyre reaches 30 cm across and the battery is 16 cm wide.
    for right in [0.39, 0.37] {
        let mut game = bench(Surface::Asphalt, 0.0, 0.0);
        let i = beside(&mut game, ItemKind::Battery, right, 4.0);
        game.items[i].rot = Quat::IDENTITY;
        run(&mut game, idle(), 1.0);
        let start = game.items[i].pos;
        let mut rise = 0.0f32;
        for _ in 0..150 {
            game.tick(&Controls { throttle: 1.0, ..idle() }, 1.0 / 60.0);
            rise = rise.max(game.items[i].pos.y - start.y);
        }
        assert!(game.rover.pos.z < start.z - 1.0);
        let moved = game.items[i].pos - start;
        if right > 0.38 {
            assert!(moved.length() < 0.002, "a centimetre to spare: {moved:?}");
        } else {
            assert!(moved.x > 0.005 && moved.x > moved.z.abs(), "grazed: {moved:?}");
            assert!(rise < 0.03, "rose {rise} m");
        }
    }
}

#[test]
fn the_arm_lifts_a_battery_from_beside_the_rover_onto_its_rack() {
    let mut game = bench(Surface::Asphalt, 0.0, 0.0);
    run(&mut game, idle(), 1.0);
    let pack = beside(&mut game, ItemKind::Battery, 0.55, 0.1);
    run(&mut game, idle(), 1.0);
    let on_it = game.items[pack].pos;
    assert!(reach(&mut game, on_it).is_some(), "the claw could not get to the battery");
    assert_eq!(game.claw_close(), Some(pack));
    let above = cargo::rack_centre(&game.rover) + Vec3::Y * 0.13;
    let lean = reach(&mut game, above).expect("the arm could not carry the battery over the rack");
    println!("D: lean {lean}");
    // Ten kilos out to one side is felt, without putting the rover over.
    assert!(lean < 0.998 && lean > 0.93, "worst lean {lean}");
    assert_eq!(game.claw_open(), Some(pack));
    run(&mut game, idle(), 2.0);
    assert!(game.aboard(pack) && game.arm.held.is_none());
    assert!(game.events.contains(&Event::Cargo(Took(pack))) && game.events.contains(&Event::Cargo(Released(pack))));
}

/// Take hold of a thing lying to the right, lift it level, then run the
/// boom all the way out sideways with it. Returns the worst lean (1 is
/// level) and whether the claw still has it.
fn hold_out(game: &mut Game, kind: ItemKind) -> (f32, bool) {
    run(game, idle(), 1.0);
    let thing = beside(game, kind, 0.45, 0.25);
    run(game, idle(), 1.0);
    let on_it = game.items[thing].pos;
    reach(game, on_it).expect("could not reach it");
    assert_eq!(game.claw_close(), Some(thing));
    let mut lean = 1.0f32;
    for k in 0..60 * 14 {
        game.arm.aim(std::f32::consts::FRAC_PI_2, 0.1);
        let boom = if k < 60 * 5 { -1.0 } else { 1.0 };
        game.tick(&Controls { reach: boom, ..idle() }, 1.0 / 60.0);
        lean = lean.min(game.rover.up().y);
    }
    println!("E: {kind:?} lean {lean} held {} len {} elev {} strain {}", game.arm.held.is_some(), game.arm.len, game.arm.elev, game.arm.strain);
    (lean, game.arm.held.is_some())
}

#[test]
fn the_arm_carries_a_parcel_at_full_reach_but_a_battery_only_close_in() {
    let (parcel, kept_parcel) = hold_out(&mut bench(Surface::Asphalt, 0.0, 0.0), ItemKind::Parcel);
    let (battery, kept_battery) = hold_out(&mut bench(Surface::Asphalt, 0.0, 0.0), ItemKind::Battery);
    assert!(kept_parcel && parcel > 0.997, "parcel: kept {kept_parcel}, lean {parcel}");
    // The battery leans the rover on the way out, and past what the
    // shoulder can hold it comes out of the claw rather than tip the rover.
    assert!(battery < 0.995, "the battery never leaned the rover: {battery}");
    assert!(!kept_battery && battery > 0.9, "battery: kept {kept_battery}, lean {battery}");
}

#[test]
fn the_claw_pressed_on_the_ground_lifts_that_side_of_the_rover() {
    let mut game = bench(Surface::Asphalt, 0.0, 0.0);
    run(&mut game, idle(), 1.0);
    let mut lean = 1.0f32;
    for _ in 0..60 * 4 {
        game.arm.aim(std::f32::consts::FRAC_PI_2, -1.2);
        game.tick(&Controls { reach: 0.25, ..idle() }, 1.0 / 60.0);
        lean = lean.min(game.rover.up().y);
        if game.arm.pressing && game.arm.strain > 0.9 {
            break;
        }
    }
    let (left, right) = (game.rover.wheels[0].load + game.rover.wheels[2].load, game.rover.wheels[1].load + game.rover.wheels[3].load);
    println!("F: lean {lean} left {left} right {right} pressing {} strain {}", game.arm.pressing, game.arm.strain);
    assert!(game.arm.pressing, "the claw never reached the ground");
    assert!(right < left * 0.6, "the claw took no weight off its side: left {left} N, right {right} N");
}

#[test]
fn the_jetty_charger_runs_while_a_battery_lies_in_its_cradle() {
    let mut game = Game::in_world(island(), island::START, island::START_HEADING);
    let pack = game.item_of(ItemKind::Battery).unwrap();
    let jetty = game.world.places[game.world.place_named(island::JETTY).unwrap()].pos;
    run(&mut game, idle(), 1.0);
    assert!(!game.jetty_powered());

    // Pull up beside the battery in the yard and load it.
    let on_it = game.items[pack].pos;
    // Roll past with the battery an arm's length off the right-hand wheels.
    let f = game.rover.forward();
    let line = [-0.6, 0.6, 3.0].map(|along| {
        let p = on_it + Vec3::new(-f.z, 0.0, f.x) * -0.47 + f * along;
        Vec2::new(p.x, p.z)
    });
    assert!(pull_up_to(&mut game, Driver::along(line.to_vec(), 0.8), on_it), "never came within reach of the battery");
    reach(&mut game, on_it).expect("the battery is out of reach from where the rover stopped");
    assert_eq!(game.claw_close(), Some(pack));
    let above = cargo::rack_centre(&game.rover) + game.rover.up() * 0.13;
    reach(&mut game, above).expect("could not bring the battery over the rack");
    game.claw_open();
    run(&mut game, idle(), 1.5);
    assert!(game.aboard(pack));

    // The moment survives a save.
    let loaded = game.save();
    game.load(&loaded).unwrap();
    run(&mut game, idle(), 1.0);
    assert!(game.aboard(pack), "the battery was not on the rack after a reload");

    // By road to the jetty: an ordinary drive keeps it aboard.
    let by_road = Driver::to(&game.world, &game.rover, jetty, 4.5);
    assert!(drive(&mut game, by_road, 120.0), "stopped at {:?}", game.rover.pos);
    assert!(game.aboard(pack), "the battery fell off on the way: {:?}", game.items[pack].pos);
    game.rover.battery_wh = 100.0;
    run(&mut game, idle(), 2.0);
    assert!(!game.charging, "a dead post charged the rover");

    // Ease up to the cradle and set the battery in it.
    let cradle = island::JETTY_CRADLE;
    let floor = game.world.height(cradle.x, cradle.y);
    let into = Vec3::new(cradle.x, floor + game.items[pack].half.y + 0.03, cradle.y);
    // Turn round on the deck and come down the cradle's side of it.
    let line = [-8.0, -6.5, -5.0, -3.5, -2.0, -0.5, 1.0, 2.4].map(|dz| cradle + Vec2::new(-0.45, dz));
    let past = Driver::along(line.to_vec(), 1.2);
    assert!(pull_up_to(&mut game, past, into), "never came within reach of the cradle: {:?}", game.rover.pos);
    let on_it = game.items[pack].pos;
    reach(&mut game, on_it).expect("could not reach the battery on the rack");
    assert_eq!(game.claw_close(), Some(pack));
    reach(&mut game, into).expect("the cradle is out of reach from where the rover stopped");
    assert!(!game.jetty_powered(), "a battery still in the claw powered the post");
    game.claw_open();
    run(&mut game, idle(), 3.0);
    assert!(game.jetty_powered() && game.events.contains(&Event::Service(JettyPower(true))));
    let before = game.rover.battery_wh;
    run(&mut game, idle(), 2.0);
    assert!(game.charging && game.rover.battery_wh > before);

    let fixed = game.save();
    game.load(&fixed).unwrap();
    assert!(game.jetty_powered());

    // Take it back out and the post goes dark again.
    let on_it = game.items[pack].pos;
    reach(&mut game, on_it).expect("could not reach the battery in the cradle");
    assert_eq!(game.claw_close(), Some(pack));
    reach(&mut game, on_it + Vec3::Y * 0.3).expect("could not lift it out");
    run(&mut game, idle(), 2.0);
    assert!(!game.jetty_powered() && !game.charging);
}

#[test]
fn a_thing_lost_in_the_sea_is_fished_out_and_put_back() {
    let mut game = Game::in_world(island(), island::START, island::START_HEADING);
    let parcel = game.item_of(ItemKind::Battery).unwrap();
    let home = game.items[parcel].pos;
    // Off the end of the jetty.
    game.items[parcel].pos = Vec3::new(2644.0, 1.0, 2600.0);
    game.items[parcel].wake();
    run(&mut game, idle(), 14.0);
    assert!(game.events.contains(&Event::Cargo(FishedOut(parcel))));
    assert!(game.items[parcel].pos.distance(home) < 0.1);
}

#[test]
fn an_old_save_with_the_battery_installed_still_powers_the_jetty() {
    let mut game = Game::in_world(island(), island::START, island::START_HEADING);
    let mut old: serde_json::Value = serde_json::from_str(&game.save()).unwrap();
    let fields = old.as_object_mut().unwrap();
    fields.remove("items");
    fields.remove("arm");
    old["version"] = 2.into();
    old["jetty_battery"] = "Installed".into();
    game.load(&old.to_string()).unwrap();
    run(&mut game, idle(), 2.0);
    assert!(game.jetty_powered());
}

#[test]
fn a_paddle_longer_than_the_rack_rides_on_its_rails_until_a_hard_swerve() {
    // How it is laid decides whether it gets home: along the rails it
    // rides a straight road and is thrown by a hard swerve; wedged
    // corner to corner it stays through the same swerve.
    let carry = |yaw: f32| {
        let mut game = bench(Surface::Asphalt, 0.0, 0.0);
        let (half, _) = ItemKind::Paddle.build();
        let pos = cargo::rack_centre(&game.rover) + game.rover.up() * (half.y + cargo::RAIL_H + 0.03);
        game.items.push(Item::at(ItemKind::Paddle, pos, game.rover.rot * tango_core::glam::Quat::from_rotation_y(yaw)));
        let i = game.items.len() - 1;
        run(&mut game, idle(), 2.0);
        assert!(game.aboard(i), "it lies on the rails of a parked rover");
        run(&mut game, Controls { throttle: 0.6, ..idle() }, 4.0);
        let straight = game.aboard(i);
        for steer in [1.0, -1.0, 1.0] {
            run(&mut game, Controls { throttle: 0.9, steer, ..idle() }, 1.5);
        }
        (straight, game.aboard(i))
    };
    assert_eq!(carry(0.0), (true, false), "laid along the rack");
    assert_eq!(carry(0.7), (true, true), "laid corner to corner");
}

#[test]
fn a_parcel_set_down_across_another_stays_where_it_was_put() {
    // Crossways and well off the middle, but with its weight over the one
    // underneath: a stack a careful driver would trust. It holds whichever
    // of the two the island happens to count first.
    let stack = |top_first: bool| {
        let mut game = bench(Surface::Asphalt, 0.0, 0.0);
        let (half, _) = ItemKind::Parcel.build();
        let spot = game.rover.pos + game.rover.rot * Vec3::new(1.5, 0.0, 0.0);
        let under = Item::on_ground(ItemKind::Parcel, &game.world, spot.x, spot.z, 0.0);
        let lift = Vec3::new(0.04, half.y * 2.0 + 0.02, -0.04);
        let top = Item::at(ItemKind::Parcel, under.pos + lift, under.rot * tango_core::glam::Quat::from_rotation_y(std::f32::consts::FRAC_PI_2));
        game.items.extend(if top_first { [top, under] } else { [under, top] });
        let (t, u) = if top_first { (0, 1) } else { (1, 0) };
        run(&mut game, idle(), 5.0);
        let off = game.items[t].pos - game.items[u].pos;
        assert!((off.y - half.y * 2.0).abs() < 0.01, "it rests flat on the other: {off:?} (top first: {top_first})");
        assert!(off.x.hypot(off.z) < 0.065, "it has not walked off: {off:?} (top first: {top_first})");
        assert!((game.items[t].rot * Vec3::Y).y > 0.999, "it is not rocking on an edge (top first: {top_first})");
    };
    stack(false);
    stack(true);
}

#[test]
fn a_box_dropped_askew_on_another_lies_still() {
    // Dropped three centimetres, well off the middle and not quite square:
    // it knocks, settles and rests. It does not jitter its way off.
    for off in [-0.05, -0.03, 0.04] {
        let mut game = bench(Surface::Asphalt, 0.0, 0.0);
        run(&mut game, idle(), 1.0);
        let at = cargo::rack_centre(&game.rover) + Vec3::new(0.0, 0.061, -0.088);
        let low = game.items.len();
        game.items.push(Item::at(ItemKind::Parcel, at, Quat::from_rotation_y(std::f32::consts::FRAC_PI_2)));
        run(&mut game, idle(), 1.0);
        let at = game.items[low].pos + Vec3::new(0.0, 0.151, off);
        game.items.push(Item::at(ItemKind::Parcel, at, Quat::from_rotation_y(-1.67)));
        run(&mut game, idle(), 1.0);
        let mut fastest = 0.0f32;
        for _ in 0..60 {
            run(&mut game, idle(), 1.0 / 60.0);
            fastest = fastest.max(game.items[low + 1].vel.y.abs());
        }
        let apart = game.items[low + 1].pos - game.items[low].pos;
        assert!((apart.y - 0.12).abs() < 0.01, "{off}: it lies {apart} from the one under it");
        assert!(fastest < 0.05, "{off}: it still hops at {fastest} m/s");
    }
}

#[test]
fn the_arm_lifts_each_lost_thing_off_the_ground_onto_the_rack() {
    for kind in [ItemKind::Float, ItemKind::Lamp, ItemKind::Paddle, ItemKind::Ball, ItemKind::Cabbage] {
        let mut game = bench(Surface::Sand, 0.0, 0.0);
        run(&mut game, idle(), 1.0);
        let i = beside(&mut game, kind, 0.1, 0.75);
        run(&mut game, idle(), 1.0);
        let target = game.items[i].pos;
        assert!(reach(&mut game, target).is_some(), "{kind:?}: the claw cannot get to it");
        assert_eq!(game.claw_close(), Some(i), "{kind:?}: the jaws do not span it");
        let over = cargo::rack_centre(&game.rover) + game.rover.up() * (game.items[i].half.y + cargo::RAIL_H + 0.06);
        assert!(reach(&mut game, over).is_some(), "{kind:?}: could not swing it over the rack");
        run(&mut game, idle(), 1.0);
        game.claw_open();
        run(&mut game, idle(), 2.5);
        assert!(game.aboard(i), "{kind:?} did not stay on the rack: {:?}", game.rover.rot.inverse() * (game.items[i].pos - game.rover.pos));
    }
}
