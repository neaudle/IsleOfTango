// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The mountain in the west: which of the ways over it takes what.

use crate::lee::arrives;
use tango_core::cargo::ItemKind;
use tango_core::island::latch::{CRACK, CURL, LATCH_TRACK, SAUCER_ROAD};

const BUSH: &[ItemKind] = &[ItemKind::BushTyres];

#[test]
fn any_rover_goes_up_to_the_water_and_over_the_saddle_both_ways() {
    let world = crate::shared_island();
    for name in [SAUCER_ROAD, LATCH_TRACK] {
        let road = world.roads.iter().find(|r| r.name == name).unwrap();
        let mut way: Vec<_> = road.pts.iter().map(|p| (p.x, p.z)).collect();
        for _ in 0..2 {
            let middle = way.len() / 2;
            for half in [&way[..=middle], &way[middle..]] {
                assert!(arrives(half, &[]), "road tyres cannot get along the {name} from {:?}", half[0]);
            }
            way.reverse();
        }
    }
}

#[test]
fn the_squeeze_is_a_way_through_for_any_rover_that_keeps_to_the_middle() {
    let mut way: Vec<_> = CRACK.iter().map(|c| (c.0, c.1)).collect();
    way.extend([(1903.0, 2142.0), (1908.0, 2126.0), (1917.0, 2114.0)]);
    assert!(arrives(&way, &[]), "not from the water");
    way.reverse();
    assert!(arrives(&way, &[]), "not from the track");
    // It is a crack: there is a wall to each side of the middle of it.
    let world = crate::shared_island();
    let (x, z, floor) = CRACK[2];
    for side in [-1.0, 1.0] {
        assert!(world.height(x + side * 20.0, z + side * 13.0) > floor + 15.0, "no wall on the side {side}");
    }
}

#[test]
fn bush_tyres_get_up_the_cowlick_and_anybody_can_come_down() {
    let mut way = vec![(1584.0, 2164.0)];
    way.extend(CURL.iter().map(|c| (c.0, c.1)));
    assert!(!arrives(&way, &[]) && arrives(&way, BUSH));
    way.reverse();
    assert!(arrives(&way, &[]));
}
