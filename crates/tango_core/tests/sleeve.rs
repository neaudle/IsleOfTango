// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use tango_core::glam::{Vec2, Vec3Swizzles};
use tango_core::island::sleeve::{BUTTON, FALLS, PLUNGE, TARN};
use tango_core::world::Look;

#[test]
fn it_is_a_wood_up_to_the_falls_and_open_hill_above_them() {
    let world = crate::shared_island();
    let trees = |z: std::ops::Range<f32>| world.obstacles.iter().filter(|o| matches!(o.look, Look::Spruce | Look::Alder) && (3140.0..3300.0).contains(&o.centre.x) && z.contains(&o.centre.z)).count();
    assert!(trees(1240.0..1440.0) > 200, "only {} trees in the ravine", trees(1240.0..1440.0));
    assert!(trees(1540.0..1740.0) < 20, "{} trees round the tarn", trees(1540.0..1740.0));
}

/// Down at the pool the falls show, and up at the end of the track the tarn does.
#[test]
fn what_the_places_are_for_can_be_seen_from_them() {
    let world = crate::shared_island();
    for (name, to, up) in [(PLUNGE, FALLS, 8.0), (BUTTON, TARN.centre, 0.2)] {
        let from = world.places[world.place_named(name).unwrap()].pos;
        let from = from.extend(world.height(from.x, from.y) + 1.0).xzy();
        let to = to.extend(world.water_level(to.x, to.y) + up).xzy();
        for k in 1..18 {
            let p = from.lerp(to, k as f32 / 20.0);
            let ground = world.height(p.x, p.z).max(world.water_level(p.x, p.z));
            assert!(ground < p.y, "the hill is in the way of {name} at {:.0}", Vec2::new(p.x, p.z));
        }
    }
}
