// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Where the land breaks: a drop with no width at all, which nobody can see
//! coming and a wheel falls off. Land is dug, banked and laid with roads by
//! rules that each have an edge, and this finds the edges that do not meet.
//! Floors and landings that people built are left out.
//!
//! cargo run --release -p tango_core --example ledges [metres from a road] [island seed]

use tango_core::glam::{Vec2, Vec3Swizzles};
use tango_core::world::World;

/// The least drop that counts, m, and what it is a drop within, m.
const DROP: f32 = 0.12;
const WITHIN: f32 = 0.01;

fn main() {
    let wide: i32 = std::env::args().nth(1).map_or(14, |a| a.parse().expect("metres from a road"));
    let world = World::new(std::env::args().nth(2).map_or(42, |a| a.parse().expect("an island's seed")));
    let mut spots: Vec<(i32, i32)> = Vec::new();
    for p in world.roads.iter().flat_map(|r| &r.pts).map(|p| p.xz()) {
        for i in -wide..=wide {
            spots.extend((-wide..=wide).map(|k| (p.x as i32 + i, p.y as i32 + k)));
        }
    }
    spots.sort_unstable();
    spots.dedup();
    let threads = std::thread::available_parallelism().map_or(4, |n| (n.get() / 2).clamp(1, 24));
    let mut found: Vec<(f32, Vec2)> = std::thread::scope(|scope| {
        let runs: Vec<_> = spots.chunks(spots.len().div_ceil(threads)).map(|part| scope.spawn(|| part.iter().flat_map(|&at| breaks(&world, at)).collect::<Vec<_>>())).collect();
        runs.into_iter().flat_map(|r| r.join().unwrap()).collect()
    });
    found.sort_by(|a, b| b.0.total_cmp(&a.0));
    println!("{} m² looked at within {wide} m of a road, {} breaks of over {:.0} cm.", spots.len(), found.len(), DROP * 100.0);
    // One line for each place, by its worst.
    let mut places: Vec<(f32, Vec2, usize)> = Vec::new();
    for (drop, at) in found {
        match places.iter_mut().find(|p| p.1.distance(at) < 25.0) {
            Some(p) => p.2 += 1,
            None => places.push((drop, at, 1)),
        }
    }
    for (drop, at, n) in places {
        let road = world.roads.iter().flat_map(|r| r.pts.iter().map(move |p| (p.xz().distance(at) - r.half_width, r.name))).min_by(|a, b| a.0.total_cmp(&b.0)).unwrap();
        println!("  {drop:.2} m at {:.2},{:.2}  ({n} m of it)  {:.1} m from the edge of {}", at.x, at.y, road.0, road.1);
    }
}

/// Look along both sides of one square metre.
fn breaks(world: &World, (x, z): (i32, i32)) -> Vec<(f32, Vec2)> {
    let from = Vec2::new(x as f32, z as f32);
    let h = |p: Vec2| world.untrodden(p.x, p.y);
    [Vec2::X, Vec2::Y]
        .into_iter()
        .filter_map(|way| {
            // Halve it towards wherever most of the drop is.
            let (mut a, mut b) = (from, from + way);
            let (mut ha, mut hb) = (h(a), h(b));
            while a.distance(b) > WITHIN {
                if (ha - hb).abs() < DROP {
                    return None;
                }
                let mid = (a + b) * 0.5;
                let hm = h(mid);
                if (ha - hm).abs() > (hm - hb).abs() { (b, hb) = (mid, hm) } else { (a, ha) = (mid, hm) }
            }
            let drop = (ha - hb).abs();
            (drop > DROP).then_some((drop, a))
        })
        .collect()
}
