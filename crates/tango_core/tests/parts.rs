// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Parts found, fitted and swapped back (`rover/parts.rs`).

use crate::new_game;
use tango_core::cargo::{Item, ItemKind};
use tango_core::chompy::{Task, would_balk};
use tango_core::game::{Driver, Game};
use tango_core::glam::{Quat, Vec2, Vec3, Vec3Swizzles};
use tango_core::island::tagged;
use tango_core::rover::Controls;
use tango_core::rover::parts::{Slot, fitted, in_slot};
use tango_core::world::{Look, Surface, World};

fn run(game: &mut Game, input: Controls, seconds: f32) {
    for _ in 0..(seconds * 60.0) as usize {
        game.tick(&input, 1.0 / 60.0);
    }
}

fn wait(game: &mut Game, seconds: f32) {
    run(game, Controls::default(), seconds);
}

/// Lay it by the nose and have Chompy pick it up.
fn hand_it(game: &mut Game, i: usize) {
    let at = game.rover.pos.xz() + game.rover.forward().xz() * 0.85;
    let laid = Item::on_ground(game.items[i].kind, &game.world, at.x, at.y, game.rover.heading());
    game.items[i].stand(laid.pos, laid.rot);
    wait(game, 0.3);
    game.arm.chompy.start(Task::Fetch(i));
    wait(game, 1.6);
    assert!(game.arm.held.is_some_and(|h| h.item == i), "{:?} {:?}", game.items[i].kind, game.arm.chompy);
}

/// Have Chompy do this, and wait until he is done.
fn has(game: &mut Game, task: Task) {
    game.arm.chompy.start(task);
    wait(game, 2.0);
}

#[test]
fn every_find_can_be_picked_up_and_goes_on_and_the_old_part_comes_back() {
    let mut game = new_game();
    wait(&mut game, 0.5);
    for (tag, slot) in [("bush-wheel-a", Slot::Wheel(0)), ("bush-wheel-b", Slot::Wheel(3)), ("rally-motor", Slot::Motor), ("wind-up-motor", Slot::Motor)] {
        let (new, old) = (tagged(&game.items, tag).unwrap(), in_slot(&game.items, slot).unwrap());
        for (on, off) in [(new, old), (old, new), (new, old)] {
            hand_it(&mut game, on);
            // The heaviest of them set it rocking as they come round.
            wait(&mut game, 0.4);
            assert!(game.arm.chompy.eager, "{tag}");
            has(&mut game, Task::Fit(slot));
            assert_eq!(in_slot(&game.items, slot), Some(on), "{tag}");
            // What came off is in its mouth, and it is not for putting straight back.
            assert!(game.arm.held.is_some_and(|h| h.item == off) && !game.arm.chompy.eager, "{tag} {:?}", game.arm.chompy);
            game.claw_open();
            wait(&mut game, 1.0);
            assert!(game.items[off].fitted.is_none() && !game.items[off].carried);
            assert!(game.rover.up().y > 0.97 && game.parked(), "{tag} upset it");
        }
    }
    assert_eq!(fitted(&game.items).count(), 6);
    // All of it back to how it was is the runabout again.
    for (tag, slot) in [("road-wheel-a", Slot::Wheel(0)), ("road-wheel-d", Slot::Wheel(3)), ("stock-motor", Slot::Motor)] {
        let i = tagged(&game.items, tag).unwrap();
        game.fit_at(i, slot);
    }
    let (built, new) = (&game.rover.spec, tango_core::rover::RoverSpec::runabout());
    assert_eq!(format!("{:?}", built.wheels), format!("{:?}", new.wheels));
    assert!((built.mass - new.mass).abs() < 1e-3 && built.balance.distance(new.balance) < 1e-4);
}

/// Everything off it but Chompy and the frame, and all of it back on again, by Chompy alone with
/// the driver doing nothing but say what goes where. In between it goes as far as he can drag it.
#[test]
fn chompy_takes_the_whole_rover_apart_and_builds_it_again() {
    let mut game = Game::in_world(std::sync::Arc::new(World::bench(Surface::Grass, 0.0, 0.0)), Vec2::splat(1000.0), 0.0);
    wait(&mut game, 1.0);
    let new = format!("{:?}", game.rover.spec.wheels);
    let on: Vec<_> = fitted(&game.items).map(|(i, slot, _)| (i, slot)).collect();
    let gone = |game: &mut Game| {
        let from = game.rover.pos;
        run(game, Controls { throttle: 1.0, ..Default::default() }, 1.5);
        let went = game.rover.pos.distance(from);
        wait(game, 3.0);
        went
    };
    for (n, &(i, slot)) in on.iter().enumerate() {
        assert!(game.could_strip().any(|(k, _)| k == i), "{slot:?} will not come off");
        has(&mut game, Task::Strip(i));
        assert!(game.arm.held.is_some_and(|h| h.item == i) && game.items[i].fitted.is_none(), "{slot:?} {:?}", game.arm.chompy);
        // Out of the way, on the side.
        game.claw_open();
        let at = Vec2::new(1001.5, 999.0 + n as f32 * 0.5);
        let laid = Item::on_ground(game.items[i].kind, &game.world, at.x, at.y, 0.0);
        game.items[i].stand(laid.pos, laid.rot);
        wait(&mut game, 1.5);
        println!("without {slot:?}: up {:.3}", game.rover.up().y);
        assert!(!game.rover.tipped() && game.rover.vel.length() < 0.05, "{slot:?}");
    }
    assert_eq!((fitted(&game.items).count(), game.rover.spec.pull), (0, 0.0));
    assert!(gone(&mut game) < 0.05, "it goes by itself");
    let from = game.rover.pos;
    game.haul(Vec3::NEG_Z, true);
    wait(&mut game, 4.0);
    game.haul(Vec3::NEG_Z, false);
    wait(&mut game, 2.0);
    println!("dragged {:.2} m", game.rover.pos.distance(from));
    assert!(game.rover.pos.distance(from) > 0.3, "he cannot drag it");

    for &(i, slot) in on.iter().rev() {
        hand_it(&mut game, i);
        wait(&mut game, 0.4);
        assert!(game.arm.chompy.eager, "{slot:?} {:?}", game.arm.chompy);
        has(&mut game, Task::Fit(slot));
        assert!(game.items[i].fitted == Some(slot) && game.arm.held.is_none(), "{slot:?} {:?}", game.arm.chompy);
        assert!(!game.rover.tipped() && game.rover.vel.length() < 0.1, "{slot:?} threw it at {}", game.rover.vel);
    }
    assert_eq!(format!("{:?}", game.rover.spec.wheels), new);
    assert_eq!(game.rover.grounded_wheels(), 4);
    assert!(game.rover.up().y > 0.99 && gone(&mut game) > 4.0);
}

/// Left in pieces a long way off, it is fetched home with all of them, and what was changed stays changed.
#[test]
fn towed_home_it_wants_for_nothing() {
    let mut game = crate::test_island::game_at(Vec2::new(2951.0, 2268.0), 0.0);
    wait(&mut game, 1.0);
    let bush = tagged(&game.items, "bush-wheel-a").unwrap();
    game.fit_at(bush, Slot::Wheel(0));
    for slot in [Slot::Wheel(1), Slot::Wheel(3), Slot::Motor, Slot::Bed] {
        let i = in_slot(&game.items, slot).unwrap();
        assert!(game.remove(i));
    }
    let things = game.items.len();
    game.recover();
    wait(&mut game, 1.0);
    assert_eq!(game.items.len(), things, "there are more of them than there were");
    assert_eq!(in_slot(&game.items, Slot::Wheel(0)), Some(bush));
    assert_eq!(fitted(&game.items).count(), 6);
    let from = game.rover.pos;
    run(&mut game, Controls { throttle: 1.0, ..Default::default() }, 1.5);
    assert!(game.rover.grounded_wheels() >= 3 && game.rover.pos.distance(from) > 3.0);
}

/// Three wheels will still get it home, down on one corner.
#[test]
fn it_limps_on_three_wheels() {
    for off in 0..4 {
        let mut game = Game::in_world(std::sync::Arc::new(World::bench(Surface::Gravel, 0.0, 0.0)), Vec2::splat(1000.0), 0.0);
        wait(&mut game, 1.0);
        let whole = game.rover.up().y;
        let wheel = in_slot(&game.items, Slot::Wheel(off)).unwrap();
        has(&mut game, Task::Strip(wheel));
        wait(&mut game, 1.5);
        let from = game.rover.pos;
        let leans = game.rover.up().y;
        run(&mut game, Controls { throttle: 1.0, ..Default::default() }, 3.0);
        let went = game.rover.pos.distance(from);
        println!("without {off} it leans {:.1} degrees and gets {went:.1} m", leans.acos().to_degrees());
        assert!(leans < whole && !game.rover.tipped() && (2.0..30.0).contains(&went), "{off}: {went} m");
        // He has the wheel in his mouth still, and somewhere to put it.
        wait(&mut game, 6.0);
        assert!(game.arm.chompy.eager, "{:?}", game.arm.chompy);
    }
}

/// With no bed there is nothing to keep a load on it, and with a load on it there is no lifting it.
#[test]
fn the_bed_is_what_holds_the_load() {
    let keeps = |bed: bool| {
        // Nose up a bank.
        let mut game = Game::in_world(std::sync::Arc::new(World::bench(Surface::Asphalt, 0.0, -0.62)), Vec2::splat(1000.0), 0.0);
        if !bed {
            let flat = in_slot(&game.items, Slot::Bed).unwrap();
            (game.items[flat].fitted, game.items[flat].pos) = (None, Vec3::new(900.0, 0.0, 900.0));
            let motor = in_slot(&game.items, Slot::Motor).unwrap();
            game.fit(motor);
        }
        let (at, rot) = (game.rover.pos + game.rover.rot * Vec3::new(0.0, 0.2, 0.05), game.rover.rot);
        let bag = game.items.len();
        game.items.push(Item::at(ItemKind::Sandbag, at, rot));
        wait(&mut game, 1.0);
        assert!(!bed || !game.could_strip().any(|(i, _)| game.items[i].kind == ItemKind::Flatbed), "out from under a load");
        run(&mut game, Controls { throttle: 1.0, ..Default::default() }, 1.5);
        game.on_rover(bag)
    };
    assert_eq!([true, false].map(keeps), [true, false]);
}

#[test]
fn parts_go_on_far_from_home_and_a_hat_stays_until_it_falls_off() {
    let mut game = new_game();
    game.place_rover(Vec2::new(2951.0, 2268.0), 0.0);
    wait(&mut game, 0.5);
    let wheel = tagged(&game.items, "bush-wheel-a").unwrap();
    hand_it(&mut game, wheel);
    has(&mut game, Task::Fit(Slot::Wheel(1)));
    // What came off comes along in its mouth.
    assert!(game.items[wheel].fitted.is_some() && game.arm.held.is_some_and(|h| h.item != wheel));
    game.claw_open();
    wait(&mut game, 1.0);

    let hat = tagged(&game.items, "hard-hat").unwrap();
    hand_it(&mut game, hat);
    game.arm.chompy.start(Task::Fit(Slot::Hat));
    wait(&mut game, 1.0);
    assert!(game.items[hat].fitted.is_some() && game.arm.held.is_none());
    run(&mut game, Controls { throttle: 0.4, ..Default::default() }, 1.0);
    assert!(game.items[hat].fitted.is_some());
    game.rover.rot *= Quat::from_rotation_z(2.6);
    game.rover.pos += Vec3::Y * 0.4;
    wait(&mut game, 1.0);
    let it = &game.items[hat];
    assert!(it.fitted.is_none() && !it.carried && it.pos.distance(game.rover.pos) < 3.0, "{:?}", it.pos);
}

/// On to one side, off again and over to the other, all by Chompy.
#[test]
fn what_is_bolted_on_can_be_moved_to_another_place_or_left_off() {
    let mut game = new_game();
    game.people.clear();
    wait(&mut game, 0.5);
    let bare = format!("{:?}", game.rover.spec);
    let [float, jet] = ["float-a", "jet-a"].map(|tag| tagged(&game.items, tag).unwrap());
    for (item, slots) in [(float, [Slot::Left, Slot::Tail]), (jet, [Slot::Tail, Slot::Right])] {
        hand_it(&mut game, item);
        wait(&mut game, 0.4);
        for slot in slots {
            assert!(game.arm.chompy.eager, "{:?}", game.arm.chompy);
            game.arm.chompy.start(Task::Fit(slot));
            wait(&mut game, 1.5);
            assert!(game.items[item].fitted == Some(slot) && game.arm.held.is_none(), "{slot:?} {:?}", game.arm.chompy);
            assert!(game.could_strip().any(|(i, _)| i == item));
            game.arm.chompy.start(Task::Strip(item));
            wait(&mut game, 2.5);
            assert!(game.items[item].fitted.is_none() && game.arm.held.is_some_and(|h| h.item == item), "{slot:?} {:?}", game.arm.chompy);
            assert!(game.rover.up().y > 0.97 && game.parked(), "{slot:?} upset it");
        }
        game.claw_open();
        wait(&mut game, 1.0);
    }
    assert_eq!(bare, format!("{:?}", game.rover.spec));
}

#[test]
fn a_trailer_and_something_on_the_tail_keep_each_other_off() {
    use tango_core::trailer::Trailer;
    let mut game = new_game();
    game.people.clear();
    wait(&mut game, 0.5);
    let [a, b, jet] = ["float-a", "float-b", "jet-a"].map(|tag| tagged(&game.items, tag).unwrap());
    game.trailer = Some(Trailer::behind(&game.world, &game.rover));
    for item in [a, b] {
        game.fit(item);
    }
    assert!(!game.slots_for(jet).any(|slot| slot == Slot::Tail));
    assert!(game.hitch(), "lets it go");
    assert_eq!(game.next_slot(jet), Some(Slot::Tail));
    game.fit(jet);
    assert!(!game.hitch(), "nothing to hitch on to");
}

/// Out in the bay, on top of the water and not on the bottom.
fn launch(game: &mut Game, heading: f32) {
    game.place_rover(Vec2::new(2620.0, 2800.0), heading);
    game.rover.pos.y = game.world.tide() + 0.15;
    game.rover.rot = Quat::from_rotation_y(-heading);
}

/// One float holds up its own side of the rover, and a pair the whole of it.
#[test]
fn floats_hold_up_the_side_they_are_on() {
    let lies = |slots: &[Slot]| {
        let mut game = new_game();
        for (tag, &slot) in ["float-a", "float-b"].into_iter().zip(slots) {
            let float = tagged(&game.items, tag).unwrap();
            game.fit_at(float, slot);
        }
        launch(&mut game, 0.0);
        wait(&mut game, 8.0);
        assert!(!game.rover.tipped(), "{slots:?} turned over");
        // How far the right side and the tail are above the other.
        ((game.rover.rot * Vec3::X).y, (game.rover.rot * Vec3::Z).y, game.rover.pos.y - game.world.tide())
    };
    let (bare, left, tail, pair) = (lies(&[]), lies(&[Slot::Left]), lies(&[Slot::Tail]), lies(&[Slot::Left, Slot::Right]));
    println!("bare {bare:?} left {left:?} tail {tail:?} pair {pair:?}");
    assert!(left.0 < bare.0 - 0.1, "{left:?}");
    assert!(tail.1 > bare.1 + 0.03, "{tail:?}");
    assert!(pair.0.abs() < 0.06 && pair.2 > bare.2 + 0.05, "{pair:?} against {bare:?}");
}

/// What one place for either never allowed: across the bay on two floats with a fire behind.
#[test]
fn floats_and_a_jet_together_are_a_speedboat() {
    let goes = |jet: bool| {
        let mut game = new_game();
        for tag in ["float-a", "float-b", "jet-a"].into_iter().take(if jet { 3 } else { 2 }) {
            let i = tagged(&game.items, tag).unwrap();
            game.fit(i);
        }
        launch(&mut game, std::f32::consts::PI);
        wait(&mut game, 2.0);
        run(&mut game, Controls { throttle: 1.0, jets: jet, ..Default::default() }, 3.5);
        assert!(game.rover.up().y > 0.85, "leant to {}", game.rover.up().y);
        (game.rover.speed(), game.rover.alight())
    };
    let (paddled, lit) = (goes(false), goes(true));
    println!("paddling {paddled:?}, lit {lit:?}");
    assert!(lit.0 > paddled.0 * 1.25 && lit.1 > 0.9, "{lit:?} against {paddled:?}");
}

/// Where the road tyres give out is where the others are wanted.
#[test]
fn a_wheel_goes_on_half_way_up_a_steep_hill() {
    let mut game = new_game();
    game.place_rover(Vec2::new(2960.0, 2235.0), 60f32.to_radians());
    let tyres = tagged(&game.items, "bush-wheel-a").unwrap();
    let (at, lie) = (tango_core::cargo::on_rack(&game.rover, game.items[tyres].half), game.rover.rot);
    game.items[tyres].stand(at, lie);
    wait(&mut game, 1.0);
    game.arm.chompy.start(Task::Fetch(tyres));
    wait(&mut game, 4.0);
    assert!(game.arm.chompy.eager && game.rover.up().y < 0.9, "{:?} at {}", game.arm.chompy, game.rover.up().y);
    game.arm.chompy.start(Task::Fit(Slot::Wheel(2)));
    wait(&mut game, 2.0);
    assert!(game.items[tyres].fitted.is_some());
}

/// The reason to want them: the hill behind the Shoulder.
#[test]
fn the_tyres_by_the_road_are_what_the_slope_above_it_wants() {
    let climbs = |parts: &[ItemKind]| {
        let mut game = Game::in_world(std::sync::Arc::new(World::bench(Surface::Grass, 0.0, -0.52)), Vec2::splat(1000.0), 0.0);
        game.outfit(parts);
        wait(&mut game, 1.0);
        let from = game.rover.pos.y;
        run(&mut game, Controls { throttle: 1.0, ..Default::default() }, 4.0);
        game.rover.pos.y - from
    };
    let (own, power, tyres) = (climbs(&[]), climbs(&[ItemKind::RallyMotor]), climbs(&[ItemKind::BushWheel]));
    assert!(tyres > 2.0 && own < 0.2 && power < 0.2, "own {own}, more power {power}, bush tyres {tyres}");
}

/// Drive up to one from nearly anywhere, stop, and have it.
#[test]
fn every_find_can_be_had_where_it_lies() {
    let mut game = new_game();
    for tag in [
        "hard-hat", "bush-wheel-a", "bush-wheel-b", "bush-wheel-c", "bush-wheel-d",
        "frame-wheel-a", "frame-wheel-b", "float-a", "float-b", "paddle-a", "paddle-b",
        "swivel-a", "swivel-b", "rally-motor", "wind-up-motor",
        "sombrero", "captains-cap", "jet-a", "jet-b", "leg-a", "leg-b", "leg-c", "ladder-frame",
    ] {
        let i = tagged(&game.items, tag).unwrap();
        let at = game.items[i].pos.xz();
        assert!(!game.world.obstacles.iter().any(|o| matches!(o.look, Look::FieldBench | Look::Workbench)
            && o.centre.xz().distance(at) < 10.0), "workbench next to {tag}");
        let lay = (game.items[i].pos, game.items[i].rot);
        let tries: Vec<_> = (0..12)
            .map(|k| {
                game.items[i].stand(lay.0, lay.1);
                let heading = k as f32 * std::f32::consts::FRAC_PI_6;
                game.place_rover(at - Vec2::new(heading.sin(), -heading.cos()) * 0.95, heading);
                wait(&mut game, 0.5);
                let balk = would_balk(&game.arm, &game.world, &game.rover, &game.items, i);
                game.arm.chompy.start(Task::Fetch(i));
                wait(&mut game, 1.6);
                let had = game.arm.held.is_some_and(|h| h.item == i);
                game.claw_open();
                wait(&mut game, 0.3);
                (had, balk)
            })
            .collect();
        assert!(tries.iter().filter(|t| t.0).count() >= 9, "{tag} {tries:?}");
    }
}

/// Drive the last stretch from the road, slip or rim. No part found on
/// this leg of the trip may be needed to make it to the pickup.
#[test]
fn approach_spares_without_the_part_being_sought() {
    for (tag, approach) in [
        ("bush-wheel-a", &[(2946., 2269.), (2941., 2274.), (2939., 2279.)][..]),
        ("rally-motor", &[(2123., 1231.), (2144., 1222.), (2165., 1217.), (2180., 1214.)]),
        ("jet-a", &[(1432., 2899.), (1451., 2933.), (1456., 2937.)]),
        ("wind-up-motor", &[(2657., 2512.), (2667., 2507.), (2677., 2504.5), (2685., 2505.5)]),
        ("leg-a", &[(2474., 2320.), (2469., 2319.)]),
        ("leg-c", &[(3101., 2920.), (3101., 2933.)]),
        ("ladder-frame", &[(2772., 2038.), (2765., 2053.)]),
        ("float-a", &[(3104., 3167.), (3100., 3161.)]),
        ("paddle-a", &[(3065., 3042.), (3032., 3064.), (3007., 3083.)]),
        ("sombrero", &[(2989., 911.), (2994., 911.)]),
        ("hard-hat", &[(2596., 2372.)]),
    ] {
        let mut game = new_game();
        match tag {
            "rally-motor" => game.outfit(&[ItemKind::BushWheel]),
            "paddle-a" => for float in ["float-a", "float-b"] {
                game.fit(tagged(&game.items, float).unwrap());
            },
            _ => {}
        }
        let i = tagged(&game.items, tag).unwrap();
        let mut path: Vec<Vec2> = approach.iter().copied().map(Vec2::from).collect();
        path.push(game.items[i].pos.xz());
        let d = path[1] - path[0];
        game.place_rover(path[0], d.x.atan2(-d.y));
        let mut driver = Driver::along(path, 4.0);
        for _ in 0..60 * 60 {
            let input = driver.controls(&game.rover);
            game.tick(&input, 1.0 / 60.0);
            if driver.arrived() { break; }
        }
        assert!(game.rover.pos.xz().distance(game.items[i].pos.xz()) < 1.6, "{tag} from {}", game.rover.pos);
    }
}

#[test]
fn raised_pipes_come_off_with_their_frame() {
    let mut game = new_game();
    let frame = tagged(&game.items, "ladder-frame").unwrap();
    let jet = tagged(&game.items, "jet-a").unwrap();
    assert!(!game.slots_for(jet).any(Slot::on_extension));
    game.fit(frame);
    for (tag, slot) in [("float-a", Slot::Left), ("float-b", Slot::Right),
                        ("jet-a", Slot::HighLeft), ("jet-b", Slot::HighRight)] {
        let item = tagged(&game.items, tag).unwrap();
        assert!(game.slots_for(item).any(|s| s == slot));
        game.fit_at(item, slot);
    }
    assert_eq!(game.rover.mouths().count(), 2);
    assert!(game.remove(frame));
    assert_eq!(game.rover.mouths().count(), 0);
    assert!(!game.items[jet].carried);
    assert!(!game.slots_for(jet).any(Slot::on_extension));
    for slot in [Slot::Left, Slot::Right] {
        assert_eq!(game.items[in_slot(&game.items, slot).unwrap()].kind, ItemKind::Float);
    }
}

#[test]
fn crab_walk_paddles_across_the_bay() {
    let mut game = new_game();
    for tag in ["swivel-a", "swivel-b", "float-a", "float-b"] {
        game.fit(tagged(&game.items, tag).unwrap());
    }
    launch(&mut game, 0.0);
    wait(&mut game, 2.0);
    let start = game.rover.pos;
    run(&mut game, Controls { throttle: 1.0, steer: 1.0, jets: true, ..Default::default() }, 3.5);
    let r = &game.rover;
    let moved = r.pos - start;
    println!("paddle {moved} {}", r.heading());
    assert!(r.grounded_wheels() == 0 && moved.x > 1.0 && moved.z < -1.0 && r.heading().abs() < 0.1);
}

#[test]
fn paddle_drums_cross_and_turn() {
    let afloat = |n: usize| {
        let mut game = new_game();
        for tag in ["float-a", "float-b", "paddle-a", "paddle-b"].into_iter().take(2 + n) {
            game.fit(tagged(&game.items, tag).unwrap());
        }
        launch(&mut game, 0.);
        wait(&mut game, 2.);
        game
    };
    let mut game = afloat(2);
    let start = game.rover.pos;
    run(&mut game, Controls { steer: 1., ..Default::default() }, 1.);
    let r = &game.rover;
    let turned = r.heading();
    assert!(turned > 1. && r.pos.distance(start) < 0.25);
    assert!(r.wheels[2].spin > 0. && r.wheels[3].spin < 0.);
    wait(&mut game, 1.);
    let drift = game.rover.heading() - turned;
    println!("Pivot {turned}, overrun {drift}");
    assert!(drift.abs() < 0.6);
    let drive = |game: &mut Game| {
        let way = game.rover.forward();
        run(game, Controls { throttle: 1., ..Default::default() }, 4.);
        (game.rover.speed(), game.rover.forward().dot(way))
    };
    let (speed, straight) = drive(&mut game);
    let (stock, _) = drive(&mut afloat(0));
    let (_, single) = drive(&mut afloat(1));
    println!("Pair {speed} against {stock}, heading agreement {straight} vs {single}");
    assert!(speed > stock * 1.5 && straight > 0.98 && single < 0.9);
    run(&mut game, Controls { throttle: -1., ..Default::default() }, 2.);
    assert!(game.rover.speed() < -1.);
}

#[test]
fn construction_checks_the_finished_layout_in_any_order() {
    use ItemKind::*;
    use Slot::*;
    use tango_core::rover::build::Build;
    for (parts, valid) in [
        (vec![(Wheel(5), SwivelWheel), (HighRight, PulseJet), (Frame, LadderFrame)], true),
        (vec![(Wheel(4), RoadWheel)], false),
        (vec![(HighLeft, PulseJet)], false),
        (vec![(Wheel(0), PaddleWheel)], false),
        (vec![(Motor, StockMotor), (Motor, StockMotor)], false),
        (vec![(Hat, HardHat)], false),
        (vec![(Twin(2), RoadWheel), (Wheel(2), RoadWheel), (Right, Float)], true),
        (vec![(Twin(2), RoadWheel), (Wheel(2), BushWheel)], false),
        (vec![(Twin(3), RoadWheel), (Wheel(3), RoadWheel), (Right, Float)], false),
    ] {
        let mut build = Build { parts, ..Default::default() };
        for _ in 0..2 {
            assert_eq!(build.validate().is_ok(), valid, "{build:?}");
            build.parts.reverse();
        }
    }
}

#[test]
fn construction_displaces_only_the_parts_in_the_way() {
    use ItemKind::*;
    use Slot::*;
    let mut build = new_game().current_build();
    build.install(Frame, LadderFrame, true, |_| 2);
    build.install(HighLeft, PulseJet, true, |_| 2);
    build.install(Left, Float, true, |_| 2);
    build.install(Twin(2), RoadWheel, true, |_| 2);
    assert_eq!((build.at(Left), build.at(Right)), (None, None));
    build.put(Right, SpringLeg);
    assert_eq!((build.at(Twin(2)), build.at(Twin(3))), (Some(RoadWheel), None));
    build.install(Wheel(2), BushWheel, true, |_| 2);
    assert_eq!(build.at(Twin(2)), None);
    build.relocate(Wheel(2), Some(Wheel(0)), true);
    for i in 0..2 {
        assert_eq!(build.at(Wheel(i)), Some(BushWheel));
        assert_eq!(build.at(Wheel(i + 2)), Some(RoadWheel));
    }
    assert_eq!(build.at(HighRight), Some(PulseJet));
    assert_eq!(build.at(Wheel(5)), Some(RoadWheel));
    build.take(Frame);
    assert!(!build.parts.iter().any(|(s, _)| s.on_extension()));
    assert_eq!(build.at(Right), Some(SpringLeg));
    build.validate().unwrap();
}

#[test]
fn construction_keeps_tagged_parts_through_failure_exchange_save_and_undo() {
    use ItemKind::*;
    use Slot::*;
    use tango_core::game::save::snapshot;
    use tango_core::rover::Ride;
    let mut game = new_game();
    let hall = game.world.plots.halls[0];
    game.place_rover(hall.centre, std::f32::consts::PI - hall.yaw);
    wait(&mut game, 1.);
    assert!(game.at_workshop());
    let ids = ["ladder-frame", "bush-wheel-a", "bush-wheel-b"]
        .map(|tag| tagged(&game.items, tag).unwrap());
    for i in ids {
        game.items[i].stand(game.rover.pos + Vec3::X * 1.5, Quat::IDENTITY);
    }
    game.gather_parts();
    let stock = game.current_build();
    let before = snapshot(&game).unwrap();
    let motor = in_slot(&game.items, Motor).unwrap();
    assert!(game.workshop_cargo(motor, Some(Vec3::splat(50.))).is_err());
    let mut bad = stock.clone();
    bad.parts.push((Motor, StockMotor));
    assert!(game.fit_build(&bad).is_err());
    let mut target = stock.clone();
    target.ride = Ride::High;
    target.install(Frame, LadderFrame, false, |_| 2);
    target.install(Wheel(2), BushWheel, true, |_| 2);
    bad = target.clone();
    bad.put(Left, Float);
    assert!(game.fit_build(&bad).is_err());
    assert!(snapshot(&game).unwrap() == before);
    let undo = game.fit_build_using(&target, Some(ids[2])).unwrap().unwrap();
    assert_eq!(in_slot(&game.items, Wheel(2)), Some(ids[2]));
    assert!(game.build_order(&target, None).unwrap().order.is_empty());
    assert_eq!(game.rover.spec.ride, Ride::High);
    assert_eq!(game.rover.spec.wheels.len(), target.spec().wheels.len());
    // Both displaced road wheels went straight onto the extension.
    for tag in ["road-wheel-c", "road-wheel-d"] {
        let id = tagged(&game.items, tag).unwrap();
        assert!(matches!(game.items[id].fitted, Some(Wheel(4 | 5))));
    }
    let restored = crate::save::resume(&snapshot(&game).unwrap()).unwrap();
    for i in ids {
        let j = tagged(&restored.items, &game.items[i].tag).unwrap();
        assert!(game.items[i].fitted.is_some());
        assert_eq!(restored.items[j].fitted, game.items[i].fitted);
    }
    assert_eq!(restored.current_build(), game.current_build());
    undo.undo(&mut game);
    assert_eq!(game.current_build(), stock);
    assert!(snapshot(&game).unwrap() == before);
}

#[test]
fn one_claw_cannot_displace_two_parts() {
    use Slot::*;
    let mut game = new_game();
    let outer = tagged(&game.items, "frame-wheel-a").unwrap();
    let inner = in_slot(&game.items, Wheel(2)).unwrap();
    let float = tagged(&game.items, "float-a").unwrap();
    let tyre = tagged(&game.items, "bush-wheel-a").unwrap();
    game.fit_at(outer, Twin(2));
    assert_eq!(in_slot(&game.items, Twin(2)), Some(outer));
    let before = game.current_build();
    for (i, slot) in [(float, Left), (tyre, Wheel(2)), (tyre, Wheel(4)), (inner, Wheel(0))] {
        assert!(!game.slots_for(i).any(|s| s == slot));
        game.fit_at(i, slot);
        assert_eq!(game.current_build(), before);
    }
    assert!(!game.remove(inner));
    assert!(game.remove(outer));
    assert_eq!(game.fit_at(tyre, Wheel(2)), Some(inner));
    game.fit_at(float, Left);
    assert_eq!(in_slot(&game.items, Left), Some(float));
    game.current_build().validate().unwrap();
}
