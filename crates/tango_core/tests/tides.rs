// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The sea goes out and comes back, and leaves nothing afloat on the bottom.

use tango_core::cargo::ItemKind;
use tango_core::glam::{Vec2, Vec3Swizzles};
use tango_core::island::{START, lamp, tagged};
use tango_core::journey::Journey;
use tango_core::tide::{self, RANGE};
use tango_core::world::Look;

/// The way to the lighthouse opens for hours and shuts for hours, and what
/// the map says about it is so. Everything on the island itself is above it all.
#[test]
fn the_strand_is_a_road_at_low_water_and_the_sea_at_high() {
    let game = crate::new_game();
    let world = &game.world;
    let light = world.places[world.place_named(lamp::LAMP).unwrap()].pos;
    let at = |level: f32| {
        world.set_tide(level);
        Journey::through(world, &[START, light])
    };
    let (low, high) = (at(-RANGE), at(0.0));
    assert!(!low.water && high.water, "low {} high {}", low.water, high.water);
    assert!(low.rough < 25.0, "{} m of it off the road", low.rough);
    let (from, to) = tide::bare(game.clock, low.lowest);
    let open = (to - from) / tide::TURN;
    assert!((0.3..0.55).contains(&open), "open for {open:.2} of the tide");
    let strand = world.roads.iter().find(|r| r.name == lamp::STRAND).unwrap();
    let deepest = strand.pts.iter().map(|p| -world.height(p.x, p.z)).fold(f32::MIN, f32::max);
    assert!((0.8..1.3).contains(&deepest), "{deepest} m over the Strand at high water");
    for o in world.obstacles.iter().filter(|o| o.look == Look::Withy) {
        assert!(o.centre.y + o.half.y > 1.0, "the sea covers a post at {}", o.centre);
    }
    let hat = &game.items[tagged(&game.items, "sou-wester").unwrap()];
    assert!(hat.kind == ItemKind::SouWester && world.dry(hat.pos.x, hat.pos.z) && hat.pos.xz().distance(light) < 30.0);
    let keeper = game.people.iter().find(|p| p.name == "Corin").unwrap();
    assert!(keeper.at().distance(Vec2::new(light.x, light.y)) < 80.0, "{} from the light", keeper.at().distance(light));
}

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
