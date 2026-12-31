// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A board on two ropes, who comes for a go on it, and what a push does
//! (`swing.rs`, `island/swing.rs`).

use super::save::resume;
use crate::new_game;
use tango_core::cargo::ItemKind;
use tango_core::chompy::Task;
use tango_core::game::Game;
use tango_core::game::save::snapshot;
use tango_core::glam::{Quat, Vec2, Vec3, Vec3Swizzles};
use tango_core::island::swing::{Hung, OUT, UNDER};
use tango_core::people::news::Deed;
use tango_core::people::{Doing, heading_to};
use tango_core::rover::Controls;
use tango_core::swing::{LOSES, Leg};

/// A dry morning, with the rover well out of it.
fn morning() -> Game {
    let mut game = new_game();
    game.place_rover(Vec2::new(2300.0, 2300.0), 0.0);
    game.force_sky(Some(tango_core::weather::Sky::FAIR));
    game.clock = (3.0 * 24.0 + 10.0) * 3600.0;
    game.gather();
    game.look_up();
    game
}

fn wait(game: &mut Game, seconds: f32) {
    for _ in 0..(seconds * 60.0) as usize {
        game.tick(&Controls::default(), 1.0 / 60.0);
    }
}

fn until(game: &mut Game, most: f32, what: &str, mut so: impl FnMut(&Game) -> bool) {
    for _ in 0..(most * 20.0) as usize {
        if so(game) {
            return;
        }
        game.tick(&Controls::default(), 0.05);
    }
    let going: Vec<_> = game.swing.goers.iter().map(|g| (game.people[g.who].name, game.people[g.who].doing, game.people[g.who].at() - UNDER, g.leg)).collect();
    panic!("not {what} after {most} s: {} {} {going:?}", game.swing.angle, game.swing.rate);
}

fn hung(game: &Game) -> Hung {
    game.works.iter().find_map(|w| w.hangs).unwrap()
}

/// Up the hill from the seat, nose to it, this far from under it.
fn park_behind(game: &mut Game, far: f32) {
    game.place_rover(UNDER - OUT.xz() * far, heading_to(OUT.xz()));
    wait(game, 0.5);
}

#[test]
fn a_board_dropped_over_the_ropes_hangs_there_and_swings() {
    let mut game = morning();
    let hung = hung(&game);
    let loose = game.items.iter().position(|it| it.kind == ItemKind::Plank && !it.carried).unwrap();
    game.items[loose].stand(hung.seat(0.0) + Vec3::new(0.2, 0.25, -0.15), Quat::from_rotation_y(0.7));
    until(&mut game, 5.0, "hung", |g| g.swing.board == Some(loose));
    until(&mut game, 5.0, "swinging", |g| g.swing.angle.abs() > 0.03);
    assert!(hung.holds(game.items[loose].pos), "{}", game.items[loose].pos);
    // There and back is as long as it ought to be for ropes like that.
    game.swing.goers.clear();
    (game.swing.angle, game.swing.rate) = (0.3, 0.0);
    let mut t = 0.0;
    until(&mut game, 8.0, "over", |g| {
        t += 0.05;
        g.swing.rate > 0.0 && t > 0.5
    });
    assert!((t - std::f32::consts::PI * (hung.long / 9.81).sqrt()).abs() < 0.2, "{t}");
}

#[test]
fn children_who_see_it_come_for_a_go_and_somebody_pushes() {
    let mut game = morning();
    wait(&mut game, 6.0);
    assert!(game.swing.knows.is_empty() && game.swing.goers.is_empty(), "there is nothing to sit on");
    assert!(game.mend_the_swing());
    until(&mut game, 120.0, "ridden", |g| g.swing.goers.iter().any(|g| matches!(g.leg, Leg::Riding(_))));
    let (mut most, mut pushed, mut flew) = (0.0f32, false, false);
    let long = hung(&game).long;
    until(&mut game, 240.0, "pushed and let go of", |g| {
        most = most.max(g.swing.reach(long));
        pushed |= g.swing.goers.iter().any(|g| matches!(g.leg, Leg::Pushing(t) if t > 4.0));
        flew |= g.swing.goers.iter().any(|g| matches!(g.leg, Leg::Flying(..)));
        for q in g.swing.goers.iter().map(|q| &g.people[q.who]) {
            assert!(q.body.is_none_or(|b| b.is_finite() && b.head().y > q.pos.y), "{}", q.name);
        }
        pushed && flew
    });
    assert!((0.45..LOSES).contains(&most), "{most}");
    until(&mut game, 200.0, "been", |g| g.swing.been.len() >= 3);
    let been = game.swing.been.clone();
    assert!(been.iter().all(|&i| game.people[i].news.iter().any(|n| n.deed == Deed::Swung)));
    // Not one of them is still at it in the dark.
    game.clock = (3.0 * 24.0 + 21.2) * 3600.0;
    until(&mut game, 90.0, "gone home", |g| g.swing.goers.is_empty());
    assert!(game.people.iter().all(|p| p.doing != Doing::Swinging));
}

#[test]
fn whoever_jumps_off_gets_out_of_the_way_and_more_often_than_not_lands_on_their_feet() {
    let mut game = morning();
    game.mend_the_swing();
    let (mut jumps, mut falls, mut off) = (0, 0, None::<usize>);
    let mut goes = std::collections::BTreeSet::new();
    for _ in 0..(420 * 20) {
        game.tick(&Controls::default(), 0.05);
        for g in &game.swing.goers {
            match g.leg {
                Leg::Flying(..) => off = Some(g.who),
                Leg::Riding(_) => _ = goes.insert(g.who),
                _ => {}
            }
        }
        if let Some(who) = off.filter(|&w| !game.swing.goers.iter().any(|g| g.who == w && matches!(g.leg, Leg::Flying(..)))) {
            (jumps, off) = (jumps + 1, None);
            for _ in 0..30 {
                game.tick(&Controls::default(), 0.05);
                if matches!(game.people[who].doing, Doing::Sprawled(_)) {
                    falls += 1;
                    break;
                }
            }
        }
        let under = |g: &&tango_core::swing::Goer| g.leg == Leg::Waiting && game.people[g.who].doing == Doing::At(tango_core::people::Act::Swing);
        for g in game.swing.goers.iter().filter(under) {
            assert!((game.people[g.who].at() - UNDER).x.abs() > 1.5, "{} waits in the way of it", game.people[g.who].name);
        }
    }
    eprintln!("{jumps} jumps, {falls} falls, {} had a go", goes.len());
    assert!(jumps >= 3 && falls * 2 < jumps && goes.len() >= 4, "{jumps} jumps, {falls} falls, {} had a go", goes.len());
}

#[test]
fn chompy_pushes_it_higher_if_he_minds_when() {
    let push = |well: bool| {
        let mut game = morning();
        game.people.clear();
        game.mend_the_swing();
        park_behind(&mut game, 1.45);
        let long = hung(&game).long;
        (game.swing.angle, game.swing.rate) = (0.0, 0.0);
        let (mut most, mut ready) = (0.0f32, true);
        for _ in 0..(24.0 * 60.0) as usize {
            let s = &game.swing;
            // As it turns to go away, or as it comes.
            let now = if well { s.rate > -0.05 && s.angle <= 0.02 } else { s.rate < -0.05 && s.angle < 0.12 };
            if now && ready && game.arm.chompy.task == Task::Rest {
                let eye = game.rover.pos + Vec3::Y - OUT * 2.4;
                if let Some(at) = game.swing_ahead(eye, (OUT - Vec3::Y * 0.19).normalize()) {
                    game.arm.chompy.start(Task::Miss(at));
                }
                ready = false;
            }
            ready |= if well { game.swing.angle > 0.03 } else { game.swing.rate > 0.0 };
            game.tick(&Controls { handbrake: true, ..Default::default() }, 1.0 / 60.0);
            most = most.max(game.swing.reach(long));
        }
        assert!(!game.rover.tipped());
        (most, game.swing.reach(long), game.rover.pos.xz() - UNDER)
    };
    let (well, badly) = (push(true), push(false));
    assert!(well.0 > 0.15 && well.0 > badly.1, "{well:?} {badly:?}");
}

#[test]
fn from_in_front_he_gets_them_by_the_shins() {
    let mut game = morning();
    game.mend_the_swing();
    until(&mut game, 160.0, "ridden", |g| g.swing.goers.iter().any(|g| matches!(g.leg, Leg::Riding(t) if t > 1.0)));
    game.place_rover(UNDER + OUT.xz() * 1.45, heading_to(-OUT.xz()));
    // Just past the bottom of it, on the way back.
    (game.swing.angle, game.swing.rate) = (0.0, -0.05);
    let eye = game.rover.pos + Vec3::Y + OUT * 2.4;
    let at = game.swing_ahead(eye, (-OUT - Vec3::Y * 0.19).normalize()).expect("they are right there");
    game.arm.chompy.start(Task::Miss(at));
    let mut back = 0.0f32;
    for _ in 0..60 {
        game.tick(&Controls { handbrake: true, ..Default::default() }, 1.0 / 60.0);
        back = back.min(game.swing.rate);
    }
    assert!(back < -0.12, "{back}");
}

#[test]
fn a_rover_under_it_stops_it_and_feels_it() {
    let mut game = morning();
    game.people.clear();
    game.mend_the_swing();
    park_behind(&mut game, 0.8);
    (game.swing.angle, game.swing.rate) = (0.7, 0.0);
    let from = game.rover.pos;
    let long = hung(&game).long;
    until(&mut game, 5.0, "stopped", |g| g.swing.reach(long) < 0.35);
    wait(&mut game, 1.0);
    assert!(game.rover.pos.distance(from) > 0.005, "it did not feel a thing");
    assert!(game.rover.pos.distance(from) < 3.0 && game.rover.pos.is_finite());
}

#[test]
fn too_high_and_they_come_off_it_and_get_up_again() {
    let mut game = morning();
    game.mend_the_swing();
    until(&mut game, 160.0, "ridden", |g| g.swing.goers.iter().any(|g| matches!(g.leg, Leg::Riding(t) if t > 1.0)));
    let who = game.swing.goers.iter().find(|g| matches!(g.leg, Leg::Riding(_))).unwrap().who;
    (game.swing.angle, game.swing.rate) = (0.0, 2.1);
    until(&mut game, 4.0, "off", |g| matches!(g.people[who].doing, Doing::Sprawled(_)));
    until(&mut game, 14.0, "up", |g| g.people[who].body.is_none());
    assert!(game.people[who].news.rover() != Some(false), "nobody pushed them");
    until(&mut game, 5.0, "had enough", |g| !g.swing.busy(who));
}

#[test]
fn a_go_on_it_goes_on_after_a_save() {
    let mut game = morning();
    game.mend_the_swing();
    until(&mut game, 160.0, "ridden", |g| g.swing.goers.iter().any(|g| matches!(g.leg, Leg::Riding(t) if t > 3.0)));
    let mut back = resume(&snapshot(&game).unwrap()).unwrap();
    wait(&mut game, 4.0);
    wait(&mut back, 4.0);
    assert_eq!((game.swing.angle, game.swing.rate), (back.swing.angle, back.swing.rate));
    assert_eq!(back.swing.board, game.swing.board);
}
