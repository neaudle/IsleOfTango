// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What the ice left in the south-east: which of the ways over it takes what.

use crate::lee::arrives;
use tango_core::cargo::ItemKind;
use tango_core::glam::Vec2;
use tango_core::island::teacups::{GLEN, HOLLOW_BRAE, MARRAM, MARRAM_TRACK, TEACUPS, WRIGGLE};
use tango_core::world::Surface;

const BUSH: &[ItemKind] = &[ItemKind::BushWheel];

fn place(name: &str) -> Vec2 {
    let world = crate::shared_island();
    world.places[world.place_named(name).unwrap()].pos
}

#[test]
fn any_rover_goes_between_the_ponds_and_down_to_the_sand_and_back() {
    let world = crate::shared_island();
    for name in [WRIGGLE, HOLLOW_BRAE, MARRAM_TRACK] {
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
fn the_glen_is_a_short_cut_for_bush_tyres() {
    let up: Vec<_> = GLEN.iter().rev().map(|g| (g.0, g.1)).collect();
    assert!(!arrives(&up, &[]) && arrives(&up, BUSH));
}

/// The track runs between two of them, and both can be seen from it.
#[test]
fn there_is_water_to_both_sides_of_the_wriggle() {
    let (world, at) = (crate::shared_island(), place(TEACUPS));
    for side in [-1.0, 1.0] {
        assert!((1..60).any(|d| world.ground(at.x + side * d as f32, at.y).water.is_some()), "none on the side {side}");
    }
}

/// Sand well above the sea, in ramps that go up the way the wind blows and
/// fall away steeply past the top.
#[test]
fn the_marram_is_sand_with_a_gentle_side_and_a_steep_one() {
    let (world, at) = (crate::shared_island(), place(MARRAM));
    let wind = Vec2::new(0.919, -0.394);
    let (mut sand, mut all, mut up, mut down) = (0, 0, 0.0f32, 0.0f32);
    for k in 0..900 {
        let p = at + Vec2::new((k % 30) as f32 * 5.0 - 60.0, (k / 30) as f32 * 4.0 - 20.0);
        if world.landform(p.x, p.y) < 4.0 || world.drift(p.x, p.y) < 0.95 {
            continue;
        }
        all += 1;
        sand += (world.ground(p.x, p.y).surface == Surface::Sand) as usize;
        let q = p + wind * 8.0;
        let rise = (world.landform(q.x, q.y) - world.landform(p.x, p.y)) / 8.0;
        (up, down) = (up.max(rise), down.max(-rise));
    }
    assert!(all > 60 && sand * 10 > all * 7, "{sand} of {all} are sand");
    assert!(down > 0.3 && down > up * 1.3, "up {up}, down {down}");
}
