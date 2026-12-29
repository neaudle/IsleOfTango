// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A child, an empty sled and a rover to pull it: on, off, and over the side.

use std::sync::Arc;
use tango_core::cargo::{Item, ItemKind};
use tango_core::game::events::PeopleEvent::{Bumped, Floored, Lifted, Sledged, Spilled, Urged};
use tango_core::game::{Driver, Event, Game};
use tango_core::glam::{Vec2, Vec3, Vec3Swizzles};
use tango_core::island;
use tango_core::people::{Act, Doing, Plan, Spot, sledge};
use tango_core::rover::{Controls, DriveMode};
use tango_core::tow;
use tango_core::world::{Surface, World};

const START: Vec2 = Vec2::new(1000.0, 1000.0);

pub fn drive(throttle: f32, steer: f32) -> Controls {
    Controls { throttle, steer, ..Default::default() }
}

pub fn run(game: &mut Game, input: Controls, seconds: f32) -> Vec<Event> {
    let mut seen = Vec::new();
    for _ in 0..(seconds * 60.0) as usize {
        game.tick(&input, 1.0 / 60.0);
        seen.append(&mut game.events);
    }
    seen
}

/// Lay a sled at the rover's hook and back up onto it.
fn hitch(game: &mut Game) -> usize {
    let r = &game.rover;
    let at = tow::hook(r) + r.rot * Vec3::new(0.0, 0.0, 0.3 + ItemKind::Sled.build().0.z);
    game.items.push(Item::on_ground(ItemKind::Sled, &game.world, at.x, at.z, r.heading()).tagged("test-sled"));
    let sled = game.items.len() - 1;
    run(game, drive(-0.35, 0.0), 3.0);
    assert_eq!(game.towing(), Some(sled));
    run(game, drive(0.3, 0.0), 0.4);
    run(game, Controls::default(), 0.5);
    sled
}

/// A flat road, the rover on it with a sled, and Yrsa a little way off.
pub fn road(surface: Surface) -> (Game, usize) {
    let mut game = Game::in_world(Arc::new(World::bench(surface, 0.0, 0.0)), START, 0.0);
    let sled = hitch(&mut game);
    let mut p = island::people(&crate::shared_island()).0.into_iter().find(|p| p.name == "Yrsa").unwrap();
    let at = START + Vec2::new(5.0, -3.0);
    p.door = at + Vec2::new(60.0, 0.0);
    p.day = vec![(0.0, Plan::Round { spots: vec![Spot { at, face: 0.0, act: Act::Stand }], dwell: 600.0 })];
    p.pos = Vec3::new(at.x, game.world.height(at.x, at.y), at.y);
    p.doing = Doing::Walking;
    game.people.push(p);
    game.tasks.push(None);
    game.sore.push(None);
    (game, sled)
}

fn sat(game: &Game, who: usize) -> bool {
    matches!(game.people[who].doing, Doing::Sledding(t) if t > 1.0)
}

pub fn get_on(game: &mut Game, who: usize) -> Vec<Event> {
    let mut seen = Vec::new();
    for _ in 0..25 * 60 {
        seen.extend(run(game, Controls::default(), 1.0 / 60.0));
        if sat(game, who) {
            return seen;
        }
    }
    panic!("she never got on: {:?}", game.people[who].doing);
}

#[test]
fn she_sits_down_in_an_empty_sled_and_is_pulled_along_in_it() {
    let (mut game, sled) = road(Surface::Asphalt);
    let empty = game.towed_kg();
    let seen = get_on(&mut game, 0);
    assert!(!seen.contains(&Event::People(Bumped(0))));
    assert!(game.towed_kg() > empty + 25.0, "the rope feels her: {:.1} kg", game.towed_kg());
    let from = game.items[sled].pos;
    let seen = run(&mut game, drive(1.0, 0.0), 14.0);
    let (it, p) = (&game.items[sled], &game.people[0]);
    let went = it.pos.distance(from);
    println!("{went:.1} m in 14 s, {:.1} m/s at the end", game.rover.speed());
    assert!(went > 27.0, "only {went:.1} m");
    assert!(sat(&game, 0), "{:?}", p.doing);
    assert!(p.pos.distance(it.pos + it.rot * sledge::seat(it)) < 0.02, "she has left her seat");
    assert!(!seen.contains(&Event::People(Spilled(0))));
    // It stops, she has had her ride, and the sled is as light as it was.
    let seen = run(&mut game, Controls::default(), 9.0);
    assert!(seen.contains(&Event::People(Sledged(0))), "{:?}", game.people[0].doing);
    assert!((game.towed_kg() - empty).abs() < 0.01);
    assert!(game.people[0].at().distance(game.items[sled].pos.xz()) > 0.3);
}

#[test]
fn a_sharp_bend_has_her_off_and_she_comes_back_for_more() {
    let (mut game, _) = road(Surface::Asphalt);
    get_on(&mut game, 0);
    let mut seen = run(&mut game, drive(1.0, 0.0), 7.0);
    assert!(!seen.contains(&Event::People(Spilled(0))), "she came off on the straight");
    for _ in 0..12 {
        seen.extend(run(&mut game, drive(1.0, 1.0), 0.5));
        if seen.contains(&Event::People(Spilled(0))) {
            break;
        }
    }
    assert!(seen.contains(&Event::People(Spilled(0))), "nothing shifts her: {:?}", game.people[0].ride());
    // Nobody holds that against the rover.
    assert!(!seen.contains(&Event::People(Floored(0))) && game.people[0].cross == 0.0);
    run(&mut game, Controls { handbrake: true, ..Default::default() }, 1.0);
    get_on(&mut game, 0);
}

#[test]
fn a_gentle_bend_does_not() {
    let (mut game, _) = road(Surface::Asphalt);
    get_on(&mut game, 0);
    let mut seen = run(&mut game, drive(0.7, 0.0), 4.0);
    seen.extend(run(&mut game, drive(0.7, 0.3), 8.0));
    assert!(!seen.contains(&Event::People(Spilled(0))));
}

/// However long the rover takes about it, setting off keeps her aboard.
#[test]
fn she_waits_for_it_and_is_still_aboard_when_it_goes() {
    let (mut game, _) = road(Surface::Asphalt);
    get_on(&mut game, 0);
    run(&mut game, Controls::default(), 8.0);
    assert!(sat(&game, 0), "she did not wait");
    for _ in 0..5 * 60 {
        run(&mut game, drive(1.0, 0.0), 1.0 / 60.0);
        assert!(sat(&game, 0), "left behind: {:?}", game.people[0].doing);
    }
}

/// The low gear only just moves the two of them. Slow is not stuck.
#[test]
fn she_sits_out_a_slow_start_in_the_low_gear() {
    let (mut game, sled) = road(Surface::Asphalt);
    get_on(&mut game, 0);
    game.rover.drive.mode = DriveMode::Crawl;
    let from = game.items[sled].pos;
    for _ in 0..30 * 60 {
        run(&mut game, drive(1.0, 0.0), 1.0 / 60.0);
        assert!(sat(&game, 0), "got down after {:.1} m: {:?}", game.items[sled].pos.distance(from), game.people[0].doing);
    }
    assert!(game.items[sled].pos.distance(from) > 5.0);
}

#[test]
fn a_loaded_sled_is_left_alone() {
    let (mut game, sled) = road(Surface::Asphalt);
    let s = &game.items[sled];
    let at = s.pos + s.rot * Vec3::new(0.0, s.half.y + ItemKind::Battery.build().0.y + 0.01, 0.0);
    let rot = s.rot;
    game.items.push(Item::at(ItemKind::Battery, at, rot));
    for _ in 0..12 * 60 {
        run(&mut game, Controls::default(), 1.0 / 60.0);
        assert!(!matches!(game.people[0].doing, Doing::ToSled | Doing::Sledding(_)));
    }
}

/// On the island, through its own roads: she says where, and gets there.
#[test]
fn on_saltgrass_she_points_the_way_and_is_taken_there() {
    let mut game = crate::new_game();
    game.bot = None;
    let yrsa = island::YRSA;
    let depot = game.items.iter().position(|it| it.tag == "depot-sled").unwrap();
    let it = &game.items[depot];
    let nose = (it.rot * Vec3::NEG_Z).xz().normalize();
    let at = tow::ring(it).xz() + nose * (1.0 + game.rover.spec.body_half.z);
    game.place_rover(at, nose.x.atan2(-nose.y));
    run(&mut game, drive(-0.35, 0.0), 6.0);
    assert_eq!(game.towing(), Some(depot));
    let mut seen = get_on(&mut game, yrsa);
    seen.extend(run(&mut game, Controls::default(), 3.0));
    let (place, to) = game.people[yrsa].ride().and_then(|r| r.fare).expect("nowhere she wants to go");
    assert!(seen.contains(&Event::People(Urged(yrsa, place))) && game.heard[place]);
    println!("to {}, {:.0} m off", game.world.places[place].name, to.distance(at));
    let mut driver = Driver::to(&game.world, &game.rover, to, 2.6);
    let mut arrived = false;
    let (mut spills, mut afoot, mut halt, mut left) = (0, 0, false, game.rover.pos);
    game.rover.drive.mode = DriveMode::Boost;
    for tick in 0..300 * 60 {
        let near = game.items[depot].pos.xz().distance(to) < 40.0;
        let aboard = game.people[yrsa].ride().is_some();
        // Back on within half a minute of coming off, or she is not coming.
        afoot = if aboard { 0 } else { afoot + 1 };
        assert!(afoot < 30 * 60, "she has given up {} s in: {:?}, {:.0} m off", tick / 60, game.people[yrsa].doing, game.people[yrsa].pos.distance(game.rover.pos));
        // Too steep for the two of them: up it without her, and wait.
        if aboard {
            left = game.rover.pos;
        }
        if near || (!aboard && game.rover.pos.distance(left) > 12.0) {
            halt = true;
        } else if aboard {
            halt = false;
        }
        let input = if halt { Controls { handbrake: true, ..Default::default() } } else { driver.controls(&game.rover) };
        for event in run(&mut game, input, 1.0 / 60.0) {
            arrived |= event == Event::People(Lifted(yrsa, place));
            spills += (event == Event::People(Spilled(yrsa))) as u32;
        }
        if arrived {
            println!("there in {} s, {spills} spills, battery {:.0}%", tick / 60, game.rover.charge() * 100.0);
            break;
        }
    }
    assert!(arrived, "{:?} at {}, {:.0} m short", game.people[yrsa].doing, game.rover.pos, game.rover.pos.xz().distance(to));
}
