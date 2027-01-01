// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Being taken to see a view: who comes out for it, what they do there and what
//! comes of it.

use super::save::resume;
use crate::new_game;
use tango_core::game::save::snapshot;
use tango_core::game::{Driver, Game};
use tango_core::glam::{Vec2, Vec3Swizzles};
use tango_core::outings::Stage;
use tango_core::people::news::{Deed, News};
use tango_core::people::{Act, Doing, heading_to};
use tango_core::rover::Controls;
use tango_core::trailer::Trailer;

const IDLE: Controls = Controls { throttle: 0.0, steer: 0.0, handbrake: false, jets: false };

fn fair() -> Game {
    let mut game = new_game();
    // Nobody is away at the swing, or sitting down somewhere.
    game.swing.hung = None;
    game.sitting.places.iter_mut().for_each(|p| p.seats.clear());
    game.force_sky(Some(tango_core::weather::Sky::FAIR));
    game
}

fn named(game: &Game, name: &str) -> usize {
    game.people.iter().position(|p| p.name == name).unwrap()
}

/// Stood on the road outside where somebody lives.
fn outside(game: &mut Game, who: usize, trailer: bool) {
    let door = game.people[who].door;
    let way = game.world.route(door, Vec2::new(2946.0, 2269.0));
    game.place_rover(way[1], heading_to(way[2] - way[1]));
    if trailer {
        game.trailer = Some(Trailer::behind(&game.world, &game.rover));
    }
}

fn until(game: &mut Game, seconds: f32, what: &str, mut done: impl FnMut(&Game) -> bool) {
    for _ in 0..(seconds * 30.0) as usize {
        if done(game) {
            return;
        }
        game.tick(&IDLE, 1.0 / 30.0);
    }
    panic!("never {what}: {:?}, {:?}", game.outings.now, game.outings.now.map(|o| (game.people[o.who].name, game.people[o.who].doing, game.people[o.who].pos, game.people[o.who].crouch)));
}

/// With the rover and the trailer at the end of the road to what they want to see, and them on foot beside it.
fn put_down(game: &mut Game, who: usize) -> Vec2 {
    let view = game.would_see(who).unwrap();
    let way = game.world.route(tango_core::island::START, view.stand);
    // The way ends at the bench itself, which is no place to park.
    let short: Vec<Vec2> = way.into_iter().filter(|p| p.distance(view.stand) > 12.0).collect();
    let [.., before, end] = short[..] else { panic!("no road to {}", view.name) };
    game.place_rover(end, heading_to(end - before));
    game.trailer = Some(Trailer::behind(&game.world, &game.rover));
    let world = game.world.clone();
    game.people[who].stand_at(&world, end + (end - before).normalize().perp() * 2.4);
    game.send_out(who, view);
    view.seat.xz()
}

#[test]
fn there_is_somewhere_to_go_and_everybody_can_sit_down_there() {
    let game = fair();
    let views = game.world.views();
    let names: Vec<&str> = views.iter().map(|v| v.name).collect();
    assert!(views.len() >= 6, "{names:?}");
    assert!(names.contains(&tango_core::island::SHOULDER), "{names:?}");
    // They do not all want the same.
    let mut wants: Vec<&str> = game.people.iter().enumerate().filter(|(_, p)| !p.young).filter_map(|(i, _)| game.would_see(i)).map(|v| v.name).collect();
    wants.sort();
    wants.dedup();
    assert!(wants.len() >= 3, "{wants:?}");
}

#[test]
fn somebody_comes_out_to_an_empty_trailer_and_is_taken_there() {
    let mut game = fair();
    let greta = named(&game, "Greta");
    outside(&mut game, greta, true);
    until(&mut game, 20.0, "hailed", |g| g.outings.now.is_some());
    let who = game.outings.now.unwrap().who;
    let mut heard = false;
    until(&mut game, 40.0, "aboard", |g| {
        assert!(g.asking.now.is_none(), "another request while collecting a passenger");
        if let Some(line) = &g.talk.now {
            assert_eq!(line.who, who);
            heard = true;
        }
        g.people[who].doing == Doing::Riding
    });
    assert!(heard, "the passenger got on without asking");
    let view = game.view_at(game.outings.now.unwrap().to).unwrap();
    assert!(game.atlas.knows(view.name));
    let mut driver = Driver::to(&game.world, &game.rover, view.stand, 7.0);
    for _ in 0..60 * 600 {
        if driver.arrived() || game.people[who].at().distance(view.stand) < 14.0 {
            break;
        }
        let input = driver.controls(&game.rover);
        game.tick(&input, 1.0 / 60.0);
        assert!(game.people[who].lift().is_some(), "{} came off on the way to {}: {:?}", game.people[who].name, view.name, game.people[who].doing);
    }
    until(&mut game, 90.0, "sat down", |g| g.people[who].act() == Some(Act::View) && g.people[who].crouch > 0.95);
    let body = game.people[who].sat(0.0).unwrap();
    assert!(body.pelvis().distance(view.seat) < 0.35, "{} on {}", body.pelvis(), view.seat);
    until(&mut game, 60.0, "left a stone", |g| g.outings.been(who, view.seat.xz()));
    until(&mut game, 10.0, "done", |g| g.outings.now.is_none());
    assert_eq!(game.people[who].news.rover(), Some(true));
    assert!(game.pasts.of_person(who).iter().any(|p| p.event == tango_core::pasts::Event::Did(Deed::Viewed)));
}

#[test]
fn they_are_glad_of_the_lift_back() {
    let mut game = fair();
    let greta = named(&game, "Greta");
    let bench = put_down(&mut game, greta);
    until(&mut game, 90.0, "sat down", |g| matches!(g.outings.now.map(|o| o.stage), Some(Stage::Looking)));
    until(&mut game, 60.0, "left a stone", |g| g.outings.been(greta, bench));
    // Up to them again, wherever they have walked to.
    until(&mut game, 20.0, "on the way home", |g| g.outings.now.is_none() && g.people[greta].bound_for().is_some_and(|b| b.1.is_none()));
    until(&mut game, 60.0, "aboard", |g| {
        // There is a board off at home, and this is no place to bring it up.
        assert!(g.people[greta].plea.is_none());
        matches!(g.people[greta].doing, Doing::Riding | Doing::Boarding)
    });
}

#[test]
fn nobody_comes_out_without_room_for_them() {
    let mut game = fair();
    let greta = named(&game, "Greta");
    outside(&mut game, greta, false);
    for _ in 0..30 * 12 {
        game.tick(&IDLE, 1.0 / 30.0);
        assert!(game.outings.now.is_none());
    }
}

#[test]
fn left_behind_they_shrug_and_go_in() {
    let mut game = fair();
    let greta = named(&game, "Greta");
    outside(&mut game, greta, true);
    until(&mut game, 20.0, "hailed", |g| g.outings.now.is_some());
    let who = game.outings.now.unwrap().who;
    game.place_rover(Vec2::new(2946.0, 2269.0), 0.0);
    until(&mut game, 5.0, "given up", |g| g.outings.now.is_none());
    until(&mut game, 60.0, "home", |g| !g.people[who].outdoors());
}

#[test]
fn hearing_of_a_view_makes_somebody_want_to_see_it() {
    let mut game = fair();
    let (greta, bram) = (named(&game, "Greta"), named(&game, "Bram"));
    let own = game.would_see(bram).unwrap();
    let door = game.people[bram].door;
    let other = *game.world.views().iter().find(|v| v.seat != own.seat && (300.0..2000.0).contains(&v.stand.distance(door))).unwrap();
    let at = other.stand.extend(0.0).xzy();
    let when = game.clock;
    game.people[bram].news.put_about(News { who: greta, deed: Deed::Viewed, at, when });
    assert_eq!(game.would_see(bram), Some(other));
    // Once is enough.
    game.lay_stone(bram, other.seat.xz());
    assert_ne!(game.would_see(bram), Some(other));
}

#[test]
fn the_stones_are_still_there_when_the_island_is_opened_again() {
    let mut game = fair();
    let (greta, bram) = (named(&game, "Greta"), named(&game, "Bram"));
    let bench = game.world.views()[0].seat.xz();
    game.lay_stone(greta, bench);
    game.lay_stone(bram, bench);
    game.lay_stone(greta, bench);
    let back = resume(&snapshot(&game).unwrap()).unwrap();
    assert_eq!(back.outings.cairns, game.outings.cairns);
    assert_eq!(back.outings.cairns[0].stones, [greta, bram]);
}
