// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Tests of the current road layout, carriageway obstructions and access.

use crate::shared_island as world;
use tango_core::glam::{Vec2, Vec3, Vec3Swizzles};
use tango_core::island;
use tango_core::world::Surface;

#[test]
fn roads_have_no_steps_and_stay_above_the_tide() {
    let world = world();
    for road in &world.roads {
        let mut worst = (0.0f32, Vec2::ZERO);
        for pair in road.pts.windows(2) {
            let (a, b) = (Vec2::new(pair[0].x, pair[0].z), Vec2::new(pair[1].x, pair[1].z));
            for k in 0..8 {
                let (p, q) = (a.lerp(b, k as f32 / 8.0), a.lerp(b, (k + 1) as f32 / 8.0));
                let step = (world.height(q.x, q.y) - world.height(p.x, p.y)).abs();
                if step > worst.0 {
                    worst = (step, p);
                }
                let g = world.ground(p.x, p.y);
                // Sand is the sea's half the time (`tides`).
                if road.kind == Surface::Sand {
                    continue;
                }
                // And a ford is a ford (`river`), and one track ends in a bath (`island::spill`).
                let meant = world.river_at(p.x, p.y).is_some() || p.distance(tango_core::island::spill::WARM) < 6.0;
                assert!(g.water.is_none() || meant, "{} is under water at {p}", road.name);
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

/// A road goes where the land lets it. One that has to be held up on a wall
/// of rubble, or sunk in a trench, has been planned without looking.
#[test]
fn a_made_road_climbs_evenly_even_where_a_yard_opens_off_it() {
    let world = world();
    let height = |p: Vec3| world.ground(p.x, p.z).height;
    let mut steps = Vec::new();
    for road in world.roads.iter().filter(|r| matches!(r.kind, Surface::Gravel | Surface::Asphalt)) {
        for (i, w) in road.pts.windows(2).enumerate() {
            let grade = (height(w[1]) - height(w[0])).abs() / w[0].xz().distance(w[1].xz()).max(0.1);
            if grade > 0.26 {
                steps.push(format!("{} at {} (point {i}): {grade:.2}", road.name, w[0].xz()));
            }
        }
    }
    assert!(steps.is_empty(), "too steep for the front wheels: {steps:#?}");
}

#[test]
fn every_road_lies_on_the_land_it_crosses() {
    let world = world();
    let off = |p: &tango_core::glam::Vec3| p.y - world.landform(p.x, p.z).max(0.0);
    let worst = world.roads.iter().map(|road| (road.name, *road.pts.iter().max_by(|a, b| off(a).abs().total_cmp(&off(b).abs())).unwrap()));
    let bad: Vec<String> = worst.filter(|(_, p)| off(p).abs() > 16.0).map(|(name, p)| format!("{name} is {:.1} m off the land at {:.0},{:.0}", off(&p), p.x, p.z)).collect();
    assert!(bad.is_empty(), "{bad:#?}");
}

#[test]
fn nothing_is_built_on_a_road() {
    let world = world();
    let mut in_the_way = Vec::new();
    for ob in &world.obstacles {
        // A bridge is what the road goes over on.
        if matches!(ob.look, tango_core::world::Look::Span | tango_core::world::Look::Trestle) {
            continue;
        }
        // A yard is a yard: its shed and what is in it belong on it.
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
fn every_place_with_a_road_can_be_reached_from_the_depot_or_the_landing() {
    let world = world();
    for place in &world.places {
        // The otters lie up where no road goes, and none goes over snow,
        // the steep turf on Whaleback, the Thumb, the Cowlick, the Buckle, the Banister or the Gangway, a hole in a bridge, the sea or the Pales,
        // up the bed of the burn at Needle's Eye along the wall to the Thimble or beyond Bill Saddle.
        if ["The Bill", island::stitch::EYE, island::stitch::THIMBLE, island::mantel::BANISTER, island::tumble::GANGWAY, tango_core::otters::COVE, island::LID, island::WHALEBACK, island::THUMB, island::latch::COWLICK, island::pocket::BUCKLE, island::nab::NAB, island::nab::BUTTON, island::sound::PALES].contains(&place.name) {
            continue;
        }
        // Each island has roads of its own.
        let landing = world.places[world.place_named(island::sound::LANDING).unwrap()].pos;
        let from = if place.pos.y > island::sound::SHORE { landing } else { island::START };
        let route = world.route(from, place.pos);
        let end = route[route.len() - 2];
        assert!(end.distance(place.pos) < place.radius, "the road to {} stops {:.0} m short", place.name, end.distance(place.pos));
        for pair in route.windows(2) {
            assert!(pair[0].distance(pair[1]) < 12.0, "the route to {} jumps {:.0} m at {}", place.name, pair[0].distance(pair[1]), pair[0]);
        }
    }
}

/// What is built on round the houses is not a trap: none of it blocks a
/// front door or a road, or stands in the water.
#[test]
fn yards_leave_the_doors_and_roads_clear() {
    use tango_core::glam::{Vec3, Vec3Swizzles};
    use tango_core::world::Look;
    let world = world();
    let yard = [Look::Leanto, Look::Tank, Look::Woodpile];
    let count = |look: Look| world.obstacles.iter().filter(|o| o.look == look).count();
    assert!(yard.iter().all(|&l| count(l) > 0));
    assert!(count(Look::StreetLamp) >= 6, "only {} street lamps", count(Look::StreetLamp));
    assert!(count(Look::Pile) >= 8);
    for name in ["Jetty", "Button Brae"] {
        let end = world.roads.iter().find(|r| r.name == name).unwrap().pts.last().unwrap().xz();
        let posts = world.obstacles.iter().filter(|o| o.look == Look::Bollard && o.centre.xz().distance(end) < 4.0);
        assert_eq!(posts.count(), 2, "mooring posts at {name}");
    }
    for o in &world.obstacles {
        let at = o.centre.xz();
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

#[test]
fn the_bank_below_high_roost_is_a_shortcut_to_slap_track() {
    use crate::lee::arrives;
    use tango_core::cargo::ItemKind;

    let mut way = [(2242.0, 4460.0), (2200.0, 4470.0), (2184.0, 4510.0), (2158.0, 4590.0), (2086.0, 4694.0)];
    assert!(arrives(&way, &[ItemKind::BushWheel]), "lost the climb from the glen");
    way.reverse();
    assert!(arrives(&way, &[]), "lost the descent on road tyres");
}

#[test]
fn bridle_lake_has_a_short_way_back_to_the_back_road() {
    use crate::lee::arrives;
    use tango_core::cargo::ItemKind;

    let mut way = [(2395.0, 714.0), (2395.0, 890.0)];
    assert!(arrives(&way, &[ItemKind::BushWheel]), "lost the climb between the crags");
    way.reverse();
    assert!(arrives(&way, &[]), "lost the descent on road tyres");
}

#[test]
fn the_wick_links_the_brow_to_hook_road() {
    use crate::lee::arrives;
    use tango_core::cargo::ItemKind;

    let world = world();
    let track = world.roads.iter().find(|r| r.name == "Wick Track").unwrap();
    let trail: Vec<_> = track.pts.iter().map(|p| p.xz().into()).collect();
    assert!(arrives(&trail, &[]), "starter rover lost the ridge track");

    let mut spur = [(1882.0, 2926.0), (1918.0, 2914.0), (1948.0, 2892.0), (1984.0, 2886.0), (2004.0, 2860.0)];
    assert!(arrives(&spur, &[ItemKind::BushWheel]), "lost the climb off Hook Road");
    spur.reverse();
    assert!(arrives(&spur, &[]), "lost the descent to the coast");
}

#[test]
fn the_lamp_is_in_view_from_the_wick_bench() {
    use tango_core::world::Look;

    let world = world();
    let wick = &world.places[world.place_named("The Wick").unwrap()];
    let seat = world.obstacles.iter().find(|o| o.look == Look::Bench && o.centre.xz().distance(wick.pos) < wick.radius).unwrap();
    let tower = world.obstacles.iter().find(|o| o.look == Look::Lighthouse).unwrap();
    let eye = seat.centre + Vec3::Y;
    let light = tower.centre + Vec3::Y * (tower.half.y + 1.0);
    assert!(tango_core::cinema::sees(&world, eye, light));
}

#[test]
fn the_bill_is_reachable_across_the_turf_beyond_the_saddle() {
    let world = world();
    let at = |name| world.places[world.place_named(name).unwrap()].pos.into();
    let rim = [at("Bill Saddle"), (3384.0, 3840.0), (3504.0, 3824.0), (3552.0, 3752.0), (3528.0, 3680.0), at("The Bill")];
    assert!(crate::lee::arrives(&rim, &[]));
}
