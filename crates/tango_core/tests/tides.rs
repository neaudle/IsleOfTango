// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The sea goes out and comes back, and leaves nothing afloat on the bottom.

use tango_core::tide::RANGE;
use tango_core::world::Look;

#[test]
fn low_water_lies_under_every_moored_boat_and_each_island_has_its_own_sea() {
    let ours = crate::shared_island();
    let world = ours.apart();
    world.set_tide(-RANGE);
    assert_eq!(world.tide(), -RANGE);
    assert_eq!(ours.tide(), 0.0, "one island at low water does not empty the sea round another");
    for boat in world.obstacles.iter().filter(|o| o.look == Look::Boat) {
        assert!(-RANGE - world.height(boat.centre.x, boat.centre.z) > 0.5, "aground at {}", boat.centre);
    }
}
