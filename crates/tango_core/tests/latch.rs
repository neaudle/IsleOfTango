// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use tango_core::island::latch::CRACK;

#[test]
fn the_squeeze_has_walls_on_both_sides() {
    let world = crate::shared_island();
    let (x, z, floor) = CRACK[2];
    for side in [-1.0, 1.0] {
        assert!(world.height(x + side * 20.0, z + side * 13.0) > floor + 15.0, "no wall on the side {side}");
    }
}
