// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use crate::shared_island as island;
use serde_json::{Value, json};
use tango_core::game::Game;
use tango_core::island;
use tango_core::rover::Controls;

fn fresh() -> Game {
    Game::in_world(island(), island::START, island::START_HEADING)
}

fn loaded(text: &str) -> Game {
    let mut game = fresh();
    game.load(text).unwrap();
    game
}

fn parsed(text: &str) -> Value {
    serde_json::from_str(text).unwrap()
}

/// An evening with something going on in it: people out, a hole in a wall,
/// the tote moved and the rover driven off.
fn evening() -> String {
    let mut game = fresh();
    game.clock += 6.0 * 3600.0;
    let go = Controls { throttle: 0.6, ..Default::default() };
    for _ in 0..240 {
        game.tick(&go, 1.0 / 60.0);
    }
    let shed = game.world.obstacles.iter().position(|o| o.look == tango_core::world::Look::Leanto).unwrap();
    game.break_wall(shed, 3, 0.3, 20.0).unwrap();
    for _ in 0..60 {
        game.tick(&Controls::default(), 1.0 / 60.0);
    }
    game.save()
}

#[test]
fn a_save_comes_back_exactly_as_it_was_written() {
    let text = evening();
    let told = |text: &str| {
        let mut save = parsed(text);
        // Whoever was in their own doorway has gone in by the time it is loaded.
        for p in save["people"].as_array_mut().unwrap() {
            p.as_object_mut().unwrap().remove("outdoors");
        }
        save
    };
    assert_eq!(told(&loaded(&text).save()), told(&text));
}

#[test]
fn a_save_of_another_island_or_another_time_is_refused_and_changes_nothing() {
    let text = evening();
    let mut game = loaded(&text);
    let before = game.save();
    let damaged: [fn(&mut Value); 3] = [
        |save| save["seed"] = 7.into(),
        |save| save["version"] = 5.into(),
        |save| save["rover"]["pos"][1] = Value::Null,
    ];
    for spoil in damaged {
        let mut other = parsed(&text);
        spoil(&mut other);
        assert!(game.load(&other.to_string()).is_err());
    }
    assert!(game.load("{ not a save").is_err());
    assert_eq!(game.save(), before);
}

#[test]
fn an_absent_feature_keeps_its_section_only_for_the_loaded_island() {
    let text = evening();
    let mut other = parsed(&text);
    other["orchard"] = json!({"found": ["apple"], "people": [1, 2], "watered": false});
    let mut game = loaded(&other.to_string());
    game.tick(&Controls::default(), 1.0 / 60.0);
    assert_eq!(parsed(&game.save())["orchard"], other["orchard"]);
    game.load(&text).unwrap();
    assert!(parsed(&game.save()).get("orchard").is_none());
}

/// A kind of thing is a file, and files get retired. A save that still
/// has one loads; the thing that took its tag starts where the island puts it.
#[test]
fn a_kind_of_thing_the_island_no_longer_has_does_not_spoil_the_save() {
    let text = evening();
    let mut save = parsed(&text);
    let tote = save["items"].as_array().unwrap().iter().position(|i| i["tag"] == "jetty-tote").unwrap();
    save["items"][tote]["kind"] = json!("Harpoon");
    save["items"][tote]["pos"] = json!([2600.0, 30.0, 2380.0]);
    let (odd, plain, fresh) = (loaded(&save.to_string()), loaded(&text), fresh());
    let at = |game: &Game, tag: &str| game.items[island::tagged(&game.items, tag).unwrap()].pos;
    assert_eq!(at(&odd, "jetty-tote"), at(&fresh, "jetty-tote"), "the tote is not moved to where a harpoon lay");
    assert_eq!(at(&odd, "jetty-battery"), at(&plain, "jetty-battery"), "everything else is where it was saved");
}

#[test]
fn returning_rebuilds_what_the_session_had_lost() {
    let text = evening();
    let mut game = loaded(&text);
    let before = game.save();
    assert!(game.flock.is_some());
    game.flock = None;
    game.gossip.news.clear();
    game.load(&text).unwrap();
    assert_eq!(game.save(), before);
}
