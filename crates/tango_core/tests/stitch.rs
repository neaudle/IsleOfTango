// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use tango_core::glam::Vec2;
use tango_core::island::stitch::{HEAD, seam};
use tango_core::world::Look;

/// Far ground is drawn too coarsely to reach a thin top, so a stone there hangs in the sky.
#[test]
fn no_loose_stone_lies_along_the_top_of_the_wall() {
    let world = crate::shared_island();
    let on_top = world.obstacles.iter().filter(|o| {
        let (x, z) = (o.centre.x, o.centre.z);
        let foot = |d: f32| world.landform(x, z + d);
        o.look == Look::Rock && (1650.0..3400.0).contains(&x) && (z - seam(x).y).abs() < 8.0 && foot(0.0) > foot(-24.0).max(foot(24.0)) + 5.0
    });
    assert_eq!(on_top.count(), 0);
}

/// It starts level with the lake, and never has to run uphill.
#[test]
fn the_thread_runs_down_from_the_lake() {
    let world = crate::shared_island();
    let near = |r: &tango_core::world::river::Reach| Vec2::new(r.at.x, r.at.z).distance(HEAD.centre) < HEAD.reach();
    let from = world.river.reaches.iter().position(near).unwrap();
    let burn = &world.river.reaches[from..from + 200];
    assert!((burn[0].at.y - HEAD.level).abs() < 0.2);
    assert!(burn.windows(2).all(|w| w[1].at.y <= w[0].at.y + 1e-3));
}
