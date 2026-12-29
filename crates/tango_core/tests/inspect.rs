// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Looking closely at people and things: the card says how they stand
//! right now and what really happened to them, and none of it is lost in
//! a save.

use std::sync::{Arc, OnceLock};
use tango_core::cargo::{self, Item, ItemKind};
use tango_core::game::Game;
use tango_core::glam::{Quat, Vec2, Vec3};
use tango_core::inspect::{self, Subject};
use tango_core::island;
use tango_core::ledger::Deed;
use tango_core::rover::Controls;
use tango_core::world::{Look, World};

fn island() -> Arc<World> {
    static WORLD: OnceLock<Arc<World>> = OnceLock::new();
    WORLD.get_or_init(|| Arc::new(World::new(42))).clone()
}

fn game_at(at: Vec2, heading: f32) -> Game {
    let mut game = Game::in_world(island(), at, heading);
    game.bot = None;
    game
}

fn run(game: &mut Game, input: Controls, seconds: f32) {
    for _ in 0..(seconds * 60.0) as usize {
        game.tick(&input, 1.0 / 60.0);
        game.events.clear();
    }
}

fn told(card: &inspect::Card, words: &str) -> bool {
    card.past.iter().any(|(_, line)| line.contains(words))
}

#[test]
fn a_parcel_remembers_its_ride_and_who_took_it() {
    let mut game = game_at(island::START, 0.0);
    let tove = island::TOVE;
    let errand = island::PAINT_ERRAND;
    let item = game.errands[errand].item;
    let before = inspect::card(&game, Subject::Item(item));
    assert_eq!(before.title, "Parcel for a horned, long-tailed islander in an apron", "nobody has met her yet");
    assert!(before.past.is_empty(), "nothing has happened to it yet: {:?}", before.past);
    assert!(before.now[0].contains("Lying loose at Saltgrass Depot"), "{:?}", before.now);

    let at = game.people[tove].at() + Vec2::new(-1.6, 0.4);
    game.place_rover(at, 0.0);
    game.items[item] = Item::at(ItemKind::Parcel, cargo::rack_centre(&game.rover) + Vec3::Y * 0.08, game.rover.rot);
    run(&mut game, Controls::default(), 14.0);
    let card = inspect::card(&game, Subject::Item(item));
    assert_eq!(card.title, "Hull paint");
    assert!(told(&card, "It went on your rack"), "{:?}", card.past);
    assert!(told(&card, "Tove took it"), "{:?}", card.past);
    assert!(card.now[0].starts_with("Where Tove put it"), "{:?}", card.now);
    // The same handover is on her card and on the rover's own.
    let hers = inspect::card(&game, Subject::Person(tove));
    assert_eq!(hers.title, "Tove");
    assert!(told(&hers, "You met Tove") && told(&hers, "Tove took the hull paint") || told(&hers, "Tove took Tove's parcel"), "{:?}", hers.past);
    assert!(hers.about.iter().any(|l| l.contains("Painting the skiff")), "{:?}", hers.about);
    let mine = inspect::card(&game, Subject::Rover);
    assert!(mine.about.iter().any(|l| l.contains("one thing handed over")), "{:?}", mine.about);

    // A save keeps the story.
    let text = game.save();
    let mut later = game_at(island::START, 0.0);
    later.load(&text).unwrap();
    assert_eq!(inspect::card(&later, Subject::Item(item)).past, card.past);
    // Loading did not write anything new.
    assert_eq!(later.ledger.entries, game.ledger.entries);
}

#[test]
fn reloading_between_surveys_keeps_the_last_stretch_and_the_fall() {
    let mut game = game_at(island::START, island::START_HEADING);
    let pack = island::tagged(&game.items, "jetty-battery").unwrap();
    game.items[pack].pos = cargo::rack_centre(&game.rover) + Vec3::Y * 0.09;
    game.items[pack].rot = game.rover.rot;
    game.items[pack].wake();
    run(&mut game, Controls::default(), 2.0);
    let drive = Controls { throttle: 1.0, ..Default::default() };
    run(&mut game, drive, 1.8);
    let ridden = game.ledger.rides[pack];
    game.items[pack].pos -= game.rover.forward() * 1.8;
    game.items[pack].wake();
    let save = game.save();
    let mut later = game_at(island::START, 0.0);
    later.load(&save).unwrap();
    assert_eq!(later.ledger, game.ledger);
    run(&mut later, drive, 0.4);
    assert!(later.ledger.rides[pack] > ridden + 0.5);
    assert!(later.ledger.entries.iter().any(|e| matches!(e.deed, Deed::Fell(i, _) if i == pack)));
}

#[test]
fn what_falls_off_on_the_road_says_so() {
    let mut game = game_at(island::START, island::START_HEADING);
    let pack = game.item_of(ItemKind::Battery).unwrap();
    game.items[pack] = Item::at(ItemKind::Battery, cargo::rack_centre(&game.rover) + Vec3::Y * 0.09, game.rover.rot);
    run(&mut game, Controls::default(), 2.0);
    assert!(game.ledger.entries.iter().any(|e| e.deed == Deed::Stowed(pack)));
    run(&mut game, Controls { throttle: 1.0, ..Default::default() }, 4.0);
    let ridden = game.ledger.rides[pack];
    assert!(ridden > 3.0, "it rode {ridden} m");
    // Shove it off the back while the rover is rolling.
    game.items[pack].pos -= game.rover.forward() * 1.2;
    game.items[pack].wake();
    run(&mut game, Controls { throttle: 1.0, ..Default::default() }, 2.0);
    let card = inspect::card(&game, Subject::Item(pack));
    assert!(told(&card, "It fell off your rack at"), "{:?}", card.past);
    assert!(card.now[0].starts_with("Lying loose"), "{:?}", card.now);
    let mine = inspect::card(&game, Subject::Rover);
    assert!(told(&mine, "The jetty battery fell off your rack"), "{:?}", mine.past);
}

#[test]
fn the_rover_card_keeps_count_of_its_mishaps() {
    let mut game = game_at(island::START, 0.0);
    let maro = island::MARO;
    let at = game.people[maro].at() + Vec2::new(-5.0, 1.0);
    game.place_rover(at, 0.0);
    game.rover.rot = Quat::from_rotation_z(1.5) * game.rover.rot;
    game.rover.pos.y += 0.1;
    run(&mut game, Controls::default(), 20.0);
    assert!(!game.rover.tipped());
    let card = inspect::card(&game, Subject::Rover);
    assert!(told(&card, "You went over") && told(&card, "Maro set you back on your wheels"), "{:?}", card.past);
    assert!(card.about.iter().any(|l| l.contains("over on its side once") && l.contains("set upright by a neighbour once")), "{:?}", card.about);
    // Newest first, each with its hour.
    assert!(card.past[0].0.starts_with("DAY 3 "), "{:?}", card.past[0]);
    let line = |what: &str| card.past.iter().position(|l| l.1.contains(what)).unwrap();
    assert!(line("Maro set you back") < line("You went over"), "{:?}", card.past);
    // And it is on his card too.
    assert!(told(&inspect::card(&game, Subject::Person(maro)), "set you back on your wheels"));
}

#[test]
fn a_dead_charger_says_where_its_battery_is() {
    let mut game = game_at(island::JETTY_CRADLE + Vec2::new(-3.0, 0.0), 0.0);
    let post = game.world.obstacles.iter().position(|o| o.look == Look::JettyCharger).unwrap();
    let card = inspect::card(&game, Subject::Fixture(post));
    assert!(card.now[0].starts_with("Dark"), "{:?}", card.now);
    assert!(card.now[1].contains("The battery: lying loose at Saltgrass Depot"), "{:?}", card.now);
    let pack = game.item_of(ItemKind::Battery).unwrap();
    let c = island::JETTY_CRADLE;
    game.items[pack] = Item::on_ground(ItemKind::Battery, &game.world, c.x, c.y, 0.0);
    run(&mut game, Controls::default(), 3.0);
    let card = inspect::card(&game, Subject::Fixture(post));
    assert!(card.now[0].starts_with("Live"), "{:?}", card.now);
    assert!(told(&card, "the charger came on"), "{:?}", card.past);
    assert_eq!(inspect::card(&game, Subject::Item(pack)).now[0], "In the cradle at Saltgrass Jetty.");
}

#[test]
fn pointing_down_at_a_parcel_on_the_lid_picks_the_parcel_first() {
    let mut game = game_at(island::START, island::START_HEADING);
    let rack = cargo::rack_centre(&game.rover);
    let up = game.rover.rot * Vec3::Y;
    let i = game.items.iter().position(|it| it.kind == ItemKind::Parcel).unwrap();
    let parcel = &mut game.items[i];
    parcel.pos = rack + up * parcel.half.y;
    parcel.rot = game.rover.rot;
    let seen = inspect::rank(&game, rack + up * 2.0, -up, 45.0);
    assert_eq!(seen.first(), Some(&Subject::Item(i)), "{seen:?}");
    assert!(seen.contains(&Subject::Rover));
}

#[test]
fn looking_picks_whatever_is_in_the_middle_of_the_view() {
    let game = game_at(island::START, island::START_HEADING);
    let maro = &game.people[island::MARO];
    let eye = game.rover.pos + Vec3::new(0.0, 1.5, 0.0);
    let to_maro = (maro.pos + Vec3::Y * 1.1 - eye).normalize();
    let seen = inspect::rank(&game, eye, to_maro, 45.0);
    assert_eq!(seen.first(), Some(&Subject::Person(island::MARO)), "{seen:?}");
    // Looking the other way he is not on offer at all.
    assert!(!inspect::rank(&game, eye, -to_maro, 45.0).contains(&Subject::Person(island::MARO)));
    // Somebody indoors cannot be looked at, but their house can.
    let mut night = game_at(island::START, 0.0);
    night.clock = 3.0 * 86_400.0 + 2.0 * 3600.0;
    night.people[island::MARO].met = true;
    tango_core::people::settle(&mut night.people, &night.errands, &night.world, night.clock);
    assert!(inspect::place_of(&night, Subject::Person(island::MARO)).is_none());
    let home = night.world.obstacles.iter().position(|o| o.look == Look::House && inspect::tenant(&night, o) == Some(island::MARO)).unwrap();
    let card = inspect::card(&night, Subject::Fixture(home));
    assert_eq!(card.title, "Maro's house");
    assert_eq!(card.now[0], "Maro is in, and asleep.");
}

#[test]
fn every_subject_has_something_to_say() {
    let game = Game::in_world(island(), island::START, 0.0);
    let mut all = vec![Subject::Rover, Subject::Bot, Subject::Ferry];
    all.extend((0..game.people.len()).map(Subject::Person));
    all.extend((0..game.items.len()).map(Subject::Item));
    all.extend((0..game.flock.as_ref().unwrap().sheep.len()).map(Subject::Sheep));
    let looks = [Look::House, Look::Depot, Look::Bunker, Look::Charger, Look::JettyCharger, Look::Skiff, Look::Relay, Look::Signpost, Look::Timetable, Look::Engine, Look::Hut, Look::Mast];
    all.extend(game.world.obstacles.iter().enumerate().filter(|(_, o)| looks.contains(&o.look)).map(|(k, _)| Subject::Fixture(k)));
    for s in all {
        let card = inspect::card(&game, s);
        assert!(!card.title.is_empty() && !card.kind.is_empty(), "{s:?} has no name: {card:?}");
        assert!(!card.now.is_empty() || !card.about.is_empty(), "{s:?} has nothing to say: {card:?}");
        for line in card.now.iter().chain(&card.about) {
            assert!(line.chars().next().is_some_and(|c| c.is_uppercase() || c.is_ascii_digit()), "{s:?}: {line}");
        }
    }
}

#[test]
fn dismissing_a_notification_does_not_hide_the_next_recovery_from_history() {
    let mut game = Game::in_world(island(), island::START, island::START_HEADING);
    game.recover();
    game.events.clear();
    game.recover();
    let save = game.save();
    game.load(&save).unwrap();
    assert_eq!(game.ledger.count(|d| matches!(d, Deed::Recovered)), 2);
}
