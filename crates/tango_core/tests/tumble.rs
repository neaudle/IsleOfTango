// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The cliffs that came down on the ocean side: who gets in, and who gets out by the wall.

use crate::lee::arrives;
use tango_core::cargo::ItemKind;
use tango_core::glam::Vec2;
use tango_core::island::tumble::{CANDLE_TRACK, CLIMB, LAP, TUMBLE_TRACK};
use tango_core::world::Look;

#[test]
fn any_rover_gets_into_the_lap_and_out_again() {
    let world = crate::shared_island();
    let road = world.roads.iter().find(|r| r.name == TUMBLE_TRACK).unwrap();
    let mut way: Vec<_> = road.pts.iter().map(|p| (p.x, p.z)).collect();
    for _ in 0..2 {
        // It is a long way, so each half by itself.
        let middle = way.len() / 2;
        for half in [&way[..=middle], &way[middle..]] {
            assert!(arrives(half, &[]), "road tyres cannot get along it from {:?}", half[0]);
        }
        way.reverse();
    }
}

#[test]
fn the_gangway_is_climbed_on_bush_tyres_and_anybody_can_come_down() {
    let mut way: Vec<_> = CLIMB.iter().map(|c| (c.0, c.1)).collect();
    assert!(arrives(&[way[way.len() - 1], (2600.0, 4670.0), (2710.0, 4650.0)], &[]), "it stops short of the high road");
    assert!(!arrives(&way, &[]), "road tyres got up it");
    assert!(arrives(&way, &[ItemKind::BushTyres]), "bush tyres did not");
    assert!(arrives(&way, &[ItemKind::BushTyres, ItemKind::LongSprings]), "nor on long springs");
    way.reverse();
    assert!(arrives(&way, &[]), "there is no way down it");
}

/// On past the blocks and round under the Brink, and back.
#[test]
fn the_way_through_goes_on_east_along_the_beach() {
    let world = crate::shared_island();
    let road = world.roads.iter().find(|r| r.name == CANDLE_TRACK).unwrap();
    let mut wood: Vec<_> = road.pts.iter().map(|p| (p.x, p.z)).collect();
    // Inland of the berries at the end of the track.
    let mut beach = vec![(3372.0, 4872.0), (3388.0, 4846.0), (3440.0, 4812.0), (3500.0, 4786.0), (3540.0, 4756.0), (3580.0, 4712.0), (3622.0, 4660.0)];
    for _ in 0..2 {
        assert!(arrives(&wood, &[]), "not through the wood from {:?}", wood[0]);
        assert!(arrives(&beach, &[]), "not along the beach from {:?}", beach[0]);
        wood.reverse();
        beach.reverse();
    }
}

/// What there is to find: high ground all round it, and the water out of sight of the street.
#[test]
fn the_lap_is_hidden_from_the_street_and_not_from_above() {
    let world = crate::shared_island();
    let eye = |x: f32, z: f32, up: f32| Vec2::new(x, z).extend(world.height(x, z) + up);
    let seen = |a: tango_core::glam::Vec3, b: tango_core::glam::Vec3| (1..100).map(|k| a.lerp(b, k as f32 / 100.0)).all(|p| world.height(p.x, p.y) < p.z);
    let lap = world.places[world.place_named(LAP).unwrap()].pos;
    let green = eye(lap.x, lap.y, 1.0);
    assert!(!seen(eye(2840.0, 5046.0, 2.0), green), "it shows from the street");
    // From a few steps in front of the bench at the edge.
    let edge = Vec2::new(2850.0, 4742.5);
    let bench = world.obstacles.iter().filter(|o| o.look == Look::Bench).map(|o| Vec2::new(o.centre.x, o.centre.z)).find(|p| p.distance(edge) < 4.0).expect("no bench on the edge");
    let steps = (-6..=6).flat_map(|x| (0..=5).map(move |z| (x as f32, z as f32)));
    assert!(steps.into_iter().any(|(x, z)| seen(eye(bench.x + x, bench.y + z, 1.5), green)), "it does not show from the bench on top of the wall");
}
