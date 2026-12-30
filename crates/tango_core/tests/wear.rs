// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What the rover's body shows of where it has been: dirt off the road
//! and scrapes off walls.

use crate::shared_island as island;
use tango_core::game::events::MotionEvent::{Knock, Scuffed};
use std::sync::Arc;
use tango_core::game::{Event, Game};
use tango_core::glam::{Vec2, Vec3, Vec3Swizzles};
use tango_core::inspect::{self, Subject};
use tango_core::island;
use tango_core::people::heading_to;
use tango_core::rover::Controls;
use tango_core::weather::Sky;
use tango_core::world::{Look, Surface, World};

fn game_at(at: Vec2, heading: f32) -> Game {
    let mut game = Game::in_world(island(), at, heading);
    game.force_sky(Some(Sky::FAIR));
    game
}

fn bench(surface: Surface) -> Game {
    Game::in_world(Arc::new(World::bench(surface, 0.0, 0.0)), Vec2::new(1000.0, 1000.0), 0.0)
}

fn run(game: &mut Game, input: Controls, seconds: f32) -> Vec<Event> {
    let mut seen = Vec::new();
    for _ in 0..(seconds * 60.0) as usize {
        game.tick(&input, 1.0 / 60.0);
        seen.append(&mut game.events);
    }
    seen
}

const GO: Controls = Controls { throttle: 1.0, steer: 0.0, handbrake: false, reach: 0.0, wrist: 0.0 };
const IDLE: Controls = Controls { throttle: 0.0, steer: 0.0, handbrake: false, reach: 0.0, wrist: 0.0 };

fn card(game: &Game) -> String {
    let c = inspect::card(game, Subject::Rover);
    c.now.iter().chain(c.past.iter().map(|(_, line)| line)).cloned().collect::<Vec<_>>().join("\n")
}

#[test]
fn mud_cakes_on_in_a_bog_stays_off_on_the_road_and_rain_takes_it_off_again() {
    let mut road = bench(Surface::Asphalt);
    run(&mut road, GO, 20.0);
    assert_eq!(road.wear.mud, 0.0, "a made road leaves nothing on it");
    let mut bog = bench(Surface::Mud);
    run(&mut bog, GO, 6.0);
    let some = bog.wear.mud;
    assert!(some > 0.05 && some < 0.6, "a few seconds in a bog is a start: {some}");
    run(&mut bog, GO, 40.0);
    let caked = bog.wear.mud;
    assert!(caked > 0.6, "most of a minute in it is a mess: {caked}");
    assert!(card(&bog).to_lowercase().contains("mud"), "and looking at the rover says so:\n{}", card(&bog));
    // A save keeps it dirty.
    let text = bog.save();
    let mut again = Game::in_world(bog.world.clone(), Vec2::new(1000.0, 1000.0), 0.0);
    again.load(&text).unwrap();
    assert_eq!(again.wear.mud, caked);
    // Parked under a downpour it comes clean, slowly.
    bog.force_sky(Some(Sky { rain: 1.0, wet: 1.0, cover: 1.0, ..Sky::FAIR }));
    run(&mut bog, IDLE, 60.0);
    assert!(bog.wear.mud < caked - 0.15, "a minute of hard rain: {} from {caked}", bog.wear.mud);
    run(&mut bog, IDLE, 240.0);
    assert!(bog.wear.mud < 0.05, "and a long shower finishes the job: {}", bog.wear.mud);
    // Wheels in standing water do it in seconds.
    let mut ford = bench(Surface::Water);
    ford.wear.mud = 0.9;
    run(&mut ford, GO, 12.0);
    assert!(ford.wear.mud < 0.2, "a ford rinses the wheels: {}", ford.wear.mud);
}

#[test]
fn driving_into_a_house_leaves_a_scrape_on_the_nose_for_good() {
    let world = island();
    // Level with the ground it is driven at from, or a nudge is a run downhill.
    let level = |o: &&tango_core::world::Obstacle| {
        let out = o.dir_to_world(Vec3::Z).xz().normalize();
        let up = |d: f32| o.centre.xz() + out * (o.half.z + d);
        let (near, off) = (up(1.0), up(8.0));
        (world.height(near.x, near.y) - world.height(off.x, off.y)).abs() < 0.4
    };
    let house = world.obstacles.iter().filter(|o| o.look == Look::House).filter(level).min_by(|a, b| a.centre.xz().distance(island::START).total_cmp(&b.centre.xz().distance(island::START))).unwrap();
    // Square on to its long wall from eight metres off.
    let out = house.dir_to_world(Vec3::Z).xz().normalize();
    let from = house.centre.xz() + out * (house.half.z + 8.0);
    let mut game = game_at(from, heading_to(-out));
    // It came scuffed: a few marks nobody now remembers making.
    let old = game.wear.scuffs.len();
    assert!(old > 0 && game.wear.scuffs.iter().all(|s| s.t < 0.0));
    assert!(card(&game).contains("from before your time"), "{}", card(&game));
    let seen = run(&mut game, GO, 8.0);
    assert!(seen.contains(&Event::Motion(Scuffed)), "it hit the wall: {:?}", seen.iter().filter(|e| matches!(e, Event::Motion(Knock(_)))).collect::<Vec<_>>());
    let s = *game.wear.scuffs.iter().find(|s| s.t >= 0.0).unwrap();
    let h = game.rover.spec.body_half;
    assert!(s.at[2] < -h.z + 0.08, "the mark is at the front, at {:?}", s.at);
    assert!(s.kmh > 9.0);
    assert!(card(&game).contains("A scrape on"), "{}", card(&game));
    // Backing off and doing it again deepens marks, it does not pile them up without end.
    for _ in 0..4 {
        run(&mut game, Controls { throttle: -1.0, ..IDLE }, 3.0);
        run(&mut game, GO, 5.0);
    }
    assert!(game.wear.scuffs.len() <= old + 12, "{} marks from five knocks", game.wear.scuffs.len());
    // A soft nudge marks nothing.
    let before = game.wear.scuffs.clone();
    run(&mut game, Controls { throttle: -0.3, ..IDLE }, 1.0);
    run(&mut game, Controls { throttle: 0.25, ..IDLE }, 6.0);
    assert_eq!(game.wear.scuffs, before);
    // And the marks are in the save.
    let text = game.save();
    let mut again = game_at(island::START, 0.0);
    again.load(&text).unwrap();
    assert_eq!(again.wear.scuffs, before);
}
