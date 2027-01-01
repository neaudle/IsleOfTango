// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use tango_core::tide::RANGE;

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
