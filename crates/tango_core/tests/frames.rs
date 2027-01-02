// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A rover with a second frame linked on behind (`rover/parts.rs`): one
//! machine on six wheels, and what that is and is not good for.

use crate::new_game;
use std::sync::Arc;
use tango_core::cargo::{Item, ItemKind, rack_centre};
use tango_core::chompy::Task;
use tango_core::game::Game;
use tango_core::glam::{Quat, Vec2, Vec3, Vec3Swizzles};
use tango_core::island::tagged;
use tango_core::rover::parts::{LINK, Slot, in_slot};
use tango_core::rover::{Controls, RoverSpec};
use tango_core::world::{Surface, World};

const GO: Controls = Controls { throttle: 1.0, ..Controls::IDLE };

fn run(game: &mut Game, input: Controls, seconds: f32) {
    for _ in 0..(seconds * 60.0) as usize {
        game.tick(&input, 1.0 / 60.0);
    }
}

fn wait(game: &mut Game, seconds: f32) {
    run(game, Controls::default(), seconds);
}

/// One surface for ever, on a rover with these on.
fn bench(surface: Surface, grade: f32, parts: &[ItemKind]) -> Game {
    let mut game = Game::in_world(Arc::new(World::bench(surface, 0.0, -grade)), Vec2::splat(1000.0), 0.0);
    game.outfit(parts);
    wait(&mut game, 1.0);
    game
}

/// Chompy lifts it, links it on and takes it off again, and the rest of the
/// rover never moves for it.
#[test]
fn chompy_links_one_on_behind_and_takes_it_off_again() {
    let mut game = new_game();
    game.people.clear();
    wait(&mut game, 0.5);
    let frame = tagged(&game.items, "ladder-frame").unwrap();
    let bare = format!("{:?}", game.rover.spec);
    let ahead = game.rover.pos.xz() + game.rover.forward().xz() * 0.95;
    let laid = Item::on_ground(ItemKind::LadderFrame, &game.world, ahead.x, ahead.y, game.rover.heading());
    game.items[frame].stand(laid.pos, laid.rot);
    wait(&mut game, 0.3);
    game.arm.chompy.start(Task::Fetch(frame));
    wait(&mut game, 2.5);
    assert!(game.arm.held.is_some_and(|h| h.item == frame) && game.arm.chompy.eager, "{:?}", game.arm.chompy);
    let nose = game.rover.pos;
    game.arm.chompy.start(Task::Fit(Slot::Frame));
    wait(&mut game, 4.0);
    assert_eq!(in_slot(&game.items, Slot::Frame), Some(frame));
    let r = &game.rover;
    // It comes with a hub each side and nothing on them.
    assert_eq!((r.grounded_wheels(), r.wheels.len()), (4, 6));
    assert!(r.pos.distance(nose) < 0.05 && r.up().y > 0.97 && game.parked(), "it moved {} m", r.pos.distance(nose));
    assert!((r.spec.tail() - RoverSpec::runabout().tail() - LINK).abs() < 1e-4);
    wait(&mut game, 4.0);
    assert!(game.rover.at_rest(), "it never settles");

    game.arm.chompy.start(Task::Strip(frame));
    wait(&mut game, 5.0);
    assert!(game.arm.held.is_some_and(|h| h.item == frame), "{:?}", game.arm.chompy);
    assert_eq!((bare, 4), (format!("{:?}", game.rover.spec), game.rover.wheels.len()));
}

/// A wall right behind leaves it nowhere to go, and so does a trailer.
#[test]
fn it_wants_room_behind() {
    let mut game = new_game();
    let frame = tagged(&game.items, "ladder-frame").unwrap();
    wait(&mut game, 0.5);
    assert_eq!(game.next_slot(frame), Some(Slot::Frame));
    game.trailer = Some(tango_core::trailer::Trailer::behind(&game.world, &game.rover));
    assert_eq!(game.next_slot(frame), None);
    game.hitch();
    game.trailer = None;
    // Backed up to the front of somebody's house.
    let house = game.world.obstacles.iter().find(|o| o.look == tango_core::world::Look::House).unwrap().clone();
    let out = Quat::from_rotation_y(house.yaw) * Vec3::X;
    let at = house.centre + out * (house.half.x + 0.55);
    game.place_rover(at.xz(), out.x.atan2(-out.z));
    assert_eq!(game.next_slot(frame), None);
}

/// It pays for the length on a tight bend and gets it back on a hill.
#[test]
fn six_wheels_turn_wider_and_carry_more() {
    let round = |parts: &[ItemKind]| {
        let mut game = bench(Surface::Asphalt, 0.0, parts);
        run(&mut game, Controls { throttle: 0.2, steer: 1.0, ..Default::default() }, 2.0);
        let r = &game.rover;
        assert!(r.up().y > 0.95);
        r.vel.length() / r.ang.y.abs()
    };
    let (short, long) = (round(&[]), round(&[ItemKind::LadderFrame]));
    println!("round in {short} m, or {long}");
    assert!(long > short * 1.15 && long < short * 3.0, "{short} and {long}");

    // A load of sandbags in rows down the bed, as high as they come, along a bumpy bend.
    let hauls = |parts: &[ItemKind]| {
        let mut game = bench(Surface::Gravel, 0.0, parts);
        let half = ItemKind::Sandbag.facts().half;
        let (front, back) = game.rover.spec.rack();
        let rows = ((back - front - 0.04) / (half.z * 2.0)) as usize;
        for k in 0..4 {
            let along = ((k % rows) as f32 + 0.5 - rows as f32 * 0.5) * half.z * 2.02;
            let spot = Vec3::new(0.0, half.y * 1.02 + (k / rows) as f32 * half.y * 2.02, along);
            let at = rack_centre(&game.rover) + game.rover.rot * spot;
            let rot = game.rover.rot;
            game.items.push(Item::at(ItemKind::Sandbag, at, rot));
        }
        wait(&mut game, 1.0);
        run(&mut game, Controls { throttle: 0.5, ..Default::default() }, 2.0);
        run(&mut game, Controls { throttle: 0.4, steer: 0.5, ..Default::default() }, 2.0);
        (0..game.items.len()).filter(|&i| game.items[i].kind == ItemKind::Sandbag && game.on_rover(i)).count()
    };
    let (short, long) = (hauls(&[]), hauls(&[ItemKind::LadderFrame, ItemKind::RearDeck]));
    println!("{short} bags still on, or {long}");
    assert!(long > short && long == 4, "{short} and {long}");
}

/// The tail moves by one section. The rear crossmember and whatever hangs
/// over it move with it, regardless of their order in the island inventory.
#[test]
fn a_link_moves_the_weight_on_the_tail() {
    use ItemKind::*;
    let parts = [(Slot::Tail, PulseJet), (Slot::Motor, RallyMotor), (Slot::Wheel(0), BushWheel)];
    let short = RoverSpec::fitted(parts);
    let build = parts.into_iter().chain([(Slot::Frame, LadderFrame)]);
    let long = RoverSpec::fitted(build.clone());
    let reversed = RoverSpec::fitted(build.rev());
    assert_eq!(long.mass, reversed.mass);
    assert!(long.balance.distance(reversed.balance) < 1e-6);
    assert_eq!(short.place(Slot::Motor, RallyMotor), long.place(Slot::Motor, RallyMotor));
    let added = LadderFrame.facts().kg;
    assert_eq!(long.mass, short.mass + added);
    let moved = (3.0 + PulseJet.facts().kg) * LINK;
    let change = long.mass * long.balance.z - short.mass * short.balance.z;
    assert!((change - moved - added * (short.tail() + LINK * 0.5)).abs() < 1e-5);
}

/// Everything there is for the four-wheeler goes on this one too, and it drives.
#[test]
fn it_goes_with_every_other_part() {
    use ItemKind::*;
    for parts in [&[LadderFrame][..], &[LadderFrame, BushWheel], &[LadderFrame, RallyMotor], &[LadderFrame, Clockwork, Float, Float], &[PulseJet, PulseJet, PulseJet, LadderFrame]] {
        let mut game = bench(Surface::Grass, 0.0, parts);
        assert_eq!(game.rover.grounded_wheels(), 6, "{parts:?}");
        run(&mut game, GO, 4.0);
        let r = &game.rover;
        println!("{parts:?} {:.1} m/s", r.speed());
        assert!(r.speed() > 7.0 && r.up().y > 0.97, "{parts:?} {} m/s", r.speed());
        assert!((r.pos.x - 1000.0).abs() < 0.5, "{parts:?} pulls to one side");
        run(&mut game, Controls { throttle: -1.0, ..Default::default() }, 1.0);
        wait(&mut game, 6.0);
        assert!(game.rover.at_rest(), "{parts:?} never settles");
    }
}

/// Over on its side Chompy can still get it up.
#[test]
fn chompy_can_right_it() {
    for roll in [1.5, -1.5, 3.0] {
        let mut game = bench(Surface::Grass, 0.0, &[ItemKind::LadderFrame]);
        game.rover.rot *= Quat::from_rotation_z(roll);
        game.rover.pos.y += 0.25;
        wait(&mut game, 1.5);
        assert!(game.rover.toppled());
        for _ in 0..4 {
            if game.rover.toppled() {
                game.brace();
            }
            wait(&mut game, 3.0);
        }
        assert!(game.rover.up().y > 0.97, "{roll}: left at {}", game.rover.up().y);
    }
}

/// A saved six-wheeler is the same one again.
#[test]
fn it_is_kept() {
    let mut game = new_game();
    let frame = tagged(&game.items, "ladder-frame").unwrap();
    wait(&mut game, 0.5);
    game.fit(frame);
    for tag in ["swivel-a", "swivel-b"] {
        game.fit(tagged(&game.items, tag).unwrap());
    }
    assert_eq!(in_slot(&game.items, Slot::Frame), Some(frame));
    run(&mut game, GO, 0.7);
    let mut again = crate::save::resume(&tango_core::game::save::snapshot(&game).unwrap()).unwrap();
    for game in [&mut game, &mut again] {
        run(game, GO, 0.5);
    }
    assert_eq!(again.rover.wheels.len(), 6);
    assert!(again.rover.spec.wheels[4..].iter().all(|w| w.swivel));
    assert_eq!((again.rover.pos, again.rover.rot), (game.rover.pos, game.rover.rot));
}

/// He can do it wherever the rover will stand, though the heave of it rocks the rover
/// and on a slope has it shuffle. The last of these is where the frame is found.
#[test]
fn it_goes_on_and_comes_off_on_a_hillside() {
    for (x, z, head) in [(2570.0, 2407.0, 260.0f32), (2570.0, 2407.0, 170.0), (2570.0, 2407.0, 80.0), (2570.0, 2407.0, 350.0), (2757.0, 2063.5, 40.0)] {
        let mut game = crate::test_island::game_at(Vec2::new(x, z), head.to_radians());
        game.people.clear();
        wait(&mut game, 0.5);
        let frame = tagged(&game.items, "ladder-frame").unwrap();
        let ahead = game.rover.pos.xz() + game.rover.forward().xz() * 0.95;
        let laid = Item::on_ground(ItemKind::LadderFrame, &game.world, ahead.x, ahead.y, game.rover.heading());
        game.items[frame].stand(laid.pos, laid.rot);
        wait(&mut game, 0.3);
        game.arm.chompy.start(Task::Fetch(frame));
        wait(&mut game, 3.0);
        assert!(game.arm.held.is_some(), "facing {head}: {:?}", game.arm.chompy);
        game.arm.chompy.start(Task::Fit(Slot::Frame));
        wait(&mut game, 5.0);
        assert_eq!(in_slot(&game.items, Slot::Frame), Some(frame), "facing {head}: {:?}", game.arm.chompy);
        game.arm.chompy.start(Task::Strip(frame));
        wait(&mut game, 5.0);
        assert!(game.arm.held.is_some_and(|h| h.item == frame), "facing {head}: {:?}", game.arm.chompy);
    }
}

#[test]
fn swivels_tighten_the_turn_at_a_walk_and_centre_at_speed() {
    use ItemKind::*;
    for parts in [&[][..], &[LadderFrame]] {
        let circle = |steering: bool, throttle: f32| {
            let mut game = bench(Surface::Asphalt, 0.0, parts);
            if steering {
                for _ in 0..2 {
                    let i = game.items.len();
                    game.items.push(Item::at(SwivelWheel, game.rover.pos, Quat::IDENTITY));
                    game.fit(i);
                }
            }
            run(&mut game, Controls { throttle, steer: 1.0, ..Default::default() }, 2.0);
            let r = &game.rover;
            assert!(r.up().y > 0.95 && r.speed().abs() > 0.4);
            println!("{parts:?} {steering} speed {} yaw {} steer {}", r.speed(), r.ang.y, r.wheels.last().unwrap().steer);
            r.vel.length() / r.ang.y.abs()
        };
        // The longer rover needs more pedal to overcome scrub on the fixed axles.
        let pedal = if parts.is_empty() { 0.15 } else { 0.25 };
        for throttle in [pedal, -pedal] {
            let (fixed, swivel) = (circle(false, throttle), circle(true, throttle));
            println!("turn radius {fixed} m, with swivels {swivel} m");
            assert!(swivel < fixed * 0.85);
        }
    }
    let mut game = bench(Surface::Asphalt, 0.0, &[SwivelWheel]);
    run(&mut game, GO, 2.0);
    run(&mut game, Controls { steer: 0.4, ..GO }, 0.2);
    let r = &game.rover;
    assert!(r.speed() > 5.0 && r.wheels[0].steer > 0.0 && r.wheels[2].steer == 0.0);
}

#[test]
fn a_fixed_axle_behind_the_swivels_turns_them_into_followers() {
    let mut game = bench(Surface::Asphalt, 0.0, &[ItemKind::SwivelWheel, ItemKind::LadderFrame]);
    for hub in [4, 5] {
        let i = game.items.len();
        game.items.push(Item::at(ItemKind::RoadWheel, game.rover.pos, Quat::IDENTITY));
        // Move the displaced swivels off the test track. Their stored poses are inside the chassis.
        let old = game.fit_at(i, Slot::Wheel(hub)).unwrap();
        game.items[old].stand(game.rover.pos + Vec3::X * hub as f32, Quat::IDENTITY);
    }
    run(&mut game, Controls { throttle: 0.25, steer: -1.0, ..Default::default() }, 0.6);
    let w = &game.rover.wheels;
    assert!(w[0].steer < w[2].steer && w[2].steer < 0.0 && w[4].steer == 0.0);
    assert!(game.rover.speed() > 0.4, "{}", game.rover.speed());
}

#[test]
fn lifting_off_catches_a_snow_slide_on_six_wheels() {
    use ItemKind::*;
    let mut game = bench(Surface::Snow, 0.0, &[LadderFrame, RallyMotor]);
    run(&mut game, GO, 5.0);
    run(&mut game, Controls { steer: 1.0, ..GO }, 2.0);
    let sideways = |game: &Game| (game.rover.rot.inverse() * game.rover.vel).x.abs();
    assert!(sideways(&game) > 1.0);
    wait(&mut game, 2.0);
    let r = &game.rover;
    assert!(r.speed() > 2.0 && sideways(&game) < 0.5 && r.ang.y.abs() < 0.1,
        "speed {} sideways {} yaw {}", r.speed(), sideways(&game), r.ang.y);
}

/// Hold the accelerator through an S bend. Judge the line the wheels
/// actually take, since a wagging tail can give impressive yaw readings.
#[test]
fn a_long_rover_can_tighten_a_fast_bend_and_change_direction() {
    use ItemKind::*;
    for parts in [&[LadderFrame][..], &[LadderFrame, SwivelWheel, SwivelWheel], &[LadderFrame, RallyMotor]] {
        let bend = |steer: f32| {
            let mut game = bench(Surface::Asphalt, 0.0, parts);
            run(&mut game, GO, 5.0);
            let entry = game.rover.speed();
            assert!(entry > 9.0);
            run(&mut game, Controls { steer, ..GO }, 1.0);
            let v = game.rover.vel;
            let turn = v.x.atan2(-v.z);
            assert!(game.rover.speed() > 0.9 * entry);
            run(&mut game, Controls { steer: -steer, ..GO }, 1.0);
            run(&mut game, GO, 0.7);
            let r = &game.rover;
            println!("{parts:?} {steer} entry {entry} turn {turn} exit {} yaw {}", r.heading(), r.ang.y);
            assert!(r.heading().abs() < 0.2 && r.ang.y.abs() < 0.05 && r.up().y > 0.95);
            turn * entry
        };
        let half = bend(0.5);
        let full = bend(1.0);
        assert!(half > 3.0 && full > 7.0 && full > 1.45 * half, "{parts:?} half {half} full {full}");
    }
}

#[test]
fn crab_walk_keeps_the_nose_on_target_in_either_gear() {
    use ItemKind::*;
    for surface in [Surface::Asphalt, Surface::Sand, Surface::Grass] {
        for throttle in [1.0, -1.0] {
            let mut game = bench(surface, 0.0, &[SwivelWheel]);
            let start = game.rover.pos;
            run(&mut game, Controls { throttle, steer: -1.0, jets: true, ..GO }, 1.6);
            let r = &game.rover;
            let moved = (r.pos - start) * throttle;
            assert!(moved.x < -0.8 && moved.z < -1.2 && r.heading().abs() < 0.03, "{surface:?} {moved} {}", r.heading());
            run(&mut game, Controls { throttle: throttle * 0.15, steer: -1.0, ..GO }, 0.4);
            assert!(game.rover.wheels[2].steer > 0.1);
        }
    }
}

#[test]
fn crab_walk_needs_a_free_lever_and_no_fixed_trailing_tyres() {
    use ItemKind::*;
    assert!(RoverSpec::with([SwivelWheel, SpringLeg]).can_crab());
    assert!(!RoverSpec::with([SwivelWheel, PulseJet]).can_crab());
    let mut game = bench(Surface::Asphalt, 0.0, &[LadderFrame]);
    for hub in [4, 5] {
        let i = game.items.len();
        game.items.push(Item::at(SwivelWheel, game.rover.pos, Quat::IDENTITY));
        game.fit_at(i, Slot::Wheel(hub));
    }
    assert!(!game.rover.spec.can_crab());
    for hub in [2, 3] {
        assert!(game.remove(in_slot(&game.items, Slot::Wheel(hub)).unwrap()));
    }
    wait(&mut game, 1.0);
    let start = game.rover.pos;
    run(&mut game, Controls { steer: -1.0, jets: true, ..GO }, 1.6);
    let r = &game.rover;
    assert!(r.pos.x < start.x - 0.7 && r.heading().abs() < 0.1, "{} {}", r.pos - start, r.heading());
}

#[test]
fn rear_deck_surfaces_follow_the_fitted_parts() {
    use ItemKind::*;
    use Slot::*;
    let mut build = new_game().current_build();
    assert!(!build.put(RearBed, RearDeck));
    for front in [true, false] {
        if !front { build.take(Bed); }
        assert!(build.put(Frame, LadderFrame));
        let bare = build.spec();
        assert_eq!(bare.decks().count(), usize::from(front));
        assert_eq!(bare.rack().1, bare.tail_of(0));
        assert!(build.put(RearBed, OpenPlatform));
        let low = build.spec();
        assert_eq!(low.decks().count(), usize::from(front) + 1);
        let platform = low.decks().last().unwrap();
        assert_eq!((platform.front, platform.back, platform.rail), (low.tail_of(0), low.tail(), 0.0));
        assert!(build.put(RearBed, RearDeck));
        let full = build.spec();
        assert_eq!(full.decks().count(), 1);
        let rack = full.decks().next().unwrap();
        assert!(rack.floor > platform.floor && rack.rail > 0.);
        assert_eq!(rack.back, full.tail());
        assert_eq!(rack.front < full.tail_of(0) - 0.01, front);
        assert!(bare.mass < low.mass && low.mass < full.mass);
        assert!(bare.balance.z < low.balance.z && low.balance.z < full.balance.z);
        assert_eq!(LadderFrame.facts().kg + RearDeck.facts().kg, 2.5);
        build.take(Frame);
        assert_eq!(build.at(RearBed), None);
    }
}

#[test]
fn rear_deck_changes_are_atomic_and_require_clearance() {
    use ItemKind::*;
    use Slot::*;
    let mut game = new_game();
    let hall = game.world.plots.halls[0];
    game.place_rover(hall.centre, std::f32::consts::PI - hall.yaw);
    wait(&mut game, 1.);
    let ids = ["ladder-frame", "rear-deck", "open-platform", "float-a"]
        .map(|tag| tagged(&game.items, tag).unwrap());
    for i in ids {
        game.items[i].stand(game.rover.pos + Vec3::X * 1.5, Quat::IDENTITY);
    }
    game.gather_parts();
    let mut b = game.current_build();
    b.put(Frame, LadderFrame);
    b.put(RearBed, RearDeck);
    game.fit_build(&b).unwrap();
    b.put(RearBed, OpenPlatform);
    let undo = game.fit_build(&b).unwrap().unwrap();
    let p = game.packing_places(ids[3]).unwrap().into_iter().find(|p| p.z > 0.36).unwrap();
    assert!(p.z + Float.facts().half.z > game.rover.spec.tail());
    let unload = game.workshop_cargo(ids[3], Some(p)).unwrap();
    b.take(RearBed);
    assert!(game.fit_build(&b).is_err());
    assert!(!game.could_strip().any(|(i, _)| i == ids[2] || i == ids[0]));
    unload.undo(&mut game);
    undo.undo(&mut game);
    assert_eq!(in_slot(&game.items, RearBed), Some(ids[1]));
    b.take(Frame);
    game.fit_build(&b).unwrap();
    for i in ids { assert!(game.stored_parts().any(|j| j == i)); }
}

#[test]
fn rear_deck_contact_and_handling() {
    use ItemKind::*;
    for kit in [&[LadderFrame][..], &[LadderFrame, RearDeck], &[LadderFrame, OpenPlatform]] {
        let mut game = bench(Surface::Gravel, 0., kit);
        let r = &game.rover;
        let centre = r.spec.tail() - LINK * 0.5;
        let probe = r.pos + r.rot * Vec3::new(0., 0.088, centre);
        let supported = tango_core::cargo::rover_solids(r).iter().any(|s| s.hit(probe, 0., probe).is_some());
        assert_eq!(supported, kit.len() == 2);
        let i = game.items.len();
        game.items.push(Item::at(Sandbag, r.pos + r.rot * Vec3::new(0., 0.19, centre), r.rot));
        wait(&mut game, 0.7);
        let local = |g: &Game| g.rover.rot.inverse() * (g.items[i].pos - g.rover.pos);
        let resting = local(&game);
        if kit.len() == 2 {
            assert!((resting.y - game.rover.spec.decks().last().unwrap().floor - Sandbag.facts().half.y).abs() < 0.012, "{kit:?} {resting:?}");
        }
        run(&mut game, Controls { throttle: 0.45, ..Controls::IDLE }, 1.5);
        run(&mut game, Controls { throttle: 0.35, steer: 0.55, ..Controls::IDLE }, 1.);
        run(&mut game, Controls { throttle: -0.7, ..Controls::IDLE }, 0.45);
        assert!(game.rover.up().y > 0.9);
        if kit.contains(&RearDeck) { assert!(game.on_rover(i), "{:?}", local(&game)); }
    }
}
