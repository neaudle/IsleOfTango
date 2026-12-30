// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use crate::shared_island as island;
use serde_json::Value;
use std::sync::Arc;
use tango_core::game::Game;
use tango_core::island;
use tango_core::ledger::Entry;
use tango_core::roster::{Map, Remap};
use tango_core::rover::Controls;
use tango_core::world::World;

const V5: &str = include_str!("saves/v5-jetty-evening.json");

/// The island each test loads into is its own: the ferry's deck is part of
/// the ground, and it is wherever the last game to touch it left it.

fn loaded(world: &Arc<World>, text: &str) -> Game {
    let mut game = Game::in_world(world.clone(), island::START, island::START_HEADING);
    game.load(text).unwrap();
    game
}

fn json(text: &str) -> Value {
    serde_json::from_str(text).unwrap()
}

/// Everything `was` says that `now` does not say too. `now` may say more:
/// a part of the game that has since begun saving something new.
fn lost(was: &Value, now: &Value, path: &str, out: &mut Vec<String>) {
    match (was, now) {
        (Value::Object(a), Value::Object(b)) => {
            for (key, v) in a {
                match b.get(key) {
                    Some(n) => lost(v, n, &format!("{path}/{key}"), out),
                    None => out.push(format!("{path}/{key} is gone")),
                }
            }
        }
        (Value::Array(a), Value::Array(b)) if a.len() == b.len() => {
            for (i, (v, n)) in a.iter().zip(b).enumerate() {
                lost(v, n, &format!("{path}/{i}"), out);
            }
        }
        _ if was == now => {}
        _ => out.push(format!("{path} was {was} and is now {now}")),
    }
}

/// Things these saves have that the island has since done away with. Nothing
/// is left of them to compare; anything else missing is a fault.
const RETIRED: [&str; 9] = ["kit-screen", "dinner-tin", "spare-tin", "relay-part", "hull-paint", "net-float", "signal-lamp", "drive-belt", "lamp-room-greens"];

/// The save as it was, without the lines about things that no longer happen.
fn still_told() -> Value {
    let mut save = json(V5);
    save["ledger"]["entries"].as_array_mut().unwrap().retain(|e| serde_json::from_value::<Entry>(e.clone()).is_ok());
    save
}

/// What `now` says, with its people and things back in the order
/// `was` counted them. The island's lists are free to change their order under a
/// save; the story is the same one whoever is counted first.
fn as_counted_by(was: &Value, now: &Value) -> Value {
    let named = |save: &Value, list: &str, name: &str| -> Vec<String> { save[list].as_array().unwrap().iter().map(|v| v[name].as_str().unwrap().to_string()).collect() };
    // Whatever is said now of the thing that was `i`th then.
    let same = |was: &Value, now: &Value, today: &[String], i: usize, n: &String| match today.iter().position(|t| t == n) {
        Some(at) => now[at].clone(),
        None if RETIRED.contains(&n.as_str()) => was[i].clone(),
        None => panic!("{n} is gone"),
    };
    let mut out = now.clone();
    let mut order = |list: &str, name: &str| {
        let (then, today) = (named(was, list, name), named(now, list, name));
        out[list] = then.iter().enumerate().map(|(i, n)| same(&was[list], &now[list], &today, i, n)).collect();
        Map::named(&today, then.len(), |n| then.iter().position(|t| t == n))
    };
    let (people, items) = (order("people", "name"), order("items", "tag"));
    let still = |list: &str| Map::same(now[list].as_array().map_or(0, Vec::len));
    // A place found since the save was written is one it has nothing to say about.
    let names = |save: &Value| -> Vec<String> { save["places"].as_array().map_or(Vec::new(), |all| all.iter().map(|v| v.as_str().unwrap().to_string()).collect()) };
    let (then, today) = (names(was), names(now));
    let places = if then.is_empty() {
        still("places")
    } else {
        for list in ["places"] {
            out[list] = then.iter().map(|n| now[list][today.iter().position(|t| t == n).unwrap()].clone()).collect();
        }
        Map::named(&today, then.len(), |n| then.iter().position(|t| t == n))
    };
    let back = Remap { people, items, places, holes: still("holes") };
    // What the ledger keeps for each thing goes with the thing.
    let (then, today) = (named(was, "items", "tag"), named(now, "items", "tag"));
    for kept in ["rides", "last"] {
        out["ledger"][kept] = then.iter().enumerate().map(|(i, n)| same(&was["ledger"][kept], &now["ledger"][kept], &today, i, n)).collect();
    }
    let entries: Vec<Entry> = serde_json::from_value(now["ledger"]["entries"].clone()).unwrap();
    let entries: Vec<Entry> = entries.iter().map(|e| Entry { deed: e.deed.moved(&back).unwrap(), ..*e }).collect();
    // By way of text, as a save is written: the numbers come out the same.
    out["ledger"]["entries"] = json(&serde_json::to_string(&entries).unwrap());
    out
}

#[test]
fn todays_save_comes_back_exactly_as_it_was_written() {
    let mut changed = Vec::new();
    let mut was = still_told();
    was.as_object_mut().unwrap().remove("safe");
    // The rover had a single 240 Wh battery. Compare the same fill
    // fraction in today's cells, keeping the original fixture intact.
    let wh = was.pointer_mut("/rover/battery_wh").unwrap();
    let expected = wh.as_f64().unwrap() as f32 / 240.0 * tango_core::rover::RoverSpec::starter().battery_wh;
    *wh = json(&serde_json::to_string(&expected).unwrap());
    // Nobody keeps count of who has met whom, or gives the rover trinkets.
    was["flock"].as_object_mut().unwrap().remove("met");
    was["wear"].as_object_mut().unwrap().remove("gifts");
    for p in was["people"].as_array_mut().unwrap() {
        p.as_object_mut().unwrap().remove("met");
    }
    // The tyres are what they are now, and nobody lets air out of them.
    was["rover"].as_object_mut().unwrap().remove("tyres");
    // Nor does it have gears.
    was["rover"]["drive"].as_object_mut().unwrap().remove("mode");
    let again = json(&loaded(&island(), V5).save());
    lost(&was, &as_counted_by(&was, &again), "", &mut changed);
    assert!(changed.is_empty(), "loading and saving again changed the story:\n{}", changed.join("\n"));
}

#[test]
fn a_save_of_another_island_is_refused_and_changes_nothing() {
    let mut game = loaded(&island(), V5);
    let before = game.save();
    let mut other = json(V5);
    other["seed"] = 7.into();
    assert!(game.load(&other.to_string()).is_err());
    assert!(game.load("{ not a save").is_err());
    let mut broken = json(V5);
    broken["rover"]["pos"][1] = Value::Null;
    assert!(game.load(&broken.to_string()).is_err());
    let mut missing_book = json(V5);
    missing_book["ledger"] = Value::Null;
    assert!(game.load(&missing_book.to_string()).is_err());
    assert_eq!(game.save(), before);
}

#[test]
fn an_absent_feature_keeps_its_section_only_for_the_loaded_island() {
    let mut game = loaded(&island(), V5);
    let mut other = json(V5);
    other["orchard"] = serde_json::json!({"found": ["apple"], "people": [1, 2], "watered": false});
    game.load(&other.to_string()).unwrap();
    game.tick(&Controls::default(), 1.0 / 60.0);
    let saved = json(&game.save());
    assert_eq!(saved["orchard"], other["orchard"]);
    assert_eq!(saved["found"], other["found"]);
    game.load(V5).unwrap();
    assert!(json(&game.save()).get("orchard").is_none());
}

#[test]
fn retired_deeds_leave_the_rest_of_the_story_intact() {
    let mut save = still_told();
    let mut told = json(V5)["ledger"]["entries"][0].clone();
    told["deed"] = serde_json::json!("Tipped");
    let entries = save["ledger"]["entries"].as_array_mut().unwrap();
    entries.push(told);
    let original = entries.clone();
    for deed in [serde_json::json!("Retired"), serde_json::json!({"RetiredTrip": [2, 5]})] {
        let mut line = entries[0].clone();
        line["deed"] = deed;
        entries.insert(1, line);
    }
    let mut game = loaded(&island(), &save.to_string());
    assert_eq!(as_counted_by(&save, &json(&game.save()))["ledger"]["entries"], Value::Array(original));

    save["ledger"]["entries"][1]["deed"] = serde_json::json!({"Knock": "broken"});
    let before = game.save();
    assert!(game.load(&save.to_string()).is_err());
    assert_eq!(game.save(), before);
}

/// A kind of thing is a file, and files get retired. A save that still
/// has one loads; the thing that took its tag starts where the island puts it.
#[test]
fn a_kind_of_thing_the_island_no_longer_has_does_not_spoil_the_save() {
    let mut save = json(V5);
    let tote = save["items"].as_array().unwrap().iter().position(|i| i["tag"] == "jetty-tote").unwrap();
    save["items"][tote]["kind"] = serde_json::json!("Harpoon");
    save["items"][tote]["pos"] = serde_json::json!([2600.0, 30.0, 2380.0]);
    let world = island();
    let (odd, plain) = (loaded(&world, &save.to_string()), loaded(&world, V5));
    let fresh = Game::in_world(world.clone(), island::START, island::START_HEADING);
    let at = |game: &Game, tag: &str| game.items[island::tagged(&game.items, tag).unwrap()].pos;
    assert_eq!(at(&odd, "jetty-tote"), at(&fresh, "jetty-tote"), "the tote is not moved to where a harpoon lay");
    assert_eq!(at(&odd, "jetty-battery"), at(&plain, "jetty-battery"), "everything else is where it was saved");
    assert_eq!(odd.ledger.entries, plain.ledger.entries);
}

/// Three hills were taken off the ends of the islands. Whoever saved on one
/// comes back on the nearest road, and a tow does not put them in the sea.
#[test]
fn a_rover_saved_on_land_that_has_gone_comes_back_on_a_road() {
    for (x, z) in [(700.0f32, 1720.0f32), (3980.0, 1230.0), (7720.0, 1880.0)] {
        let mut save = json(V5);
        save["safe"] = serde_json::json!([[x, z], 0.0]);
        save["rover"]["pos"] = serde_json::json!([x, 150.0, z]);
        let mut game = loaded(&island(), &save.to_string());
        let dry = |game: &mut Game| {
            for _ in 0..180 {
                game.tick(&Controls::default(), 1.0 / 60.0);
            }
            let p = game.rover.pos;
            assert!(!game.rover.flooded && !game.rover.tipped() && game.rover.grounded_wheels() == 4 && p.y > 0.0, "from {x},{z}: {p}");
            assert!(game.world.ground(p.x, p.z).water.is_none());
        };
        dry(&mut game);
        game.recover();
        dry(&mut game);
    }
}

#[test]
fn returning_to_the_jetty_rebuilds_sections_even_if_they_were_absent() {
    let mut game = loaded(&island(), V5);
    let evening = game.save();
    assert!(game.flock.is_some());

    game.flock = None;
    game.ledger.entries.clear();
    game.load(V5).unwrap();
    assert_eq!(game.save(), evening);
}
