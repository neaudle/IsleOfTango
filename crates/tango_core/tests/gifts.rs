// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What one household sends another (`gifts.rs`).

use crate::new_game;
use tango_core::cargo::{ItemKind, on_rack};
use tango_core::game::Game;
use tango_core::game::save::{resume, snapshot};
use tango_core::gifts::Leg;
use tango_core::glam::{Vec2, Vec3Swizzles};
use tango_core::people::Doing;
use tango_core::people::news::Deed;
use tango_core::rover::Controls;

/// Two in the afternoon, dry, and everybody with what they need and nothing over.
fn content() -> Game {
    let mut game = new_game();
    game.place_rover(Vec2::new(2300.0, 2300.0), 0.0);
    game.force_sky(Some(tango_core::weather::Sky::FAIR));
    game.clock = (3.0 * 24.0 + 14.0) * 3600.0;
    game.woodpiles.piles.iter_mut().for_each(|p| p.wood = 2.0);
    game.supper.larders = game.supper.kitchens.iter().map(|k| k.eats).collect();
    // Nobody is out for berries when something comes for them.
    game.berries.baskets.clear();
    game.gather();
    game.look_up();
    game
}

fn house(game: &Game, name: &str) -> usize {
    game.supper.kitchens.iter().map(|k| k.house).find(|&h| game.house_name(h) == name).unwrap()
}

fn food(game: &Game, house: usize) -> f32 {
    game.supper.larders[game.supper.kitchens.iter().position(|k| k.house == house).unwrap()]
}

fn stock(game: &mut Game, house: usize, kg: f32) {
    let k = game.supper.kitchens.iter().position(|k| k.house == house).unwrap();
    game.supper.larders[k] = kg;
    if kg < 0.1 {
        // And has been so since breakfast.
        game.gifts.bare.push((house, ItemKind::Fish, game.clock - 6.0 * 3600.0));
    }
}

/// A rover standing in front of this house, side on.
fn call_at(game: &mut Game, house: usize) {
    let at = game.world.obstacles[house].centre.xz();
    let plot = *game.world.plots.all.iter().find(|p| p.centre.distance(at) < 0.5).unwrap();
    let out = (plot.gate() - plot.centre).normalize();
    game.place_rover(plot.gate() + out * 1.8, tango_core::people::heading_to(out.perp()));
    for _ in 0..20 {
        game.tick(&Controls::default(), 0.05);
    }
    assert!(game.parked(), "{} is no place to park", game.house_name(house));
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
    let busy: Vec<_> = game.people.iter().filter(|p| p.outdoors()).map(|p| (p.name, p.doing, p.at(), p.carrying)).collect();
    panic!("not {what} after {most} s: {:?} {busy:?}", game.gifts.all);
}

/// The nearest two houses a walk apart, and one a long way from both.
fn neighbours(game: &Game) -> (usize, usize) {
    let all: Vec<_> = game.supper.kitchens.iter().map(|k| (k.house, k.door)).collect();
    let pairs = all.iter().flat_map(|a| all.iter().map(move |b| (a, b))).filter(|(a, b)| a.0 != b.0 && (25.0..60.0).contains(&a.1.distance(b.1)));
    let (a, b) = pairs.min_by(|x, y| x.0.1.distance(x.1.1).total_cmp(&y.0.1.distance(y.1.1))).unwrap();
    (a.0, b.0)
}

#[test]
fn a_household_with_plenty_walks_some_round_to_one_with_none() {
    let mut game = content();
    let (from, to) = neighbours(&game);
    stock(&mut game, from, 9.0);
    stock(&mut game, to, 0.0);
    until(&mut game, 60.0, "on the way with it", |g| g.gifts.all.iter().any(|x| x.from == from && x.to == to));
    let left = food(&game, from);
    assert!(left < 8.0, "it came out of nowhere");
    until(&mut game, 200.0, "handed in", |g| food(g, to) > 1.0);
    assert!(game.gifts.all.is_empty());
    assert!(game.gifts.owed.iter().any(|d| d.by == to && d.to == from), "and forgotten");
}

#[test]
fn what_is_meant_for_somebody_over_the_mountain_goes_on_the_rover_outside() {
    let mut game = content();
    let (from, _) = neighbours(&game);
    let to = house(&game, "Far House");
    call_at(&mut game, from);
    stock(&mut game, from, 9.0);
    stock(&mut game, to, 0.0);
    until(&mut game, 90.0, "on the rack", |g| g.gifts.all.first().is_some_and(|x| g.on_rover(x.item) && x.leg == Leg::Sent));
    let gift = game.gifts.all[0];
    assert_eq!((gift.from, gift.to), (from, to));
    // They show it where, on the map and with an arm.
    let door = game.supper.kitchens.iter().find(|k| k.house == to).unwrap().door;
    assert!(game.atlas.stops.iter().any(|s| s.distance(door) < 1.0));
    until(&mut game, 5.0, "pointing", |g| g.people[gift.who].points().is_some_and(|at| at.xz().distance(door) < 1.0));
    until(&mut game, 60.0, "back indoors", |g| !g.people[gift.who].outdoors());

    // Saved with it aboard, it still has a name on it.
    game = resume(&snapshot(&game).unwrap()).unwrap();
    assert_eq!(game.gifts.all[0].to, to);

    // Nobody else takes it in on the way.
    let other = game.supper.kitchens.iter().map(|k| k.house).find(|&h| h != from && h != to && game.house_name(h) == "Rope House").unwrap_or(from);
    let drive = |game: &mut Game, house: usize| {
        call_at(game, house);
        let (at, rot) = (on_rack(&game.rover, game.items[gift.item].half), game.rover.rot);
        game.items[gift.item].stand(at, rot);
        game.items[gift.item].favour = f32::MAX;
    };
    drive(&mut game, other);
    for _ in 0..400 {
        game.tick(&Controls::default(), 0.05);
    }
    assert!(game.on_rover(gift.item), "it had somebody else's name on it");

    drive(&mut game, to);
    until(&mut game, 120.0, "taken in", |g| food(g, to) > 1.0);
    let thanked = |g: &Game| g.people.iter().any(|p| p.house == Some(to) && p.news.iter().any(|n| n.deed == Deed::Helped));
    assert!(thanked(&game));

    // And with some to spare, there is something to take back the other way.
    call_at(&mut game, to);
    stock(&mut game, to, 9.0);
    stock(&mut game, from, 1.5);
    until(&mut game, 90.0, "something in return", |g| g.gifts.all.iter().any(|x| x.from == to && x.to == from && g.on_rover(x.item)));
    assert!(game.gifts.owed.is_empty());
}

#[test]
fn a_rover_that_drives_off_leaves_them_to_put_it_by_the_gate() {
    let mut game = content();
    let (from, _) = neighbours(&game);
    let to = house(&game, "Far House");
    call_at(&mut game, from);
    stock(&mut game, from, 9.0);
    stock(&mut game, to, 0.0);
    until(&mut game, 60.0, "coming out", |g| g.gifts.all.first().is_some_and(|x| g.people[x.who].doing == Doing::Carrying));
    game.place_rover(Vec2::new(2300.0, 2300.0), 0.0);
    let gift = game.gifts.all[0];
    until(&mut game, 60.0, "down by the gate", |g| !g.items[gift.item].carried);
    let door = game.supper.kitchens.iter().find(|k| k.house == from).unwrap().door;
    for _ in 0..200 {
        game.tick(&Controls::default(), 0.05);
    }
    let it = &game.items[gift.item];
    assert!(it.asleep && it.pos.xz().distance(door) < 8.0, "{} m off", it.pos.xz().distance(door));
    assert!(food(&game, from) < 8.0, "taken in again directly");
}

#[test]
fn nobody_trusts_it_to_a_rover_that_had_their_fence_down() {
    let mut game = content();
    let lived_in = |b: &&tango_core::fences::Bay| game.supper.kitchens.iter().any(|k| k.house == b.house);
    let bay = game.fences.bays.iter().find(lived_in).unwrap().clone();
    let (from, to) = (bay.house, house(&game, "Far House"));
    let way = (bay.put.at.xz() - bay.put.stand).normalize();
    game.place_rover(bay.put.stand - way * 0.3, tango_core::people::heading_to(way));
    game.rover.vel = game.rover.forward() * 7.0;
    until(&mut game, 5.0, "through it", |g| g.fences.gaps() > 0);
    // Once that has been seen to.
    game.place_rover(Vec2::new(2300.0, 2300.0), 0.0);
    until(&mut game, 200.0, "mended", |g| g.fences.gaps() == 0 && g.people.iter().all(|p| p.house != Some(from) || !p.outdoors()));
    call_at(&mut game, from);
    stock(&mut game, from, 9.0);
    stock(&mut game, to, 0.0);
    until(&mut game, 90.0, "by the gate", |g| g.gifts.all.first().is_some_and(|x| !g.items[x.item].carried));
    assert!(!game.on_rover(game.gifts.all[0].item));
}

#[test]
fn an_island_from_before_anybody_sent_anything_still_opens() {
    let game = content();
    let saved = snapshot(&game).unwrap();
    let (_, body) = saved.split_once('\n').unwrap().1.split_once('\n').unwrap();
    let a = body.find("gifts:(").unwrap();
    let b = a + body[a..].find("weather:").unwrap();
    let body = format!("{}{}", &body[..a], &body[b..]).replace("show:None,", "");
    let old = format!("Tango island 24\n{:08x}\n{body}", crc32fast::hash(body.as_bytes()));
    let opened = resume(&old).unwrap();
    assert_eq!((opened.clock, opened.gifts.all.len()), (game.clock, 0));
    assert!(resume(&snapshot(&opened).unwrap()).is_ok());
}

#[test]
fn a_rover_parked_across_the_path_is_walked_round() {
    let mut game = content();
    let (a, b) = neighbours(&game);
    call_at(&mut game, a);
    stock(&mut game, a, 9.0);
    stock(&mut game, b, 0.0);
    let was = game.rover.pos;
    until(&mut game, 240.0, "brought round", |g| food(g, b) > 1.0);
    let moved = game.rover.pos.distance(was);
    assert!(moved < 0.15, "they pushed it {moved} m along in front of them");
}

#[test]
fn nobody_sends_anything_to_a_house_that_has_only_just_run_out() {
    let mut game = content();
    let (a, b) = neighbours(&game);
    stock(&mut game, a, 9.0);
    stock(&mut game, b, 0.0);
    game.gifts.bare.clear();
    for _ in 0..60 * 20 {
        game.tick(&Controls::default(), 0.05);
    }
    assert!(game.gifts.all.is_empty() && game.gifts.bare.iter().any(|g| g.0 == b), "{:?}", game.gifts);
}

#[test]
fn whoever_is_asked_between_one_look_round_and_the_next_still_comes_out() {
    let mut game = content();
    let (from, to) = neighbours(&game);
    stock(&mut game, from, 9.0);
    game.tick(&Controls::default(), 0.05);
    assert!(game.send_gift(from, to, ItemKind::Fish));
    let who = game.gifts.all[0].who;
    for _ in 0..40 {
        game.tick(&Controls::default(), 0.05);
        assert_eq!(game.people[who].doing, Doing::Carrying);
    }
}
