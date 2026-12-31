// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The other island: getting there, and getting about on it.

use crate::shared_island;
use tango_core::game::Driver;
use tango_core::glam::{Vec2, Vec3Swizzles};
use tango_core::island::{START, sound, tagged};

const FRAME: f32 = 1.0 / 60.0;

fn place(name: &str) -> Vec2 {
    let world = shared_island();
    world.places[world.place_named(name).unwrap()].pos
}

/// How long it takes to drive all that way, if it ever gets there the right way up.
fn drive(parts: &[&str], way: Vec<Vec2>, cruise: f32, most: f32) -> Option<f32> {
    let mut game = crate::new_game();
    for tag in parts {
        let it = tagged(&game.items, tag).unwrap();
        game.fit(it);
    }
    let first = way[1] - way[0];
    game.place_rover(way[0], first.x.atan2(-first.y));
    let mut driver = Driver::along(way, cruise);
    let mut t = 0.0;
    while t < most && !driver.arrived() {
        let input = driver.controls(&game.rover);
        game.tick(&input, FRAME);
        t += FRAME;
    }
    (driver.arrived() && !game.rover.tipped()).then_some(t)
}

/// Worth setting out on, with a rock to rest on, and long enough to be a journey.
#[test]
fn floats_get_over_the_sound_from_rock_to_rock() {
    let way = [&sound::FROM[..], &sound::SKERRIES, &[Vec2::new(2952.0, 3552.0), sound::PUT_IN, Vec2::new(2888.0, 3598.0), Vec2::new(2862.0, 3616.0), Vec2::new(2854.0, 3634.0), Vec2::new(2880.0, 3622.0), place(sound::LANDING)]].concat();
    let took = drive(&["float-a", "float-b"], way, 5.0, 420.0);
    println!("over the sound in {took:?} s");
    assert!(took.is_some_and(|t| t > 60.0), "{took:?}");
}

/// The starting resident positions and absence of a road across the sound.
#[test]
fn nobody_has_any_business_on_the_other_island() {
    let game = crate::new_game();
    let far: Vec<&str> = game.people.iter().filter(|p| (p.pos.z > sound::SHORE) != (p.door.y > sound::SHORE)).map(|p| p.name).collect();
    assert!(far.is_empty(), "{far:?}");
    assert_eq!(game.world.route(START, place(sound::LANDING)).len(), 1, "a way by road over the sound");
}

#[test]
fn the_roads_over_there_take_a_rover_as_it_comes() {
    let world = shared_island();
    let runs: Vec<_> = [sound::RISE_ROAD, sound::SLAP_TRACK, sound::LAGOON_ROAD, sound::TARN_TRACK, sound::CROOK_BANK, "Bill Track"]
        .into_iter()
        .map(|name| {
            let way: Vec<Vec2> = world.roads.iter().find(|r| r.name == name).unwrap().pts.iter().map(|p| p.xz()).collect();
            std::thread::spawn(move || (name, drive(&[], way, 7.0, 700.0)))
        })
        .collect();
    for (name, took) in runs.into_iter().map(|r| r.join().unwrap()) {
        assert!(took.is_some(), "{name}");
    }
}

/// It rises the way it was tipped, and falls off sheer on the far side.
#[test]
fn it_is_a_long_slope_with_a_cliff_at_the_top() {
    let world = shared_island();
    let high = |p: Vec2| world.height(p.x, p.y);
    let [low, top, gap, sand] = [sound::LANDING, sound::BRINK, sound::SLAP, sound::OCEAN_SIDE].map(|name| high(place(name)));
    assert!(low < 20.0 && top > 150.0 && gap < top * 0.6 && sand < 12.0, "{low} {top} {gap} {sand}");
    // Under the Brink, where none of it has come down (`tumble`).
    let (edge, foot) = (high(Vec2::new(3500.0, 4580.0)), high(Vec2::new(3660.0, 4620.0)));
    assert!(edge > 140.0 && foot < 6.0, "{edge} {foot}");
}
