// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The sled and the rope, worked through the controls a player has.

use std::sync::{Arc, OnceLock};
use tango_core::cargo::{Item, ItemKind};
use tango_core::game::events::TowEvent;
use tango_core::game::{Event, Game};
use tango_core::glam::{Vec2, Vec3, Vec3Swizzles};
use tango_core::island;
use tango_core::rover::Controls;
use tango_core::tow;
use tango_core::world::{Surface, World};

fn island() -> Arc<World> {
    static WORLD: OnceLock<Arc<World>> = OnceLock::new();
    WORLD.get_or_init(|| Arc::new(World::new(42))).clone()
}

fn bench(surface: Surface, grade_z: f32) -> Game {
    Game::in_world(Arc::new(World::bench(surface, 0.0, grade_z)), Vec2::new(1000.0, 1000.0), 0.0)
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

/// A sled lying `gap` metres behind the rover's hook, nose towards it.
fn sled_behind(game: &mut Game, gap: f32) -> usize {
    let r = &game.rover;
    let half = ItemKind::Sled.build().0;
    let at = tow::hook(r) + r.rot * Vec3::new(0.0, 0.0, gap + 0.02 + half.z);
    game.items.push(Item::on_ground(ItemKind::Sled, &game.world, at.x, at.z, r.heading()).tagged("test-sled"));
    game.items.len() - 1
}

/// Back up until the hook takes the ring.
fn hitch(game: &mut Game, sled: usize) {
    let seen = run(game, drive(-0.35), 4.0);
    assert!(seen.contains(&Event::Tow(TowEvent::Hitched(sled))), "backing up to the ring hitches it");
    run(game, Controls { handbrake: true, ..Default::default() }, 1.0);
}

fn set_on(game: &mut Game, sled: usize, kind: ItemKind, right: f32, along: f32) -> usize {
    let s = &game.items[sled];
    let pos = s.pos + s.rot * Vec3::new(right, s.half.y + kind.build().0.y + 0.01, along);
    game.items.push(Item::at(kind, pos, s.rot));
    game.items.len() - 1
}

#[test]
fn backing_up_to_the_ring_hitches_the_sled_and_it_follows() {
    let mut game = bench(Surface::Asphalt, 0.0);
    let sled = sled_behind(&mut game, 0.6);
    run(&mut game, Controls::default(), 1.0);
    assert_eq!(game.towing(), None, "lying behind the rover is not being hitched to it");
    hitch(&mut game, sled);
    let (rover0, sled0) = (game.rover.pos, game.items[sled].pos);
    run(&mut game, drive(0.6), 5.0);
    let (went, came) = (game.rover.pos.distance(rover0), game.items[sled].pos.distance(sled0));
    assert!(went > 6.0, "the rover drives off with it: {went:.1} m");
    assert!(came > went - 0.7, "the sled comes too: {came:.1} of {went:.1} m");
    let rope = tow::ring(&game.items[sled]).distance(tow::hook(&game.rover));
    assert!(rope < tow::ROPE + 0.08, "the rope holds at its length: {rope:.2} m");
    assert!((game.items[sled].rot * Vec3::Y).y > 0.95, "and the sled rides flat");
}

#[test]
fn a_load_rides_between_the_boards_and_the_weight_is_felt() {
    let top_speed = |loaded: bool| {
        let mut game = bench(Surface::Grass, -0.16);
        let sled = sled_behind(&mut game, 0.5);
        let mut load = Vec::new();
        if loaded {
            load.push(set_on(&mut game, sled, ItemKind::Battery, -0.09, 0.0));
            load.push(set_on(&mut game, sled, ItemKind::Boards, 0.09, 0.0));
        }
        hitch(&mut game, sled);
        run(&mut game, drive(1.0), 6.0);
        for &i in &load {
            assert!(game.sled_load(sled).contains(&i), "{:?} is still on the sled at the top", game.items[i].kind);
        }
        (game.rover.speed(), game.towed_kg())
    };
    let (empty, light) = top_speed(false);
    let (full, heavy) = top_speed(true);
    assert!(heavy > light + 9.0, "the hook carries the load: {light:.1} kg empty, {heavy:.1} kg loaded");
    assert!(full < empty - 0.25, "a loaded sled is slower up the hill: {empty:.2} m/s empty, {full:.2} m/s loaded");
}

#[test]
fn the_rope_only_pulls_so_a_braking_rover_is_run_into_and_backing_up_shoves() {
    let mut game = bench(Surface::Asphalt, 0.0);
    let sled = sled_behind(&mut game, 0.5);
    hitch(&mut game, sled);
    run(&mut game, drive(1.0), 3.0);
    run(&mut game, Controls { handbrake: true, ..Default::default() }, 2.0);
    let slack = tow::ring(&game.items[sled]).distance(tow::hook(&game.rover));
    assert!(slack < tow::ROPE - 0.05, "the sled runs up behind a rover that stops: {slack:.2} m of rope out");
    assert_eq!(game.tow.tension, 0.0, "and a slack rope pulls on nothing");
    // Backing up pushes it along by the nose.
    let before = game.items[sled].pos;
    run(&mut game, drive(-0.5), 3.0);
    assert!(game.items[sled].pos.distance(before) > 0.5, "backing up shoves the sled");
    assert_eq!(game.towing(), Some(sled), "and it is still on the hook");
}

/// Its deck is lower than the rover's belly. Backed into at a run it used
/// to go in under the tail, wedge between the wheels and be carried off.
#[test]
fn a_sled_backed_into_at_a_run_does_not_go_in_under_the_tail() {
    let mut game = Game::in_world(island(), Vec2::ZERO, 0.0);
    let sled = game.items.iter().position(|it| tow::towable(it.kind)).unwrap();
    let nose = game.items[sled].rot * Vec3::NEG_Z;
    let at = tow::ring(&game.items[sled]) + nose * 1.2;
    game.place_rover(Vec2::new(at.x, at.z), nose.x.atan2(-nose.z));
    for _ in 0..240 {
        game.tick(&drive(-1.0), 1.0 / 60.0);
        if game.towing().is_some() {
            break;
        }
    }
    assert!(game.rover.speed() < -1.5 && game.cast_off(), "hitched on the run, and let go");
    run(&mut game, Controls::default(), 1.0);
    let ring = game.rover.rot.inverse() * (tow::ring(&game.items[sled]) - game.rover.pos);
    let tail = game.rover.spec.body_offset.z + game.rover.spec.body_half.z;
    assert!(ring.z > tail - 0.04, "the nose is {:.2} m in under the tail", tail - ring.z);
    let left = game.items[sled].pos;
    // Not so far as to run into the things standing about the yard.
    run(&mut game, drive(1.0), 0.75);
    assert!(game.items[sled].pos.distance(left) < 0.3, "the rover leaves without it");
    // Far enough off now to be going too fast for the hook when it gets
    // there. The tail shoves the sled along, and then the ring takes.
    let seen = run(&mut game, drive(-1.0), 4.0);
    assert!(seen.contains(&Event::Tow(TowEvent::Hitched(sled))), "backed into again, it hitches");
}

#[test]
fn cast_off_leaves_it_where_it_stands_until_backed_up_to_again() {
    let mut game = bench(Surface::Asphalt, 0.0);
    let sled = sled_behind(&mut game, 0.5);
    hitch(&mut game, sled);
    assert!(game.cast_off());
    assert!(!game.cast_off(), "there is nothing on the hook to let go twice");
    // Standing with the ring still at the hook does not take it straight back.
    run(&mut game, Controls::default(), 2.0);
    assert_eq!(game.towing(), None);
    let left = game.items[sled].pos;
    run(&mut game, drive(0.6), 3.0);
    run(&mut game, Controls { handbrake: true, ..Default::default() }, 1.5);
    assert!(game.items[sled].pos.distance(left) < 0.05, "the rover drives away without it");
    // Back up to it again and it hitches again.
    let seen = run(&mut game, drive(-0.4), 12.0);
    assert!(seen.contains(&Event::Tow(TowEvent::Hitched(sled))), "backing up to it again takes it again");
}

#[test]
fn a_rope_hauled_far_past_its_length_slips_the_hook() {
    let mut game = bench(Surface::Asphalt, 0.0);
    let sled = sled_behind(&mut game, 0.5);
    hitch(&mut game, sled);
    // The sled is held fast, as if wedged, and the rover is dragged on.
    let mut slipped = false;
    for _ in 0..600 {
        let held = game.items[sled].pos;
        game.rover.vel = game.rover.forward() * 3.0;
        game.tick(&drive(1.0), 1.0 / 60.0);
        game.items[sled].pos = held;
        game.items[sled].vel = Vec3::ZERO;
        slipped |= game.events.drain(..).any(|e| e == Event::Tow(TowEvent::Slipped(sled)));
    }
    assert!(slipped, "the ring comes off before anything breaks");
    assert_eq!(game.towing(), None);
}

#[test]
fn somebody_takes_their_own_parcel_off_the_sled() {
    use tango_core::game::events::PeopleEvent::Handed;
    let mut game = Game::in_world(island(), island::START, island::START_HEADING);
    let tove = game.people.iter().position(|p| p.name == "Tove").unwrap();
    let errand = game.errands.iter().position(|e| e.who == tove && !e.find).unwrap();
    let item = game.errands[errand].item;
    // Pulled up beside her with the sled on the hook and her parcel on the sled.
    game.place_rover(game.people[tove].at() + Vec2::new(-1.6, -0.6), 0.0);
    let sled = island::tagged(&game.items, "depot-sled").unwrap();
    let r = &game.rover;
    let behind = tow::hook(r) + r.rot * Vec3::new(0.0, 0.0, 0.5 + 0.02 + game.items[sled].half.z);
    game.items[sled] = Item::on_ground(ItemKind::Sled, &game.world, behind.x, behind.z, r.heading()).tagged("depot-sled");
    let deck = game.items[sled].pos + game.items[sled].rot * Vec3::new(0.0, 0.14, 0.0);
    let tag = game.items[item].tag;
    game.items[item] = Item::at(ItemKind::Parcel, deck, game.items[sled].rot).tagged(tag);
    run(&mut game, drive(-0.35), 2.0);
    assert_eq!(game.towing(), Some(sled), "backed up to it, the hook took the ring");
    assert!(game.sled_load(sled).contains(&item), "and her parcel is riding on it");
    let seen = run(&mut game, Controls::default(), 16.0);
    assert!(seen.contains(&Event::People(Handed(tove, item))), "she never took it off the sled: {:?}", game.people[tove].doing);
}

#[test]
fn the_depot_sled_lies_in_view_of_the_start_and_a_save_keeps_it_hitched() {
    let mut game = Game::in_world(island(), island::START, island::START_HEADING);
    let sled = island::tagged(&game.items, "depot-sled").expect("the depot has a sled");
    let to = game.rover.rot.inverse() * (game.items[sled].pos - game.rover.pos);
    assert!(to.x > 1.2 && to.x < 3.0 && to.z < 0.5 && to.z > -2.0, "it lies off the cooler's right bow where the driver sees it: {to:.1}");
    run(&mut game, Controls::default(), 2.0);
    assert_eq!(game.towing(), None);
    assert!(game.items[sled].pos.distance(game.items[sled].home.0) < 0.02, "and lies still");
    // Pull up ahead of its nose and back onto the ring.
    let nose = game.items[sled].rot * Vec3::NEG_Z;
    let ahead = tow::ring(&game.items[sled]) + nose * 1.6;
    game.place_rover(ahead.xz(), nose.x.atan2(-nose.z));
    let seen = run(&mut game, drive(-0.4), 8.0);
    assert!(seen.contains(&Event::Tow(TowEvent::Hitched(sled))), "backing up to it hitches it");
    run(&mut game, drive(0.5), 2.0);
    let saved = game.save();
    let mut again = Game::in_world(island(), island::START, island::START_HEADING);
    again.load(&saved).expect("the save loads");
    assert_eq!(again.towing(), Some(sled), "the ring is on the hook even before driving");
    run(&mut again, drive(0.5), 2.0);
    assert_eq!(again.towing(), Some(sled), "a loaded game still has it on the hook");
    let rope = tow::ring(&again.items[sled]).distance(tow::hook(&again.rover));
    assert!(rope < tow::ROPE + 0.08, "and it is still following: {rope:.2} m");
}

#[test]
fn runners_settle_behind_the_hook_after_an_s_bend() {
    for loaded in [false, true] {
        let mut game = bench(Surface::Asphalt, 0.0);
        let sled = sled_behind(&mut game, 0.6);
        let battery = loaded.then(|| set_on(&mut game, sled, ItemKind::Battery, 0.0, 0.0));
        hitch(&mut game, sled);
        run(&mut game, drive(0.5), 3.0);
        for steer in [0.65, -0.65, 0.0] {
            run(&mut game, Controls { steer, ..drive(0.5) }, 1.0);
        }
        // Allow a second to unwind, then watch for a swing back across the road.
        for _ in 0..120 {
            game.tick(&drive(0.5), 1.0 / 60.0);
            let delta = game.rover.rot.inverse() * (game.items[sled].pos - tow::hook(&game.rover));
            assert!(delta.z > 0.5 && delta.x.abs() < 0.3, "sled relative to hook {delta:?}, loaded {loaded}");
        }
        assert_eq!(game.towing(), Some(sled));
        if let Some(item) = battery {
            assert!(game.sled_load(sled).contains(&item));
        }
    }
}

#[test]
fn battery_meets_the_boards_in_a_fast_bend() {
    let mut game = bench(Surface::Asphalt, 0.0);
    let sled = sled_behind(&mut game, 0.6);
    let battery = set_on(&mut game, sled, ItemKind::Battery, 0.0, 0.0);
    hitch(&mut game, sled);
    run(&mut game, drive(1.0), 3.0);
    let mut travel = 0.0_f32;
    for steer in [0.65, -0.65, 0.0, 0.0, 0.0] {
        for _ in 0..60 {
            game.tick(&Controls { steer, ..drive(1.0) }, 1.0 / 60.0);
            let s = &game.items[sled];
            let offset = s.rot.inverse() * (game.items[battery].pos - s.pos);
            travel = travel.max(offset.x.abs());
            assert!(offset.x.abs() < s.half.x && offset.z.abs() < s.half.z, "battery escaped at {offset:?}");
        }
    }
    assert!(travel > 0.07, "the battery should still slide across the deck");
    assert_eq!(game.towing(), Some(sled));
    assert!(game.sled_load(sled).contains(&battery));
}

#[test]
fn braking_on_a_downhill_bend_keeps_the_load_behind_the_rover() {
    let mut game = bench(Surface::Asphalt, 0.12);
    let sled = sled_behind(&mut game, 0.6);
    let battery = set_on(&mut game, sled, ItemKind::Battery, 0.0, 0.0);
    hitch(&mut game, sled);
    run(&mut game, drive(0.5), 3.0);
    run(&mut game, Controls { steer: 1.0, ..drive(0.5) }, 0.8);
    for _ in 0..120 {
        game.tick(&Controls { handbrake: true, ..Default::default() }, 1.0 / 60.0);
        let delta = game.rover.rot.inverse() * (game.items[sled].pos - tow::hook(&game.rover));
        assert!(delta.x.abs() < 0.4 && delta.z > 0.2, "sled ran alongside the rover at {delta:.2}");
    }
    assert!(game.sled_load(sled).contains(&battery));
    assert_eq!(game.towing(), Some(sled));
}
