// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Something to eat (`supper.rs`), and catching it (`fishing.rs`).

use crate::new_game;
use tango_core::cargo::{Item, ItemKind, on_rack};
use tango_core::fishing::{Stage, sized};
use tango_core::game::Game;
use tango_core::game::save::{resume, snapshot};
use tango_core::glam::{Vec2, Vec3Swizzles};
use tango_core::people::news::Deed;
use tango_core::people::{Act, Doing};
use tango_core::rover::Controls;

/// Everybody at home with plenty in, and the weather holding.
fn at_hour(hour: f64) -> Game {
    let mut game = new_game();
    game.place_rover(Vec2::new(2300.0, 2300.0), 0.0);
    game.force_sky(Some(tango_core::weather::Sky::FAIR));
    game.clock = (3.0 * 24.0 + hour) * 3600.0;
    game.woodpiles.piles.iter_mut().for_each(|p| p.wood = 4.0);
    let full: Vec<f32> = game.supper.kitchens.iter().map(|k| k.eats * 2.0).collect();
    game.supper.larders = full;
    game.gather();
    game.look_up();
    game
}

fn kitchen_of(game: &Game, name: &str) -> usize {
    let house = game.people.iter().find(|p| p.name == name).unwrap().house;
    game.supper.kitchens.iter().position(|k| Some(k.house) == house).unwrap()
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
    let busy: Vec<_> = game.people.iter().filter(|p| p.outdoors()).map(|p| (p.name, p.doing, p.at(), p.rod.map(|r| r.stage))).collect();
    panic!("not {what} after {most} s: {busy:?}");
}

/// Somebody with a line in the water from the nearest place to their door, nobody else about.
fn angler(game: &mut Game, name: &str) -> usize {
    let who = game.people.iter().position(|p| p.name == name).unwrap();
    let k = kitchen_of(game, name);
    let door = game.people[who].door;
    let mark = *game.supper.marks.iter().min_by(|a, b| a.at.distance(door).total_cmp(&b.at.distance(door))).unwrap();
    game.supper.larders[k] = 0.0;
    game.go_fishing(who, k, &mark);
    game.gather();
    until(game, 10.0, "cast", |g| g.people[who].rod.is_some_and(|r| r.stage == Stage::Waiting));
    who
}

/// A fish that nobody has caught, on the rover's rack.
fn load(game: &mut Game, kg: f32) -> usize {
    let i = game.items.iter().position(|it| it.kind == ItemKind::Fish).unwrap();
    let it = &mut game.items[i];
    (it.half, it.mass, it.carried) = (sized(kg), kg, false);
    let (at, rot) = (on_rack(&game.rover, game.items[i].half), game.rover.rot);
    game.items[i].stand(at, rot);
    i
}

#[test]
fn a_household_with_nothing_in_catches_its_own_supper() {
    let mut game = at_hour(12.0);
    let k = kitchen_of(&game, "Pell");
    game.supper.larders[k] = 0.0;
    until(&mut game, 30.0, "out with a rod", |g| g.people.iter().any(|p| p.outdoors() && p.rod.is_some()));
    let who = game.supper.out[0].who;
    assert_eq!(game.people[who].house, Some(game.supper.kitchens[k].house), "somebody else went");
    assert_eq!(game.supper.out.len(), 1, "nobody else is short of anything");
    until(&mut game, 700.0, "home with one", |g| g.supper.larders[k] > 1.0);
    assert!(game.people[who].news.iter().any(|n| n.who == who && n.deed == Deed::Caught));
    until(&mut game, 120.0, "in, and the rod with them", |g| !g.people[who].outdoors() && g.people[who].rod.is_none());
    // It was the very fish that was caught, and it has been eaten off the island.
    assert!(game.items.iter().filter(|it| it.kind == ItemKind::Fish).all(|it| it.carried || it.pos.y > 0.0));
}

#[test]
fn a_fish_brought_to_any_door_is_supper_there_and_the_rover_is_thanked() {
    let mut game = at_hour(15.0);
    let k = kitchen_of(&game, "Orla");
    let kitchen = game.supper.kitchens[k].clone();
    game.supper.larders[k] = 1.0;
    let ob = &game.world.obstacles[kitchen.house];
    let out = (kitchen.door - ob.centre.xz()).normalize();
    game.place_rover(kitchen.door + out * 4.0, out.perp().x.atan2(-out.perp().y));
    let i = load(&mut game, 5.0);
    until(&mut game, 120.0, "taken in", |g| g.supper.larders[k] > 5.0);
    assert!(game.items[i].pos.y < -20.0, "eaten, and still lying there");
    let thanked = |g: &Game| g.people.iter().any(|p| p.house == Some(kitchen.house) && p.news.iter().any(|n| n.deed == Deed::Helped));
    assert!(thanked(&game));
}

#[test]
fn nothing_bites_with_a_rover_tearing_about_beside_the_float() {
    let mut game = at_hour(14.0);
    let who = angler(&mut game, "Pell");
    let bitten = |g: &Game| g.people[who].doing == Doing::Hooked;
    let mut noisy = resume(&snapshot(&game).unwrap()).unwrap();
    // Down at the water's edge, and the pedal down.
    let out = noisy.people[who].forward().xz();
    let bank = noisy.people[who].at() + out * 4.5 + out.perp() * 3.0;
    let mut left_alone = None;
    for n in 0..1100 {
        game.tick(&Controls::default(), 0.1);
        noisy.place_rover(bank, 0.0);
        noisy.rover.vel = noisy.rover.forward() * 7.0;
        noisy.tick(&Controls { throttle: 1.0, ..Default::default() }, 0.1);
        let gap = noisy.rover.pos.distance(noisy.people[who].rod.unwrap().end);
        assert!(!bitten(&noisy), "one bit after {} s of that, {gap} m off at {} m/s", n as f32 * 0.1, noisy.rover.vel.length());
        if bitten(&game) {
            left_alone = Some(n);
            break;
        }
    }
    assert!(left_alone.is_some(), "nothing bit in peace and quiet either");
}

#[test]
fn a_fight_goes_on_from_where_it_was_saved() {
    let mut game = at_hour(14.0);
    let who = angler(&mut game, "Pell");
    until(&mut game, 200.0, "on", |g| g.people[who].doing == Doing::Hooked);
    let mut again = resume(&snapshot(&game).unwrap()).unwrap();
    for _ in 0..200 {
        game.tick(&Controls::default(), 0.05);
        again.tick(&Controls::default(), 0.05);
    }
    assert!(snapshot(&game).unwrap() == snapshot(&again).unwrap());
}

#[test]
fn somebody_knocked_down_with_one_on_loses_it_and_goes_on() {
    let mut game = at_hour(14.0);
    let who = angler(&mut game, "Pell");
    until(&mut game, 200.0, "on", |g| g.people[who].rod.is_some_and(|r| r.fights()));
    let (at, way) = (game.people[who].at(), game.people[who].forward().xz().perp());
    game.place_rover(at - way * 1.6, tango_core::people::heading_to(way));
    game.rover.vel = game.rover.forward() * 7.0;
    until(&mut game, 5.0, "off their feet", |g| g.people[who].body.is_some());
    assert!(game.people[who].rod.is_some_and(|r| r.stage == Stage::Slung && r.item.is_none()));
    game.place_rover(Vec2::new(2300.0, 2300.0), 0.0);
    until(&mut game, 90.0, "at it again", |g| g.people[who].rod.is_some_and(|r| r.stage == Stage::Waiting));
}

#[test]
fn nobody_sits_hungry_while_a_neighbour_has_a_pot_on() {
    // Too wet to fish.
    let mut game = at_hour(18.0);
    game.force_sky(Some(tango_core::weather::Sky { rain: 0.3, cover: 1.0, ..tango_core::weather::Sky::FAIR }));
    let k = kitchen_of(&game, "Pell");
    let house = game.supper.kitchens[k].house;
    game.supper.larders[k] = 0.0;
    until(&mut game, 200.0, "round at a neighbour's", |g| g.people.iter().any(|p| p.house == Some(house) && p.guest.is_some()));
    let host = game.people.iter().find(|p| p.house == Some(house)).unwrap().guest.unwrap();
    assert!(!game.supper.bare(host) && game.lit.contains(&host));
    assert!(game.people.iter().all(|p| p.drawn.is_none_or(|d| d.act != Act::Fish)));
    game.supper.larders[k] = 5.0;
    until(&mut game, 200.0, "home again", |g| g.people.iter().all(|p| p.house != Some(house) || p.guest.is_none() && !p.outdoors()));
}

#[test]
fn a_fish_dropped_in_the_sea_is_another_to_catch() {
    let mut game = at_hour(12.0);
    let i = load(&mut game, 3.0);
    game.items[i].stand(tango_core::glam::Vec3::new(2700.0, -4.0, 2600.0), Default::default());
    until(&mut game, 20.0, "gone", |g| g.items[i].pos.y < -20.0);
    assert!(!game.flotsam.has(i), "it would wash up on the beach");
}

/// Islands from the build before this had no larders, rods or fish.
#[test]
fn an_island_from_before_supper_still_opens() {
    let game = at_hour(12.0);
    let saved = snapshot(&game).unwrap();
    let (_, body) = saved.split_once('\n').unwrap().1.split_once('\n').unwrap();
    // What that build would have written: none of the new names in it.
    let cut = |text: &str, from: &str, to: &str| {
        let a = text.find(from).unwrap();
        let b = a + text[a..].find(to).unwrap();
        format!("{}{}", &text[..a], &text[b..])
    };
    let body = cut(body, ",kitchens:[", "),(").replace("rod:None,", "");
    let body = cut(&body, "supper:(", "weather:");
    assert!(!body.contains("larders") && !body.contains("kitchens") && !body.contains("rod:"));
    let old = format!("Tango island 23\n{:08x}\n{body}", crc32fast::hash(body.as_bytes()));
    assert!(tango_core::game::save::opens("Tango island 23"));
    let opened = resume(&old).unwrap();
    assert_eq!(opened.supper.larders.len(), game.supper.kitchens.len());
    assert_eq!(opened.clock, game.clock);
    // And from then on it is an island like any other.
    assert!(resume(&snapshot(&opened).unwrap()).is_ok());
}

/// The size of one follows from its weight, and Chompy can manage a middling one.
#[test]
fn a_middling_fish_is_no_trouble_to_a_claw() {
    let mut game = at_hour(12.0);
    game.place_rover(Vec2::new(2585.0, 2275.0), 0.0);
    let at = game.rover.pos + game.rover.forward() * 0.75;
    let i = game.items.iter().position(|it| it.kind == ItemKind::Fish).unwrap();
    let mut fish = Item::on_ground(ItemKind::Fish, &game.world, at.x, at.z, 1.2);
    fish.tag = game.items[i].tag.clone();
    game.items[i] = fish;
    for _ in 0..40 {
        game.tick(&Controls::default(), 0.05);
    }
    assert_eq!(tango_core::chompy::would_balk(&game.arm, &game.world, &game.rover, &game.items, i), None);
    assert!(sized(8.0).z < 0.5 && sized(1.4).z > 0.2);
}
