// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The island as laid out must be a place a small rover can actually get
//! around: roads without walls across them, nothing built on the
//! carriageway, and a road to every place that claims one.

use tango_core::glam::Vec2;
use tango_core::island;
use tango_core::world::{PlaceKind, Surface, World};

fn world() -> &'static World {
    static WORLD: std::sync::OnceLock<World> = std::sync::OnceLock::new();
    WORLD.get_or_init(|| World::new(42))
}

#[test]
fn roads_have_no_steps_and_stay_above_the_tide() {
    let world = world();
    for road in &world.roads {
        let mut worst = (0.0f32, Vec2::ZERO);
        for pair in road.pts.windows(2) {
            let (a, b) = (Vec2::new(pair[0].x, pair[0].z), Vec2::new(pair[1].x, pair[1].z));
            for k in 0..8 {
                let (p, q) = (a.lerp(b, k as f32 / 8.0), a.lerp(b, (k + 1) as f32 / 8.0));
                // What is put up in the try-out yard is meant to be a step.
                let bed = |p: Vec2| world.height(p.x, p.y) - world.raised(p.x, p.y).map_or(0.0, |up| up.rise);
                let step = (bed(q) - bed(p)).abs();
                if step > worst.0 {
                    worst = (step, p);
                }
                let g = world.ground(p.x, p.y);
                // Standing water never; a burn running through a ford is allowed.
                // (The one over the sands is laid for low water: see `tests/tides.rs`.)
                assert!(g.water.is_none() || g.flow != Vec2::ZERO || road.name == tango_core::world::STRAND, "{} is under water at {p}", road.name);
                // At a junction the better road's surface wins, but it is always a road.
                assert!(
                    matches!(g.surface, Surface::Asphalt | Surface::Gravel | Surface::Dirt),
                    "{} turns to {:?} at {p}",
                    road.name,
                    g.surface
                );
            }
        }
        // Over half a metre a made road may rise a hand's width, pothole
        // included; a dirt track is allowed to be a scramble, not a wall.
        let limit = if road.kind == Surface::Dirt { 0.45 } else { 0.2 };
        assert!(worst.0 < limit, "{} has a {:.2} m step at {}", road.name, worst.0, worst.1);
    }
}

#[test]
fn nothing_is_built_on_a_road() {
    let world = world();
    let mut in_the_way = Vec::new();
    for ob in &world.obstacles {
        // A yard is a yard: its shed, charger and crates belong on it.
        for road in world.roads.iter().filter(|r| !r.name.ends_with("Yard")) {
            let clear = road
                .pts
                .iter()
                .map(|p| {
                    let q = ob.to_local(*p).abs();
                    (q.x - ob.half.x).max(q.z - ob.half.z)
                })
                .fold(f32::MAX, f32::min);
            if clear < road.half_width + 0.3 {
                in_the_way.push(format!("{:?} at {:.0},{:.0} is {clear:.1} m from the middle of {}", ob.look, ob.centre.x, ob.centre.z, road.name));
            }
        }
    }
    assert!(in_the_way.is_empty(), "{in_the_way:#?}");
}

#[test]
fn every_place_with_a_road_can_be_reached_from_the_depot() {
    let world = world();
    // Somewhere a neighbour shows you is off the roads: that is why they walk you there.
    let shown = island::sights(world);
    for (i, place) in world.places.iter().enumerate() {
        if place.kind == PlaceKind::Summit || shown.iter().any(|s| s.place == i) {
            continue;
        }
        let route = world.route(island::START, place.pos);
        let end = route[route.len() - 2];
        assert!(end.distance(place.pos) < place.radius, "the road to {} stops {:.0} m short", place.name, end.distance(place.pos));
        for pair in route.windows(2) {
            assert!(pair[0].distance(pair[1]) < 12.0, "the route to {} jumps {:.0} m at {}", place.name, pair[0].distance(pair[1]), pair[0]);
        }
    }
}

#[test]
fn the_two_islands_stand_apart_across_open_water() {
    let world = world();
    assert!(world.ground(6100.0, 2000.0).water.is_none(), "the east island should be land");
    assert!(world.ground(4600.0, 2000.0).water.is_some(), "the strait should be sea");
    assert_ne!(world.ground(2596.0, 2372.0).surface, Surface::Water);
}

/// What stands round the houses is lived-in clutter, not a trap: every
/// street has it, none of it blocks a front door or a road, and nothing
/// but a moored boat stands in the water.
#[test]
fn yards_are_furnished_and_leave_the_doors_and_roads_clear() {
    use tango_core::glam::{Vec3, Vec3Swizzles};
    use tango_core::world::Look;
    let world = world();
    let yard = [Look::Leanto, Look::Tank, Look::Pots, Look::Woodpile, Look::DryRack, Look::Line, Look::Dinghy, Look::Barrel];
    let count = |look: Look| world.obstacles.iter().filter(|o| o.look == look).count();
    let houses = count(Look::House);
    let things: usize = yard.iter().map(|&l| count(l)).sum();
    assert!(things >= houses, "{things} yard things for {houses} houses");
    assert!(count(Look::StreetLamp) >= 6, "only {} street lamps", count(Look::StreetLamp));
    assert_eq!(count(Look::Boat), 2, "two boats lie off the jetty");
    assert!(count(Look::Pile) >= 8 && count(Look::Bollard) == 2);
    for o in &world.obstacles {
        let at = o.centre.xz();
        if o.look == Look::Boat {
            assert!(world.ground(at.x, at.y).water.is_some(), "a boat aground at {at}");
            continue;
        }
        if !yard.contains(&o.look) && o.look != Look::StreetLamp {
            continue;
        }
        assert!(world.ground(at.x, at.y).water.is_none(), "{:?} in the water at {at}", o.look);
        assert!(world.off_road(at.x, at.y, 0.3), "{:?} on a road at {at}", o.look);
        // Clear of every front door and the step outside it.
        for house in world.obstacles.iter().filter(|h| h.look == Look::House) {
            let step = house.centre.xz() + house.dir_to_world(Vec3::Z).xz() * (house.half.z + 0.9);
            let reach = o.half.x.max(o.half.z);
            assert!(step.distance(at) > reach + 0.4, "{:?} at {at} blocks the door at {step}", o.look);
        }
    }
}
