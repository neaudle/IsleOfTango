// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use tango_core::rover::Controls;
use tango_core::world::Look;

/// A doorstep too high to roll over has a side to it. A wheel that went in
/// under the edge used to be thrown up by the floor.
#[test]
fn every_doorstep_worth_the_name_has_a_side_a_wheel_can_meet() {
    let world = crate::shared_island();
    let steps = world.obstacles.iter().filter(|o| o.look == Look::Porch).count();
    let high = world.plots.all.iter().filter(|p| p.rise() >= 0.1).count();
    assert!(high > 0 && steps == high * 2, "{high} doorsteps, {steps} boxes");
}

/// Out of the depot flat out and hard left, which used to put a new player on
/// the roof, by way of the bank beside the yard.
#[test]
fn a_new_rover_can_leave_the_depot_flat_out_on_any_lock() {
    for lock in [-1.0, -0.6, -0.3, 0.0, 0.3, 0.6, 1.0] {
        let mut game = crate::new_game();
        for tick in 0..60 * 6 {
            let steer = if tick < 60 { 0.0 } else { lock };
            game.tick(&Controls { throttle: 1.0, steer, ..Default::default() }, 1.0 / 60.0);
            assert!(!game.rover.tipped(), "over on lock {lock} after {:.1} s at {}", tick as f32 / 60.0, game.rover.pos);
        }
    }
}
