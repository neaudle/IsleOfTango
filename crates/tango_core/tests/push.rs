// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A rover spinning its wheels and getting nowhere, with somebody near
//! enough to see it: they come round behind and push while it tries.

use std::sync::Arc;
use tango_core::game::events::PeopleEvent::Pushed;
use tango_core::game::{Event, Game};
use tango_core::glam::{Vec2, Vec3, Vec3Swizzles};
use tango_core::island;
use tango_core::ledger::Deed;
use tango_core::people::{Act, Doing, Plan, Spot};
use tango_core::rover::Controls;
use tango_core::world::{Surface, World};

const GO: Controls = Controls { throttle: 1.0, steer: 0.0, handbrake: false, right: false, reach: 0.0, wrist: 0.0 };
const BACK: Controls = Controls { throttle: -1.0, ..GO };
const IDLE: Controls = Controls { throttle: 0.0, ..GO };
/// A bank of mud too steep for firm tyres. The nose faces north, uphill.
const GRADE: f32 = 0.3;
const START: Vec2 = Vec2::new(1000.0, 1000.0);

/// The rover at the foot of a muddy bank, and one islander standing
/// `offset` from it with nothing better to do than stand there.
fn bank(offset: Vec2) -> Game {
    bank_facing(offset, 0.0)
}

fn bank_facing(offset: Vec2, heading: f32) -> Game {
    let world = Arc::new(World::bench(Surface::Mud, 0.0, -GRADE));
    let mut game = crate::all_wheels(Game::in_world(world, START, heading));
    let (people, _) = island::people(&crate::shared_island());
    let mut p = people.into_iter().find(|p| p.name == "Tove").unwrap();
    let at = START + offset;
    p.door = at + Vec2::new(40.0, 0.0);
    p.day = vec![(0.0, Plan::Round { spots: vec![Spot { at, face: 0.0, act: Act::Stand }], dwell: 600.0 })];
    p.pos = Vec3::new(at.x, game.world.height(at.x, at.y), at.y);
    p.doing = Doing::Walking;
    game.people.push(p);
    game.tasks.push(None);
    game.sore.push(None);
    run(&mut game, IDLE, 3.0);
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

#[test]
fn a_neighbour_pushes_a_bogged_rover_up_the_bank_while_it_tries() {
    // Alone, it spins and gets nowhere.
    let mut alone = bank(Vec2::new(300.0, 0.0));
    let from = alone.rover.pos;
    run(&mut alone, GO, 14.0);
    let made_alone = from.z - alone.rover.pos.z;
    assert!(made_alone < 0.6 && alone.bogged > 8.0, "the bank should beat it: {made_alone} m, bogged {}", alone.bogged);

    // With Tove standing off to one side, she comes round to the tail.
    let mut game = bank(Vec2::new(5.0, 2.0));
    let from = game.rover.pos;
    let mut seen = Vec::new();
    let (mut hands_on, mut leant) = (false, 0.0f32);
    for _ in 0..40 {
        seen.extend(run(&mut game, GO, 0.5));
        let p = &game.people[0];
        if let Doing::Pushing(_) = p.doing {
            hands_on = true;
            leant = leant.max(p.crouch);
            // Behind it, facing the way it is trying to go, hands on the tail.
            let behind = (p.at() - game.rover.pos.xz()).dot(game.rover.forward().xz());
            assert!(behind < -0.3, "she is not behind it: {behind}");
            if let Some(hands) = p.reach {
                assert!(hands.distance(game.rover.pos) < 0.5, "her hands are not on it");
            }
        }
        if seen.contains(&Event::People(Pushed(0))) {
            break;
        }
    }
    let made = from.z - game.rover.pos.z;
    assert!(hands_on, "nobody came: {:?}", game.people[0].doing);
    assert!(seen.contains(&Event::People(Pushed(0))), "she never got it moving: {made} m, {:?}", game.people[0].doing);
    assert!(made > 3.0 && made > made_alone + 2.5, "the push should take it up the bank: {made} m against {made_alone} m");
    assert!(leant > 0.3, "she has to lean into it: {leant}");
    assert!(!game.rover.tipped(), "a push is not a throw");
    assert!(game.rover.vel.length() < 2.5, "it left her hands faster than a walk: {}", game.rover.vel.length());
    assert_eq!(game.ledger.count(|d| matches!(d, Deed::Pushed(_))), 1);
    println!("pushed {made:.1} m up the bank, {made_alone:.2} m alone, leaving at {:.2} m/s", game.rover.vel.length());
}

#[test]
fn backing_up_the_bank_brings_her_round_to_the_nose() {
    let mut game = bank_facing(Vec2::new(-4.0, -3.0), std::f32::consts::PI);
    let from = game.rover.pos;
    let mut seen = Vec::new();
    for _ in 0..70 {
        seen.extend(run(&mut game, BACK, 0.5));
        let p = &game.people[0];
        if let Doing::Pushing(_) = p.doing {
            let ahead = (p.at() - game.rover.pos.xz()).dot(game.rover.forward().xz());
            assert!(ahead > 0.3, "she should be at the nose: {ahead}");
        }
        if seen.contains(&Event::People(Pushed(0))) {
            break;
        }
    }
    let made = from.z - game.rover.pos.z;
    assert!(seen.contains(&Event::People(Pushed(0))) && made > 3.0, "backwards up the bank: {made} m, {:?}", game.people[0].doing);
}

#[test]
fn she_only_pushes_while_the_driver_is_trying() {
    // Let off the throttle once her hands are on: she waits, then steps back.
    let mut game = bank(Vec2::new(4.0, 2.0));
    for _ in 0..60 {
        run(&mut game, GO, 0.25);
        if matches!(game.people[0].doing, Doing::Pushing(_)) {
            break;
        }
    }
    assert!(matches!(game.people[0].doing, Doing::Pushing(_)), "{:?}", game.people[0].doing);
    let at = game.rover.pos;
    let seen = run(&mut game, Controls { handbrake: true, ..IDLE }, 4.0);
    assert!(!matches!(game.people[0].doing, Doing::Pushing(_) | Doing::ToPush), "she is still leaning on a parked machine");
    assert!(at.distance(game.rover.pos) < 0.5, "she pushed a rover that was not trying: {}", at.distance(game.rover.pos));
    assert!(!seen.contains(&Event::People(Pushed(0))));

    // A rover rolling freely is nobody's business.
    let mut game = bank(Vec2::new(4.0, 2.0));
    run(&mut game, BACK, 4.0);
    assert!(game.bogged == 0.0 && game.people[0].doing != Doing::ToPush, "downhill it is not stuck");
}
