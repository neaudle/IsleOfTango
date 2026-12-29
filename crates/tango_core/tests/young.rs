// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A child and a rover: a face in the lens of one that stands parked, gone
//! the moment it moves, a race beside one that goes by, and a googly eye
//! on its nose once she has had a proper look at it.

use std::sync::Arc;
use tango_core::game::events::PeopleEvent::{Bumped, Gifted, Peered};
use tango_core::game::{Event, Game};
use tango_core::glam::{Vec2, Vec3, Vec3Swizzles};
use tango_core::island;
use tango_core::ledger::Deed;
use tango_core::people::{self, Act, Doing, Plan, Spot};
use tango_core::rover::Controls;
use tango_core::wear::Keepsake;
use tango_core::world::{Surface, World};

const IDLE: Controls = Controls { throttle: 0.0, steer: 0.0, handbrake: false, right: false, reach: 0.0, wrist: 0.0 };
const GO: Controls = Controls { throttle: 1.0, ..IDLE };
const START: Vec2 = Vec2::new(1000.0, 1000.0);

fn run(game: &mut Game, input: Controls, seconds: f32) -> Vec<Event> {
    let mut seen = Vec::new();
    for _ in 0..(seconds * 60.0) as usize {
        game.tick(&input, 1.0 / 60.0);
        seen.append(&mut game.events);
    }
    seen
}

/// Run until she is doing what `want` says, or the time is up.
fn until(game: &mut Game, input: Controls, seconds: f32, who: usize, want: impl Fn(Doing) -> bool) -> (bool, Vec<Event>) {
    let mut seen = Vec::new();
    for _ in 0..(seconds * 60.0) as usize {
        game.tick(&input, 1.0 / 60.0);
        seen.append(&mut game.events);
        if want(game.people[who].doing) {
            return (true, seen);
        }
    }
    (false, seen)
}

/// A flat road with the rover on it, nose north, and Yrsa standing
/// `offset` from it with nothing to do but stand there.
fn road(offset: Vec2) -> Game {
    let world = Arc::new(World::bench(Surface::Asphalt, 0.0, 0.0));
    let mut game = Game::in_world(world, START, 0.0);
    let (people, _) = island::people(&crate::shared_island());
    let mut p = people.into_iter().find(|p| p.name == "Yrsa").unwrap();
    let at = START + offset;
    p.door = at + Vec2::new(60.0, 0.0);
    p.day = vec![(0.0, Plan::Round { spots: vec![Spot { at, face: 0.0, act: Act::Stand }], dwell: 600.0 })];
    p.pos = Vec3::new(at.x, game.world.height(at.x, at.y), at.y);
    p.doing = Doing::Walking;
    game.people.push(p);
    game.tasks.push(None);
    game.sore.push(None);
    game
}

#[test]
fn she_gets_down_in_front_of_a_parked_rovers_lens_and_is_gone_when_it_moves() {
    // Off to one side and behind it: she has to come round to the nose.
    let mut game = road(Vec2::new(6.0, 4.0));
    let (there, seen) = until(&mut game, IDLE, 25.0, 0, |d| matches!(d, Doing::Peering(t) if t > 2.5));
    assert!(there, "she never got down to look: {:?}", game.people[0].doing);
    assert!(seen.contains(&Event::People(Peered(0))));
    assert!(!seen.contains(&Event::People(Bumped(0))));
    assert_eq!(game.ledger.count(|d| matches!(d, Deed::Peered(_))), 1);
    // Out in front of the glass, facing it, and right down.
    let p = &game.people[0];
    let glass = people::lens(&game.rover);
    let out = (p.at() - glass.xz()).dot(game.rover.forward().xz());
    let aside = (p.at() - glass.xz()).dot((game.rover.rot * Vec3::X).xz());
    assert!((0.5..1.1).contains(&out) && aside.abs() < 0.3, "not in front of the lens: {out} out, {aside} aside");
    assert!(p.forward().xz().dot(game.rover.forward().xz()) < -0.8, "she is not facing it");
    assert!(p.crouch > 0.8, "she is not down at its level: {}", p.crouch);
    // She has not shifted the machine getting there.
    assert!(game.rover.pos.xz().distance(START) < 0.1, "the rover was moved {} m", game.rover.pos.xz().distance(START));

    // It inches forward. She is off, and it is not held up by her.
    let (ran, _) = until(&mut game, GO, 1.5, 0, |d| matches!(d, Doing::Scattering(_)));
    assert!(ran, "she stayed put in front of a moving rover: {:?}", game.people[0].doing);
    let seen = run(&mut game, IDLE, 3.0);
    assert!(!seen.contains(&Event::People(Bumped(0))), "it ran into her");
    let p = &game.people[0];
    assert!(p.at().distance(game.rover.pos.xz()) > 2.0, "she only got {} m off", p.at().distance(game.rover.pos.xz()));

    // And once it has settled, back she comes.
    let (back, _) = until(&mut game, IDLE, 30.0, 0, |d| matches!(d, Doing::Peering(_)));
    assert!(back, "she lost interest: {:?}", game.people[0].doing);
}

#[test]
fn she_races_a_rover_going_by_and_gives_up_within_the_block() {
    // Standing on the verge a little way up the road.
    let mut game = road(Vec2::new(3.0, -14.0));
    let from = game.people[0].at();
    let (mut raced, mut beside, mut nearest, mut ran) = (false, 0, f32::MAX, 0.0f32);
    let mut seen = Vec::new();
    for _ in 0..(40.0 * 60.0) as usize {
        // An easy pace: something a child can keep up with for a while.
        let ease = if game.rover.speed() > 2.4 { IDLE } else { GO };
        game.tick(&ease, 1.0 / 60.0);
        seen.append(&mut game.events);
        let p = &game.people[0];
        if let Doing::Racing(_) = p.doing {
            raced = true;
            let off = p.at() - game.rover.pos.xz();
            nearest = nearest.min(off.length());
            ran = ran.max(p.at().distance(from));
            if off.dot((game.rover.rot * Vec3::X).xz()).abs() > 0.8 {
                beside += 1;
            }
        }
    }
    assert!(raced, "she let it go by: {:?}", game.people[0].doing);
    assert!(!seen.contains(&Event::People(Bumped(0))), "it ran into her");
    assert!(nearest > 0.7, "she got under its wheels: {nearest} m");
    assert!(beside > 240, "she was beside it for only {beside} steps");
    // Half a block, give or take the steps it takes to pull up.
    assert!((10.0..people::BLOCK + 12.0).contains(&ran), "she ran {ran} m");
    assert!(!matches!(game.people[0].doing, Doing::Racing(_)), "she is still at it");
}

#[test]
fn on_saltgrass_she_finds_the_rover_in_the_yard_and_leaves_it_a_googly_eye() {
    let mut game = crate::new_game();
    let yrsa = island::YRSA;
    assert!(game.people[yrsa].young && game.people[yrsa].outdoors(), "she should be out in the yard when the game opens");
    // Left parked where the game sets it down, it gets looked at, waved to
    // and then improved.
    let mut seen = Vec::new();
    for _ in 0..(90.0 * 60.0) as usize {
        game.tick(&IDLE, 1.0 / 60.0);
        seen.append(&mut game.events);
        if game.wear.has(Keepsake::GooglyEye) {
            break;
        }
    }
    assert!(seen.contains(&Event::People(Peered(yrsa))), "she never looked: {:?}", game.people[yrsa].doing);
    assert!(seen.contains(&Event::People(Gifted(yrsa))), "nothing was stuck on: {:?}", game.people[yrsa].doing);
    assert!(game.wear.has(Keepsake::GooglyEye));
    assert!(game.rover.pos.xz().distance(island::START) < 0.3, "the rover was shoved about");
    // The book has both, and reads them back for her.
    assert_eq!(game.ledger.count(|d| matches!(d, Deed::Peered(p) if *p == yrsa)), 1);
    assert_eq!(game.ledger.count(|d| matches!(d, Deed::Gifted(p) if *p == yrsa)), 1);
}

/// The children of the east street are out together. A rover parked by them
/// gets all of their faces at once, and none of them once it moves.
#[test]
fn a_street_full_of_children_crowds_round_the_lens_and_scatters() {
    let mut game = crate::new_game();
    game.bot = None;
    game.clock = 5.0 * 86_400.0 + 17.7 * 3600.0;
    people::settle(&mut game.people, &game.errands, &game.world, game.clock);
    let gang = ["Pim", "Tuva", "Lalla"].map(|n| game.people.iter().position(|p| p.name == n).unwrap());
    let mid = gang.iter().map(|&i| game.people[i].at()).sum::<Vec2>() / 3.0;
    assert!(gang.iter().all(|&i| game.people[i].young && game.people[i].at().distance(mid) < 3.0), "they are not together");
    game.place_rover(mid - Vec2::X * 7.0, 0.0);
    let mut seen = Vec::new();
    let mut all = false;
    for _ in 0..30 * 60 {
        game.tick(&IDLE, 1.0 / 60.0);
        seen.append(&mut game.events);
        all = gang.iter().all(|&i| matches!(game.people[i].doing, Doing::Peering(t) if t > 1.0));
        if all {
            break;
        }
    }
    assert!(all, "not all at once: {:?}", gang.map(|i| game.people[i].doing));
    for (a, b) in [(0, 1), (0, 2), (1, 2)] {
        let apart = game.people[gang[a]].at().distance(game.people[gang[b]].at());
        assert!(apart > 0.4, "one on top of another: {apart} m");
    }
    let mut ran = [false; 3];
    for i in 0..4 * 60 {
        game.tick(if i < 80 { &GO } else { &IDLE }, 1.0 / 60.0);
        seen.append(&mut game.events);
        for (ran, &k) in ran.iter_mut().zip(&gang) {
            *ran |= matches!(game.people[k].doing, Doing::Scattering(_));
        }
    }
    assert_eq!(ran, [true; 3], "somebody stayed in front of it");
    assert!(gang.iter().all(|&i| !seen.contains(&Event::People(Bumped(i)))), "it ran into one of them");
}

#[test]
fn where_she_stands_about_is_dry_open_ground() {
    let world = crate::shared_island();
    let (people, _) = island::people(&world);
    let p = people.iter().find(|p| p.name == "Yrsa").unwrap();
    for (_, plan) in &p.day {
        let Plan::Round { spots, .. } = plan else { continue };
        for s in spots {
            assert!(world.ground(s.at.x, s.at.y).water.is_none(), "a haunt of hers at {} is under water", s.at);
            for ob in world.obstacles_near(s.at.x, s.at.y) {
                let q = ob.to_local(Vec3::new(s.at.x, ob.centre.y, s.at.y)).abs();
                assert!(q.x > ob.half.x + 0.3 || q.z > ob.half.z + 0.3, "a haunt of hers at {} is inside {:?}", s.at, ob.look);
            }
        }
    }
}
