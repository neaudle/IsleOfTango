// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Where the salmonberries grow: out of the wind on a slope that water seeps
//! down, clear of the trees. A dozen thickets are a walk from Saltgrass, and the
//! rest are by the roads, one to a stretch of country, to be come upon.
//! What becomes of the berries is `berries.rs`.

use super::{VILLAGE, clear_of_things};
use crate::noise::smoothstep;
use crate::world::{Look, Obstacle, Surface, World};
use glam::{Vec2, Vec3, Vec3Swizzles};
use std::collections::BTreeSet;
use std::f32::consts::TAU;

/// Within this of the village is a walk, m; and how far apart they are there and elsewhere.
const WALK: f32 = 520.0;
const APART: (f32, f32) = (75.0, 330.0);
const MOST: (usize, usize) = (13, 16);
/// Near enough to a road to be seen from it, m.
const SEEN: f32 = 32.0;
const GRID: f32 = 9.0;

/// How well they would do here.
fn suits(world: &World, at: Vec2) -> f32 {
    let (high, slope) = (world.landform(at.x, at.y), world.slope_at(at.x, at.y));
    if !(4.0..190.0).contains(&high) || !(0.05..0.42).contains(&slope) {
        return 0.0;
    }
    let here = world.habitat(at.x, at.y);
    smoothstep(0.15, 0.6, here.lee) * smoothstep(0.1, 0.4, here.wet) * (1.0 - here.bog) * (1.0 - smoothstep(0.2, 0.6, here.wood)) * (1.0 - here.fell)
}

/// The bushes of every thicket. Those of one have its number for a tint.
pub(crate) fn brambles(world: &World) -> Vec<Obstacle> {
    if world.places.is_empty() {
        return Vec::new();
    }
    let round = |at: Vec2, far: f32| {
        let (c, n) = ((at / GRID).round().as_ivec2(), (far / GRID).ceil() as i32);
        (-n..=n).flat_map(move |x| (-n..=n).map(move |z| (c.x + x, c.y + z)))
    };
    let mut squares: BTreeSet<(i32, i32)> = round(VILLAGE, WALK).collect();
    for p in world.roads.iter().flat_map(|r| r.pts.iter().step_by(3)) {
        squares.extend(round(p.xz(), SEEN));
    }
    let score = |(x, z): (i32, i32)| {
        let at = (Vec2::new(x as f32, z as f32) + Vec2::new(world.scatter(x, z, 1610), world.scatter(x, z, 1611)) * 0.8) * GRID;
        let suits = suits(world, at);
        // Of two that would do, the one less far to walk to.
        let far = (at.distance(VILLAGE) / WALK).min(1.0);
        (suits > 0.25).then_some((suits * (1.0 - 0.45 * far) + 0.1 * world.scatter(x, z, 1612), at))
    };
    let mut spots: Vec<(f32, Vec2)> = squares.into_iter().filter_map(score).collect();
    spots.sort_by(|a, b| b.0.total_cmp(&a.0));
    let (mut out, mut all): (Vec<Obstacle>, Vec<(Vec2, bool)>) = Default::default();
    for (_, at) in spots {
        let walk = at.distance(VILLAGE) < WALK;
        let (apart, most) = if walk { (APART.0, MOST.0) } else { (APART.1, MOST.1) };
        if all.iter().filter(|o| o.1 == walk).count() >= most || all.iter().any(|o| o.0.distance(at) < apart) {
            continue;
        }
        let bushes = thicket(world, at, all.len() as u8);
        if bushes.len() >= 3 {
            out.extend(bushes);
            all.push((at, walk));
        }
    }
    out
}

/// Some bushes along the slope, with room between them to get in and pick.
fn thicket(world: &World, at: Vec2, number: u8) -> Vec<Obstacle> {
    let along = world.normal(at.x, at.y).xz().normalize_or(Vec2::X).perp();
    let r = |k: usize, salt: u32| world.scatter(at.x as i32 + k as i32 * 7, at.y as i32, 1620 + salt);
    let places = [(0.0, 0.0), (-2.2, 0.5), (2.3, -0.5), (-0.9, 2.2), (1.5, 2.5)];
    let bush = |(k, (x, z)): (usize, (f32, f32))| {
        let p = at + along * (x + 0.7 * r(k, 0)) + along.perp() * (z + 0.7 * r(k, 1));
        let g = world.ground(p.x, p.y);
        // Nor does anybody pick them up to the ankles in a tarn that fills when it rains.
        let dry = (0..8).all(|n| {
            let q = p + Vec2::from_angle(n as f32 * TAU / 8.0) * 2.0;
            world.height(q.x, q.y) > world.water_level(q.x, q.y) + 0.4
        });
        let rooted = dry && matches!(g.surface, Surface::Grass | Surface::Mud) && !world.settled(p);
        let clear = world.off_road(p.x, p.y, 3.4) && clear_of_things(world, p, 1.7) && world.places.iter().all(|q| q.pos.distance(p) > q.radius + 3.0);
        // Chest high to a grown-up, and over most children's heads.
        let half = Vec3::new(0.56 + 0.42 * r(k, 2), 0.7 + 0.35 * r(k, 3), 0.52 + 0.3 * r(k, 4));
        (rooted && clear).then(|| Obstacle { building: None, look: Look::Salmonberry, centre: Vec3::new(p.x, g.height + half.y * 0.8, p.y), half, yaw: r(k, 5) * TAU, tint: number })
    };
    places.into_iter().enumerate().filter_map(bush).collect()
}
