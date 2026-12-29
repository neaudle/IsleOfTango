// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A rover that keeps running into somebody gets picked up and put
//! somewhere else. One that says sorry does not.

use std::sync::{Arc, OnceLock};
use tango_core::face::Sign;
use tango_core::game::events::PeopleEvent::{Answered, Floored, PutOut};
use tango_core::game::{Event, Game};
use tango_core::glam::{Quat, Vec2, Vec3, Vec3Swizzles};
use tango_core::island;
use tango_core::people::enough::{nature, Manner};
use tango_core::people::{Act, Answer, Doing, Plan, Resident, Spot};
use tango_core::rover::Controls;
use tango_core::world::{Surface, World};

const HERE: Vec2 = Vec2::new(2600.0, 2400.0);
const GO: Controls = Controls { throttle: 1.0, steer: 0.0, handbrake: false, right: false, reach: 0.0, wrist: 0.0 };
const IDLE: Controls = Controls { throttle: 0.0, ..GO };

fn join(game: &mut Game, name: &str, at: Vec2) {
    static ALL: OnceLock<Vec<Resident>> = OnceLock::new();
    let mut p = ALL.get_or_init(|| island::people(&crate::shared_island()).0).iter().find(|p| p.name == name).unwrap().clone();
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

/// The rover puts this up on its screen, right in front of them.
fn say(game: &mut Game, sign: Sign) {
    game.face.set(sign);
    for _ in 0..60 * 5 {
        game.tick(&IDLE, 1.0 / 60.0);
    }
    game.face.set(Sign::Eyes);
}

#[test]
fn sorry_covers_an_accident_and_not_a_habit() {
    let mut game = yard("Maro", 2.5);
    let gone_down = |game: &mut Game| game.people[0].grudge += 2.0;
    gone_down(&mut game);
    say(&mut game, Sign::Hello);
    assert!(!game.people[0].sour(), "the once: {}", game.people[0].grudge);
    gone_down(&mut game);
    say(&mut game, Sign::Hello);
    assert!(game.people[0].sour(), "twice in a morning: {}", game.people[0].grudge);
    let left = game.people[0].grudge;
    game.events.clear();
    say(&mut game, Sign::Hello);
    assert!(game.events.contains(&Event::People(Answered(0, Answer::Snub))), "{:?}", game.events);
    assert!((game.people[0].grudge - left).abs() < 0.05, "waving away at them does nothing more");
}

#[test]
fn nobody_who_had_to_carry_it_off_is_won_round_by_a_wave() {
    for name in ["Maro", "Hesper", "Toma"] {
        let mut game = yard(name, 3.0);
        let enough = nature(name).patience + 0.1;
        (game.people[0].temper, game.people[0].grudge) = (enough, enough);
        let tale = watch(&mut game, IDLE, 25.0);
        assert!(tale.how.is_some(), "{name}: {tale:?}");
        // Right up to them again, all smiles.
        let at = game.people[0].at() - Vec2::Y * 2.5;
        game.place_rover(at, std::f32::consts::PI);
        game.events.clear();
        say(&mut game, Sign::Hello);
        assert!(game.people[0].sour(), "{name}: {}", game.people[0].grudge);
        assert!(game.events.contains(&Event::People(Answered(0, Answer::Snub))), "{name}: {:?}", game.events);
    }
}

#[test]
fn some_take_a_fall_harder_than_others() {
    let after = |name: &str| {
        let mut game = yard(name, 2.5);
        game.people[0].grudge = 2.0;
        say(&mut game, Sign::Hello);
        game.people[0].sour()
    };
    assert!(after("Hedda") && !after("Maro"));
}

#[test]
fn a_neighbour_with_a_grudge_does_not_push() {
    let helped = |grudge: f32| {
        let mut game = yard("Maro", 4.0);
        game.people[0].grudge = grudge;
        game.bogged = 60.0;
        (0..60 * 4).any(|_| {
            game.bogged = 60.0;
            // Too little to pull away, enough to be seen trying.
            game.rover.vel = Vec3::ZERO;
            game.tick(&Controls { throttle: 0.4, ..IDLE }, 1.0 / 60.0);
            matches!(game.people[0].doing, Doing::ToPush | Doing::Pushing(_))
        })
    };
    assert!(helped(0.0) && !helped(2.0));
}

#[test]
fn bringing_what_they_wanted_mends_it_and_so_does_time() {
    let mut game = crate::new_game();
    let errand = game.errands.iter().position(|e| !e.find && game.people[e.who].outdoors()).unwrap();
    let (who, item) = (game.errands[errand].who, game.errands[errand].item);
    (game.people[who].grudge, game.people[who].excused) = (6.0, 2.0);
    let at = game.people[who].at() + Vec2::new(1.5, 0.0);
    game.items[item].pos = Vec3::new(at.x, game.world.height(at.x, at.y) + 0.2, at.y);
    game.items[item].wake();
    let mended = (0..60 * 40).any(|_| {
        game.tick(&IDLE, 1.0 / 60.0);
        !game.people[who].sour()
    });
    assert!(mended, "{:?}", game.people[who].doing);

    let mut game = yard("Maro", 30.0);
    game.people[0].grudge = 2.0;
    for _ in 0..60 * 60 * 20 {
        game.tick(&IDLE, 1.0 / 60.0);
    }
    assert!(!game.people[0].sour(), "{}", game.people[0].grudge);
}

#[test]
fn a_first_word_gets_it_put_down_gently_and_no_more_than_that() {
    let mut game = yard("Maro", 3.0);
    game.people[0].temper = 4.0;
    game.people[0].grudge = 4.0;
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
    assert!(!p.had_enough() && p.cross == 0.0 && p.sour(), "{} {}", p.temper, p.grudge);
    assert!(game.rover.up().y > 0.95 && tale.fastest < 2.5, "{tale:?}");
}

#[test]
fn out_on_the_jetty_nobody_throws_it_in_the_sea() {
    let mut game = crate::new_game();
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
