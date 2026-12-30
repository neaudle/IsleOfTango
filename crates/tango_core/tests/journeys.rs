// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Planning a drive on the map.

use crate::shared_island;
use tango_core::glam::Vec2;
use tango_core::island;
use tango_core::journey::{Journey, STEEP};

#[test]
fn the_way_to_the_shoulder_goes_by_road_and_climbs_what_the_hill_does() {
    let world = shared_island();
    let top = world.places[world.place_named(island::SHOULDER).unwrap()].pos;
    let way = Journey::through(&world, &[island::START, top]);
    assert!(way.rough < 25.0, "{} m of it off the road", way.rough);
    assert!(way.metres > island::START.distance(top));
    let rise = world.height(top.x, top.y) - world.height(island::START.x, island::START.y);
    assert!((way.up - way.down - rise).abs() < 2.0, "{} up and {} down for {rise}", way.up, way.down);
    assert!(way.steepest < STEEP, "a made road is never steep: {}", way.steepest);
    assert!(way.steps.windows(2).all(|w| w[1].along > w[0].along && w[0].at.distance(w[1].at) < 4.1), "no gaps in it");
}

#[test]
fn a_stop_on_the_hillside_takes_the_shortcut() {
    let world = shared_island();
    let top = world.places[world.place_named(island::SHOULDER).unwrap()].pos;
    let foot = Vec2::new(2857.5, 2490.5);
    let over = Vec2::new(2885.0, 2390.0);
    let (road, cut) = (Journey::through(&world, &[top, foot]), Journey::through(&world, &[top, over, foot]));
    assert!(cut.metres < road.metres && cut.rough > road.rough + 100.0, "{} m against {}", cut.metres, road.metres);
    assert!(cut.steepest > road.steepest, "it is shorter for a reason");
}

#[test]
fn one_stop_is_no_journey() {
    assert!(Journey::through(&shared_island(), &[island::START]).steps.is_empty());
}
