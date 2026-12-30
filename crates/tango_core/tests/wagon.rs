// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The wagon and its hitch, worked through the controls a player has.

use crate::shared_island;
use std::sync::Arc;
use tango_core::cargo::{Item, ItemKind};
use tango_core::game::events::HitchEvent;
use tango_core::game::{Event, Game};
use tango_core::glam::{Vec2, Vec3, Vec3Swizzles};
use tango_core::island;
use tango_core::rover::Controls;
use tango_core::wagon;
use tango_core::world::{Surface, World};

fn bench(surface: Surface, grade_z: f32) -> Game {
    Game::in_world(Arc::new(World::bench(surface, 0.0, grade_z)), Vec2::splat(1000.0), 0.0)
}

fn run(game: &mut Game, input: Controls, seconds: f32) -> Vec<Event> {
    let mut seen = Vec::new();
    for _ in 0..(seconds * 60.0) as usize {
        game.tick(&input, 1.0 / 60.0);
        seen.append(&mut game.events);
    }
    seen
}

fn drive(throttle: f32) -> Controls {
    Controls { throttle, ..Default::default() }
}

fn stop() -> Controls {
    Controls { handbrake: true, ..Default::default() }
}

/// A wagon standing `gap` metres further back than its bar reaches, and
/// `aside` to the right.
fn behind(game: &mut Game, gap: f32, aside: f32) -> usize {
    let r = &game.rover;
    let at = wagon::hook(r) + r.rot * Vec3::new(aside, 0.0, wagon::BAR + 0.4 + gap);
    game.items.push(wagon::standing(&game.world, at.xz(), r.heading()).tagged("test-wagon"));
    game.items.len() - 1
}

fn hitch(game: &mut Game, w: usize) {
    let seen = run(game, drive(-0.12), 4.0);
    assert!(seen.contains(&Event::Hitch(HitchEvent::Hitched(w))), "backing up to it hitches it");
    run(game, stop(), 1.0);
}

fn set_in(game: &mut Game, w: usize, kind: ItemKind, right: f32, along: f32) -> usize {
    let it = &game.items[w];
    let pos = it.pos + it.rot * Vec3::new(right, it.half.y + kind.build().0.y + 0.01, along);
    game.items.push(Item::at(kind, pos, it.rot));
    game.items.len() - 1
}

/// How far round the wagon is from behind the rover, degrees.
fn bend(game: &Game, w: usize) -> f32 {
    (game.items[w].rot * Vec3::NEG_Z).angle_between(game.rover.forward()).to_degrees()
}

/// The least any corner of the wagon's bed is clear of the rover's body, m.
fn clear(game: &Game, w: usize) -> f32 {
    let (o, h) = game.rover.spec.hull();
    let mut least = f32::MAX;
    for x in [-1.0, -0.5, 0.0, 0.5, 1.0] {
        for z in [-1.0, -0.5, 0.0, 0.5, 1.0] {
            let it = &game.items[w];
            let p = it.pos + it.rot * (it.half * Vec3::new(x, 1.0, z));
            let q = (game.rover.rot.inverse() * (p - game.rover.pos) - o).abs() - h;
            least = least.min(q.x.max(q.z));
        }
    }
    least
}

#[test]
fn backed_up_to_it_takes_the_hook_and_follows_loaded() {
    let mut game = bench(Surface::Gravel, 0.0);
    let w = behind(&mut game, 0.5, 0.08);
    run(&mut game, Controls::default(), 1.0);
    assert_eq!(game.towing(), None, "standing behind the rover is not being hitched to it");
    let load = [
        set_in(&mut game, w, ItemKind::Battery, -0.1, -0.15),
        set_in(&mut game, w, ItemKind::Battery, 0.1, -0.15),
        set_in(&mut game, w, ItemKind::FeedSack, 0.0, 0.17),
    ];
    hitch(&mut game, w);
    assert!(game.towed_kg() > 30.0, "{:.1} kg on the hook", game.towed_kg());
    assert!(load.iter().all(|&i| game.aboard(i)), "what is in the wagon is along for the ride");
    let from = (game.rover.pos, game.items[w].pos);
    run(&mut game, drive(0.8), 5.0);
    for steer in [0.6, -0.6, 0.0] {
        run(&mut game, Controls { steer, ..drive(0.8) }, 1.2);
    }
    let went = (game.rover.pos.distance(from.0), game.items[w].pos.distance(from.1));
    assert!(went.0 > 8.0 && (went.0 - went.1).abs() < 2.5, "both go: {went:.1?}");
    assert!(wagon::ring(&game.items[w]).distance(wagon::hook(&game.rover)) < 0.03, "the ring stays on the hook");
    assert!((game.items[w].rot * Vec3::Y).y > 0.97);
    for i in load {
        assert!(game.in_tow(i), "{:?} is still in the bed", game.items[i].kind);
    }
}

#[test]
fn a_load_is_felt_uphill() {
    let climb = |loaded: bool, rear: bool| {
        let mut game = bench(Surface::Gravel, -0.12);
        if rear {
            game = crate::all_wheels(game);
        }
        let w = behind(&mut game, 0.3, 0.0);
        if loaded {
            for z in [-0.2, 0.1] {
                set_in(&mut game, w, ItemKind::Battery, -0.1, z);
                set_in(&mut game, w, ItemKind::Battery, 0.1, z);
            }
        }
        hitch(&mut game, w);
        run(&mut game, drive(1.0), 6.0);
        game.rover.speed()
    };
    let (empty, full) = (climb(false, true), climb(true, true));
    let front = climb(true, false);
    assert!(full > front + 0.2, "loaded: {front:.2} m/s on front drive, {full:.2} m/s on all four");
    assert!(full > 0.4, "it still gets up: {full:.2} m/s");
    assert!(full < empty - 0.2, "{empty:.2} m/s empty, {full:.2} m/s loaded");
}

#[test]
fn braking_and_backing_never_put_it_under_the_rover() {
    for (steer, throttle) in [(0.0, -1.0), (1.0, -1.0), (-1.0, -0.6), (0.3, -0.8)] {
        let mut game = bench(Surface::Asphalt, 0.0);
        let w = behind(&mut game, 0.3, 0.0);
        set_in(&mut game, w, ItemKind::Battery, 0.0, 0.0);
        hitch(&mut game, w);
        run(&mut game, drive(1.0), 3.0);
        let mut least = f32::MAX;
        for k in 0..60 * 7 {
            let input = if k < 60 { stop() } else { Controls { steer, ..drive(throttle) } };
            game.tick(&input, 1.0 / 60.0);
            least = least.min(clear(&game, w));
        }
        assert!(least > -0.03, "at {steer} it came {:.2} m in under the rover", -least);
        assert!(game.rover.up().y > 0.9 && (game.items[w].rot * Vec3::Y).y > 0.9, "both still on their wheels");
        // However it ended up, driving on straightens it out.
        run(&mut game, drive(0.6), 5.0);
        assert_eq!(game.towing(), Some(w));
        assert!(bend(&game, w) < 12.0, "pulled out straight again: {:.0} degrees", bend(&game, w));
    }
}

#[test]
fn it_backs_up_straight_long_enough_to_put_it_somewhere() {
    let mut game = bench(Surface::Gravel, 0.0);
    let w = behind(&mut game, 0.3, 0.0);
    hitch(&mut game, w);
    let from = game.items[w].pos;
    // Watching the wagon and steering into the bend, as a driver does.
    for _ in 0..60 * 8 {
        let (a, b) = (game.rover.forward(), game.items[w].rot * Vec3::NEG_Z);
        let steer = (a.cross(b).y * 3.0).clamp(-1.0, 1.0);
        game.tick(&Controls { steer, ..drive(-0.3) }, 1.0 / 60.0);
    }
    let back = game.items[w].pos - from;
    assert!(back.z > 2.0 && back.x.abs() < 0.6, "it went back {back:.2}");
    assert!(bend(&game, w) < 15.0, "{:.0} degrees", bend(&game, w));
}

#[test]
fn let_go_it_stands_on_its_brakes_until_wanted_again() {
    let mut game = bench(Surface::Grass, 0.12);
    let w = behind(&mut game, 0.3, 0.0);
    set_in(&mut game, w, ItemKind::Battery, 0.0, 0.0);
    // Backing uphill on grass takes more throttle than on level ground.
    run(&mut game, drive(-0.6), 4.0);
    run(&mut game, stop(), 1.0);
    assert_eq!(game.towing(), Some(w));
    assert!(game.work_hitch());
    let left = game.items[w].pos;
    run(&mut game, Controls::default(), 2.0);
    assert_eq!(game.towing(), None, "it does not take the hook straight back");
    assert!(game.work_hitch() && game.towing() == Some(w), "asked to, it does");
    assert!(game.work_hitch());
    run(&mut game, drive(0.12), 1.5);
    run(&mut game, stop(), 1.5);
    assert!(game.items[w].pos.distance(left) < 0.05, "the rover drives away without it, on a hill");
    assert!(!game.work_hitch(), "too far off to hitch");
    let seen = run(&mut game, drive(-0.1), 12.0);
    let off = game.items[w].rot.inverse() * (wagon::hook(&game.rover) - wagon::ring(&game.items[w]));
    assert!(seen.contains(&Event::Hitch(HitchEvent::Hitched(w))), "hook {off:.2} from the ring, {:.0} degrees, {:.1} m/s", bend(&game, w), game.rover.speed());
}

#[test]
fn a_rover_carried_off_leaves_it_behind() {
    let mut game = bench(Surface::Asphalt, 0.0);
    let w = behind(&mut game, 0.3, 0.0);
    hitch(&mut game, w);
    let mut seen = Vec::new();
    for _ in 0..120 {
        game.rover.pos.y += 0.02;
        game.rover.vel = Vec3::ZERO;
        game.tick(&Controls::default(), 1.0 / 60.0);
        seen.append(&mut game.events);
    }
    assert!(seen.contains(&Event::Hitch(HitchEvent::Jumped(w))));
    run(&mut game, Controls::default(), 2.0);
    assert!((game.items[w].rot * Vec3::Y).y > 0.95, "and it is back on its wheels");
}

#[test]
fn the_depot_wagon_waits_by_the_start_and_a_save_keeps_it_hitched() {
    let mut game = Game::in_world(shared_island(), island::START, island::START_HEADING);
    let w = island::tagged(&game.items, "depot-wagon").expect("the depot has a wagon");
    let to = game.rover.rot.inverse() * (game.items[w].pos - game.rover.pos);
    assert!(to.x < -1.0 && to.x > -3.0 && to.z.abs() < 2.0, "where the driver sees it: {to:.1}");
    run(&mut game, Controls::default(), 3.0);
    let (at, home) = (game.items[w].pos, game.items[w].home.0);
    assert!(at.distance(home) < 0.03, "it stands still: {at:.2} {home:.2}");
    let nose = game.items[w].rot * Vec3::NEG_Z;
    let ahead = wagon::ring(&game.items[w]) + nose * 1.2;
    game.place_rover(ahead.xz(), nose.x.atan2(-nose.z));
    hitch(&mut game, w);
    run(&mut game, drive(0.5), 2.0);
    let saved = game.save();
    let mut again = Game::in_world(shared_island(), island::START, island::START_HEADING);
    again.load(&saved).unwrap();
    assert_eq!(again.towing(), Some(w), "hitched even before driving");
    run(&mut again, drive(0.5), 2.0);
    assert_eq!(again.towing(), Some(w));
    assert!(wagon::ring(&again.items[w]).distance(wagon::hook(&again.rover)) < 0.05);
}

#[test]
fn nobody_is_left_standing_in_it() {
    let mut game = Game::in_world(shared_island(), island::START, island::START_HEADING);
    run(&mut game, Controls::default(), 2.0);
    let w = island::tagged(&game.items, "depot-wagon").unwrap();
    let who = (0..game.people.len())
        .find(|&i| matches!(game.people[i].doing, tango_core::people::Doing::At(_)) && game.people[i].seat < 0.1 && game.people[i].pos.distance(game.rover.pos) < 60.0)
        .expect("somebody on their feet in the village");
    let at = game.people[who].at();
    let stood = wagon::standing(&game.world, at + tango_core::glam::Vec2::new(0.1, 0.05), 0.4);
    (game.items[w].pos, game.items[w].rot) = (stood.pos, stood.rot);
    game.items[w].wake();
    run(&mut game, Controls::default(), 4.0);
    let feet = game.items[w].rot.inverse() * (game.people[who].pos - game.items[w].pos);
    let half = game.items[w].half;
    assert!(feet.x.abs() > half.x || feet.z.abs() > half.z, "{} is standing in the wagon: {feet:.2}", game.people[who].name);
    assert!(game.people[who].at().distance(at) < 2.5, "a step, not a flight");
}

#[test]
fn a_delivery_is_taken_out_of_the_wagon() {
    use tango_core::game::events::PeopleEvent::Handed;
    let mut game = Game::in_world(shared_island(), island::START, island::START_HEADING);
    game.clock = 10.0 * 3600.0;
    run(&mut game, Controls::default(), 1.0);
    let tove = game.people.iter().position(|p| p.name == "Tove").unwrap();
    let paint = island::tagged(&game.items, "hull-paint").unwrap();
    let errand = game.errands.iter().position(|e| e.item == paint).unwrap();
    let w = island::tagged(&game.items, "depot-wagon").unwrap();
    // Pulled up past her, the wagon alongside.
    let at = game.people[tove].at() + Vec2::new(-4.0, 0.4);
    game.place_rover(at, 0.0);
    let hook = wagon::hook(&game.rover);
    game.items[w] = wagon::standing(&game.world, hook.xz() + Vec2::new(0.0, wagon::BAR + game.items[w].half.z), 0.0).tagged("depot-wagon");
    hitch(&mut game, w);
    let bed = game.items[w].pos + game.items[w].rot * Vec3::new(0.0, game.items[w].half.y + 0.07, 0.15);
    game.items[paint] = Item::at(ItemKind::Parcel, bed, game.items[w].rot).tagged("hull-paint");
    let seen = run(&mut game, Controls::default(), 30.0);
    assert!(seen.iter().any(|e| matches!(e, Event::People(Handed(..)))), "{:?} {:?}", game.people[tove].doing, game.errands[errand].stage);
    assert_ne!(game.errands[errand].stage, tango_core::people::Stage::Waiting);
    assert_eq!(game.towing(), Some(w), "and the wagon is left on the hook");
}
