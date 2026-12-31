// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Parts found, fitted and swapped back (`rover/parts.rs`).

use crate::new_game;
use tango_core::cargo::{Item, ItemKind};
use tango_core::chompy::{Task, would_balk};
use tango_core::game::Game;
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

#[test]
fn every_find_can_be_picked_up_and_goes_on_and_the_old_part_comes_back() {
    let mut game = new_game();
    wait(&mut game, 0.5);
    for (tag, slot) in [("bush-tyres", Slot::Tyres), ("long-springs", Slot::Springs), ("rally-motor", Slot::Motor), ("wind-up-motor", Slot::Motor)] {
        let (new, old) = (tagged(&game.items, tag).unwrap(), in_slot(&game.items, slot).unwrap());
        for (on, off) in [(new, old), (old, new), (new, old)] {
            hand_it(&mut game, on);
            // The heaviest of them set it rocking as they come round.
            wait(&mut game, 0.4);
            assert!(game.arm.chompy.eager, "{tag}");
            game.arm.chompy.start(Task::Fit(slot));
            wait(&mut game, 2.0);
            assert_eq!(in_slot(&game.items, slot), Some(on), "{tag}");
            // What came off is in its mouth, and it is not for putting straight back.
            assert!(game.arm.held.is_some_and(|h| h.item == off) && !game.arm.chompy.eager, "{tag} {:?}", game.arm.chompy);
            game.claw_open();
            wait(&mut game, 1.0);
            assert!(game.items[off].fitted.is_none() && !game.items[off].carried);
            assert!(game.rover.up().y > 0.97 && game.parked(), "{tag} upset it");
        }
    }
    assert_eq!(fitted(&game.items).count(), 3);
    // All of it back to how it was is the runabout again.
    for tag in ["road-tyres", "stock-springs", "stock-motor"] {
        let i = tagged(&game.items, tag).unwrap();
        game.fit(i);
    }
    assert_eq!(format!("{:?}", game.rover.spec), format!("{:?}", tango_core::rover::RoverSpec::runabout()));
}

#[test]
fn parts_go_on_far_from_home_and_a_hat_stays_until_it_falls_off() {
    let mut game = new_game();
    game.place_rover(Vec2::new(2951.0, 2268.0), 0.0);
    wait(&mut game, 0.5);
    let tyres = tagged(&game.items, "bush-tyres").unwrap();
    hand_it(&mut game, tyres);
    game.arm.chompy.start(Task::Fit(Slot::Tyres));
    wait(&mut game, 2.0);
    // What came off comes along in its mouth.
    assert!(game.items[tyres].fitted.is_some() && game.arm.held.is_some_and(|h| h.item != tyres));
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
fn tyres_go_on_half_way_up_a_steep_hill() {
    let mut game = new_game();
    game.place_rover(Vec2::new(2960.0, 2235.0), 60f32.to_radians());
    let tyres = tagged(&game.items, "bush-tyres").unwrap();
    let (at, lie) = (tango_core::cargo::on_rack(&game.rover, game.items[tyres].half), game.rover.rot);
    game.items[tyres].stand(at, lie);
    wait(&mut game, 1.0);
    game.arm.chompy.start(Task::Fetch(tyres));
    wait(&mut game, 4.0);
    assert!(game.arm.chompy.eager && game.rover.up().y < 0.9, "{:?} at {}", game.arm.chompy, game.rover.up().y);
    game.arm.chompy.start(Task::Fit(Slot::Tyres));
    wait(&mut game, 2.0);
    assert!(game.items[tyres].fitted.is_some());
}

/// The reason to want them: the hill behind the Shoulder.
#[test]
fn the_tyres_by_the_road_are_what_the_slope_above_it_wants() {
    let climbs = |parts: &[&str]| {
        let mut game = Game::in_world(std::sync::Arc::new(World::bench(Surface::Grass, 0.0, -0.52)), Vec2::splat(1000.0), 0.0);
        for (k, kind) in ItemKind::ALL.iter().enumerate().filter(|(_, k)| parts.contains(&k.name())) {
            game.items.push(Item::on_ground(*kind, &game.world, 900.0 + k as f32, 900.0, 0.0));
            game.fit(game.items.len() - 1);
        }
        wait(&mut game, 1.0);
        let from = game.rover.pos.y;
        run(&mut game, Controls { throttle: 1.0, ..Default::default() }, 4.0);
        game.rover.pos.y - from
    };
    let (own, power, tyres) = (climbs(&[]), climbs(&["RALLY MOTOR"]), climbs(&["BUSH TYRES"]));
    assert!(tyres > 2.0 && own < 0.2 && power < 0.2, "own {own}, more power {power}, bush tyres {tyres}");
}

/// Drive up to one from nearly anywhere, stop, and have it.
#[test]
fn every_find_can_be_had_where_it_lies_and_no_pennant_stands_in_a_road() {
    let mut game = new_game();
    for tag in ["hard-hat", "bush-tyres", "long-springs", "rally-motor", "wind-up-motor", "sombrero", "captains-cap", "jet-a", "jet-b", "ladder-frame"] {
        let i = tagged(&game.items, tag).unwrap();
        let at = game.items[i].pos.xz();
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
    let poles: Vec<_> = game.world.obstacles.iter().filter(|o| o.look == Look::Pennant).collect();
    assert_eq!(poles.len(), 9);
    for pole in poles {
        let ground = game.world.ground(pole.centre.x, pole.centre.z).surface;
        assert!(!matches!(ground, Surface::Asphalt | Surface::Gravel | Surface::Dirt), "{ground:?} at {}", pole.centre);
    }
}
