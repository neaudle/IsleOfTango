// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A rover that keeps running into somebody gets picked up and put
//! somewhere else. One that says sorry does not.

use std::sync::{Arc, OnceLock};
use tango_core::face::Sign;
use tango_core::game::events::PeopleEvent::{Floored, PutOut};
use tango_core::game::{Event, Game};
use tango_core::glam::{Quat, Vec2, Vec3, Vec3Swizzles};
use tango_core::island;
use tango_core::people::enough::Manner;
use tango_core::people::{Act, Doing, Plan, Resident, Spot};
use tango_core::rover::Controls;
use tango_core::world::{Surface, World};

const HERE: Vec2 = Vec2::new(2600.0, 2400.0);
const GO: Controls = Controls { throttle: 1.0, steer: 0.0, handbrake: false, right: false, reach: 0.0, wrist: 0.0 };
const IDLE: Controls = Controls { throttle: 0.0, ..GO };

fn join(game: &mut Game, name: &str, at: Vec2) {
    static ALL: OnceLock<Vec<Resident>> = OnceLock::new();
    let mut p = ALL.get_or_init(|| island::people(&World::new(42)).0).iter().find(|p| p.name == name).unwrap().clone();
    p.door = at + Vec2::new(40.0, 0.0);
    p.day = vec![(0.0, Plan::Round { spots: vec![Spot { at, face: 0.0, act: Act::Stand }], dwell: 600.0 })];
    p.pos = Vec3::new(at.x, game.world.height(at.x, at.y), at.y);
    p.doing = Doing::At(Act::Stand);
    game.people.push(p);
    game.tasks.push(None);
    game.sore.push(None);
}

/// Somebody on open grass, facing a rover `off` metres north of them that is
/// pointed at them.
fn yard(name: &str, off: f32) -> Game {
    let mut game = Game::in_world(Arc::new(World::bench(Surface::Grass, 0.0, 0.0)), HERE - Vec2::Y * off, std::f32::consts::PI);
    join(&mut game, name, HERE);
    game
}

fn at_pace(game: &mut Game, pace: f32) {
    game.rover.vel = game.rover.forward() * pace;
    for w in &mut game.rover.wheels {
        w.spin = pace / game.rover.spec.wheel_radius;
    }
}

#[derive(Default, Debug)]
struct Tale {
    how: Option<Manner>,
    highest: f32,
    caught: bool,
    fell: bool,
    fastest: f32,
}

fn watch(game: &mut Game, input: Controls, seconds: f32) -> Tale {
    let mut tale = Tale::default();
    for _ in 0..(seconds * 60.0) as usize {
        game.tick(&input, 1.0 / 60.0);
        for e in game.events.drain(..) {
            match e {
                Event::People(PutOut(0, how)) => tale.how = Some(how),
                Event::People(Floored(0)) => tale.fell = true,
                _ => {}
            }
        }
        let r = &game.rover;
        assert!(r.pos.is_finite() && r.rot.is_finite());
        tale.highest = tale.highest.max(r.pos.y - game.world.height(r.pos.x, r.pos.z));
        tale.fastest = tale.fastest.max(r.vel.length());
        tale.caught |= matches!(game.people[0].doing, Doing::Bracing(_));
        if tale.how.is_some() && matches!(game.people[0].doing, Doing::Walking | Doing::At(_)) {
            break;
        }
    }
    tale
}

#[test]
fn a_first_knock_is_let_go() {
    let mut game = yard("Maro", 3.0);
    game.people[0].doing = Doing::Thanking(0.0);
    at_pace(&mut game, 5.0);
    let tale = watch(&mut game, IDLE, 12.0);
    assert!(tale.how.is_none() && tale.highest < 0.6, "{tale:?}");
    assert!(game.people[0].temper > 0.2, "but not forgotten");
}

#[test]
fn driven_at_again_and_again_he_puts_a_stop_to_it() {
    let mut game = yard("Maro", 5.0);
    let (mut knocks, mut before, mut caught, mut back) = (0, 0.0, false, false);
    for _ in 0..60 * 90 {
        // Straight at him, and after him when he steps out of the way: then
        // off, round and at him again.
        let to = game.people[0].at() - game.rover.pos.xz();
        let (ahead, right) = (game.rover.forward().xz(), (game.rover.rot * Vec3::X).xz());
        let off = to.dot(right).atan2(to.dot(ahead));
        back = if back { to.length() < 4.0 || off.abs() > 0.5 } else { to.length() < 3.0 && off.abs() > 0.9 };
        back &= to.length() < 8.0;
        let way = if back { -1.0 } else { 1.0 };
        let tale = watch(&mut game, Controls { steer: (off * way).clamp(-1.0, 1.0), throttle: way, ..IDLE }, 1.0 / 60.0);
        caught |= tale.caught;
        if tale.how.is_some() {
            assert!(knocks > 1 && caught, "he let some go first: {knocks}");
            return;
        }
        let temper = game.people[0].temper;
        knocks += (temper > before + 0.05) as u32;
        before = temper;
    }
    panic!("{knocks} knocks: {before} {:?}", game.people[0].doing);
}

#[test]
fn each_of_them_gets_rid_of_it_their_own_way() {
    for (name, how) in [("Maro", Manner::March), ("Bram", Manner::Throw), ("Tamsin", Manner::Upend)] {
        let mut game = yard(name, 4.0);
        game.people[0].temper = 4.0;
        let from = game.rover.pos.xz();
        // Wheels turning the whole time: it makes no odds.
        let tale = watch(&mut game, Controls { throttle: 0.15, ..IDLE }, 25.0);
        assert_eq!(tale.how, Some(how), "{name}: {tale:?} {:?}", game.people[0].doing);
        assert!(tale.highest > 0.75 && tale.fastest < 7.0, "{name}: {tale:?}");
        watch(&mut game, IDLE, 2.0);
        match how {
            Manner::Upend => assert!(game.rover.up().y < 0.0, "left on its back: {}", game.rover.up()),
            _ => assert!(game.rover.pos.xz().distance(from) > 2.0, "{name} moved it: {}", game.rover.pos.xz() - from),
        }
        if how == Manner::March {
            assert!(game.rover.up().y > 0.95 && game.rover.vel.length() < 0.5);
        }
    }
}

#[test]
fn set_for_it_they_stop_it_with_their_hands_unless_it_is_really_going() {
    let run = |pace: f32| {
        let mut game = yard("Maro", 3.5);
        game.people[0].temper = 1.5;
        at_pace(&mut game, pace);
        watch(&mut game, GO, 4.0)
    };
    let stopped = run(3.0);
    assert!(stopped.caught && !stopped.fell, "{stopped:?}");
    let beaten = run(9.5);
    assert!(beaten.fell, "{beaten:?}");
}

#[test]
fn a_word_settles_it_even_in_mid_air() {
    let mut game = yard("Maro", 3.0);
    game.people[0].temper = 4.0;
    for _ in 0..60 * 12 {
        game.tick(&IDLE, 1.0 / 60.0);
        if matches!(game.people[0].doing, Doing::Hauling(_)) {
            break;
        }
    }
    assert!(matches!(game.people[0].doing, Doing::Hauling(_)), "{:?}", game.people[0].doing);
    game.events.clear();
    game.face.set(Sign::Thanks);
    let tale = watch(&mut game, IDLE, 6.0);
    assert!(tale.how.is_none(), "{tale:?}");
    let p = &game.people[0];
    assert!(p.temper == 0.0 && p.cross == 0.0 && game.rover.up().y > 0.95 && tale.fastest < 2.5, "{tale:?}");
}

#[test]
fn out_on_the_jetty_nobody_throws_it_in_the_sea() {
    let mut game = Game::new(42);
    let who = game.people.iter().position(|p| p.name == "Jory").unwrap();
    let p = &mut game.people[who];
    let spot = p.at() - p.forward().xz() * 1.2;
    p.temper = 6.0;
    assert!(p.outdoors(), "he is about at midday");
    game.place_rover(spot, 0.0);
    let mut done = false;
    for _ in 0..60 * 30 {
        game.tick(&IDLE, 1.0 / 60.0);
        done |= game.events.drain(..).any(|e| matches!(e, Event::People(PutOut(i, _)) if i == who));
        assert!(!game.rover.flooded, "{} {:?} {:?}", game.rover.pos, game.people[who].pos, game.people[who].doing);
    }
    assert!(done, "{:?}", game.people[who].doing);
}

#[test]
fn it_can_get_away_if_it_is_quick() {
    let mut game = yard("Maro", 9.0);
    game.people[0].temper = 4.0;
    game.rover.rot = Quat::IDENTITY;
    let tale = watch(&mut game, GO, 10.0);
    assert!(tale.how.is_none() && tale.highest < 0.6, "{tale:?}");
}

#[test]
fn whoever_sees_a_child_go_down_takes_it_up_with_the_rover() {
    let mut game = yard("Maro", 6.0);
    let child = HERE + Vec2::new(3.0, -3.0);
    join(&mut game, "Yrsa", child);
    let k = game.people.len() - 1;
    game.people[k].doing = Doing::Thanking(0.0);
    game.rover.pos.x = child.x;
    game.rover.pos.z = child.y - 1.2;
    at_pace(&mut game, 6.5);
    watch(&mut game, IDLE, 2.0);
    assert!(game.people[0].temper > 1.5, "{}", game.people[0].temper);
}
