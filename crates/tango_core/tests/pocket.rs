// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The hollow on the east side of the volcano: which of the ways in and out of it takes what.

use crate::lee::arrives;
use tango_core::cargo::ItemKind;
use tango_core::island::pocket::{BELT, GULLY, POCKET_TRACK, SHIRT_TAIL, SPINE};

const BUSH: &[ItemKind] = &[ItemKind::BushTyres];

#[test]
fn any_rover_goes_up_to_the_pocket_and_out_of_it_either_way_round() {
    let world = crate::shared_island();
    for name in [POCKET_TRACK, BELT, SHIRT_TAIL] {
        let road = world.roads.iter().find(|r| r.name == name).unwrap();
        let mut way: Vec<_> = road.pts.iter().map(|p| (p.x, p.z)).collect();
        for _ in 0..2 {
            let middle = way.len() / 2;
            for half in [&way[..=middle], &way[middle..]] {
                assert!(arrives(half, &[]), "road tyres cannot get along {name} from {:?}", half[0]);
            }
            way.reverse();
        }
    }
}

#[test]
fn bush_tyres_get_up_the_buckle_and_road_tyres_do_not() {
    let mut way = vec![(2732.0, 1770.0)];
    way.extend(SPINE[1..].iter().map(|c| (c.0, c.1)));
    assert!(!arrives(&way, &[]), "road tyres got up it");
    assert!(arrives(&way, BUSH), "bush tyres did not");
}

/// The short way in is for anybody. Going back by it is not.
#[test]
fn the_gully_lets_any_rover_over_into_the_pocket_and_only_bush_tyres_back() {
    let mut way = GULLY.to_vec();
    assert!(arrives(&way, &[]), "road tyres cannot get over it");
    way.reverse();
    assert!(!arrives(&way, &[]), "road tyres got back");
    assert!(arrives(&way, BUSH), "bush tyres did not get back");
}
