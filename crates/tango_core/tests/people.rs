// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The residents, lived alongside as a rover would: their days, and what
//! happens when the rover gets in their way or ends up on its side.

use crate::shared_island as island;
use tango_core::game::events::PeopleEvent::{Answered, Bumped, Righted};
use tango_core::cargo::{self, Item, ItemKind};
use tango_core::game::{Event, Game};
use tango_core::glam::{Quat, Vec2, Vec3, Vec3Swizzles};
use tango_core::island;
use tango_core::people::{self, Act, Doing};
use tango_core::rover::Controls;
use tango_core::world::Look;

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

#[test]
fn everybody_keeps_their_own_day_without_the_rover() {
    // Only the people are stepped: a whole day in a blink, the rover parked
    // far away. They must reach each place their day names, on dry ground
    // and outside every wall.
    // A world of its own: the ferry's deck is part of the ground, and the
    // other tests here sail it about at hours of their own.
    let mut game = Game::in_world(crate::shared_island(), Vec2::new(2300.0, 2500.0), 0.0);
    game.clock = 4.5 * 3600.0;
    // The ferry lies at the west slip all through this day: nothing here sails it.
    game.sail();
    people::settle(&mut game.people, &game.world, game.clock);
    assert!(game.people.iter().all(|p| p.doing == Doing::Indoors), "everyone is at home at half past four in the morning");
    let mut seen: Vec<Vec<Act>> = vec![Vec::new(); game.people.len()];
    let mut events = Vec::new();
    let dt = 1.0 / 20.0;
    while game.clock < 28.5 * 3600.0 {
        game.clock += dt as f64 * 30.0;
        let around = people::Around { world: &game.world, rover: &mut game.rover, arm: &mut game.arm, items: &mut game.items, clock: game.clock, over: 0.0, plight: None, gesture: None, chores: &[], owed: &[], tasks: &[], sore: &[], bogged: 0.0 };
        people::step(&mut game.people, around, dt, &mut events);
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
                // its steps can be stepped onto from beside them. So can the
                // whole of one too low to have rails.
                let open = || game.world.plots.all.iter().min_by(|a, b| a.centre.distance(p.at()).total_cmp(&b.centre.distance(p.at()))).is_some_and(|plot| !plot.railed());
                if ob.look == Look::Porch && (ob.centre.y + ob.half.y < p.pos.y + 0.2 || open()) {
                    continue;
                }
                let q = ob.to_local(Vec3::new(p.pos.x, ob.centre.y, p.pos.z)).abs();
                assert!(q.x > ob.half.x + 0.05 || q.z > ob.half.z + 0.05, "{} is inside a {:?} at {}", p.name, ob.look, p.at());
            }
        }
    }
    let did = |name: &str, act: Act| seen[who(&game, name)].contains(&act);
    assert!(did("Maro", Act::Sort) && did("Maro", Act::Stand), "Maro works the yard: {seen:?}");
    assert!(did("Tove", Act::Sort) && did("Tove", Act::Stand), "Tove sees to her gear and goes down to her boat: {seen:?}");
    assert!(did("Ibuki", Act::Fish), "Ibuki fishes: {seen:?}");
    assert!(did("Renn", Act::Listen), "Renn listens to the relay: {seen:?}");
    let out: Vec<_> = game.people.iter().filter(|p| p.outdoors()).map(|p| (p.name, p.doing, p.at(), p.door)).collect();
    assert!(out.is_empty(), "everyone should be home again by half past four the next morning: {out:?}");
    assert!(events.is_empty(), "nothing involved the rover: {events:?}");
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
fn a_load_rides_up_from_the_black_sand_to_the_saddle() {
    // The new end of the Saddle Road as a player would use it: off the
    // beach and up the face of the bluff, with a box loose on the rack.
    // (Carried on down to the village at this pace it comes off at the
    // last corner, which is the driver's lookout, not the road's.)
    use tango_core::game::Driver;
    let mut game = game_at(island::START, 0.0);
    let strand = game.world.place_named("Cinder Strand").unwrap();
    let saddle = game.world.place_named("Windy Saddle").unwrap();
    // On the last of the gravel, nose to the hill: the sea is a dozen metres behind.
    game.place_rover(Vec2::new(2643.0, 601.6), 1.77);
    let item = island::tagged(&game.items, "yard-box-a").unwrap();
    game.items[item] = Item::at(ItemKind::Parcel, cargo::rack_centre(&game.rover) + Vec3::Y * 0.11, game.rover.rot);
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
    assert!(game.aboard(item), "the box fell off on the way: it is at {}", game.items[item].pos);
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
fn hailed_with_the_jetty_battery_aboard_they_point_the_way_to_the_jetty() {
    // Everybody knows where the jetty's battery goes.
    let (mut game, maro) = face_up_to("Maro", Vec2::new(-3.0, -3.0), Some(ItemKind::Battery));
    let seen = crate::wiggle(&mut game, 2.2);
    assert!(answers(&seen).contains(&(maro, people::Answer::Point)), "{seen:?}");
    let cradle = island::JETTY_CRADLE;
    assert!(game.people[maro].forward().xz().dot((cradle - game.people[maro].at()).normalize()) > 0.95);
}

#[test]
fn a_rover_running_flat_can_ask_for_a_charge_and_be_wound_one() {
    use tango_core::game::events::PeopleEvent::Charged;
    use tango_core::ledger::Deed;
    let (mut game, ibuki) = face_up_to("Ibuki", Vec2::new(0.0, -4.0), None);

    // Nearly flat, he nods, comes round to the flank and winds his pack into it.
    let full = game.rover.spec.battery_wh;
    game.rover.battery_wh = 0.08 * full;
    let seen = crate::wiggle(&mut game, 1.5);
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
    let wound = 0.08 + people::CRANK_WH / full;
    assert!((wound - 0.03..wound + 0.02).contains(&got), "one winding went in: {got}");
    assert_eq!(game.ledger.count(|d| matches!(d, Deed::Charged(_))), 1);

    // His pack is wound down for the day: now he can only point. It is
    // remembered across a save, and wound again by the next day.
    game.rover.battery_wh = 0.05 * full;
    let mut later = game_at(island::START, 0.0);
    later.load(&game.save()).unwrap();
    assert_eq!(later.people[ibuki].cranked, Some(game.day()));
    run(&mut game, Controls::default(), 7.0);
    game.rover.battery_wh = 0.05 * full;
    let seen = crate::wiggle(&mut game, 2.2);
    let [(_, people::Answer::Post(post))] = answers(&seen)[..] else { panic!("{:?}", answers(&seen)) };
    assert!(game.world.places[post].charger && game.heard[post]);
    let p = &game.people[ibuki];
    assert!(p.arm_out() > 0.9 && p.forward().xz().dot((game.world.places[post].pos - p.at()).normalize()) > 0.95, "he is not pointing at the post");
    game.people[ibuki].cranked = Some(game.day().wrapping_sub(1));
    run(&mut game, Controls::default(), 7.0);
    let seen = crate::wiggle(&mut game, 1.5);
    assert_eq!(answers(&seen), vec![(ibuki, people::Answer::Charge)]);

    // Driving off as he comes over leaves him standing, with his pack still wound.
    let seen = run(&mut game, Controls { throttle: 1.0, ..Controls::default() }, 6.0);
    assert!(!seen.iter().any(|e| matches!(e, Event::People(Charged(_)))));
    assert!(game.people[ibuki].cranked != Some(game.day()));
}
