// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Football on the green: a ball that is round, a game that gets played with
//! it, and a rover that can score, get in the way or make off with it.

use super::save::reopen;
use tango_core::cargo::ItemKind;
use tango_core::cinema::{Director, Subject};
use tango_core::game::{Game, save::snapshot};
use tango_core::glam::{Vec2, Vec3, Vec3Swizzles};
use tango_core::people::{self, Doing};
use tango_core::rover::Controls;
use tango_core::island;

const IDLE: Controls = Controls { throttle: 0.0, steer: 0.0, handbrake: false, jets: false };

fn green(hour: f64) -> (Game, usize) {
    let mut game = crate::new_game();
    game.force_sky(Some(tango_core::weather::Sky::FAIR));
    game.clock = 5.0 * 86_400.0 + hour * 3600.0;
    game.gather();
    let ball = island::tagged(&game.items, "saltgrass-ball").expect("a ball on the green");
    (game, ball)
}

fn run(game: &mut Game, seconds: f32) {
    for _ in 0..(seconds * 60.0) as usize {
        game.tick(&IDLE, 1.0 / 60.0);
    }
}

/// Everybody on this side of the sound: there is another game over there.
fn here(game: &Game) -> impl Iterator<Item = &people::Resident> {
    game.people.iter().filter(|p| p.door.y < island::sound::SHORE)
}

#[test]
fn the_pitch_is_open_dry_ground_with_a_ball_on_it() {
    let game = crate::new_game();
    let pitches = island::pitches(&game.world);
    assert_eq!(pitches.len(), 2, "one on either side of the sound");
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
fn the_children_celebrate_the_last_goal_then_take_a_break() {
    let (mut game, _) = green(15.4);
    let mut most = 0;
    for _ in 0..150 {
        run(&mut game, 1.0);
        most = most.max(here(&game).filter(|p| p.game.is_some()).count());
        if game.kickabouts.all[0].score.iter().sum::<u32>() == 3 {
            break;
        }
    }
    let play = &game.kickabouts.all[0];
    assert_eq!(most, 6);
    assert_eq!(play.score.iter().sum::<u32>(), 3);
    assert_eq!(play.rover_goals, 0);
    run(&mut game, 0.5);
    assert!(here(&game).any(|p| p.game.is_some() && matches!(p.doing, Doing::Cheering(_))));
    run(&mut game, 8.0);
    assert!(here(&game).all(|p| p.game.is_none()), "still playing after the third goal");
}

#[test]
fn a_goal_is_a_party_for_one_side_and_the_end_of_the_world_for_one_of_the_other() {
    let (mut game, _) = green(15.4);
    let mut goals = 0;
    for _ in 0..60 * 90 {
        let score = game.kickabouts.all[0].score;
        game.tick(&IDLE, 1.0 / 60.0);
        let Some(side) = (0..2).find(|&s| game.kickabouts.all[0].score[s] > score[s]) else { continue };
        goals += 1;
        let doing = |mine: bool| here(&game).filter(move |p| p.game.is_some_and(|g| (g.side == side) == mine)).map(|p| p.doing);
        assert!(!doing(true).any(|d| matches!(d, Doing::Sunk(_))) && !doing(false).any(|d| matches!(d, Doing::Cheering(_))));
        // Whoever is flat on their back already is let off.
        assert!(doing(false).filter(|d| matches!(d, Doing::Sunk(_))).count() <= 1);
        assert!(doing(true).any(|d| matches!(d, Doing::Cheering(_))));
        if doing(false).any(|d| matches!(d, Doing::Sunk(_))) {
            run(&mut game, 3.0);
            assert!(!here(&game).any(|p| matches!(p.doing, Doing::Sunk(t) if t > 2.6)), "still down there");
            return;
        }
    }
    panic!("nobody minded any of {goals} goals");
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
    // By lamplight, until half past nine.
    let (mut game, _) = green(21.3);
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
    for _ in 0..180 {
        game.tick(&Controls { throttle: 1.0, ..IDLE }, 1.0 / 60.0);
    }
    assert_eq!(game.kickabouts.all[0].rover_goals, 1, "no goal: {:?}", game.items[ball].pos);

    // A new build lists both the pitches and the balls in another order.
    let score = game.kickabouts.all[0].score;
    game.kickabouts.all.reverse();
    game.items.reverse();
    let (mut open, exact) = reopen(&snapshot(&game).unwrap()).unwrap();
    assert!(!exact);
    run(&mut open, 0.1);
    let play = open.kickabouts.with(&open.items, ball).unwrap();
    assert_eq!((play.score, play.rover_goals), (score, 1));
    open.clock += 86_400.0;
    run(&mut open, 0.1);
    assert_eq!(open.kickabouts.all[0].rover_goals, 0);
}

#[test]
fn a_ball_at_sea_stays_afloat_across_high_water() {
    let (mut game, ball) = green(9.5);
    run(&mut game, 1.0);
    // Off the end of the jetty, some time before a tide in daylight.
    game.items[ball].stand(Vec3::new(2644.0, 0.0, 2600.0), Default::default());
    run(&mut game, 14.0);
    let afloat = game.items[ball].pos;
    assert!(!game.items[ball].carried && afloat.y > -0.3 && afloat.z > 2560.0, "not still floating there: {afloat}");
    let light = |t: &f64| (9.5..16.0).contains(&(t.rem_euclid(86_400.0) / 3600.0));
    game.clock = (0..40).map(tango_core::tide::high).find(|t| *t > game.clock && light(t)).unwrap() - 30.0;
    run(&mut game, 2.0);
    let at = game.items[ball].pos;
    assert!(!game.items[ball].carried && at.distance(afloat) < 5.0, "at {at}");
}

#[test]
fn one_left_out_of_sight_stays_where_it_was_left() {
    let (mut game, ball) = green(11.0);
    let there = Vec3::new(2400.0, game.world.height(2400.0, 2400.0) + 0.12, 2400.0);
    assert!(there.y > 1.0, "that is in the sea");
    game.items[ball].stand(there, Default::default());
    // It has a hill to roll down first.
    run(&mut game, 40.0);
    let lies = game.items[ball].pos;
    game.clock += 2.0 * 86_400.0;
    run(&mut game, 20.0);
    assert!(game.items[ball].pos.distance(lies) < 1.0, "it went by itself to {}", game.items[ball].pos);
}

#[test]
fn no_ball_no_game_until_it_comes_back() {
    let (mut game, ball) = green(15.4);
    run(&mut game, 5.0);
    assert!(here(&game).any(|p| p.doing == Doing::Football));
    // Onto the rack, and away.
    let spot = game.kickabouts.all[0].pitch.centre;
    let home = Vec3::new(spot.x, game.world.height(spot.x, spot.y) + 0.12, spot.y);
    game.place_rover(home.xz() + Vec2::new(70.0, -5.0), 0.0);
    game.items[ball].pos = tango_core::cargo::rack_centre(&game.rover) + Vec3::Y * 0.12;
    game.items[ball].vel = Vec3::ZERO;
    run(&mut game, 15.0);
    assert!(game.kickabouts.all[0].lost());
    assert!(!here(&game).any(|p| p.doing == Doing::Football), "playing without a ball");
    let at = game.kickabouts.all[0].pitch.centre;
    assert!(game.people.iter().any(|p| p.doing == Doing::At(people::Act::Football) && p.at().distance(at) < 12.0), "somebody waits for it");
    // A fresh gathering after an upgrade should not bring everybody
    // out for a game at an empty pitch.
    game.items.reverse();
    let (open, exact) = reopen(&snapshot(&game).unwrap()).unwrap();
    game.items.reverse();
    assert!(!exact && open.kickabouts.all[0].lost());
    assert!(!here(&open).any(|p| p.doing == Doing::At(people::Act::Football)));

    game.place_rover(home.xz() + Vec2::new(3.0, 0.0), 0.0);
    game.items[ball].pos = home;
    game.items[ball].vel = Vec3::ZERO;
    run(&mut game, 20.0);
    // The rover that brought it may be worth a look first.
    let back = (0..25).find(|_| {
        run(&mut game, 1.0);
        here(&game).any(|p| p.doing == Doing::Football)
    });
    let there: Vec<_> = game.people.iter().filter(|p| p.at().distance(at) < 25.0).map(|p| (p.name, p.doing)).collect();
    println!("playing again {back:?} s on");
    assert!(back.is_some(), "they have it back and are not playing: {there:?}");
}
