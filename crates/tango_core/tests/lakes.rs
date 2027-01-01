// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Fresh water above the sea.

use tango_core::glam::Vec2;
use tango_core::rover::Controls;
use tango_core::tide::RANGE;
use tango_core::world::Surface;

#[test]
fn a_lake_is_full_and_has_a_shore_all_round_whatever_the_tide_does() {
    for world in crate::islands().take(2) {
        world.set_tide(-RANGE);
        assert!(!world.lakes.is_empty());
        for lake in &world.lakes {
            let middle = world.ground(lake.centre.x, lake.centre.y);
            assert_eq!((middle.water, middle.surface), (Some(lake.level), Surface::Water));
            for k in 0..180 {
                let p = lake.centre + Vec2::from_angle(k as f32 * 0.035) * (lake.reach() - 0.5);
                // Unless a stream is what runs out of it.
                let out = world.river_at(p.x, p.y).is_some();
                let bank = world.height(p.x, p.y) - lake.level;
                assert!(out || bank > 0.2, "seed {} at {p}, bank {bank:.2} m above the water", world.seed);
            }
        }
    }
}

#[test]
fn a_rover_floats_in_a_lake() {
    let mut game = crate::new_game();
    let lake = game.world.lakes[0];
    game.place_rover(lake.centre, 0.0);
    for _ in 0..60 * 20 {
        game.tick(&Controls::default(), 1.0 / 60.0);
    }
    assert!((game.rover.pos.y - lake.level).abs() < 0.6, "{} in a lake at {}", game.rover.pos, lake.level);
}
