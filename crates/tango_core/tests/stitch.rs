// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The wall across the moors of the other island: what goes through it, and what does not.

use crate::lee::arrives;
use tango_core::cargo::ItemKind;
use tango_core::glam::Vec2;
use tango_core::island::stitch::{HEAD, PEAT_ROAD, THROUGH, UP, seam};
use tango_core::world::Look;

#[test]
fn any_rover_takes_the_peat_road_both_ways() {
    let world = crate::shared_island();
    let road = world.roads.iter().find(|r| r.name == PEAT_ROAD).unwrap();
    let mut way: Vec<_> = road.pts.iter().map(|p| (p.x, p.z)).collect();
    for _ in 0..2 {
        let middle = way.len() / 2;
        for half in [&way[..=middle], &way[middle..]] {
            assert!(arrives(half, &[]), "road tyres cannot get along it from {:?}", half[0]);
        }
        way.reverse();
    }
}

/// Up the bed of the burn, out by the lake it comes from, and back.
#[test]
fn bush_tyres_get_up_through_the_eye_and_nobody_over_the_wall_beside_it() {
    let mut way = THROUGH.to_vec();
    assert!(!arrives(&way, &[]), "road tyres got up it");
    assert!(arrives(&way, &[ItemKind::BushWheel]), "bush tyres did not");
    way.reverse();
    assert!(arrives(&way, &[]), "there is no way down it");
    for x in [1790.0, 1950.0, 2100.0, 2520.0, 3020.0, 3330.0] {
        let z = seam(x).y;
        assert!(!arrives(&[(x, z - 40.0), (x, z), (x, z + 40.0)], &[]), "road tyres went straight over the wall at {x}");
    }
}

#[test]
fn there_is_a_way_up_to_the_thimble_and_down_again() {
    let mut way = UP.to_vec();
    for _ in 0..2 {
        assert!(arrives(&way, &[]), "not from {:?}", way[0]);
        way.reverse();
    }
}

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
