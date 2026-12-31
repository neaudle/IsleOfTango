// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Worn roads: worth watching, never a trap.

use crate::shared_island as world;
use tango_core::game::Game;
use tango_core::glam::{Vec2, Vec3Swizzles};
use tango_core::people::heading_to;
use tango_core::rover::Controls;
use tango_core::world::paving::{Flaw, LINE};
use tango_core::world::{Road, Surface};

fn holes(road: &Road) -> impl Iterator<Item = &Flaw> {
    road.flaws.iter().flatten().filter(|f| f.depth > 0.0)
}

#[test]
fn there_is_always_a_way_past_the_holes() {
    let world = world();
    let all: usize = world.roads.iter().map(|r| holes(r).count()).sum();
    assert!(all > 150, "only {all} holes on the whole island");
    for road in &world.roads {
        for pair in road.pts.windows(2) {
            let (a, b) = (pair[0].xz(), pair[1].xz());
            let side = (b - a).normalize().perp();
            for k in 0..4 {
                let mid = a.lerp(b, k as f32 / 4.0);
                // A rover's width and a little over, somewhere across the road.
                let clear = (-4..=4).map(|i| i as f32 / 4.0 * (road.half_width - 0.4)).any(|across| {
                    let p = mid + side * across;
                    holes(road).filter(|f| f.at.distance(p) < 2.0).all(|f| (f.at - p).dot(side).abs() > f.half.y + 0.3 || (f.at - p).dot(side.perp()).abs() > f.half.x + 0.3)
                });
                assert!(clear, "no way past on {} at {mid}", road.name);
            }
        }
    }
}

#[test]
fn a_hole_is_as_deep_as_it_looks_and_full_of_loose_stones() {
    let world = world();
    let road = world.roads.iter().find(|r| r.name == "Saddle Road").unwrap();
    let big = holes(road).max_by(|a, b| a.depth.total_cmp(&b.depth)).unwrap();
    let floor = world.ground(big.at.x, big.at.y);
    let rim = |s: f32| world.height(big.at.x + big.way.x * big.half.x * s, big.at.y + big.way.y * big.half.x * s);
    let drop = (rim(1.4) + rim(-1.4)) * 0.5 - floor.height;
    assert!((0.02..0.1).contains(&drop), "{drop} m, meant to be {}", big.depth);
    assert!(floor.tread < -0.5);
}

/// Steps down the hill start at the side of a lane. They once took a ditch
/// right across it, and threw off whoever was driven over that.
#[test]
fn no_steps_are_cut_into_the_road_they_start_from() {
    let world = world();
    for steps in world.roads.iter().filter(|r| !r.takes_wheels()) {
        for end in [steps.pts[0], steps.pts[steps.pts.len() - 1]] {
            for road in world.roads.iter().filter(|r| r.takes_wheels()) {
                for w in road.pts.windows(2).filter(|w| w[0].distance(end) < 14.0) {
                    let side = (w[1] - w[0]).xz().normalize().perp();
                    for k in 0..12 {
                        let on = w[0].lerp(w[1], k as f32 / 12.0);
                        let p = on.xz() + side * ((k % 3) as f32 - 1.0) * (road.half_width - 0.5);
                        let off = (world.height(p.x, p.y) - on.y).abs();
                        assert!(off < 0.15, "{} is {off} m out at {p}, by the {}", road.name, steps.name);
                    }
                }
            }
        }
    }
}

/// Following the wheel lines pays: the same push carries the rover further
/// up a gravel road than it does along the loose stones of the crown.
#[test]
fn the_wheel_lines_roll_easier_than_the_crown() {
    let world = world();
    let road = world.roads.iter().find(|r| r.name == "Saddle Road").unwrap();
    // A stretch with no holes, no bend and next to no hill.
    let s = (4..road.pts.len() - 8)
        .find(|&s| {
            let way = |k: usize| (road.pts[k + 1] - road.pts[k]).normalize();
            road.flaws[s - 1..s + 7].iter().all(|f| f.is_empty()) && way(s).dot(way(s + 5)) > 0.998 && way(s).y.abs() < 0.06
        })
        .expect("one easy stretch");
    let (a, b) = (road.pts[s].xz(), road.pts[s + 5].xz());
    let way = (b - a).normalize();
    let coast = |across: f32| {
        let from = a + way.perp() * across;
        assert_eq!(world.ground(from.x, from.y).surface, Surface::Gravel);
        let mut game = Game::in_world(world.clone(), from, heading_to(way));
        for i in 0..60 * 5 {
            let throttle = if (60..108).contains(&i) { 1.0 } else { 0.0 };
            game.tick(&Controls { throttle, ..Default::default() }, 1.0 / 60.0);
        }
        (game.rover.pos.xz() - from).dot(way)
    };
    let (line, crown) = (coast(LINE), coast(0.0));
    assert!(line > crown + 0.1, "line {line} m, crown {crown} m");
}

#[test]
fn rock_shows_on_the_hills_and_not_on_the_flats() {
    let world = world();
    let (mut steep, mut flat) = ((0, 0), (0, 0));
    for k in 0..40_000 {
        let p = Vec2::new(1500.0 + (k % 200) as f32 * 9.0, 1000.0 + (k / 200) as f32 * 8.0);
        let slope = world.slope_at(p.x, p.y);
        let count = if (0.35..0.6).contains(&slope) {
            &mut steep
        } else if slope < 0.1 {
            &mut flat
        } else {
            continue;
        };
        count.0 += 1;
        count.1 += (world.ground(p.x, p.y).surface == Surface::Rock) as usize;
    }
    let share = |c: (usize, usize)| c.1 as f32 / c.0.max(1) as f32;
    assert!((0.06..0.5).contains(&share(steep)) && share(flat) < 0.05, "{} of the steep, {} of the flat", share(steep), share(flat));
}
