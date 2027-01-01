// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Leaving the ground, and what people make of it (`leaps.rs`).

use crate::new_game;
use super::save::resume;
use tango_core::game::save::snapshot;
use tango_core::game::{Driver, Game};
use tango_core::glam::{Vec2, Vec3Swizzles};
use tango_core::people::news::Deed;
use tango_core::people::{Act, Doing, heading_to};
use tango_core::rover::Controls;
use tango_core::weather::Sky;
use tango_core::world::heap::Heap;

/// A dry afternoon, and the rover at the far end of the grass.
fn afternoon() -> (Game, Heap) {
    let mut game = new_game();
    game.force_sky(Some(Sky::FAIR));
    let heap = game.world.heaps[0];
    line_up(&mut game, &heap, 45.0);
    (game, heap)
}

fn line_up(game: &mut Game, heap: &Heap, run: f32) {
    game.place_rover(heap.top - heap.way * run, heading_to(heap.way));
}

/// Flat out up it and over, with nothing but the throttle and the wheel.
fn over(game: &mut Game, heap: &Heap, pace: f32) {
    let mut driver = Driver::along(vec![heap.top - heap.way * 8.0, heap.top + heap.way * 60.0], pace);
    for _ in 0..600 {
        let input = driver.controls(&game.rover);
        game.tick(&input, 1.0 / 30.0);
        if (game.rover.pos.xz() - heap.top).dot(heap.way) > 12.0 {
            break;
        }
    }
    wait(game, 1.5);
}

fn wait(game: &mut Game, seconds: f32) {
    for _ in 0..(seconds * 20.0) as usize {
        game.tick(&Controls::default(), 0.05);
    }
}

fn until(game: &mut Game, most: f32, what: &str, so: impl Fn(&Game) -> bool) {
    for _ in 0..(most * 2.0) as usize {
        if so(game) {
            return;
        }
        wait(game, 0.5);
    }
    let out: Vec<_> = game.people.iter().filter(|p| p.outdoors()).map(|p| (p.name, p.doing, p.at(), p.drawn)).collect();
    panic!("not {what} after {most} s: {:?} {out:?}", game.leaps);
}

/// Somebody grown up with nothing to do, stood by where it will come down.
fn onlooker(game: &mut Game, heap: &Heap) -> usize {
    let who = game.people.iter().position(|p| !p.young && p.doing == Doing::Indoors && p.drawn.is_none() && p.carrying.is_none() && p.door.distance(heap.top) < 100.0).unwrap();
    let world = game.world.clone();
    let p = &mut game.people[who];
    p.stand_at(&world, heap.top + heap.way * 8.0 + heap.way.perp() * 7.0);
    p.heading = heading_to(heap.top - p.at());
    who
}

#[test]
fn the_heap_by_the_jetty_is_good_for_a_leap_and_a_slow_climb_is_not() {
    let (mut game, heap) = afternoon();
    let world = game.world.clone();
    assert!(world.off_road(heap.top.x, heap.top.y, 2.5), "it is on the road");
    for k in 0..55 {
        let p = heap.top - heap.way * k as f32;
        let clear = world.obstacles_near(p.x, p.y).all(|o| o.centre.xz().distance(p) > 2.0 + o.half.x.max(o.half.z));
        assert!(clear && world.dry(p.x, p.y), "the run up to it is blocked {k} m back");
    }
    over(&mut game, &heap, 2.0);
    assert_eq!(game.leaps.last, None);
    line_up(&mut game, &heap, 45.0);
    over(&mut game, &heap, 14.0);
    let leap = game.leaps.last.expect("it never left the ground");
    assert!(!leap.flop && leap.long > 5.0 && leap.long < 12.0, "{leap:?}");
}

#[test]
fn whoever_sees_it_cheers_and_somebody_puts_a_stake_there() {
    let (mut game, heap) = afternoon();
    let who = onlooker(&mut game, &heap);
    wait(&mut game, 0.1);
    over(&mut game, &heap, 14.0);
    let leap = game.leaps.last.unwrap();
    assert!(leap.seen > 0, "nobody saw {leap:?}");
    let p = &game.people[who];
    assert!(matches!(p.doing, Doing::Cheering(_)), "{:?}", p.doing);
    assert!(p.news.iter().any(|n| n.deed == Deed::Flew));
    game.place_rover(Vec2::new(2300.0, 2300.0), 0.0);
    until(&mut game, 120.0, "staked", |g| !g.leaps.stakes.is_empty());
    let stake = game.leaps.stakes[0];
    assert_eq!(stake.long, leap.long);
    assert!(stake.at.distance(leap.to.xz()) < 4.0, "{stake:?} is not where it came down");
    until(&mut game, 10.0, "on their way home", |g| g.leaps.pacing.is_none());
    assert_eq!(game.people[who].drawn, None);
}

#[test]
fn a_shorter_one_leaves_the_stake_where_it_is_and_a_longer_one_moves_it() {
    let (mut game, heap) = afternoon();
    let mut longs = Vec::new();
    for pace in [8.5, 7.5, 14.0] {
        onlooker(&mut game, &heap);
        line_up(&mut game, &heap, 45.0);
        over(&mut game, &heap, pace);
        until(&mut game, 200.0, "measured", |g| g.leaps.pacing.is_none());
        assert_eq!(game.leaps.stakes.len(), 1);
        longs.push((game.leaps.last.unwrap().long, game.leaps.stakes[0].long));
    }
    assert!(longs[1].0 < longs[0].0 && longs[1].1 == longs[0].1, "{longs:?}");
    assert!(longs[2].0 > longs[0].0 && longs[2].1 == longs[2].0, "{longs:?}");
}

#[test]
fn with_nobody_looking_nothing_comes_of_it() {
    let (mut game, heap) = afternoon();
    // Before anybody is up.
    game.clock = (4.0 * 24.0 + 3.5) * 3600.0;
    game.gather();
    over(&mut game, &heap, 14.0);
    let leap = game.leaps.last.unwrap();
    assert_eq!(leap.seen, 0);
    assert!(game.leaps.pacing.is_none());
    assert!(!game.people.iter().any(|p| p.news.iter().any(|n| n.deed == Deed::Flew)));
}

#[test]
fn one_that_ends_on_its_side_is_laughed_at_and_not_measured() {
    let (mut game, heap) = afternoon();
    let who = onlooker(&mut game, &heap);
    let at = heap.top + heap.way * 1.0;
    game.place_rover(at, heading_to(heap.way));
    game.rover.pos.y += 2.0;
    let r = &mut game.rover;
    r.vel = r.forward() * 7.0;
    r.rot = tango_core::glam::Quat::from_axis_angle(r.forward(), 1.75) * r.rot;
    until(&mut game, 8.0, "a flop", |g| g.leaps.last.is_some());
    assert!(game.leaps.last.unwrap().flop);
    let p = &game.people[who];
    assert!(p.laughs().is_some(), "{:?}", p.doing);
    assert!(p.news.iter().any(|n| n.deed == Deed::Flopped));
    assert!(game.leaps.pacing.is_none() && game.leaps.stakes.is_empty());
    // And then somebody gives it a hand.
    until(&mut game, 60.0, "helped up", |g| !g.rover.tipped());
}

#[test]
fn people_who_have_heard_come_to_watch_and_go_home_again() {
    let (mut game, heap) = afternoon();
    onlooker(&mut game, &heap);
    over(&mut game, &heap, 14.0);
    until(&mut game, 200.0, "staked", |g| g.leaps.pacing.is_none() && !g.leaps.stakes.is_empty());
    let known = game.leaps.last.unwrap();
    line_up(&mut game, &heap, 25.0);
    // The word is round.
    let news = *game.people.iter().flat_map(|p| p.news.iter()).find(|n| n.deed == Deed::Flew).unwrap();
    let watching = |g: &Game| g.people.iter().filter(|p| p.act() == Some(Act::Watch)).count();
    until(&mut game, 90.0, "watched", |g| watching(g) > 0);
    for p in game.people.iter().filter(|p| p.act() == Some(Act::Watch)) {
        assert!(p.news.iter().any(|n| n.deed == Deed::Flew && n.at == news.at));
        assert!((p.at() - heap.top).dot(heap.way.perp()).abs() > 3.5, "{} stands in the way of {known:?}", p.name);
    }
    until(&mut game, 240.0, "bored", |g| g.people.iter().all(|p| p.drawn.is_none_or(|s| s.act != Act::Watch)));
}

#[test]
fn a_stake_and_whoever_is_seeing_to_one_are_in_the_save() {
    let (mut game, heap) = afternoon();
    onlooker(&mut game, &heap);
    over(&mut game, &heap, 14.0);
    assert!(game.leaps.pacing.is_some());
    let mut back = resume(&snapshot(&game).unwrap()).unwrap();
    until(&mut back, 200.0, "staked", |g| !g.leaps.stakes.is_empty());
    assert_eq!(back.leaps.stakes[0].long, game.leaps.last.unwrap().long);
    let again = resume(&snapshot(&back).unwrap()).unwrap();
    assert_eq!(again.leaps.stakes, back.leaps.stakes);
}

#[test]
fn a_standing_flip_gets_a_cheer_without_a_distance_stake() {
    use tango_core::cargo::ItemKind::SpringLeg;
    for correct in [false, true] {
        let (mut game, heap) = afternoon();
        let who = onlooker(&mut game, &heap);
        line_up(&mut game, &heap, 12.0);
        game.outfit(&[SpringLeg; 3]);
        wait(&mut game, 1.0);
        for _ in 0..60 {
            game.tick(&Controls { legs: true, ..Controls::IDLE }, 1.0 / 60.0);
        }
        // Here the slope leaves it just short of a full turn.
        wait(&mut game, 0.2);
        if correct {
            for _ in 0..4 {
                game.tick(&Controls { throttle: -1.0, ..Controls::IDLE }, 1.0 / 60.0);
            }
        }
        until(&mut game, 4.0, "a flip", |g| g.leaps.last.is_some());
        let jump = game.leaps.last.unwrap();
        assert!(jump.inverted && jump.long < 3.0 && jump.flop != correct, "{jump:?}");
        assert!(game.leaps.pacing.is_none());
        let p = &game.people[who];
        if correct {
            assert!(matches!(p.doing, Doing::Cheering(_)), "{:?}", p.doing);
        } else {
            assert!(p.laughs().is_some());
        }
    }
}
