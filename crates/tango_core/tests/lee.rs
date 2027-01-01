// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use tango_core::glam::Vec2;
use tango_core::tide::RANGE;
use tango_core::world::Surface;

/// From the foot of one brae to the foot of the other.
const BEACH: [(f32, f32); 9] = [(2230.0, 624.0), (2195.0, 598.0), (2160.0, 580.0), (2110.0, 566.0), (2058.0, 556.0), (2004.0, 582.0), (1950.0, 610.0), (1911.0, 650.0), (1885.0, 684.0)];

#[test]
fn the_beach_below_the_slip_is_lent_by_the_tide() {
    let world = crate::test_island::new_world();
    let wet = || BEACH.iter().filter(|p| world.ground(p.0, p.1).water.is_some()).count();
    world.set_tide(-RANGE);
    assert_eq!(wet(), 0, "it is under water when the tide is out");
    world.set_tide(0.0);
    assert!(wet() >= 5, "it is dry when the tide is in");
}

#[test]
fn the_clinker_has_cinders() {
    let world = crate::shared_island();
    assert_eq!(world.ground(1545.0, 1160.0).surface, Surface::Gravel, "no cinders");
}

/// Black rock, whatever the turf round it is doing, and rough enough to feel.
#[test]
fn the_boilover_is_bare_rock_and_the_road_goes_over_it() {
    let world = crate::shared_island();
    let spots: Vec<_> = (0..400).map(|k| Vec2::new(1230.0 + (k % 20) as f32 * 6.0, 1250.0 + (k / 20) as f32 * 5.0)).collect();
    let rock = spots.iter().filter(|p| world.ground(p.x, p.y).surface == Surface::Rock).count();
    assert!(rock > 280, "only {rock} of {} spots are lava", spots.len());
    assert!(world.crust(1384.0, 1300.0) > 0.5 && !world.off_road(1384.0, 1300.0, 1.0));
}
