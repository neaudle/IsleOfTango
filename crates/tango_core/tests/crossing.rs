// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Getting over the sound and what it takes (`crossing.rs`, `people/guest.rs`).

use super::save::resume;
use crate::new_game;
use tango_core::boats::{Boat, Leg};
use tango_core::cargo::ItemKind;
use tango_core::game::Game;
use tango_core::game::save::snapshot;
use tango_core::glam::{Quat, Vec2, Vec3, Vec3Swizzles};
use tango_core::people::{Doing, heading_to};
use tango_core::people::news::Deed;
use tango_core::rover::Controls;
use tango_core::weather::Sky;
use tango_core::world::Look;

/// The boat sound and out once, with or without its engine, and whose it is.
fn at_hour(hour: f64, engine: bool) -> (Game, usize) {
    let mut game = new_game();
    game.place_rover(Vec2::new(2300.0, 2300.0), 0.0);
    game.force_sky(Some(Sky::FAIR));
    game.clock = (3.0 * 24.0 + hour) * 3600.0;
    game.gather();
    game.look_up();
    game.engine_the_boat(0, engine);
    let who = game.skipper(0).unwrap();
    (game, who)
}

fn boat(game: &Game) -> &Boat {
    &game.boats.all[0]
}

fn leg(game: &Game) -> Option<Leg> {
    boat(game).crew.map(|c| c.leg)
}

fn until(game: &mut Game, most: f32, what: &str, so: impl Fn(&Game) -> bool) {
    for _ in 0..(most * 10.0) as usize {
        if so(game) {
            return;
        }
        for _ in 0..2 {
            game.tick(&Controls::default(), 0.05);
        }
    }
    let b = boat(game);
    panic!("not {what} after {most} s: {:?} with {:?} at {}, abroad {}", b.crew, b.mate.map(|m| m.who), b.pos, b.abroad);
}

/// Whether there is a boat to walk into there.
fn hull(game: &Game, at: Vec2) -> bool {
    game.world.obstacles_near(at.x, at.y).any(|o| o.look == Look::Hull && o.centre.xz().distance(at) < 1.0)
}

#[test]
fn an_engine_that_is_brought_is_hung_on_the_boat() {
    let (mut game, who) = at_hour(9.0, false);
    let engine = game.items.iter().position(|it| it.kind == ItemKind::Engine).unwrap();
    let pad = boat(&game).pos.xz();
    assert!(game.items[engine].pos.xz().distance(pad) > 500.0, "it is a drive away");
    // Whoever stops at the gate is shown what it wants.
    let (door, by) = (game.people[who].door, game.waits_at(game.people[who].house.unwrap()));
    let at = by + (by - door).normalize() * 3.0;
    game.place_rover(at, heading_to(door - at));
    crate::asking::ask(&mut game, who);
    until(&mut game, 90.0, "asked for", |g| g.people.iter().any(|p| p.plea.is_some_and(|a| a.what == ItemKind::Engine)));
    until(&mut game, 60.0, "done asking", |g| g.asking.now.is_none());
    game.place_rover(pad + Vec2::new(-5.0, -0.5), 0.0);
    let bed = game.rover.pos + Vec3::Y * 0.45;
    game.items[engine].stand(bed, Quat::IDENTITY);
    until(&mut game, 120.0, "hung on", |g| boat(g).engine == Some(engine));
    assert!(game.items[engine].carried && game.boats.has(engine));
    assert_eq!(game.people[who].news.rover(), Some(true), "and thanks for it");
    assert!(game.items[engine].pos.distance(boat(&game).pos) < 3.0);
}

#[test]
fn two_go_over_the_sound_and_stay_with_somebody_there() {
    let (mut game, who) = at_hour(7.0, true);
    let mate = game.people.iter().position(|p| p.name == "Hedda").unwrap();
    let (home, own) = (boat(&game).pos.xz(), game.people[mate].house);
    game.go_over(0, who, Some(mate));
    let world = game.world.clone();
    for i in [who, mate] {
        let at = game.people[i].drawn.unwrap().at;
        game.people[i].stand_at(&world, at + Vec2::new(0.6, 0.0));
    }
    until(&mut game, 90.0, "under way", |g| leg(g) == Some(Leg::Crossing(1)));
    let mut steps = 0;
    while !boat(&game).abroad {
        for _ in 0..2 {
            game.tick(&Controls::default(), 0.05);
        }
        let b = boat(&game);
        assert!(game.world.tide() - game.world.height(b.pos.x, b.pos.z) > 0.3, "aground at {}", b.pos);
        for i in [who, mate] {
            let p = &game.people[i];
            assert!(p.doing == Doing::Boating && p.pos.distance(b.pos) < 1.8 && p.body.unwrap().is_finite());
        }
        assert!(game.items[b.engine.unwrap()].pos.distance(b.pos) < 3.0);
        steps += 1;
        assert!(steps < 4000, "still out at {}", b.pos);
        if steps == 600 {
            // Half way over is as good a place to stop as any.
            let mut again = resume(&snapshot(&game).unwrap()).unwrap();
            for _ in 0..100 {
                game.tick(&Controls::default(), 0.05);
                again.tick(&Controls::default(), 0.05);
            }
            assert!(snapshot(&again).unwrap() == snapshot(&game).unwrap());
        }
    }
    until(&mut game, 200.0, "ashore over there", |g| matches!(leg(g), Some(Leg::Visiting(_))));
    let lies = boat(&game).pos.xz();
    assert!(lies.distance(home) > 900.0);
    assert!(hull(&game, lies) && !hull(&game, home));
    for i in [who, mate] {
        let p = &game.people[i];
        assert!(p.guest.is_some() && p.door.y > 3400.0 && p.lives_at() != p.house);
        assert!(p.news.iter().any(|n| n.deed == Deed::Crossed && n.who == i));
    }
    assert_eq!(game.people[mate].lives_at(), own);
    assert_eq!(game.skipper(0), Some(who), "it is still theirs");
    // Somebody over there hears of it, and nobody on this side does.
    let heard = |p: &tango_core::people::Resident| p.news.iter().any(|n| n.deed == Deed::Crossed);
    until(&mut game, 400.0, "talked about over there", |g| g.people.iter().any(|p| p.guest.is_none() && p.door.y > 3400.0 && heard(p)));
    assert!(game.people.iter().all(|p| p.door.y > 3400.0 || !heard(p)));
    // They are all where they were after a night's sleep of ours.
    let back = resume(&snapshot(&game).unwrap()).unwrap();
    assert!(back.people[mate].house == game.people[mate].house && boat(&back).abroad && hull(&back, lies));
    until(&mut game, 900.0, "home", |g| leg(g).is_none() && !boat(g).abroad);
    assert!(boat(&game).pos.xz().distance(home) < 0.1 && hull(&game, home) && !hull(&game, lies));
    assert!(game.people[who].guest.is_none() && game.people[who].house == game.people[who].lives_at());
    assert!(game.people[mate].guest.is_some(), "they have only just got there");
}

#[test]
fn nobody_goes_over_without_an_engine_or_in_a_blow() {
    let (mut game, _) = at_hour(9.0, false);
    let goes = |g: &mut Game| {
        (0..1200).any(|_| {
            g.tick(&Controls::default(), 0.05);
            boat(g).over
        })
    };
    assert!(!goes(&mut game));
    game.gather();
    game.engine_the_boat(0, true);
    game.force_sky(Some(Sky { rain: 0.9, wind: Vec2::new(14.0, 0.0), ..Sky::FAIR }));
    assert!(!goes(&mut game));
    game.force_sky(Some(Sky::FAIR));
    game.look_up();
    assert!(goes(&mut game), "and then they do");
    // The clock put on in the middle of it has everybody home.
    game.gather();
    assert!(leg(&game).is_none() && !boat(&game).over && boat(&game).mate.is_none());
}
