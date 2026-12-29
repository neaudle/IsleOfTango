// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A save names what it is talking about, so the island's lists can gain,
//! lose and reorder people, things, places and buildings without a
//! player's history landing on a neighbour.

use serde_json::{json, Value};
use std::collections::HashSet;
use std::sync::{Arc, OnceLock};
use tango_core::game::Game;
use tango_core::glam::{Vec3, Vec3Swizzles};
use tango_core::island;
use tango_core::ledger::{Deed, Entry};
use tango_core::people::Stage;
use tango_core::roster;
use tango_core::world::{Look, World};

fn island() -> Arc<World> {
    static WORLD: OnceLock<Arc<World>> = OnceLock::new();
    WORLD.get_or_init(|| Arc::new(World::new(42))).clone()
}

struct Told {
    game: Game,
    lamp: usize,
    lamp_at: Vec3,
    tarn: usize,
    shed: usize,
}

/// A game with some history in it: a thing moved and ridden, a job done,
/// somebody met, a place found and a hole in Tove's lean-to.
fn told() -> Told {
    let mut game = Game::in_world(island(), island::START, island::START_HEADING);
    let lamp = island::tagged(&game.items, "signal-lamp").unwrap();
    let paint = island::tagged(&game.items, "hull-paint").unwrap();
    let tarn = game.world.place_named("Mirror Tarn").unwrap();
    let at = game.rover.pos + game.rover.forward() * 3.0;
    let lamp_at = Vec3::new(at.x, game.world.height(at.x, at.z) + game.items[lamp].half.y, at.z);
    game.items[lamp].pos = lamp_at;
    game.ledger.rides[lamp] = 123.0;
    game.errands[island::BELT_ERRAND].stage = Stage::Done;
    game.errands[island::BELT_ERRAND].finished = Some(game.clock);
    game.people[island::KAEDE].met = true;
    let here = game.rover.pos.xz();
    for deed in [
        Deed::Lifted(lamp),
        Deed::Handed(island::TOVE, paint),
        Deed::Found(tarn),
        Deed::Finished(island::BELT_ERRAND),
        Deed::Met(island::KAEDE),
        Deed::Tipped,
    ] {
        game.ledger.write(game.clock, here, deed);
    }
    let shed = game
        .world
        .obstacles
        .iter()
        .enumerate()
        .filter(|(_, o)| o.look == Look::Leanto)
        .min_by(|a, b| a.1.centre.xz().distance(game.people[island::TOVE].door).total_cmp(&b.1.centre.xz().distance(game.people[island::TOVE].door)))
        .unwrap()
        .0;
    game.break_wall(shed, 3, 0.3, 20.0, false).unwrap();
    assert!(game.ledger.entries.iter().any(|e| matches!(e.deed, Deed::Broke(0, _))));
    Told { game, lamp, lamp_at, tarn, shed }
}

fn same_story(was: &Told, text: &str) {
    let mut later = Game::in_world(island(), island::START, island::START_HEADING);
    // The outgoing session may have reordered jobs or retired residents.
    // Its indices must never decide who inherits this story.
    later.errands.reverse();
    later.people.clear();
    later.load(text).unwrap();
    assert_eq!(later.ledger.entries, was.game.ledger.entries, "every line still names who and what it did");
    assert!(later.items[was.lamp].pos.distance(was.lamp_at) < 1e-3, "the lamp is where it was left");
    assert_eq!(later.ledger.rides[was.lamp], 123.0);
    assert_eq!(later.errands[island::BELT_ERRAND].stage, Stage::Done);
    assert_eq!(later.errands[island::PAINT_ERRAND].stage, Stage::Waiting);
    assert!(later.people[island::KAEDE].met && !later.people[island::BRAM].met);
    assert!(later.found[was.tarn].is_none(), "a line in the book is not a visit");
    assert_eq!(later.holes.len(), 1);
    assert_eq!(later.holes[0].ob, was.shed, "the hole is in the wall it was made in");
    assert_eq!(later.holes[0].keeper, was.game.holes[0].keeper);
}

#[test]
fn a_save_reads_the_same_back() {
    let was = told();
    same_story(&was, &was.game.save());
}

/// The save as an island with a stranger at the head of every list would
/// have written it: everything that island counted is one further along,
/// and it remembers things about the strangers too.
#[test]
fn a_save_from_an_island_that_counted_differently_keeps_its_story_straight() {
    let was = told();
    let mut save: Value = serde_json::from_str(&was.game.save()).unwrap();
    let front = |list: &mut Value, v: Value| list.as_array_mut().unwrap().insert(0, v);
    front(&mut save["items"], json!({"tag": "long-gone", "kind": "Parcel", "pos": [1.0, 2.0, 3.0], "rot": [0.0, 0.0, 0.0, 1.0], "vel": [0.0, 0.0, 0.0], "ang": [0.0, 0.0, 0.0]}));
    front(&mut save["people"], json!({"name": "Nobody", "pos": [0.0, 0.0], "heading": 0.0, "met": true}));
    front(&mut save["places"], json!("Nowhere"));
    let mut gone = save["errands"][0].clone();
    gone["key"] = json!("long-gone");
    gone["stage"] = json!("Done");
    front(&mut save["errands"], gone);
    // A hole in a shed that has since been pulled down.
    let mut hole = save["holes"][0].clone();
    hole["keeper"] = json!(0);
    front(&mut save["holes"], hole);
    front(&mut save["hole_sites"], json!([10.0, 10.0]));
    let live = &mut save["holes"][1];
    for who in ["keeper", "seen_by"] {
        if let Some(k) = live[who].as_u64() {
            live[who] = json!(k + 1);
        }
    }
    // The building itself is somewhere else in that island's list.
    live["ob"] = json!(0);
    front(&mut save["ledger"]["rides"], json!(9.0));
    front(&mut save["ledger"]["last"], json!("Rack"));
    let entries: Vec<Entry> = serde_json::from_value(save["ledger"]["entries"].clone()).unwrap();
    let mut shifted: Vec<Entry> = entries
        .iter()
        .map(|e| Entry {
            deed: match e.deed {
                Deed::Lifted(i) => Deed::Lifted(i + 1),
                Deed::Handed(p, i) => Deed::Handed(p + 1, i + 1),
                Deed::Found(p) => Deed::Found(p + 1),
                Deed::Finished(x) => Deed::Finished(x + 1),
                Deed::Met(p) => Deed::Met(p + 1),
                Deed::Broke(h, kmh) => Deed::Broke(h + 1, kmh),
                Deed::Noticed(p, h) => Deed::Noticed(p + 1, h + 1),
                Deed::Tipped => Deed::Tipped,
                other => panic!("the test does not shift {other:?}"),
            },
            ..*e
        })
        .collect();
    // What that island remembered about its strangers.
    let about = |deed| Entry { deed, ..entries[0] };
    for deed in [Deed::Lifted(0), Deed::Handed(0, 3), Deed::Handed(2, 0), Deed::Found(0), Deed::Finished(0), Deed::Broke(0, 30.0), Deed::Noticed(1, 0)] {
        shifted.insert(2, about(deed));
    }
    save["ledger"]["entries"] = serde_json::to_value(&shifted).unwrap();
    same_story(&was, &save.to_string());
}

/// Saves written before version 5 named nothing. They are read against the
/// island as it stood then.
#[test]
fn a_save_from_before_things_had_names_still_loads() {
    let mut was = told();
    // A neighbour who has moved in since cannot have been written down.
    let there: Vec<bool> = was.game.people.iter().map(|p| roster::v4::PEOPLE.contains(&p.name)).collect();
    for h in &mut was.game.holes {
        h.keeper = h.keeper.filter(|&k| there[k]);
    }
    was.game.ledger.entries.retain(|e| !matches!(e.deed, Deed::Met(p) | Deed::Noticed(p, _) if !there[p]));
    let mut save: Value = serde_json::from_str(&was.game.save()).unwrap();
    save["version"] = json!(4);
    let top = save.as_object_mut().unwrap();
    top.remove("places");
    top.remove("hole_sites");
    // That island counted its people, things and errands in the order they
    // were first written down, which is not the order they stand in today.
    let people = &was.game.people;
    let thing = |now: usize| roster::v4::ITEMS.iter().position(|tag| *tag == was.game.items[now].tag).unwrap();
    let person = |now: usize| roster::v4::PEOPLE.iter().position(|name| *name == people[now].name).unwrap();
    let job = |now: usize| roster::v4::ERRANDS.iter().position(|tag| *tag == was.game.items[was.game.errands[now].item].tag).unwrap();
    let as_then = |list: &mut Value, order: &[&str], name: &str| {
        let was: Vec<Value> = list.as_array().unwrap().clone();
        *list = order.iter().map(|n| was.iter().find(|v| v[name] == *n).unwrap().clone()).collect();
    };
    as_then(&mut save["people"], &roster::v4::PEOPLE, "name");
    as_then(&mut save["errands"], &roster::v4::ERRANDS, "key");
    as_then(&mut save["items"], &roster::v4::ITEMS, "tag");
    for item in save["items"].as_array_mut().unwrap() {
        item.as_object_mut().unwrap().remove("tag");
    }
    let rides: Vec<f32> = serde_json::from_value(save["ledger"]["rides"].clone()).unwrap();
    let mut rides_then = vec![0.0; roster::v4::ITEMS.len()];
    for (now, ridden) in rides.iter().enumerate() {
        // A thing the island has gained since was not there to ride.
        if let Some(then) = roster::v4::ITEMS.iter().position(|tag| *tag == was.game.items[now].tag) {
            rides_then[then] = *ridden;
        }
    }
    save["ledger"]["rides"] = json!(rides_then);
    for errand in save["errands"].as_array_mut().unwrap() {
        errand.as_object_mut().unwrap().remove("key");
    }
    for hole in save["holes"].as_array_mut().unwrap() {
        for who in ["keeper", "seen_by"] {
            // Nobody who has moved in since could have been written down.
            if let Some(k) = hole[who].as_u64() {
                hole[who] = json!(roster::v4::PEOPLE.iter().position(|name| *name == people[k as usize].name));
            }
        }
    }
    let entries: Vec<Entry> = serde_json::from_value(save["ledger"]["entries"].clone()).unwrap();
    let then: Vec<Entry> = entries
        .iter()
        .map(|e| Entry {
            deed: match e.deed {
                Deed::Lifted(i) => Deed::Lifted(thing(i)),
                Deed::Handed(p, i) => Deed::Handed(person(p), thing(i)),
                Deed::Finished(x) => Deed::Finished(job(x)),
                Deed::Met(p) => Deed::Met(person(p)),
                Deed::Noticed(p, h) => Deed::Noticed(person(p), h),
                other => other,
            },
            ..*e
        })
        .collect();
    assert_ne!(then, entries, "today's order is that island's order: this proves nothing");
    save["ledger"]["entries"] = serde_json::to_value(&then).unwrap();
    same_story(&was, &save.to_string());
}

#[test]
fn everything_a_save_names_has_a_name_of_its_own() {
    let game = Game::in_world(island(), island::START, island::START_HEADING);
    let all_differ = |names: Vec<&str>, what: &str| {
        assert!(names.iter().all(|n| !n.is_empty()), "every {what} needs a name: {names:?}");
        assert_eq!(names.iter().collect::<HashSet<_>>().len(), names.len(), "two {what}s share a name: {names:?}");
    };
    all_differ(game.items.iter().map(|i| i.tag).collect(), "thing");
    all_differ(game.people.iter().map(|p| p.name).collect(), "resident");
    all_differ(game.world.places.iter().map(|p| p.name).collect(), "place");
    all_differ(game.errands.iter().map(|e| game.items[e.item].tag).collect(), "errand");
    // The lists old saves are read against are history. If one of these
    // fails, a name was changed or reused; old saves would lose that thing.
    for tag in roster::v4::ITEMS {
        assert!(island::tagged(&game.items, tag).is_some(), "{tag} is gone: old saves can no longer place it");
    }
    assert_eq!(game.tins.len(), 2, "both dinner tins are in stock");
}
