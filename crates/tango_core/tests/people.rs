// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The residents, lived alongside as a rover would: their days, what
//! happens when a parcel reaches the person waiting for it, and what
//! happens when the rover gets in their way or ends up on its side.

use std::sync::{Arc, OnceLock};
use tango_core::cargo::{self, Item, ItemKind};
use tango_core::game::{Event, Game};
use tango_core::glam::{Quat, Vec2, Vec3, Vec3Swizzles};
use tango_core::island;
use tango_core::people::{self, Act, Doing, Stage};
use tango_core::rover::Controls;
use tango_core::world::World;

fn island() -> Arc<World> {
    static WORLD: OnceLock<Arc<World>> = OnceLock::new();
    WORLD.get_or_init(|| Arc::new(World::new(42))).clone()
}

fn game_at(at: Vec2, heading: f32) -> Game {
    Game::in_world(island(), at, heading)
}

fn run(game: &mut Game, input: Controls, seconds: f32) -> Vec<Event> {
    let mut seen = Vec::new();
    for _ in 0..(seconds * 60.0) as usize {
        game.tick(&input, 1.0 / 60.0);
        seen.append(&mut game.events);
    }
    seen
}

fn who(game: &Game, name: &str) -> usize {
    game.people.iter().position(|p| p.name == name).unwrap()
}

/// Park the rover beside somebody with their parcel on its rack.
fn pull_up_with_parcel(name: &str, offset: Vec2) -> (Game, usize, usize) {
    let mut game = game_at(island::START, 0.0);
    let i = who(&game, name);
    let errand = game.errands.iter().position(|e| e.who == i).unwrap();
    let at = game.people[i].at() + offset;
    game.place_rover(at, 0.0);
    let item = game.errands[errand].item;
    let pos = cargo::rack_centre(&game.rover) + Vec3::Y * 0.08;
    game.items[item] = Item::at(ItemKind::Parcel, pos, game.rover.rot);
    (game, i, errand)
}

#[test]
fn everybody_keeps_their_own_day_without_the_rover() {
    // Only the people are stepped: a whole day in a blink, the rover parked
    // far away. They must reach each place their day names, on dry ground
    // and outside every wall.
    let mut game = game_at(Vec2::new(2300.0, 2500.0), 0.0);
    game.clock = 5.0 * 3600.0;
    people::settle(&mut game.people, &game.errands, &game.world, game.clock);
    assert!(game.people.iter().all(|p| p.doing == Doing::Indoors), "everyone is at home at five in the morning");
    let mut seen: Vec<Vec<Act>> = vec![Vec::new(); game.people.len()];
    let mut events = Vec::new();
    let dt = 1.0 / 20.0;
    while game.clock < 29.0 * 3600.0 {
        game.clock += dt as f64 * 30.0;
        let around = people::Around { world: &game.world, rover: &mut game.rover, arm: &mut game.arm, items: &mut game.items, clock: game.clock, over: 0.0 };
        people::step(&mut game.people, &mut game.errands, around, dt, &mut events);
        for (i, p) in game.people.iter().enumerate() {
            if let Doing::At(act) = p.doing
                && !seen[i].contains(&act)
            {
                seen[i].push(act);
            }
            if !p.outdoors() {
                continue;
            }
            assert!(game.world.ground(p.pos.x, p.pos.z).water.is_none(), "{} walked into the water at {}", p.name, p.at());
            for ob in game.world.obstacles_near(p.pos.x, p.pos.z) {
                let q = ob.to_local(Vec3::new(p.pos.x, ob.centre.y, p.pos.z)).abs();
                assert!(q.x > ob.half.x + 0.05 || q.z > ob.half.z + 0.05, "{} is inside a {:?} at {}", p.name, ob.look, p.at());
            }
        }
    }
    let did = |name: &str, act: Act| seen[who(&game, name)].contains(&act);
    assert!(did("Maro", Act::Sort) && did("Maro", Act::Stand), "Maro works the yard: {seen:?}");
    assert!(did("Tove", Act::Sand) && !did("Tove", Act::Paint), "Tove can only sand until her paint comes: {seen:?}");
    assert!(did("Ibuki", Act::Fish), "Ibuki fishes: {seen:?}");
    assert!(did("Renn", Act::Tinker), "Renn tinkers: {seen:?}");
    let out: Vec<_> = game.people.iter().filter(|p| p.outdoors()).map(|p| (p.name, p.doing, p.at(), p.door)).collect();
    assert!(out.is_empty(), "everyone should be home again by five the next morning: {out:?}");
    assert!(events.is_empty(), "nothing involved the rover: {events:?}");
}

#[test]
fn the_parcel_is_lifted_off_the_rack_and_the_work_gets_done() {
    let (mut game, tove, errand) = pull_up_with_parcel("Tove", Vec2::new(-1.6, 0.4));
    let item = game.errands[errand].item;
    assert_eq!(game.addressed(item).map(|e| e.who), Some(tove));
    let seen = run(&mut game, Controls::default(), 14.0);
    assert!(seen.contains(&Event::Handed(tove, item)), "she never took it: {:?}, {seen:?}", game.people[tove].doing);
    assert_eq!(game.errands[errand].stage, Stage::Working, "{:?}", game.people[tove].doing);
    assert!(game.items[item].pos.distance(game.errands[errand].bench) < 0.01, "the parcel ends up on her box");
    assert!(!game.aboard(item) && game.addressed(item).is_none());
    assert!(game.rover.up().y > 0.95, "and the rover is left standing");
    // She paints; the job takes real time and then it is finished.
    let before = game.errands[errand].progress;
    let seen = run(&mut game, Controls::default(), 30.0);
    assert!(game.errands[errand].progress > before + 0.05, "no painting got done: {:?}", game.people[tove].doing);
    assert!(!seen.contains(&Event::Finished(errand)));
    run(&mut game, Controls::default(), 170.0);
    assert_eq!(game.errands[errand].stage, Stage::Done);
    // A save taken now comes back with the job still done.
    let text = game.save();
    let mut later = game_at(island::START, 0.0);
    later.load(&text).unwrap();
    assert_eq!(later.errands[errand].stage, Stage::Done);
    assert!(later.items[item].pos.distance(later.errands[errand].bench) < 0.01);
    assert!(later.people[tove].met);
}

#[test]
fn nobody_snatches_a_parcel_off_a_rover_that_drives_past() {
    let (mut game, tove, errand) = pull_up_with_parcel("Tove", Vec2::new(-2.5, 6.0));
    let item = game.errands[errand].item;
    let seen = run(&mut game, Controls { throttle: 0.5, ..Default::default() }, 6.0);
    assert!(!seen.iter().any(|e| matches!(e, Event::Handed(..))), "{seen:?}");
    assert_eq!(game.errands[errand].stage, Stage::Waiting);
    assert!(seen.contains(&Event::Met(tove)), "but she did see it go by");
    assert!(!game.items[item].carried);
}

#[test]
fn a_parcel_held_out_in_the_claw_is_taken_from_it() {
    let (mut game, tove, errand) = pull_up_with_parcel("Tove", Vec2::new(-1.6, 0.4));
    let item = game.errands[errand].item;
    let grip = game.arm.grip(&game.rover);
    game.items[item] = Item::at(ItemKind::Parcel, grip, game.rover.rot * Quat::from_rotation_y(std::f32::consts::FRAC_PI_2));
    assert_eq!(game.claw_close(), Some(item));
    let seen = run(&mut game, Controls::default(), 14.0);
    assert!(seen.contains(&Event::Handed(tove, item)), "{:?}", game.people[tove].doing);
    assert!(game.arm.held.is_none(), "the claw let her have it");
    assert_eq!(game.errands[errand].stage, Stage::Working);
}

#[test]
fn an_islander_stops_a_rover_and_is_none_the_worse() {
    let mut game = game_at(island::START, 0.0);
    let maro = who(&game, "Maro");
    let stood = game.people[maro].at();
    // Straight at him from six metres, flat out.
    let from = stood + Vec2::new(-6.0, 0.0);
    game.place_rover(from, std::f32::consts::FRAC_PI_2);
    game.rover.vel = Vec3::new(5.0, 0.0, 0.0);
    let mut closest = f32::MAX;
    let mut seen = Vec::new();
    for _ in 0..60 * 4 {
        game.tick(&Controls { throttle: 1.0, ..Default::default() }, 1.0 / 60.0);
        seen.append(&mut game.events);
        closest = closest.min(game.rover.pos.xz().distance(game.people[maro].at()));
    }
    assert!(closest > 0.2, "the rover went through him ({closest:.2} m)");
    let p = &game.people[maro];
    assert!(p.outdoors() && p.at().distance(stood) < 4.0, "he was carried off to {}", p.at());
    assert!(p.pos.is_finite() && game.rover.pos.is_finite());
    assert!(seen.contains(&Event::Bumped(maro)) || closest > 0.6, "he neither got out of the way nor noticed: {seen:?}");
}

#[test]
fn a_neighbour_tips_a_fallen_rover_back_onto_its_wheels() {
    let mut game = game_at(island::START, 0.0);
    let maro = who(&game, "Maro");
    let at = game.people[maro].at() + Vec2::new(-5.0, 1.0);
    game.place_rover(at, 0.0);
    // On its side.
    game.rover.rot = Quat::from_rotation_z(1.5) * game.rover.rot;
    game.rover.pos.y += 0.1;
    run(&mut game, Controls::default(), 1.0);
    assert!(game.rover.tipped());
    let seen = run(&mut game, Controls::default(), 18.0);
    assert!(seen.contains(&Event::Righted(maro)), "{:?} {seen:?}", game.people[maro].doing);
    assert!(!game.rover.tipped() && game.rover.grounded_wheels() >= 3);
    // And then he goes back to what he was doing.
    run(&mut game, Controls::default(), 12.0);
    assert!(matches!(game.people[maro].doing, Doing::At(_) | Doing::Walking), "{:?}", game.people[maro].doing);
}

#[test]
fn lost_things_lie_where_a_rover_can_reach_them() {
    let game = game_at(island::START, 0.0);
    for (e, place) in [(island::FLOAT_ERRAND, "Cinder Strand"), (island::LAMP_ERRAND, "Lantern Point"), (island::PADDLE_ERRAND, "Mirror Tarn")] {
        let errand = &game.errands[e];
        let it = &game.items[errand.item];
        let g = game.world.ground(it.pos.x, it.pos.z);
        println!("{} {:?} at {} h {:.2} {:?} slope {:.2} water {:?}", errand.what, it.kind, it.pos, g.height, g.surface, game.world.slope_at(it.pos.x, it.pos.z), g.water);
        assert!(errand.find && !errand.known && errand.place == place);
        assert!(g.water.is_none() && g.height > game.world.water_level(it.pos.x, it.pos.z) + 0.4, "{} is in the water", errand.what);
        assert!(game.world.slope_at(it.pos.x, it.pos.z) < 0.25, "{} is on a slope too steep to park beside", errand.what);
        let spot = game.world.places[game.world.place_named(place).unwrap()].pos;
        assert!(spot.distance(it.pos.xz()) < 30.0, "{} is {} m from {place}", errand.what, spot.distance(it.pos.xz()));
        assert!(game.world.obstacles_near(it.pos.x, it.pos.z).all(|o| o.to_local(it.pos).abs().cmpgt(o.half + 0.3).any()), "{} is inside something", errand.what);
        // Where it ends up is dry, level and clear of walls too.
        let b = errand.bench;
        assert!(game.world.ground(b.x, b.z).water.is_none() && b.y - game.world.height(b.x, b.z) < 1.2);
    }
}

#[test]
fn a_lost_thing_brought_home_is_taken_in_by_whoever_lost_it() {
    // Ibuki knows his float on sight, with no parcel label to tell him.
    let mut game = game_at(island::START, 0.0);
    let i = who(&game, "Ibuki");
    let e = island::FLOAT_ERRAND;
    let item = game.errands[e].item;
    game.place_rover(game.people[i].at() + Vec2::new(0.0, -2.2), 0.0);
    game.items[item] = Item::at(ItemKind::Float, cargo::rack_centre(&game.rover) + Vec3::Y * 0.1, game.rover.rot);
    let seen = run(&mut game, Controls::default(), 30.0);
    assert!(seen.contains(&Event::Handed(i, item)), "he lifted it off the rack: {seen:?}");
    assert!(seen.contains(&Event::Finished(e)));
    assert_eq!(game.errands[e].stage, Stage::Done);
    assert!(game.items[item].pos.distance(game.errands[e].bench) < 0.01 && game.items[item].carried);
    // And a save remembers it is home.
    let text = game.save();
    let mut again = game_at(island::START, 0.0);
    again.load(&text).unwrap();
    assert_eq!(again.errands[e].stage, Stage::Done);
    assert!(again.errands[e].known && again.items[item].pos.distance(again.errands[e].bench) < 0.01);
    // Tove still has her paint to wait for: one person, two things.
    let t = who(&game, "Tove");
    assert_eq!(game.errands.iter().filter(|x| x.who == t && x.stage == Stage::Waiting).count(), 2);
}

#[test]
fn picking_a_lost_thing_up_writes_it_in_the_logbook_once() {
    let mut game = game_at(island::START, 0.0);
    let e = island::LAMP_ERRAND;
    let item = game.errands[e].item;
    let grip = game.arm.grip(&game.rover);
    game.items[item] = Item::at(ItemKind::Lamp, grip, game.rover.rot);
    assert_eq!(game.claw_close(), Some(item));
    assert!(game.events.contains(&Event::PickedUp(e)) && game.errands[e].known);
    game.claw_open();
    game.events.clear();
    game.items[item] = Item::at(ItemKind::Lamp, game.arm.grip(&game.rover), game.rover.rot);
    assert_eq!(game.claw_close(), Some(item));
    assert!(!game.events.contains(&Event::PickedUp(e)));
}

#[test]
fn the_float_rides_up_from_the_black_sand_to_the_saddle() {
    // The new end of the Saddle Road as a player would use it: off the
    // beach and up the face of the bluff, with the float loose on the rack.
    // (Carried on down to the village at this pace it comes off at the
    // last corner, which is the driver's lookout, not the road's.)
    use tango_core::game::Driver;
    let mut game = game_at(island::START, 0.0);
    let strand = game.world.place_named("Cinder Strand").unwrap();
    let saddle = game.world.place_named("Windy Saddle").unwrap();
    // On the last of the gravel, nose to the hill: the sea is a dozen metres behind.
    game.place_rover(Vec2::new(2643.0, 601.6), 1.77);
    let item = game.errands[island::FLOAT_ERRAND].item;
    game.items[item] = Item::at(ItemKind::Float, cargo::rack_centre(&game.rover) + Vec3::Y * 0.11, game.rover.rot);
    let mut driver = Driver::to(&game.world, &game.rover, game.world.places[saddle].pos, 4.0);
    let mut seconds = 0.0;
    while !driver.arrived() && seconds < 700.0 {
        let input = driver.controls(&game.rover);
        game.tick(&input, 1.0 / 60.0);
        seconds += 1.0 / 60.0;
        assert!(!game.rover.flooded && !game.rover.tipped(), "came to grief at {} after {seconds:.0} s", game.rover.pos);
    }
    assert!(driver.arrived(), "stopped at {} after {seconds:.0} s", game.rover.pos);
    assert!(game.found[strand].is_some() && game.found[saddle].is_some());
    assert!(game.aboard(item), "the float fell off on the way: it is at {}", game.items[item].pos);
}
