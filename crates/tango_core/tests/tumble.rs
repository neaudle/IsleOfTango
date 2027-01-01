// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use tango_core::glam::Vec2;
use tango_core::island::tumble::LAP;
use tango_core::world::Look;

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
