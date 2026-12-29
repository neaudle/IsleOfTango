// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What people tell each other: it happened, they know it because they saw
//! it or were told, and a rover beside them hears.

use tango_core::game::Game;
use tango_core::glam::Vec2;
use tango_core::gossip::Topic;
use tango_core::ledger::Deed;
use tango_core::rover::Controls;

const DT: f32 = 1.0 / 20.0;

/// The rover on its lid in the depot yard at noon, among whoever is out.
fn spill() -> Game {
    let mut game = crate::new_game();
    game.tick(&Controls::default(), DT);
    game.rover.rot = tango_core::glam::Quat::from_rotation_z(std::f32::consts::PI) * game.rover.rot;
    game.rover.pos.y += 0.3;
    for _ in 0..(6.0 / DT) as u32 {
        game.tick(&Controls::default(), DT);
    }
    assert!(game.ledger.count(|d| matches!(d, Deed::Tipped)) > 0, "it never went over");
    game
}

#[test]
fn news_belongs_to_who_saw_it_and_travels_by_being_told() {
    let mut game = spill();
    let known = |game: &Game| game.gossip.news.iter().find(|n| matches!(n.entry.deed, Deed::Tipped)).map(|n| n.knows.clone()).expect("somebody saw it");
    let saw = known(&game);
    assert!(saw.iter().all(|(_, from)| from.is_none()));
    for (i, _) in &saw {
        assert!(game.people[*i].pos.distance(game.rover.pos) < 70.0, "{} was nowhere near", game.people[*i].name);
    }
    assert!(saw.len() < game.people.len() / 2, "the whole island cannot have seen it");

    // Who gets round to it, and when, is the luck of the afternoon: from one
    // start or another it has been seen to take three minutes, or eleven: at
    // any one meeting it comes up about one time in three.
    let mut told = false;
    for _ in 0..(900.0 / DT) as u32 {
        game.tick(&Controls::default(), DT);
        let now = known(&game);
        for (who, from) in &now {
            if let Some(from) = from {
                assert!(now.iter().any(|(k, _)| k == from) && who != from);
                told = true;
            }
        }
        if told {
            break;
        }
    }
    assert!(told, "nobody passed it on in fifteen minutes");

    let mut again = crate::new_game();
    again.load(&game.save()).unwrap();
    assert_eq!(known(&again), known(&game), "a load forgets who knows");
}

#[test]
fn a_rover_standing_by_learns_of_a_place_and_one_further_off_does_not() {
    let mut game = crate::new_game();
    let place = game.world.place_named("Halfway Hut").unwrap();
    // Two who are talking about it, wherever they are.
    let mut heard_from = None;
    for near in [false, true] {
        game.place_rover(Vec2::new(2300.0, 2500.0), 0.0);
        game.heard.fill(false);
        for _ in 0..(900.0 / DT) as u32 {
            game.tick(&Controls::default(), DT);
            let about = game.people.iter().position(|p| p.outdoors() && p.talk.is_some_and(|t| t.beat() == 0 && t.opened() && matches!(t.topic(), Some(Topic::Place(_)))));
            let Some(i) = about else { continue };
            let Some(Topic::Place(j)) = game.people[i].talk.and_then(|t| t.topic()) else { continue };
            if game.found[j].is_some() || game.heard[j] {
                continue;
            }
            if near {
                let at = game.people[i].at();
                let clear = |v: &Vec2| game.people.iter().all(|p| p.at().distance(*v) > 1.5);
                let spot = (0..16).map(|k| at + Vec2::from_angle(k as f32 * 0.4) * 5.0).find(clear).unwrap();
                game.place_rover(spot, 0.0);
            }
            for _ in 0..(5.0 / DT) as u32 {
                game.tick(&Controls::default(), DT);
            }
            assert_eq!(game.heard[j], near, "{} at {}", game.world.places[j].name, if near { "their side" } else { "a distance" });
            heard_from = Some(i);
            break;
        }
    }
    assert!(heard_from.is_some(), "nobody spoke of anywhere, {place}");
}

/// Everything said in a day of talk can be put into words, and nobody gets
/// a place out of a neighbour who would sooner show it themselves.
#[test]
fn there_is_always_something_to_say() {
    let mut game = crate::new_game();
    game.place_rover(Vec2::new(2300.0, 2500.0), 0.0);
    let (mut subjects, mut lines) = (std::collections::HashSet::new(), std::collections::HashSet::new());
    for _ in 0..(240.0 / DT) as u32 {
        game.tick(&Controls::default(), DT);
        for (i, p) in game.people.iter().enumerate() {
            let Some(topic) = p.talk.and_then(|t| t.topic()) else { continue };
            subjects.insert(format!("{topic:?}").split('(').next().unwrap().to_owned());
            if let Topic::Place(j) = topic {
                assert!(game.sights.iter().all(|s| s.place != j), "that was a secret");
            }
            if p.talk.unwrap().speaking() {
                let line = game.words(i).expect("words for it");
                assert!(line.chars().count() < 90, "a mouthful: {line}");
                lines.insert(line);
            }
        }
    }
    for l in &lines {
        println!("{l}");
    }
    assert!(subjects.len() >= 4, "they only talk about {subjects:?}");
    assert!(lines.len() > 25, "only {} things were said", lines.len());
}
