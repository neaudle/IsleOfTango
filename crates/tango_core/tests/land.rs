// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The land beside the roads, where rovers end up. Every rule that digs or
//! banks it has an edge, and the edges have to meet. The `ledges` example
//! lists every place where they do not.

use tango_core::glam::{Vec2, Vec3Swizzles};
use tango_core::rover::Controls;
use tango_core::world::{Look, World};

/// The most the ground may drop with no width at all, m. A wheel is 0.22 m
/// across, and climbs or falls off this much without noticing much. A lip of
/// bare rock can be 0.12.
const LIP: f32 = 0.16;
/// The same on islands nobody plays, which are not gone over by hand.
const ELSEWHERE: f32 = 0.25;

/// The biggest drop inside a centimetre somewhere along a metre from here.
fn drop(world: &World, from: Vec2, way: Vec2) -> f32 {
    let h = |p: Vec2| world.untrodden(p.x, p.y);
    let (mut a, mut b) = (from, from + way);
    let (mut ha, mut hb) = (h(a), h(b));
    while a.distance(b) > 0.01 && (ha - hb).abs() > LIP {
        let mid = (a + b) * 0.5;
        let hm = h(mid);
        if (ha - hm).abs() > (hm - hb).abs() { (b, hb) = (mid, hm) } else { (a, ha) = (mid, hm) }
    }
    (ha - hb).abs()
}

#[test]
fn there_are_no_hidden_drops_beside_the_roads() {
    // Other islands have other bends, yards and houses in other places.
    let others = [7, 1234].map(World::new);
    let ours = crate::shared_island();
    for (world, most) in others.iter().map(|w| (w, ELSEWHERE)).chain([(&*ours, LIP)]) {
        let mut spots: Vec<(i32, i32)> = Vec::new();
        for p in world.roads.iter().flat_map(|r| &r.pts).map(|p| p.xz()) {
            for i in -14..=14 {
                spots.extend((-14..=14).map(|k| (p.x as i32 + i, p.y as i32 + k)));
            }
        }
        spots.sort_unstable();
        spots.dedup();
        assert!(spots.len() > 100_000, "hardly any roads");
        let worst = std::thread::scope(|scope| {
            let runs: Vec<_> = spots
                .chunks(spots.len().div_ceil(4))
                .map(|part| {
                    scope.spawn(move || {
                        let all = part.iter().map(|&(x, z)| Vec2::new(x as f32, z as f32));
                        all.flat_map(|at| [Vec2::X, Vec2::Y].map(|way| (drop(world, at, way), at))).max_by(|a, b| a.0.total_cmp(&b.0)).unwrap()
                    })
                })
                .collect();
            runs.into_iter().map(|r| r.join().unwrap()).max_by(|a, b| a.0.total_cmp(&b.0)).unwrap()
        });
        assert!(worst.0 <= most, "the ground drops {:.2} m at once by {}", worst.0, worst.1);
    }
}

/// Include the actual steps and yard surfaces a tyre meets. The bare
/// hillside alone misses porches reaching into the downhill shoulder.
#[test]
fn ramsfold_ferry_road_has_two_clear_shoulders() {
    let world = crate::shared_island();
    let road = |name| world.roads.iter().find(|r| r.name == name).unwrap();
    let slip = road("Ramsfold Slip");
    let fold = road("Fold Road");
    let approach = slip.pts.iter().rev().chain(fold.pts.iter().skip(1).take_while(|p| p.x < 5370.0));
    let line: Vec<_> = approach.map(|p| p.xz()).collect();
    for pair in line.windows(2) {
        let along = (pair[1] - pair[0]).normalize();
        for side in [-3.0, -2.5, 0.0, 2.5, 3.0] {
            let height = |p: Vec2| world.footing(p.x, p.y).0;
            for i in 0..8 {
                let p = pair[0].lerp(pair[1], i as f32 / 8.0) + along.perp() * side;
                let rise = height(p + along * 0.5) - height(p);
                assert!(rise.abs() < 0.13, "half a metre at {p} rises {rise} m");
            }
        }
    }
}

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
