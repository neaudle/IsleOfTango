// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Football on the green: a ball that is round, a game that gets played with
//! it, and a rover that can score, get in the way or make off with it.

use tango_core::cargo::ItemKind;
use tango_core::cinema::{Director, Subject};
use tango_core::game::events::FootballEvent::{Returned, Scored, Taken};
use tango_core::game::{Event, Game};
use tango_core::glam::{Vec2, Vec3, Vec3Swizzles};
use tango_core::people::{self, Doing};
use tango_core::rover::Controls;
use tango_core::island;

const IDLE: Controls = Controls { throttle: 0.0, steer: 0.0, handbrake: false, reach: 0.0, wrist: 0.0 };

fn green(hour: f64) -> (Game, usize) {
    let mut game = crate::all_wheels(crate::new_game());
    game.bot = None;
    game.force_sky(Some(tango_core::weather::Sky::FAIR));
    game.clock = 5.0 * 86_400.0 + hour * 3600.0;
    people::settle(&mut game.people, &game.errands, &game.world, game.clock);
    let ball = island::tagged(&game.items, "saltgrass-ball").expect("a ball on the green");
    (game, ball)
}

fn run(game: &mut Game, seconds: f32) -> Vec<Event> {
    let mut seen = Vec::new();
    for _ in 0..(seconds * 60.0) as usize {
        game.tick(&IDLE, 1.0 / 60.0);
        seen.append(&mut game.events);
    }
    seen
}

#[test]
fn both_pitches_are_open_dry_ground_with_a_ball_on_them() {
    let game = crate::new_game();
    let pitches = island::pitches(&game.world);
    assert_eq!(pitches.len(), 2);
    for pitch in pitches {
        let ball = island::tagged(&game.items, pitch.ball).unwrap();
        assert_eq!(game.items[ball].kind, ItemKind::Ball);
        for (x, y) in (-9..=9).flat_map(|x| (-6..=6).map(move |y| (x as f32, y as f32))) {
            let at = pitch.at(Vec2::new(x * 0.95, y * 0.95));
            assert!(game.world.dry(at.x, at.y), "{at} is wet");
            let p = &game.people[0];
            assert!(p.can_stand(&game.world, at), "something stands on {} at {x} {y}", pitch.ball);
        }
    }
}

#[test]
fn a_ball_rolls_bounces_and_comes_to_rest() {
    // Before anybody is up.
    let (mut game, ball) = green(4.0);
    let from = game.items[ball].pos;
    run(&mut game, 3.0);
    assert!(game.items[ball].pos.distance(from) < 0.3, "it would not stay on its spot");
    assert!(game.items[ball].asleep);
    game.items[ball].kick(Vec3::new(5.0, 3.0, 0.0));
    let ground = |game: &Game| {
        let p = game.items[ball].pos;
        p.y - game.world.height(p.x, p.z)
    };
    let (mut high, mut bounced, mut low) = (0.0f32, 0.0f32, false);
    for _ in 0..90 {
        run(&mut game, 1.0 / 60.0);
        low |= high > 0.3 && ground(&game) < 0.13;
        if low { bounced = bounced.max(ground(&game)) } else { high = high.max(ground(&game)) }
        assert!(ground(&game) > 0.0, "it went into the ground");
    }
    assert!(high > 0.4 && bounced > 0.15 && bounced < high * 0.7, "up to {high}, then {bounced}");
    let rolling = &game.items[ball];
    let slip = rolling.vel + rolling.ang.cross(Vec3::NEG_Y * 0.11);
    assert!(slip.xz().length() < 0.3 * rolling.vel.length(), "it slides instead of rolling: {slip}");
    run(&mut game, 14.0);
    let went = game.items[ball].pos.xz().distance(from.xz());
    assert!((5.0..25.0).contains(&went), "it went {went} m");
    assert!(game.items[ball].asleep, "still going at {}", game.items[ball].vel.length());
}

#[test]
fn a_rover_sends_it_the_way_it_was_going() {
    let (mut game, ball) = green(4.0);
    let at = game.items[ball].pos.xz();
    game.place_rover(at - Vec2::X * 5.0, std::f32::consts::FRAC_PI_2);
    let go = Controls { throttle: 1.0, ..IDLE };
    for _ in 0..240 {
        game.tick(&go, 1.0 / 60.0);
        if game.items[ball].vel.length() > 1.0 {
            break;
        }
    }
    run(&mut game, 0.2);
    let v = game.items[ball].vel;
    assert!(v.x > 1.5 && v.z.abs() < v.x && v.y.abs() < 2.0, "it went off at {v}");
}

#[test]
fn it_can_be_driven_at_flat_out() {
    for aside in [0.0, 0.12, 0.2] {
        let (mut game, ball) = green(4.0);
        let at = game.items[ball].pos.xz();
        game.place_rover(at + Vec2::new(-4.0, aside), std::f32::consts::FRAC_PI_2);
        let go = Controls { throttle: 1.0, ..IDLE };
        let (mut quick, mut level) = (0.0f32, 1.0f32);
        for _ in 0..360 {
            game.tick(&go, 1.0 / 60.0);
            quick = quick.max(game.items[ball].vel.length());
            level = level.min(game.rover.up().y);
        }
        assert!(quick > 2.0 && quick < 14.0, "{aside}: it went off at {quick} m/s");
        assert!(level > 0.85, "{aside}: a football tipped the rover to {level}");
    }
}

#[test]
fn the_children_play_and_somebody_scores() {
    let (mut game, _) = green(15.4);
    let seen = run(&mut game, 150.0);
    let goals = seen.iter().filter(|e| matches!(e, Event::Football(Scored(0, ..)))).count();
    assert!((2..=25).contains(&goals), "{goals} goals in two and a half minutes");
    assert!(!seen.iter().any(|e| matches!(e, Event::Football(Scored(_, true, _) | Taken(_)))), "the rover was nowhere near it");
    let score = game.kickabouts.all[0].score;
    assert_eq!(score[0] + score[1], goals as u32);
    // Any of them may have stopped to look at something just now.
    let playing = |game: &Game| game.people.iter().filter(|p| p.game.is_some()).count();
    for _ in 0..6 {
        if playing(&game) == 4 {
            break;
        }
        run(&mut game, 1.0);
    }
    assert_eq!(playing(&game), 4, "they did not stay in it");
}

#[test]
fn cinema_keeps_the_player_in_the_picture() {
    let (mut game, _) = green(15.5);
    run(&mut game, 8.0);
    let who = game.people.iter().position(|p| p.name == "Tuva").unwrap();
    let mut cinema = Director::new(&game);
    cinema.follow(Subject::Person(who));
    let (mut frames, mut seen, mut cuts, mut eye) = (0, 0, 0, Vec3::ZERO);
    for _ in 0..60 * 60 {
        game.tick(&IDLE, 1.0 / 60.0);
        let view = cinema.step(&game, 1.0 / 60.0);
        let p = &game.people[who];
        frames += 1;
        // From the boots to the eyes: it is the kick there is to see.
        seen += (view.frames(p.pos + Vec3::Y * 0.1) && view.frames(p.pos + Vec3::Y * p.build.height * 0.9)) as i32;
        cuts += (view.eye.distance(eye) > 1.0) as i32;
        eye = view.eye;
    }
    println!("in the picture {seen} of {frames}, {cuts} cuts");
    assert!(seen * 10 > frames * 9, "Tuva was in only {seen} of {frames} frames");
    assert!(cuts < 16, "{cuts} cuts in a minute is no way to watch a game");
}

#[test]
fn they_go_home_when_it_is_time() {
    let (mut game, _) = green(16.9);
    run(&mut game, 8.0);
    assert!(game.people.iter().any(|p| p.doing == Doing::Football));
    run(&mut game, 25.0);
    assert!(game.people.iter().all(|p| p.game.is_none()), "somebody is still at it");
}

#[test]
fn it_counts_off_the_rover() {
    let (mut game, ball) = green(15.4);
    run(&mut game, 8.0);
    let pitch = game.kickabouts.all[0].pitch;
    // Back on the spot until any goal of their own has been got over.
    for _ in 0..360 {
        let spot = pitch.at(Vec2::ZERO);
        game.items[ball].pos = Vec3::new(spot.x, game.world.height(spot.x, spot.y) + 0.12, spot.y);
        game.items[ball].kick(Vec3::ZERO);
        game.tick(&IDLE, 1.0 / 60.0);
    }
    // On the line and moving, with the rover's nose behind it.
    let at = pitch.at(Vec2::new(8.0, 0.0));
    let ground = game.world.height(at.x, at.y);
    game.place_rover(pitch.at(Vec2::new(6.9, 0.0)), people::heading_to(pitch.along));
    game.items[ball].pos = Vec3::new(at.x, ground + 0.12, at.y);
    game.items[ball].kick(Vec3::ZERO);
    // Everybody else is caught up the other end.
    for (k, p) in game.people.iter_mut().filter(|p| p.game.is_some()).enumerate() {
        let far = pitch.at(Vec2::new(-9.0, k as f32 - 1.5));
        p.pos = Vec3::new(far.x, game.world.height(far.x, far.y), far.y);
    }
    let mut seen = Vec::new();
    for _ in 0..180 {
        game.tick(&Controls { throttle: 1.0, ..IDLE }, 1.0 / 60.0);
        seen.append(&mut game.events);
    }
    assert!(seen.iter().any(|e| matches!(e, Event::Football(Scored(0, true, 1)))), "no goal: {:?}", game.items[ball].pos);
    assert_eq!(game.ledger.count(|d| matches!(d, tango_core::ledger::Deed::ScoredGoal)), 1);
}

#[test]
fn no_ball_no_game_until_it_comes_back() {
    let (mut game, ball) = green(15.4);
    run(&mut game, 5.0);
    assert!(game.people.iter().any(|p| p.doing == Doing::Football));
    // Onto the rack, and away.
    let home = game.items[ball].home.0;
    game.place_rover(home.xz() + Vec2::new(70.0, -5.0), 0.0);
    game.items[ball].pos = tango_core::cargo::rack_centre(&game.rover) + Vec3::Y * 0.12;
    game.items[ball].vel = Vec3::ZERO;
    let seen = run(&mut game, 15.0);
    assert!(seen.contains(&Event::Football(Taken(0))));
    assert!(game.kickabouts.all[0].lost());
    assert!(!game.people.iter().any(|p| p.doing == Doing::Football), "playing without a ball");
    let at = game.kickabouts.all[0].pitch.centre;
    let left = game.people.iter().position(|p| p.doing == Doing::At(people::Act::Football) && p.at().distance(at) < 12.0).expect("somebody waits for it");
    // They may well be chatting while they do.
    game.people[left].talk = None;
    let card = tango_core::inspect::card(&game, tango_core::inspect::Subject::Person(left));
    assert!(format!("{card:?}").contains("no football"), "{card:?}");
    // A save in the middle of it remembers who had it.
    let text = game.save();
    game.load(&text).unwrap();
    assert!(game.kickabouts.all[0].lost());
    game.place_rover(home.xz() + Vec2::new(3.0, 0.0), 0.0);
    game.items[ball].pos = home;
    game.items[ball].vel = Vec3::ZERO;
    let seen = run(&mut game, 20.0);
    assert!(seen.contains(&Event::Football(Returned(0))));
    // The rover that brought it may be worth a look first.
    let back = (0..25).find(|_| {
        run(&mut game, 1.0);
        game.people.iter().any(|p| p.doing == Doing::Football)
    });
    let there: Vec<_> = game.people.iter().filter(|p| p.at().distance(at) < 25.0).map(|p| (p.name, p.doing)).collect();
    println!("playing again {back:?} s on");
    assert!(back.is_some(), "they have it back and are not playing: {there:?}");
}
