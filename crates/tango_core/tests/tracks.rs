// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Ground that remembers: what goes over it leaves a mark, the mark changes
//! how it drives, and time takes it away again.

use std::sync::Arc;
use tango_core::game::Game;
use tango_core::glam::{Vec2, Vec3, Vec3Swizzles};
use tango_core::inspect::{self, Subject};
use tango_core::island;
use tango_core::marks::{Maker, chunk_of};
use tango_core::rover::Controls;
use tango_core::weather::Sky;
use tango_core::world::{Surface, World};

const HERE: Vec2 = Vec2::new(1000.0, 1000.0);

fn bench(surface: Surface, grade: f32) -> Game {
    let mut game = crate::all_wheels(Game::in_world(Arc::new(World::bench(surface, 0.0, -grade)), HERE, 0.0));
    drive(&mut game, 0.0, 1.0);
    game
}

fn drive(game: &mut Game, throttle: f32, seconds: f32) {
    let input = Controls { throttle, ..Default::default() };
    for _ in 0..(seconds * 60.0) as usize {
        game.tick(&input, 1.0 / 60.0);
    }
}

/// Metres made up the hill in a few seconds from a standing start.
fn climb(game: &mut Game, seconds: f32) -> f32 {
    game.place_rover(HERE, 0.0);
    drive(game, 0.0, 0.5);
    drive(game, 1.0, seconds);
    HERE.y - game.rover.pos.z
}

fn soaked() -> Sky {
    Sky { wet: 1.0, ..Sky::FAIR }
}

#[test]
fn wheels_leave_two_lines_and_nothing_on_a_hard_road() {
    let mut snow = bench(Surface::Snow, 0.0);
    drive(&mut snow, 0.6, 3.0);
    let marks = &snow.world.marks;
    let behind = snow.rover.pos.z + 1.0;
    assert!(marks.at(999.75, behind) > 0.3 && marks.at(1000.25, behind) > 0.3);
    assert_eq!(marks.at(1000.0, behind), 0.0, "the belly touches nothing");
    let ground = snow.world.ground(1000.25, behind);
    assert!(ground.height < snow.world.ground(1000.0, behind).height - 0.02, "the track lies lower");

    let mut road = bench(Surface::Asphalt, 0.0);
    drive(&mut road, 1.0, 3.0);
    assert!(road.world.marks.save().is_empty());
}

#[test]
fn a_packed_track_is_the_easy_way_up_a_snowy_hill() {
    let mut game = bench(Surface::Snow, 0.1);
    let fresh = climb(&mut game, 5.0);
    for _ in 0..4 {
        climb(&mut game, 5.0);
    }
    let packed = climb(&mut game, 5.0);
    assert!(packed > fresh * 1.15, "fresh {fresh}, packed {packed}");
}

#[test]
fn a_worn_line_over_turf_is_quick_when_dry_and_grease_in_the_rain() {
    let rolls = |worn: bool, wet: bool| {
        let mut game = bench(Surface::Grass, 0.0);
        if worn {
            game.world.marks.stroke(Vec2::new(999.75, 1002.0), Vec2::new(999.75, 960.0), 0.12, 0.7, 1.0);
            game.world.marks.stroke(Vec2::new(1000.25, 1002.0), Vec2::new(1000.25, 960.0), 0.12, 0.7, 1.0);
        }
        if wet {
            game.force_sky(Some(soaked()));
        }
        climb(&mut game, 4.0)
    };
    assert!(rolls(true, false) > rolls(false, false) * 1.02);
    assert!(rolls(true, true) < rolls(false, true) * 0.97);
}

#[test]
fn soft_tyres_go_easier_on_the_ground() {
    let pressed = |soft: bool| {
        let mut game = bench(Surface::Grass, 0.0);
        if soft {
            game.rover.tyres.service(true);
            drive(&mut game, 0.0, 4.0);
        }
        drive(&mut game, 0.6, 3.0);
        game.world.marks.near(Vec2::new(1000.25, game.rover.pos.z + 1.5), 0.2).unwrap().1
    };
    let (soft, firm) = (pressed(true), pressed(false));
    assert!(soft < firm * 0.8, "soft {soft}, firm {firm}");
}

#[test]
fn spinning_in_a_bog_digs_a_hole_but_not_a_grave() {
    let mut game = bench(Surface::Mud, 0.35);
    drive(&mut game, 1.0, 8.0);
    let (_, worst) = game.world.marks.near(game.rover.pos.xz(), 0.5).unwrap();
    assert!(worst > 0.7, "dug {worst}");
    // It can still back down out of it.
    let stuck = game.rover.pos.z;
    drive(&mut game, -1.0, 5.0);
    assert!(game.rover.pos.z > stuck + 2.0);
}

#[test]
fn a_single_pass_is_gone_in_days_and_a_worn_path_stays_for_weeks() {
    let world = World::bench(Surface::Grass, 0.0, 0.0);
    let marks = &world.marks;
    let (once, often) = (Vec2::new(1000.0, 1000.0), Vec2::new(1003.0, 1000.0));
    marks.dab(once, Vec2::Y, Vec2::splat(0.2), 0.15, 1.0);
    marks.dab(often, Vec2::Y, Vec2::splat(0.2), 0.7, 1.0);
    let days = |from: i32, to: i32| (from * 48..to * 48).for_each(|half_hour| marks.tend(&world, half_hour as f64 * 1800.0, |_| 0.0));
    days(0, 2);
    assert_eq!(marks.at(once.x, once.y), 0.0);
    assert!(marks.at(often.x, often.y) > 0.5);
    days(2, 30);
    assert_eq!(marks.at(often.x, often.y), 0.0, "even that grows over");
}

#[test]
fn tracks_are_there_after_a_save_and_say_who_made_them() {
    let world = crate::shared_island();
    // On the turf beside the depot yard.
    let at = (0..400)
        .map(|k| island::START + Vec2::from_angle(k as f32 * 2.4) * (10.0 + k as f32 * 0.2))
        .find(|p| (0..6).all(|i| world.land(p.x, p.y - i as f32).surface == Surface::Grass) && world.obstacles.iter().all(|o| o.centre.xz().distance(*p) > 9.0))
        .unwrap();
    let mut game = Game::in_world(world.clone(), at, 0.0);
    drive(&mut game, 0.5, 2.0);
    let world = game.world.clone();
    let track = world.marks.near(Vec2::new(at.x, at.y - 0.5), 0.5).expect("a track").0;
    let (cx, cz) = chunk_of(track);
    assert!(world.marks.passes(cx, cz).iter().any(|p| p.who == Maker::Rover));
    let saved = game.save();

    // The depot once had a sled to tow, which left marks and history of its own.
    let mut saved: serde_json::Value = serde_json::from_str(&saved).unwrap();
    for chunk in saved["tracks"].as_array_mut().unwrap() {
        let passes = chunk["passes"].as_array_mut().unwrap();
        passes.insert(0, serde_json::json!({"who": "Sled", "t": 1.0, "way": 0.5}));
    }
    saved["tow"] = serde_json::json!("depot-sled");
    let mut sled = saved["items"][0].clone();
    (sled["tag"], sled["kind"]) = ("depot-sled".into(), "Sled".into());
    let items = saved["items"].as_array_mut().unwrap();
    items.push(sled);
    let last = items.len() - 1;
    let (t, here) = (saved["clock"].clone(), serde_json::json!([at.x, at.y]));
    for deed in [serde_json::json!({"Hitched": last}), serde_json::json!({"Jaunted": [0, 0]})] {
        saved["ledger"]["entries"].as_array_mut().unwrap().push(serde_json::json!({"t": t, "at": here, "deed": deed}));
    }

    let mut later = Game::in_world(crate::shared_island(), island::START, 0.0);
    assert!(later.world.marks.near(track, 0.1).is_none());
    later.load(&saved.to_string()).unwrap();
    assert_eq!(later.items.len(), game.items.len());
    assert_eq!(later.ledger.entries, game.ledger.entries);
    assert!((later.world.marks.at(track.x, track.y) - world.marks.at(track.x, track.y)).abs() < 0.04);
    assert!(later.world.marks.passes(cx, cz).iter().any(|p| p.who == Maker::Rover));
    // A new game on the same island starts on ground nobody has touched.
    let fresh = Game::in_world(later.world.clone(), island::START, 0.0);
    assert!(fresh.world.marks.near(track, 0.1).is_none());
    assert!(later.world.marks.near(track, 0.1).is_some(), "and leaves the other game's alone");
}

#[test]
fn looking_at_a_track_says_who_went_which_way() {
    let mut game = bench(Surface::Sand, 0.0);
    drive(&mut game, 0.6, 5.0);
    let mut at = Vec3::new(1000.25, 0.0, game.rover.pos.z + 1.0);
    at.y = game.world.height(at.x, at.z);
    let eye = at + Vec3::new(3.0, 2.0, 0.0);
    let seen = inspect::rank(&game, eye, (at - eye).normalize(), 40.0);
    let track = seen.into_iter().find(|s| matches!(s, Subject::Track(..))).expect("the track is there to look at");
    let card = inspect::card(&game, track);
    assert_eq!(card.title, "Wheel tracks");
    assert_eq!(card.kind, "Pressed into the sand");
    assert!(card.past.iter().any(|(_, line)| line == "You came by, heading north."), "{:?}", card.past);
    // Clean ground has nothing to say.
    let aside = inspect::rank(&game, eye + Vec3::X * 20.0, -Vec3::Y, 40.0);
    assert!(!aside.iter().any(|s| matches!(s, Subject::Track(..))));
}

#[test]
fn an_ordinary_day_on_the_island_writes_itself_on_the_ground() {
    let mut game = Game::in_world(crate::shared_island(), island::START, island::START_HEADING);
    // Two island hours: people about, the flock grazing.
    for _ in 0..240 * 30 {
        game.tick(&Controls::default(), 1.0 / 30.0);
    }
    let saved = game.world.marks.save();
    let made_by = |f: &dyn Fn(Maker) -> bool| saved.iter().filter(|c| c.passes.iter().any(|p| f(p.who))).count();
    assert!(made_by(&|m| matches!(m, Maker::Person(_))) > 3, "footprints");
    assert!(made_by(&|m| m == Maker::Sheep) > 3, "hoofprints");
    // And does not swell the save beyond reason.
    let size = game.save().len();
    assert!(size < 1_500_000, "{size} bytes from {} chunks", saved.len());
}
