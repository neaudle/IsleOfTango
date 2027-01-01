// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The other island: getting there, and getting about on it.

use crate::shared_island;
use tango_core::game::Driver;
use tango_core::glam::Vec2;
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
fn bush_tyres_can_cut_across_the_elbow() {
    let way = [4024.0, 4048.0, 4072.0, 4096.0, 4120.0, 4144.0, 4168.0, 4192.0, 4224.0]
        .map(|z| Vec2::new(3656.0, z));
    let road = shared_island().route(way[0], way[8]);
    let around: f32 = road.windows(2).map(|w| w[0].distance(w[1])).sum();
    assert!(around > 400.0, "expected the mapped route to follow the coast, got {around} m");
    let tyres = ["bush-wheel-a", "bush-wheel-b", "bush-wheel-c", "bush-wheel-d"];
    assert!(drive(&tyres, way.into(), 7.0, around / 7.0).is_some());
}

#[test]
fn bellows_links_the_glens_in_both_directions() {
    let west = Vec2::new(2570.0, 4390.0);
    let east = Vec2::new(2944.0, 4254.0);
    for (from, to) in [(west, east), (east, west)] {
        let way = shared_island().route(from, to);
        let distance: f32 = way.windows(2).map(|w| w[0].distance(w[1])).sum();
        assert!((400.0..550.0).contains(&distance), "{distance} m");
        let took = drive(&[], way, 6.0, 130.0);
        println!("{from} to {to}: {distance} m in {took:?}");
        assert!(took.is_some());
    }
}

#[test]
fn bellows_scramble_rejoins_rise_road() {
    let way = [4352.0, 4408.0, 4432.0, 4480.0, 4520.0, 4584.0, 4668.0].map(|z| Vec2::new(2752.0, z));
    let tyres = ["bush-wheel-a", "bush-wheel-b", "bush-wheel-c", "bush-wheel-d"];
    let took = drive(&tyres, way.into(), 6.0, 110.0);
    println!("scramble {took:?}");
    assert!(took.is_some());
}

#[test]
fn bush_tyres_can_climb_from_the_pond_to_the_curl() {
    let way = [(1996., 4052.), (2024., 4072.), (2048., 4104.), (2064., 4128.), (2080., 4144.), (2118., 4144.)]
        .map(Vec2::from);
    let tyres = ["bush-wheel-a", "bush-wheel-b", "bush-wheel-c", "bush-wheel-d"];
    assert!(drive(&tyres, way.into(), 7.0, 60.0).is_some());
}

#[test]
fn the_fan_has_a_gentle_approach_and_a_short_climb_from_the_lagoon() {
    let foot = Vec2::new(2384., 3854.);
    let lip = place("The Fan");
    let rise = Vec2::new(2446., 4060.);
    let world = shared_island();
    let scenic = world.route(foot, lip);
    let length: f32 = scenic.windows(2).map(|w| w[0].distance(w[1])).sum();
    assert!(length > 260., "{length} m");
    let up = drive(&[], scenic, 7., 75.).expect("stock rover stalled on Fan Road");
    assert!(drive(&[], world.route(lip, rise), 7., 60.).is_some(), "could not reach Rise Road");
    let tyres = ["bush-wheel-a", "bush-wheel-b", "bush-wheel-c", "bush-wheel-d"];
    let cut = drive(&tyres, [3854., 3872., 3896., 3914., 3936.].map(|z| Vec2::new(2384., z)).into(), 7., 30.);
    assert!(cut.is_some_and(|s| s < up), "road {up}s, shortcut {cut:?}");
}

#[test]
fn cockle_crest_from_the_spit() {
    let way = [3632., 3616., 3600., 3584., 3568., 3544.].map(|z| Vec2::new(2144., z));
    let around = shared_island().route(way[0], way[5]);
    let metres: f32 = around.windows(2).map(|w| w[0].distance(w[1])).sum();
    let tyres = ["bush-wheel-a", "bush-wheel-b", "bush-wheel-c", "bush-wheel-d"];
    assert!(metres > 300.);
    assert!(drive(&[], around, 7., 80.).is_some(), "stock rover stalled on the long climb");
    assert!(drive(&tyres, way.into(), 6., 32.).is_some());
}
