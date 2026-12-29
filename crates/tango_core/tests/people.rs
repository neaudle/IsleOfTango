// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The residents, lived alongside as a rover would: their days, what
//! happens when a parcel reaches the person waiting for it, and what
//! happens when the rover gets in their way or ends up on its side.

use tango_core::game::events::CargoEvent::PickedUp;
use tango_core::game::events::PeopleEvent::{Answered, Bumped, Finished, Handed, Met, Righted};
use std::sync::{Arc, OnceLock};
use tango_core::cargo::{self, Item, ItemKind};
use tango_core::game::{Event, Game};
use tango_core::glam::{Quat, Vec2, Vec3, Vec3Swizzles};
use tango_core::island;
use tango_core::people::{self, Act, Doing, Stage};
use tango_core::rover::Controls;
use tango_core::world::{Look, World};

fn island() -> Arc<World> {
    static WORLD: OnceLock<Arc<World>> = OnceLock::new();
    WORLD.get_or_init(|| Arc::new(World::new(42))).clone()
}

/// The island without the depot's own cooler on its round, so that nobody
/// here is called away to load it: that round has its own tests.
fn game_at(at: Vec2, heading: f32) -> Game {
    let mut game = Game::in_world(island(), at, heading);
    game.bot = None;
    // Nor has anybody anywhere to take the rover: that has its own tests too.
    game.sights.clear();
    game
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
    let errand = game.errands.iter().position(|e| e.who == i && !e.find).unwrap();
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
    // A world of its own: the ferry's deck is part of the ground, and the
    // other tests here sail it about at hours of their own.
    let mut game = Game::in_world(Arc::new(World::new(42)), Vec2::new(2300.0, 2500.0), 0.0);
    game.bot = None;
    game.clock = 4.5 * 3600.0;
    // The ferry lies at the west slip all through this day: nothing here sails it.
    game.sail();
    people::settle(&mut game.people, &game.errands, &game.world, game.clock);
    assert!(game.people.iter().all(|p| p.doing == Doing::Indoors), "everyone is at home at half past four in the morning");
    let mut seen: Vec<Vec<Act>> = vec![Vec::new(); game.people.len()];
    let mut events = Vec::new();
    let dt = 1.0 / 20.0;
    while game.clock < 28.5 * 3600.0 {
        game.clock += dt as f64 * 30.0;
        let around = people::Around { words: &[], world: &game.world, rover: &mut game.rover, arm: &mut game.arm, items: &mut game.items, clock: game.clock, over: 0.0, shown: None, gesture: None, bot: None, bot_over: 0.0, chores: &[], owed: &[], tasks: &[], sore: &[], bogged: 0.0, sights: &[], towing: None, found: &[] };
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
                // A porch is under them when they come out, and the lowest of
                // its steps can be stepped onto from beside them.
                if ob.look == Look::Porch && ob.centre.y + ob.half.y < p.pos.y + 0.2 {
                    continue;
                }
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
    assert!(out.is_empty(), "everyone should be home again by half past four the next morning: {out:?}");
    assert!(events.is_empty(), "nothing involved the rover: {events:?}");
}

#[test]
fn a_wiggle_gets_a_nod_without_interrupting_the_carry() {
    use tango_core::gesture::Gesture;
    let (mut game, who, errand) = pull_up_with_parcel("Tove", Vec2::new(-4.0, 0.4));
    for _ in 0..600 {
        if game.people[who].doing == Doing::Carrying { break; }
        game.tick(&Controls::default(), 1.0 / 60.0);
    }
    let item = game.errands[errand].item;
    assert_eq!(game.people[who].carrying, Some(item));
    let start = game.people[who].at();
    let mut replies = Vec::new();
    for frame in 0..72 {
        let input = Gesture::Wiggle.hands(frame as f32 / 60.0).unwrap_or_default();
        game.tick(&input, 1.0 / 60.0);
        replies.extend(game.events.drain(..).filter(|e| matches!(e, Event::People(Answered(i, _)) if *i == who)));
        assert_eq!(game.people[who].carrying, Some(item));
    }
    assert_eq!(replies, [Event::People(Answered(who, people::Answer::Nod))]);
    assert!(game.people[who].nod > 0.0 && game.people[who].at().distance(start) > 0.5);
    run(&mut game, Controls::default(), 14.0);
    assert_eq!(game.errands[errand].stage, Stage::Working);
}

#[test]
fn the_parcel_is_lifted_off_the_rack_and_the_work_gets_done() {
    let (mut game, tove, errand) = pull_up_with_parcel("Tove", Vec2::new(-1.6, 0.4));
    let item = game.errands[errand].item;
    assert_eq!(game.addressed(item).map(|e| e.who), Some(tove));
    let seen = run(&mut game, Controls::default(), 14.0);
    assert!(seen.contains(&Event::People(Handed(tove, item))), "she never took it: {:?}, {seen:?}", game.people[tove].doing);
    assert_eq!(game.errands[errand].stage, Stage::Working, "{:?}", game.people[tove].doing);
    assert!(game.items[item].pos.distance(game.errands[errand].bench) < 0.01, "the parcel ends up on her box");
    assert!(!game.aboard(item) && game.addressed(item).is_none());
    assert!(game.rover.up().y > 0.95, "and the rover is left standing");
    // She paints; the job takes real time and then it is finished.
    let before = game.errands[errand].progress;
    let seen = run(&mut game, Controls::default(), 30.0);
    assert!(game.errands[errand].progress > before + 0.05, "no painting got done: {:?}", game.people[tove].doing);
    assert!(!seen.contains(&Event::People(Finished(errand))));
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
    assert!(!seen.iter().any(|e| matches!(e, Event::People(Handed(..)))), "{seen:?}");
    assert_eq!(game.errands[errand].stage, Stage::Waiting);
    assert!(seen.contains(&Event::People(Met(tove))), "but she did see it go by");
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
    assert!(seen.contains(&Event::People(Handed(tove, item))), "{:?}", game.people[tove].doing);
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
    assert!(seen.contains(&Event::People(Bumped(maro))) || closest > 0.6, "he neither got out of the way nor noticed: {seen:?}");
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
    assert!(seen.contains(&Event::People(Righted(maro))), "{:?} {seen:?}", game.people[maro].doing);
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
    assert!(seen.contains(&Event::People(Handed(i, item))), "he lifted it off the rack: {seen:?}");
    assert!(seen.contains(&Event::People(Finished(e))));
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
    assert!(game.events.contains(&Event::Cargo(PickedUp(e))) && game.errands[e].known);
    game.claw_open();
    game.events.clear();
    game.items[item] = Item::at(ItemKind::Lamp, game.arm.grip(&game.rover), game.rover.rot);
    assert_eq!(game.claw_close(), Some(item));
    assert!(!game.events.contains(&Event::Cargo(PickedUp(e))));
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

/// Park the rover a few metres from somebody, nose towards them, with a
/// thing of this kind riding on the rack.
fn face_up_to(name: &str, offset: Vec2, aboard: Option<ItemKind>) -> (Game, usize) {
    let mut game = game_at(island::START, 0.0);
    let i = who(&game, name);
    let at = game.people[i].at() + offset;
    game.place_rover(at, people::heading_to(-offset));
    if let Some(kind) = aboard {
        let item = game.item_of(kind).unwrap();
        let pos = cargo::rack_centre(&game.rover) + Vec3::Y * 0.12;
        game.items[item] = Item::at(kind, pos, game.rover.rot);
    }
    run(&mut game, Controls::default(), 1.0);
    (game, i)
}

fn answers(seen: &[Event]) -> Vec<(usize, people::Answer)> {
    seen.iter().filter_map(|e| if let Event::People(Answered(who, how)) = e { Some((*who, *how)) } else { None }).collect()
}

#[test]
fn a_hello_on_the_screen_is_waved_back_by_whoever_can_see_the_glass() {
    use tango_core::face::Sign;
    let (mut game, tove) = face_up_to("Tove", Vec2::new(-4.0, 1.0), None);
    // Clicking past a sign on the way to another says nothing.
    game.face.turn(1);
    run(&mut game, Controls::default(), 0.2);
    game.face.turn(-1);
    let seen = run(&mut game, Controls::default(), 2.0);
    assert!(answers(&seen).is_empty(), "{seen:?}");
    game.face.turn(1);
    assert_eq!(game.face.sign, Sign::Hello);
    // Whoever else is by may wave too.
    let hers = |seen: &[Event]| answers(seen).into_iter().filter(|(who, _)| *who == tove).collect::<Vec<_>>();
    let seen = run(&mut game, Controls::default(), 1.5);
    assert_eq!(hers(&seen), vec![(tove, people::Answer::Wave)]);
    assert!(game.people[tove].wave > 0.0 && matches!(game.people[tove].doing, Doing::Answering(_)));
    // One wave for one hello, and then she goes back to the hull.
    let seen = run(&mut game, Controls::default(), 12.0);
    assert!(hers(&seen).is_empty(), "{seen:?}");
    assert_eq!(game.face.sign, Sign::Eyes, "the sign does not stay up for ever");
    assert!(matches!(game.people[tove].doing, Doing::At(_)), "{:?}", game.people[tove].doing);
    // With its back to her there is nothing for her to read.
    let behind = game.people[tove].at() + Vec2::new(-4.0, 1.0);
    game.place_rover(behind, people::heading_to(Vec2::new(-4.0, 1.0)));
    game.face.set(Sign::Hello);
    let seen = run(&mut game, Controls::default(), 3.0);
    assert!(hers(&seen).is_empty(), "{seen:?}");
}

#[test]
fn asking_whose_a_lost_thing_is_gets_a_pointed_arm_or_a_shrug() {
    use tango_core::face::Sign;
    // Ibuki's day never takes him near the depot yard: the lamp means nothing to him.
    let (mut game, ibuki) = face_up_to("Ibuki", Vec2::new(0.0, -4.0), Some(ItemKind::Lamp));
    let lamp = game.item_of(ItemKind::Lamp).unwrap();
    assert_eq!(game.in_question(), Some(lamp));
    game.face.set(Sign::Ask);
    let seen = run(&mut game, Controls::default(), 1.5);
    assert_eq!(answers(&seen), vec![(ibuki, people::Answer::Shrug)]);
    let errand = game.errands.iter().position(|e| e.item == lamp).unwrap();
    assert!(game.errands[errand].told.is_none());

    // Tove works a stone's throw from the yard. She points up at it.
    let (mut game, tove) = face_up_to("Tove", Vec2::new(-4.0, 1.0), Some(ItemKind::Lamp));
    let maro = who(&game, "Maro");
    game.face.set(Sign::Ask);
    let seen = run(&mut game, Controls::default(), 2.2);
    assert_eq!(answers(&seen), vec![(tove, people::Answer::Point)]);
    let p = &game.people[tove];
    let to_maro = (game.people[maro].at() - p.at()).normalize();
    assert!(p.arm_out() > 0.9, "her arm is not out: {:?}", p.doing);
    assert!(p.forward().xz().dot(to_maro) > 0.95, "she is not turned towards the yard");
    assert_eq!(game.errands[errand].told.map(|t| t.0), Some(tove));
    assert_eq!(game.errands[errand].stage, Stage::Waiting, "pointing is all she does about it");
    // It is in the logbook's memory after a save.
    let text = game.save();
    let mut later = game_at(island::START, 0.0);
    later.load(&text).unwrap();
    assert_eq!(later.errands[errand].told.map(|t| t.0), Some(tove));
    run(&mut game, Controls::default(), 6.0);
    assert!(matches!(game.people[tove].doing, Doing::At(_)), "{:?}", game.people[tove].doing);

    // Everybody knows where the jetty's battery goes.
    let (mut game, maro) = face_up_to("Maro", Vec2::new(-3.0, -3.0), Some(ItemKind::Battery));
    game.face.set(Sign::Ask);
    let seen = run(&mut game, Controls::default(), 2.2);
    assert!(answers(&seen).contains(&(maro, people::Answer::Point)), "{seen:?}");
    let cradle = island::JETTY_CRADLE;
    assert!(game.people[maro].forward().xz().dot((cradle - game.people[maro].at()).normalize()) > 0.95);
}

#[test]
fn a_rover_running_flat_can_ask_for_a_charge_and_be_wound_one() {
    use tango_core::face::Sign;
    use tango_core::game::events::PeopleEvent::Charged;
    use tango_core::ledger::Deed;
    // With plenty in the battery the sign only gets the way to a post.
    let (mut game, ibuki) = face_up_to("Ibuki", Vec2::new(0.0, -4.0), None);
    game.face.set(Sign::Low);
    let seen = run(&mut game, Controls::default(), 2.2);
    let [(_, people::Answer::Post(post))] = answers(&seen)[..] else { panic!("{:?}", answers(&seen)) };
    assert!(game.world.places[post].charger && game.heard[post]);
    let p = &game.people[ibuki];
    assert!(p.arm_out() > 0.9 && p.forward().xz().dot((game.world.places[post].pos - p.at()).normalize()) > 0.95, "he is not pointing at the post");
    run(&mut game, Controls::default(), 7.0);

    // Nearly flat, he nods, comes round to the flank and winds his pack into it.
    let full = game.rover.spec.battery_wh;
    game.rover.battery_wh = 0.08 * full;
    game.face.set(Sign::Low);
    let seen = run(&mut game, Controls::default(), 1.5);
    assert_eq!(answers(&seen), vec![(ibuki, people::Answer::Charge)]);
    assert_eq!(game.people[ibuki].doing, Doing::ToCharge);
    let mut seen = Vec::new();
    let mut crouched = 0.0f32;
    for _ in 0..30 {
        seen.extend(run(&mut game, Controls::default(), 1.0));
        if matches!(game.people[ibuki].doing, Doing::Charging(_)) {
            crouched = crouched.max(game.people[ibuki].crouch);
            let hands = game.people[ibuki].reach.expect("his hands are on it");
            assert!(hands.distance(game.rover.pos) < 0.6, "the pack is not against the rover");
        }
        if seen.contains(&Event::People(Charged(ibuki))) {
            break;
        }
    }
    assert!(seen.contains(&Event::People(Charged(ibuki))), "he never got to it: {:?}", game.people[ibuki].doing);
    assert!(crouched > 0.3, "he has to get down to it: {crouched}");
    let got = game.rover.charge();
    assert!((0.25..0.3).contains(&got), "a fifth of a battery went in: {got}");
    assert_eq!(game.ledger.count(|d| matches!(d, Deed::Charged(_))), 1);

    // His pack is wound down for the day: now he can only point. It is
    // remembered across a save, and wound again by the next day.
    game.rover.battery_wh = 0.05 * full;
    let mut later = game_at(island::START, 0.0);
    later.load(&game.save()).unwrap();
    assert_eq!(later.people[ibuki].cranked, Some(game.day()));
    run(&mut game, Controls::default(), 7.0);
    // He is at its flank now: turn the screen to him.
    let at = game.rover.pos.xz();
    game.place_rover(at, people::heading_to(game.people[ibuki].at() - at));
    game.rover.battery_wh = 0.05 * full;
    game.face.set(Sign::Low);
    let seen = run(&mut game, Controls::default(), 2.2);
    assert!(matches!(answers(&seen)[..], [(_, people::Answer::Post(_))]), "{:?}", answers(&seen));
    game.people[ibuki].cranked = Some(game.day().wrapping_sub(1));
    run(&mut game, Controls::default(), 7.0);
    game.face.set(Sign::Low);
    let seen = run(&mut game, Controls::default(), 1.5);
    assert_eq!(answers(&seen), vec![(ibuki, people::Answer::Charge)]);

    // Driving off as he comes over leaves him standing, with his pack still wound.
    let seen = run(&mut game, Controls { throttle: 1.0, ..Controls::default() }, 6.0);
    assert!(!seen.iter().any(|e| matches!(e, Event::People(Charged(_)))));
    assert!(game.people[ibuki].cranked != Some(game.day()));
}

#[test]
fn asking_for_an_outing_gives_a_bearing_and_a_map_lead_until_visited() {
    use tango_core::face::Sign;
    let (mut game, maro) = face_up_to("Maro", Vec2::new(-3.0, -3.0), None);
    game.face.set(Sign::Ask);
    let seen = run(&mut game, Controls::default(), 2.2);
    let point = game.world.place_named("Lantern Point").unwrap();
    let his: Vec<_> = answers(&seen).into_iter().filter(|a| a.0 == maro).collect();
    assert_eq!(his, vec![(maro, people::Answer::Directions(point))]);
    let p = &game.people[maro];
    let bearing = (game.world.places[point].pos - p.at()).normalize();
    assert!(p.arm_out() > 0.9 && p.forward().xz().dot(bearing) > 0.95);
    let mut later = game_at(island::START, 0.0);
    later.load(&game.save()).unwrap();
    assert!(later.heard[point] && later.found[point].is_none());

    let hut = game.world.place_named(island::HUT).unwrap();
    for j in [hut, point] {
        run(&mut game, Controls::default(), 7.0);
        game.face.set(Sign::Ask);
        let seen = run(&mut game, Controls::default(), 2.2);
        // A child in the yard may have her own idea of where to go: this is about his.
        let his: Vec<_> = answers(&seen).into_iter().filter(|a| a.0 == maro).collect();
        assert_eq!(his, vec![(maro, people::Answer::Directions(j))]);
        // Leave just the point unvisited.
        game.found[hut] = Some(game.clock);
        game.found[game.world.place_named(island::WEST_SLIP).unwrap()] = Some(game.clock);
    }
    game.found[point] = Some(game.clock);
    run(&mut game, Controls::default(), 7.0);
    game.face.set(Sign::Ask);
    let seen = run(&mut game, Controls::default(), 1.5);
    let his: Vec<_> = answers(&seen).into_iter().filter(|a| a.0 == maro).collect();
    assert_eq!(his, vec![(maro, people::Answer::Shrug)]);
}

#[test]
fn the_eyes_show_how_the_machine_is_getting_on() {
    use tango_core::face::{self, Mood};
    let mut game = game_at(Vec2::new(2300.0, 2500.0), 0.0);
    run(&mut game, Controls::default(), 1.0);
    assert!(matches!(game.mood(), Mood::Calm | Mood::Blink));
    game.rover.flooded = true;
    assert_eq!(game.mood(), Mood::Out);
    assert_eq!(game.face_glyph(), face::eyes(Mood::Out, 0));
    game.rover.flooded = false;
    game.face.glad = 1.0;
    assert_eq!(game.mood(), Mood::Glad);
    // Every sign is a different picture, and each fits the glass.
    let pictures: Vec<_> = face::DIAL.iter().map(|s| face::sign_glyph(*s)).collect();
    for (i, a) in pictures.iter().enumerate() {
        assert!(a.iter().all(|row| *row < 1 << face::GRID) && a.iter().any(|row| *row != 0));
        assert!(pictures[i + 1..].iter().all(|b| a != b));
    }
}
