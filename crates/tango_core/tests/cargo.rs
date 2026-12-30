// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Loose cargo and the arm, worked through the controls a player has.

use crate::shared_island as island;
use tango_core::game::events::CargoEvent::{FishedOut, Released, Took};
use std::sync::Arc;
use tango_core::cargo::{self, Item, ItemKind};
use tango_core::game::{Event, Game};
use tango_core::glam::{Quat, Vec2, Vec3};
use tango_core::island;
use tango_core::rover::Controls;
use tango_core::world::{Surface, World};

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

/// A parcel with ten kilos in it: as much as the arm can lift close in.
fn fill(game: &mut Game, i: usize) -> usize {
    game.items[i].mass = 10.0;
    i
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

#[test]
fn a_heavy_parcel_on_the_rack_weighs_on_the_wheels_and_rides_through_a_drive() {
    let mut game = bench(Surface::Asphalt, 0.0, 0.0);
    run(&mut game, idle(), 1.0);
    let empty: f32 = game.rover.wheels.iter().map(|w| w.load).sum();
    let height = game.rover.pos.y;
    let pack = set_on_rack(&mut game, ItemKind::Parcel);
    fill(&mut game, pack);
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
    assert!(game.aboard(pack), "the heavy parcel left the rack: {:?}", game.items[pack].pos - game.rover.pos);
}

#[test]
fn the_handbrake_stops_a_laden_rover_without_putting_it_on_its_nose() {
    for (surface, grade) in [(Surface::Asphalt, 0.0), (Surface::Gravel, 0.12)] {
        // Heading north with the ground falling away ahead.
        let mut game = bench(surface, 0.0, grade);
        run(&mut game, idle(), 1.0);
        let pack = set_on_rack(&mut game, ItemKind::Parcel);
    fill(&mut game, pack);
        run(&mut game, Controls { throttle: 1.0, ..idle() }, 3.0);
        let fast = game.rover.speed();
        let mut pitch = 1.0f32;
        for _ in 0..60 * 6 {
            game.tick(&Controls { handbrake: true, ..idle() }, 1.0 / 60.0);
            pitch = pitch.min(game.rover.up().y);
        }
        assert!(fast > 4.0 && game.rover.vel.length() < 0.2, "{surface:?}: from {fast} m/s to {} m/s", game.rover.vel.length());
        assert!(pitch > 0.9 && game.aboard(pack), "{surface:?}: pitched to {pitch}, heavy parcel aboard: {}", game.aboard(pack));
    }
}

#[test]
fn full_lock_at_full_speed_is_survivable_empty_and_with_a_heavy_parcel_up_top() {
    let mut upright = Vec::new();
    for laden in [false, true] {
        let mut game = bench(Surface::Asphalt, 0.0, 0.0);
        run(&mut game, idle(), 1.0);
        let pack = laden.then(|| set_on_rack(&mut game, ItemKind::Parcel)).map(|i| fill(&mut game, i));
        run(&mut game, Controls { throttle: 1.0, ..idle() }, 3.0);
        run(&mut game, Controls { throttle: 1.0, steer: 1.0, ..idle() }, 1.5);
        let spilled = pack.is_some_and(|i| !game.aboard(i));
        println!("A2: laden {laden} up {} spilled {spilled}", game.rover.up().y);
        upright.push(game.rover.up().y > 0.8 && !spilled);
    }
    assert!(upright[0], "the empty rover went over");
    assert!(upright[1], "it stands wide enough to keep hold of a heavy parcel on the deck");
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
        for _ in 0..175 {
            game.tick(&Controls { throttle: 1.0, ..idle() }, 1.0 / 60.0);
            let parcel = &game.items[i];
            rise = rise.max(parcel.pos.y - start.y);
            let gap = game.rover.pos - parcel.pos;
            // The nose is 35 cm out, and at this speed it is up on its springs
            // and gets over the parcel a little before that is moving as fast
            // as it is. It never gets back between the wheels.
            assert!(gap.z > 0.15 || gap.x.abs() > 0.2, "parcel went under bumper at {yaw}: {gap}");
        }
        let ahead = start.z - game.items[i].pos.z;
        assert!(ahead > 0.8 && rise < 0.12, "at {yaw}: {ahead} m forward, {rise} m up");
    }
}

#[test]
fn a_close_pass_clears_the_heavy_parcel_or_brushes_it_aside() {
    // The tyre reaches 34.5 cm across and the parcel is 18 cm wide.
    for right in [0.445, 0.425] {
        let mut game = bench(Surface::Asphalt, 0.0, 0.0);
        let i = beside(&mut game, ItemKind::Parcel, right, 4.0);
        fill(&mut game, i);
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
        if right > 0.435 {
            assert!(moved.length() < 0.002, "a centimetre to spare: {moved:?}");
        } else {
            assert!(moved.x > 0.005 && moved.x > moved.z.abs(), "grazed: {moved:?}");
            assert!(rise < 0.03, "rose {rise} m");
        }
    }
}

#[test]
fn the_arm_lifts_a_heavy_parcel_from_beside_the_rover_onto_its_rack() {
    let mut game = bench(Surface::Asphalt, 0.0, 0.0);
    run(&mut game, idle(), 1.0);
    let pack = beside(&mut game, ItemKind::Parcel, 0.55, 0.1);
    fill(&mut game, pack);
    run(&mut game, idle(), 1.0);
    let on_it = game.items[pack].pos;
    assert!(reach(&mut game, on_it).is_some(), "the claw could not get to the heavy parcel");
    assert_eq!(game.claw_close(), Some(pack));
    let above = cargo::rack_centre(&game.rover) + Vec3::Y * 0.13;
    let lean = reach(&mut game, above).expect("the arm could not carry the heavy parcel over the rack");
    println!("D: lean {lean}");
    // Ten kilos out to one side is felt, without putting the rover over.
    assert!(lean < 0.9995 && lean > 0.93, "worst lean {lean}");
    assert_eq!(game.claw_open(), Some(pack));
    run(&mut game, idle(), 2.0);
    assert!(game.aboard(pack) && game.arm.held.is_none());
    assert!(game.events.contains(&Event::Cargo(Took(pack))) && game.events.contains(&Event::Cargo(Released(pack))));
}

/// Take hold of a thing lying to the right, lift it level, then run the
/// boom all the way out sideways with it. Returns the worst lean (1 is
/// level) and whether the claw still has it.
fn hold_out(game: &mut Game, full: bool) -> (f32, bool) {
    run(game, idle(), 1.0);
    let thing = beside(game, ItemKind::Parcel, 0.45, 0.25);
    if full {
        fill(game, thing);
    }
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
    println!("E: full {full} lean {lean} held {} len {} elev {} strain {}", game.arm.held.is_some(), game.arm.len, game.arm.elev, game.arm.strain);
    (lean, game.arm.held.is_some())
}

#[test]
fn the_arm_carries_an_empty_parcel_at_full_reach_but_a_full_one_only_close_in() {
    let (parcel, kept_parcel) = hold_out(&mut bench(Surface::Asphalt, 0.0, 0.0), false);
    let (heavy_parcel, kept_heavy_parcel) = hold_out(&mut bench(Surface::Asphalt, 0.0, 0.0), true);
    assert!(kept_parcel && parcel > 0.997, "parcel: kept {kept_parcel}, lean {parcel}");
    // The heavy parcel leans the rover on the way out, and past what the
    // shoulder can hold it comes out of the claw rather than tip the rover.
    assert!(heavy_parcel < 0.998, "the heavy parcel never leaned the rover: {heavy_parcel}");
    assert!(!kept_heavy_parcel && heavy_parcel > 0.9, "heavy parcel: kept {kept_heavy_parcel}, lean {heavy_parcel}");
}

#[test]
fn the_claw_pressed_on_the_ground_lifts_that_side_of_the_rover() {
    let mut game = bench(Surface::Asphalt, 0.0, 0.0);
    run(&mut game, idle(), 1.0);
    let mut lean = 1.0f32;
    // The least there was on that side while it pressed.
    let (mut left, mut right) = (1.0f32, 1.0f32);
    for _ in 0..60 * 4 {
        game.arm.aim(std::f32::consts::FRAC_PI_2, -1.2);
        game.tick(&Controls { reach: 0.25, ..idle() }, 1.0 / 60.0);
        lean = lean.min(game.rover.up().y);
        if game.arm.pressing {
            let side = |a: usize| game.rover.wheels[a].load + game.rover.wheels[a + 2].load;
            if side(1) / side(0).max(1.0) < right / left {
                (left, right) = (side(0), side(1));
            }
        }
    }
    println!("F: lean {lean} left {left} right {right} pressing {} strain {}", game.arm.pressing, game.arm.strain);
    assert!(game.arm.pressing, "the claw never reached the ground");
    assert!(right < left * 0.6, "the claw took no weight off its side: left {left} N, right {right} N");
}

#[test]
fn a_thing_lost_in_the_sea_is_fished_out_and_put_back() {
    let mut game = Game::in_world(island(), island::START, island::START_HEADING);
    let parcel = game.item_of(ItemKind::Parcel).unwrap();
    fill(&mut game, parcel);
    let home = game.items[parcel].pos;
    // Off the end of the jetty.
    game.items[parcel].pos = Vec3::new(2644.0, 1.0, 2600.0);
    game.items[parcel].wake();
    run(&mut game, idle(), 14.0);
    assert!(game.events.contains(&Event::Cargo(FishedOut(parcel))));
    assert!(game.items[parcel].pos.distance(home) < 0.1);
}

#[test]
fn a_paddle_longer_than_the_rack_rides_on_its_rails_until_a_hard_swerve() {
    // How it is driven decides whether it gets home: it rides a straight
    // road at any pace and the bends at an easy one, and a hard swerve
    // throws it.
    let carry = |pace: f32, lock: f32| {
        let mut game = bench(Surface::Asphalt, 0.0, 0.0);
        let (half, _) = ItemKind::Paddle.build();
        let pos = cargo::rack_centre(&game.rover) + game.rover.up() * (half.y + cargo::RAIL_H + 0.03);
        game.items.push(Item::at(ItemKind::Paddle, pos, game.rover.rot));
        let i = game.items.len() - 1;
        run(&mut game, idle(), 2.0);
        assert!(game.aboard(i), "it lies on the rails of a parked rover");
        run(&mut game, Controls { throttle: 0.4, ..idle() }, 4.0);
        let straight = game.aboard(i);
        for steer in [1.0, -1.0, 1.0] {
            run(&mut game, Controls { throttle: pace, steer: steer * lock, ..idle() }, 1.5);
        }
        (straight, game.aboard(i))
    };
    assert_eq!(carry(0.4, 0.3), (true, true), "taken gently");
    assert_eq!(carry(1.0, 1.0), (true, false), "taken hard");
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
    for kind in [ItemKind::Parcel, ItemKind::Paddle, ItemKind::Ball, ItemKind::Cabbage] {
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
