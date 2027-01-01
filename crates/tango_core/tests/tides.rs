// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The sea goes out and comes back.

use tango_core::cargo::ItemKind;
use tango_core::glam::{Vec2, Vec3Swizzles};
use tango_core::island::{lamp, tagged};
use tango_core::tide::RANGE;
use tango_core::world::Look;

#[test]
fn the_strand_posts_stand_above_high_water() {
    let game = crate::new_game();
    let world = &game.world;
    let light = world.places[world.place_named(lamp::LAMP).unwrap()].pos;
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
fn each_island_has_its_own_sea() {
    let ours = crate::shared_island();
    let world = ours.apart();
    world.set_tide(-RANGE);
    assert_eq!(world.tide(), -RANGE);
    assert_eq!(ours.tide(), 0.0, "one island at low water does not empty the sea round another");
}

#[test]
fn the_chimes_bar_joins_two_islets_to_the_track_at_low_water() {
    use tango_core::{game::Driver, tide};

    let path = [
        (3864.0, 2320.0), (3896.0, 2344.0), (3936.0, 2352.0), (3968.0, 2376.0),
        (3960.0, 2408.0), (3928.0, 2440.0), (3896.0, 2456.0), (3856.0, 2456.0),
        (3824.0, 2440.0), (3792.0, 2424.0), (3776.0, 2400.0), (3760.0, 2376.0),
    ].map(Vec2::from);
    let mut game = crate::new_game();
    game.world.set_tide(0.0);
    for i in [2, 5, 9] {
        assert!(game.world.height(path[i].x, path[i].y) < -0.6, "gap {i}");
    }
    for i in [3, 7] {
        assert!(game.world.dry(path[i].x, path[i].y), "islet {i}");
    }

    game.clock = tide::next_low(game.clock);
    let start = path[1] - path[0];
    game.place_rover(path[0], start.x.atan2(-start.y));
    let mut driver = Driver::along(path.into(), 5.0);
    for _ in 0..115 * 60 {
        let input = driver.controls(&game.rover);
        game.tick(&input, 1.0 / 60.0);
        assert!(!game.rover.swimming() && !game.rover.tipped(), "at {}", game.rover.pos);
        if driver.arrived() {
            return;
        }
    }
    panic!("stranded at {}", game.rover.pos);
}

#[test]
fn herring_bar_drains_between_the_posts_and_the_lagoon_stays_wet() {
    use tango_core::{game::Driver, tide};

    let mut game = crate::new_game();
    let bar = game.world.roads.iter().find(|r| r.name == "Herring Bar").unwrap();
    let way: Vec<_> = bar.pts.iter().map(|p| p.xz()).collect();
    let middle = way[way.len() / 2];
    game.world.set_tide(0.0);
    assert!(game.world.height(middle.x, middle.y) < -0.7);
    assert!(game.world.obstacles.iter().any(|o| o.look == Look::Withy && o.centre.xz().distance(middle) < 16.0));

    game.clock = tide::next_low(game.clock);
    let start = way[1] - way[0];
    game.place_rover(way[0], start.x.atan2(-start.y));
    let mut driver = Driver::along(way, 7.0);
    for _ in 0..55 * 60 {
        let input = driver.controls(&game.rover);
        game.tick(&input, 1.0 / 60.0);
        assert!(!game.rover.swimming() && !game.rover.tipped(), "at {}", game.rover.pos);
        if driver.arrived() {
            assert!(game.world.ground(middle.x, middle.y).water.is_none());
            assert!(game.world.ground(1080.0, 2512.0).water.is_some());
            return;
        }
    }
    panic!("stranded at {}", game.rover.pos);
}

#[test]
fn cockle_run_has_two_channels_and_a_dry_refuge() {
    use tango_core::{game::Driver, tide};

    let mut game = crate::new_game();
    let road = game.world.roads.iter().find(|r| r.name == "Cockle Run").unwrap();
    let way: Vec<_> = road.pts.iter().map(|p| p.xz()).collect();
    game.world.set_tide(0.0);
    for (x, z) in [(1972., 3688.), (1972., 3780.)] {
        assert!(game.world.height(x, z) < -0.45, "channel at {x},{z}");
    }
    assert!(game.world.dry(1904., 3736.));
    game.clock = tide::next_low(game.clock);
    let start = way[1] - way[0];
    game.place_rover(way[0], start.x.atan2(-start.y));
    let mut driver = Driver::along(way, 6.);
    for _ in 0..75 * 60 {
        let input = driver.controls(&game.rover);
        game.tick(&input, 1.0 / 60.0);
        assert!(!game.rover.swimming() && !game.rover.tipped(), "at {}", game.rover.pos);
        if driver.arrived() {
            assert!(game.world.ground(2200., 3712.).water.is_some());
            return;
        }
    }
    panic!("stranded at {}", game.rover.pos);
}
