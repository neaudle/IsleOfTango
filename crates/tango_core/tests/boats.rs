// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A boat that has been ashore too long, and what it takes to get it out again
//! (`boats.rs`, `island/slip.rs`).

use crate::new_game;
use super::save::resume;
use tango_core::boats::{Boat, HOLES, Leg};
use tango_core::cargo::ItemKind;
use tango_core::fishing::{Rod, Stage};
use tango_core::game::Game;
use tango_core::game::save::snapshot;
use tango_core::glam::{Quat, Vec2, Vec3, Vec3Swizzles};
use tango_core::people::news::Deed;
use tango_core::people::{Act, Doing};
use tango_core::rover::Controls;
use tango_core::world::Look;

/// The rover well out of it, and the weather holding.
fn at_hour(hour: f64) -> Game {
    let mut game = new_game();
    game.place_rover(Vec2::new(2300.0, 2300.0), 0.0);
    game.force_sky(Some(tango_core::weather::Sky::FAIR));
    game.clock = (3.0 * 24.0 + hour) * 3600.0;
    game.gather();
    game.look_up();
    game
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
    let p = &game.people[game.skipper(0).unwrap()];
    panic!("not {what} after {most} s: {:?} at {} {:?} {:?}, painted {}, {:?} at {}", b.crew, b.pos, b.shift, b.boards, b.paint, p.doing, p.at());
}

/// Ready to go, with whoever's it is on the spot.
fn ready(hour: f64) -> (Game, usize) {
    let mut game = at_hour(hour);
    let who = game.skipper(0).unwrap();
    game.mend_the_boat(0, HOLES.len(), 1.0);
    game.take_boat(0, who);
    let (world, at) = (game.world.clone(), game.people[who].drawn.unwrap().at);
    game.people[who].stand_at(&world, at + Vec2::new(0.6, 0.0));
    (game, who)
}

#[test]
fn its_owner_paints_it_and_nails_on_whatever_board_is_brought() {
    let mut game = at_hour(8.0);
    let who = game.skipper(0).unwrap();
    let pad = boat(&game).pos.xz();
    until(&mut game, 200.0, "being painted", |g| g.people[who].act() == Some(Act::Paint) && boat(g).paint > 0.02);
    for _ in 0..1200 {
        game.tick(&Controls::default(), 0.05);
    }
    assert!(boat(&game).boards.iter().all(Option::is_none), "it helped itself to the board that lies by it");
    // One comes on a rover.
    let board = game.items.iter().rposition(|it| it.kind == ItemKind::Plank && !it.carried && it.pos.xz().distance(pad) > 60.0).unwrap();
    game.place_rover(pad + Vec2::new(-5.0, -0.5), 0.0);
    let bed = game.rover.pos + Vec3::Y * 0.45;
    game.items[board].stand(bed, Quat::IDENTITY);
    until(&mut game, 120.0, "wearing the one that was brought", |g| boat(g).boards.contains(&Some(board)));
    assert!(boat(&game).helped, "and the rover brought it");
    assert!(game.items[board].carried && game.boats.has(board));
    // It is all still there after a night's sleep of ours.
    let back = resume(&snapshot(&game).unwrap()).unwrap();
    assert_eq!(boat(&back).boards, boat(&game).boards);
}

#[test]
fn a_sound_one_is_turned_over_shoved_out_fished_from_and_brought_home() {
    let (mut game, who) = ready(6.0);
    let pad = boat(&game).pos.xz();
    let ashore = |g: &Game| g.world.obstacles_near(pad.x, pad.y).any(|o| o.look == Look::Hull);
    assert!(ashore(&game));
    until(&mut game, 30.0, "being shoved", |g| leg(g) == Some(Leg::Shoving));
    assert!(boat(&game).upright && !ashore(&game));
    until(&mut game, 60.0, "afloat", |g| leg(g) == Some(Leg::Out));
    let over = |g: &Game| g.world.tide() - g.world.height(boat(g).pos.x, boat(g).pos.z);
    assert!(over(&game) > 0.14, "in {} m", over(&game));
    assert!(game.people[who].news.iter().any(|n| n.deed == Deed::Launched && n.who == who));
    // Out there it goes by the oars, and never over ground it would touch.
    for _ in 0..600 {
        game.tick(&Controls::default(), 0.05);
        assert!(over(&game) > 0.14);
        let p = &game.people[who];
        assert!(p.doing == Doing::Boating && p.pos.distance(boat(&game).pos) < 1.0);
        assert!(p.body.unwrap().is_finite() && p.body.unwrap().pelvis().y > game.world.tide());
        for board in boat(&game).boards.into_iter().flatten() {
            assert!(game.items[board].pos.distance(boat(&game).pos) < 1.5, "its boards go with it");
        }
    }
    assert!(boat(&game).pace > 0.5, "{}", boat(&game).pace);
    // Half way out, it goes on from there.
    let mut back = resume(&snapshot(&game).unwrap()).unwrap();
    assert_eq!((leg(&back), boat(&back).pos), (leg(&game), boat(&game).pos));
    back.tick(&Controls::default(), 0.05);
    assert!(!ashore(&back));
    until(&mut game, 240.0, "fishing", |g| g.people[who].rod.is_some_and(|r| r.stage == Stage::Waiting));
    until(&mut game, 400.0, "on", |g| g.people[who].rod.is_some_and(|r| r.fights()));
    // A fight goes on from where it was saved as well.
    let mut again = resume(&snapshot(&game).unwrap()).unwrap();
    for _ in 0..100 {
        game.tick(&Controls::default(), 0.05);
        again.tick(&Controls::default(), 0.05);
    }
    assert!(snapshot(&game).unwrap() == snapshot(&again).unwrap());
    until(&mut game, 700.0, "in with one", |g| boat(g).catch.is_some());
    let fish = boat(&game).catch.unwrap();
    let catch = game.pasts.of_item(fish).next().unwrap();
    assert_eq!(catch.by, tango_core::pasts::Hand::Person(who));
    assert_eq!(catch.event, tango_core::pasts::Event::Caught);
    until(&mut game, 900.0, "on the way home", |g| matches!(leg(g), Some(Leg::Back(_))));
    until(&mut game, 300.0, "ashore again", |g| leg(g).is_none());
    assert!(ashore(&game) && boat(&game).pos.xz().distance(pad) < 0.1 && boat(&game).trips == 1);
    assert!(game.people[who].pos.y > 1.0 && game.people[who].body.is_none());
    assert!(!game.items[fish].carried || game.people[who].carrying == Some(fish), "the fish is out of it");
    until(&mut game, 200.0, "supper", |g| Game::is_uncaught(&g.items[fish]));
}

#[test]
fn a_rover_in_the_way_is_waited_for_and_rain_sends_it_home() {
    let (mut game, who) = ready(6.0);
    let pad = boat(&game).pos.xz();
    until(&mut game, 30.0, "being shoved", |g| leg(g) == Some(Leg::Shoving));
    game.place_rover(pad + Vec2::new(0.0, 3.0), 0.0);
    until(&mut game, 6.0, "stopped", |g| boat(g).pace.abs() < 0.01);
    let at = boat(&game).pos;
    for _ in 0..100 {
        game.tick(&Controls::default(), 0.05);
    }
    assert!(boat(&game).pos.distance(at) < 0.05);
    game.place_rover(Vec2::new(2300.0, 2300.0), 0.0);
    until(&mut game, 60.0, "afloat", |g| leg(g) == Some(Leg::Out));
    game.force_sky(Some(tango_core::weather::Sky { rain: 0.9, ..tango_core::weather::Sky::FAIR }));
    until(&mut game, 10.0, "turning back", |g| matches!(leg(g), Some(Leg::Back(_))));
    until(&mut game, 120.0, "ashore", |g| leg(g).is_none());
    assert!(game.people[who].rod.is_none_or(|r: Rod| r.stage == Stage::Slung));
    // Put to another hour in the middle of anything, everybody is home and so is the boat.
    game.force_sky(Some(tango_core::weather::Sky::FAIR));
    game.take_boat(0, who);
    until(&mut game, 90.0, "out", |g| leg(g) == Some(Leg::Out));
    game.gather();
    assert!(leg(&game).is_none() && !game.people[who].outdoors() && boat(&game).pos.xz().distance(pad) < 0.1);
}
