// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What households chalk up by their doors (`slates.rs`), and what they do for
//! whoever brings it.

use crate::new_game;
use tango_core::cargo::{ItemKind, on_rack};
use tango_core::game::Game;
use tango_core::game::save::{resume, snapshot};
use tango_core::glam::{Vec2, Vec3, Vec3Swizzles};
use tango_core::people::Act;
use tango_core::rover::{Controls, RoverSpec};
use tango_core::slates::{SIZE, Want, place};

/// Everybody at home, and nobody short of anything.
fn plenty(hour: f64) -> Game {
    let mut game = new_game();
    game.force_sky(Some(tango_core::weather::Sky::FAIR));
    game.clock = (3.0 * 24.0 + hour) * 3600.0;
    let eats: Vec<f32> = game.supper.kitchens.iter().map(|k| k.eats).collect();
    game.supper.larders = eats.into_iter().map(|kg| kg * 2.0).collect();
    game.slates.asks.clear();
    game.gather();
    game.look_up();
    game
}

fn house_of(game: &Game, name: &str) -> usize {
    game.people.iter().find(|p| p.name == name).unwrap().house.unwrap()
}

fn larder(game: &Game, house: usize) -> f32 {
    game.supper.larders[game.supper.kitchens.iter().position(|k| k.house == house).unwrap()]
}

fn stock(game: &mut Game, house: usize, kg: f32) {
    let k = game.supper.kitchens.iter().position(|k| k.house == house).unwrap();
    game.supper.larders[k] = kg;
}

fn until(game: &mut Game, most: f32, what: &str, so: impl Fn(&Game) -> bool) {
    for _ in 0..(most * 2.0) as usize {
        if so(game) {
            return;
        }
        for _ in 0..10 {
            game.tick(&Controls::default(), 0.05);
        }
    }
    let busy: Vec<_> = game.people.iter().filter(|p| p.outdoors()).map(|p| (p.name, p.doing, p.at())).collect();
    panic!("not {what} after {most} s: {:?}, {busy:?}", game.slates);
}

/// In the street before that house, with this on the rack.
/// A fish on the rack, by the door.
fn deliver(game: &mut Game, house: usize) {
    let ob = game.world.obstacles[house];
    let door = game.slates.of(house).map(|_| tango_core::homes::doorstep(&ob)).unwrap();
    let out = (door - ob.centre.xz()).normalize();
    game.place_rover(door + out * 4.0, out.perp().x.atan2(-out.perp().y));
    let i = (0..game.items.len()).find(|&i| game.items[i].kind == ItemKind::Fish).unwrap();
    game.items[i].carried = false;
    let (at, rot) = (on_rack(&game.rover, game.items[i].half), game.rover.rot);
    game.items[i].stand(at, rot);
}

#[test]
fn a_household_running_short_chalks_it_up_and_wipes_it_when_there_is_some() {
    let mut game = plenty(12.0);
    let house = house_of(&game, "Orla");
    for _ in 0..200 {
        game.tick(&Controls::default(), 0.05);
    }
    assert!(game.slates.asks.is_empty(), "asked for with plenty in: {:?}", game.slates.asks);
    stock(&mut game, house, 0.05);
    until(&mut game, 60.0, "out with the chalk", |g| g.people.iter().any(|p| p.house == Some(house) && p.act() == Some(Act::Chalk)));
    assert!(!game.slates.asks.contains_key(&house), "chalked up before anybody had touched it");
    until(&mut game, 20.0, "chalked up", |g| g.slates.asks.get(&house) == Some(&Want::Food));
    stock(&mut game, house, 6.0);
    until(&mut game, 60.0, "wiped", |g| !g.slates.asks.contains_key(&house));
    until(&mut game, 60.0, "in again", |g| !g.people.iter().any(|p| p.drawn.is_some_and(|s| s.act == Act::Chalk)));
    assert!(game.slates.stuck.is_empty(), "a sticker, and the rover nowhere near");
}

#[test]
fn whoever_brings_what_was_asked_for_gets_that_houses_sticker_once() {
    let mut game = plenty(12.0);
    let house = house_of(&game, "Orla");
    stock(&mut game, house, 0.0);
    game.slates.asks.insert(house, Want::Food);
    deliver(&mut game, house);
    until(&mut game, 120.0, "stuck on", |g| !g.slates.stuck.is_empty());
    assert_eq!(game.slates.stuck[0].house, house);
    // It is on the rover for good, and nobody is owed another.
    let mut game = resume(&snapshot(&game).unwrap()).unwrap();
    assert_eq!(game.slates.stuck[0].house, house);
    stock(&mut game, house, 0.0);
    game.slates.asks.insert(house, Want::Food);
    deliver(&mut game, house);
    until(&mut game, 120.0, "taken in", |g| larder(g, house) > 0.8);
    for _ in 0..600 {
        game.tick(&Controls::default(), 0.05);
    }
    assert_eq!(game.slates.stuck.len(), 1);
}

#[test]
fn a_load_nobody_asked_for_is_only_thanked_for() {
    let mut game = plenty(12.0);
    let house = house_of(&game, "Orla");
    let had = larder(&game, house);
    deliver(&mut game, house);
    until(&mut game, 120.0, "taken in", |g| larder(g, house) > had + 1.0);
    for _ in 0..600 {
        game.tick(&Controls::default(), 0.05);
    }
    assert!(game.slates.stuck.is_empty());
}

/// It drives off before they get to it, and has it the next time it stops there.
#[test]
fn a_sticker_keeps_until_the_rover_is_back() {
    let mut game = plenty(12.0);
    let house = house_of(&game, "Orla");
    stock(&mut game, house, 0.0);
    game.slates.asks.insert(house, Want::Food);
    deliver(&mut game, house);
    until(&mut game, 120.0, "on the way out to it", |g| g.people.iter().any(|p| p.drawn.is_some_and(|s| s.act == Act::Stick)));
    let here = game.rover.pos.xz();
    game.place_rover(tango_core::island::START, tango_core::island::START_HEADING);
    for _ in 0..200 {
        game.tick(&Controls::default(), 0.05);
    }
    assert!(game.slates.stuck.is_empty() && !game.people.iter().any(|p| p.drawn.is_some_and(|s| s.act == Act::Stick)));
    let mut game = resume(&snapshot(&game).unwrap()).unwrap();
    game.place_rover(here, 0.0);
    until(&mut game, 90.0, "stuck on", |g| g.slates.stuck.iter().any(|s| s.house == house));
}

#[test]
fn there_is_somewhere_to_stand_at_every_slate_and_it_is_in_reach() {
    let game = new_game();
    assert!(game.slates.all.len() > 50, "{}", game.slates.all.len());
    let mut wrong = Vec::new();
    for s in game.slates.all.iter() {
        let ob = &game.world.obstacles[s.house];
        let half = ob.half;
        // Neither over the door frame nor over a window.
        let x = ob.to_local(s.at).x;
        let clear = tango_core::homes::panes(ob).iter().filter(|p| p.out.z > 0.5).all(|p| (p.centre(half).x - x).abs() > p.size.x * 0.5 + SIZE.x);
        for p in game.people.iter().filter(|p| p.house == Some(s.house)) {
            let up = s.at.y - game.world.height(s.stand().x, s.stand().y);
            let far = s.at.xz().distance(s.stand());
            if !p.can_stand(&game.world, s.stand()) || !(0.9..1.8).contains(&up) || far > 0.85 || !clear {
                wrong.push((game.house_name(s.house), p.name, up, far, clear, half));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:?}");
}

#[test]
fn there_is_room_on_the_rover_for_one_from_every_house() {
    let spec = RoverSpec::runabout();
    let game = new_game();
    let all: Vec<_> = (0..game.slates.all.len()).map(|n| place(spec.body_half, spec.bed_front, n)).collect();
    for (n, p) in all.iter().enumerate() {
        let off = p.at.abs() - spec.body_half;
        assert!(off.max_element() < 0.001, "{n} is off the edge at {}", p.at);
    }
    // The first two dozen lie clear of each other.
    for (n, p) in all[..24].iter().enumerate() {
        let near = all[..n].iter().map(|q| Vec2::new(q.at.x, q.at.z).distance(Vec2::new(p.at.x, p.at.z))).fold(f32::MAX, f32::min);
        assert!(p.out == Vec3::Y && near > 0.07, "{n} lies {near} from another");
    }
}
