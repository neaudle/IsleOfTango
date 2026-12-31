// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What there is to find out about somebody or a house (`pasts.rs`).

use crate::new_game;
use tango_core::cargo::ItemKind;
use tango_core::flotsam::ADRIFT;
use tango_core::game::Game;
use tango_core::game::save::{resume, snapshot};
use tango_core::glam::{Vec2, Vec3Swizzles};
use tango_core::pasts::{Event, Hand, Whereabouts};
use tango_core::people::news::Deed;
use tango_core::rover::Controls;

fn wait(game: &mut Game, seconds: f32) {
    for _ in 0..(seconds * 60.0) as usize {
        game.tick(&Controls::default(), 1.0 / 60.0);
    }
}

/// Mid morning on a dry day, with nobody short of anything.
fn morning() -> Game {
    let mut game = new_game();
    game.force_sky(Some(tango_core::weather::Sky::FAIR));
    game.clock = 5.0 * 86_400.0 + 10.0 * 3600.0;
    game.woodpiles.piles.iter_mut().for_each(|p| p.wood = 2.0);
    game.supper.larders = game.supper.kitchens.iter().map(|k| k.eats).collect();
    game.berries.baskets.clear();
    game.gather();
    game
}

#[test]
fn a_house_remembers_who_broke_its_fence_and_who_mended_it() {
    let mut game = morning();
    let lived_in = |h: usize| game.people.iter().any(|p| p.house == Some(h) && !p.young && !p.outdoors());
    let bay = game.fences.bays.iter().find(|b| lived_in(b.house) && game.world.obstacles[b.ob].tint == 0).unwrap().clone();
    assert!(game.pasts.of_house(bay.house).is_empty(), "made up");
    let way = (bay.put.at.xz() - bay.put.stand).normalize();
    game.place_rover(bay.put.stand - way * 0.3, tango_core::people::heading_to(way));
    wait(&mut game, 0.3);
    game.rover.vel = game.rover.forward() * 7.0;
    wait(&mut game, 1.0);
    let broken = |g: &Game| g.pasts.of_house(bay.house).iter().any(|p| p.by == Hand::Rover && p.event == Event::Broken);
    assert!(broken(&game), "{:?}", game.pasts.of_house(bay.house));
    let told = |(k, p): (usize, &tango_core::people::Resident)| p.house == Some(bay.house) && game.pasts.of_person(k).iter().any(|p| p.event == Event::Did(Deed::Broken));
    assert!(game.people.iter().enumerate().any(told));
    game.place_rover(Vec2::new(2300.0, 2300.0), 0.0);
    for _ in 0..240 {
        wait(&mut game, 1.0);
        if game.fences.gaps() == 0 {
            break;
        }
    }
    wait(&mut game, 0.5);

    // And it is all still there on another day.
    let again = resume(&snapshot(&game).unwrap()).unwrap();
    assert!(broken(&again));
    let log = again.pasts.of_house(bay.house);
    let Some(Hand::Person(who)) = log.iter().find(|p| p.event == Event::Mended).map(|p| p.by) else { panic!("{log:?}") };
    assert_eq!(again.people[who].house, Some(bay.house));
}

#[test]
fn both_houses_remember_a_fish_sent_from_one_to_the_other() {
    let mut game = morning();
    let doors: Vec<_> = game.supper.kitchens.iter().map(|k| (k.house, k.door)).collect();
    let pairs = doors.iter().flat_map(|a| doors.iter().map(move |b| (*a, *b))).filter(|(a, b)| a.0 != b.0 && a.1.distance(b.1) > 25.0);
    let (from, to) = pairs.min_by(|x, y| x.0.1.distance(x.1.1).total_cmp(&y.0.1.distance(y.1.1))).map(|(a, b)| (a.0, b.0)).unwrap();
    let k = game.supper.kitchens.iter().position(|k| k.house == from).unwrap();
    game.supper.larders[k] = 9.0;
    wait(&mut game, 0.3);
    assert!(game.send_gift(from, to, ItemKind::Fish));
    let (item, who) = (game.gifts.all[0].item, game.gifts.all[0].who);
    let sent = Event::Sent { kind: ItemKind::Fish, to };
    assert!(game.pasts.of_house(from).iter().any(|p| p.event == sent && p.by == Hand::Person(who)));
    assert!(game.pasts.of_person(who).iter().any(|p| p.event == sent));
    for _ in 0..240 {
        wait(&mut game, 1.0);
        if game.items[item].pos == ADRIFT {
            break;
        }
    }
    let got = Event::TakenIn { kind: ItemKind::Fish, sender: Some(from) };
    assert!(game.pasts.of_house(to).iter().any(|p| p.event == got && p.by == Hand::Person(who)), "{:?}", game.pasts.of_house(to));
}

#[test]
fn nobody_is_told_the_name_of_a_place_they_have_not_found() {
    let mut game = morning();
    let here = game.rover.pos.xz();
    let far = game.world.places.iter().max_by(|a, b| a.pos.distance(here).total_cmp(&b.pos.distance(here))).unwrap();
    let (at, name) = (far.pos, far.name);
    assert!(!game.atlas.knows(name), "{name} is known from the start");
    let named = |w| matches!(w, Whereabouts::Place(n) if n == name);
    assert!(!named(game.whereabouts(at)));
    game.place_rover(at, 0.0);
    let (world, rover) = (game.world.clone(), game.rover.clone());
    game.atlas.look(&world, &rover);
    assert!(named(game.whereabouts(at)) || matches!(game.whereabouts(at), Whereabouts::House(_)));
}
