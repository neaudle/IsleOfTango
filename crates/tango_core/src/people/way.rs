// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Finding a way on foot round whatever stands between two spots: out of a
//! back yard past the oil tank and the washing, along a wall to a gate.
//! Roads take care of distance; this takes care of the last few yards.

use super::*;
use std::cmp::Reverse;
use std::collections::BinaryHeap;

/// The size of a step on the ground plan, m.
const CELL: f32 = 0.5;
/// How wide of the straight line it will look for a way round, m.
const MARGIN: f32 = 14.0;
/// No leg longer than this is worth looking round: the roads do those.
const FAR: f32 = 140.0;
/// How much ground it will look over before giving a way up as not there.
const PATIENCE: u32 = 6_000;
/// What somebody likes to leave between themselves and a wall, over and
/// above what they cannot do without, m.
const ROOM: f32 = 0.18;

/// The room they make do with next to what they are working on, however
/// wide a way they want for whatever is coming along behind.
fn close(girth: f32) -> f32 {
    girth.min(0.32) + 0.02
}

/// Nothing standing here that they would have to go round.
fn free(world: &World, p: Vec2, room: f32) -> bool {
    // A porch is walked up onto, and only its sides are in the way.
    !world.plots.railing(p, room) && world.obstacles_near(p.x, p.y).filter(|ob| ob.look != crate::world::Look::Porch).all(|ob| {
        let q = ob.to_local(Vec3::new(p.x, ob.centre.y, p.y)).abs();
        q.x > ob.half.x + room || q.z > ob.half.z + room || ob.centre.y + ob.half.y < world.height(p.x, p.y) + 0.2
    })
}

fn fits(world: &World, p: Vec2, room: f32) -> bool {
    free(world, p, room) && world.ground(p.x, p.y).water.is_none()
}

impl Resident {
    /// Can they stand here on dry ground without touching a wall or rail?
    pub fn can_stand(&self, world: &World, at: Vec2) -> bool {
        fits(world, at, self.radius())
    }
}

/// Whether somebody this far round can walk straight from one spot to the other.
pub(super) fn clear(world: &World, from: Vec2, to: Vec2, girth: f32) -> bool {
    let steps = (from.distance(to) / 0.12).ceil().max(1.0) as usize;
    let mut was = from;
    (0..=steps).all(|k| {
        let p = from.lerp(to, k as f32 / steps as f32);
        if world.plots.rail_between(std::mem::replace(&mut was, p), p) {
            return false;
        }
        // They are stood at one end already, and mean to be at the other.
        let end = p.distance(from).min(p.distance(to));
        // A post is narrower than any water: the ground itself is slower to
        // ask about, and needs asking less often.
        end < 0.12 || (free(world, p, if end < 0.9 { close(girth) } else { girth + 0.1 }) && (k % 4 != 0 || world.ground(p.x, p.y).water.is_none()))
    })
}

/// The corners to turn on the way round, ending at `to`. `None` if there is
/// no way, or nothing here that could find one.
pub(super) fn round(world: &World, from: Vec2, to: Vec2, girth: f32) -> Option<Vec<Vec2>> {
    if from.distance(to) > FAR {
        return None;
    }
    let low = from.min(to) - MARGIN;
    let size = ((from.max(to) + MARGIN - low) / CELL).ceil();
    let (w, d) = (size.x as i32 + 1, size.y as i32 + 1);
    let at = |i: i32| low + Vec2::new((i % w) as f32, (i / w) as f32) * CELL;
    let near = |p: Vec2| {
        let c = ((p - low) / CELL).round();
        c.y as i32 * w + c.x as i32
    };
    let (start, goal) = (near(from), near(to));
    // The first square and the last stand for where the two ends really are.
    let spot = |i: i32| if i == start { from } else if i == goal { to } else { at(i) };
    // Both ends are MARGIN inside the grid. Before searching the whole
    // neighbourhood for a way into a blocked yard, check the last step.
    // Use the same clearance as the forward search at both ends.
    let open = |j| {
        let p = at(j);
        let ends = p.distance(from).min(p.distance(to)) < 0.9;
        fits(world, p, if ends { close(girth) } else { girth + ROOM })
    };
    if start != goal && ![-1, 1, -w, w, -w - 1, -w + 1, w - 1, w + 1].into_iter().any(|offset| {
        let j = goal + offset;
        (j == start || open(j)) && !world.plots.rail_between(spot(j), to)
    }) {
        return None;
    }
    let n = (w * d) as usize;
    let mut cost = vec![f32::MAX; n];
    let mut came = vec![-1i32; n];
    // Looked at only when it is come to: 0 not yet, 1 open, 2 shut.
    const DONE: u8 = 3;
    let mut seen = vec![0u8; n];
    let mut heap = BinaryHeap::new();
    // Millimetres, so that the heap has something it can put in order.
    let key = |c: f32| (c * 1000.0) as u64;
    cost[start as usize] = 0.0;
    heap.push(Reverse((key(from.distance(to)), start)));
    // Leaning towards where they are going: a way that may be a step or two
    // over the shortest, for a fraction of the looking about.
    let left = |p: Vec2| p.distance(to) * 1.5;
    let mut looked = 0;
    while let Some(Reverse((_, i))) = heap.pop() {
        if i == goal {
            let mut corners = vec![to];
            let mut k = i;
            while came[k as usize] >= 0 {
                k = came[k as usize];
                corners.push(at(k));
            }
            corners.reverse();
            corners[0] = from;
            return Some(taut(world, &corners, girth));
        }
        let here = cost[i as usize];
        if seen[i as usize] == DONE {
            continue;
        }
        seen[i as usize] = DONE;
        looked += 1;
        if looked > PATIENCE {
            return None;
        }
        let (x, z) = (i % w, i / w);
        for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)] {
            let (nx, nz) = (x + dx, z + dz);
            if nx < 0 || nz < 0 || nx >= w || nz >= d {
                continue;
            }
            let j = nz * w + nx;
            if seen[j as usize] == 0 {
                seen[j as usize] = if j == goal || open(j) { 1 } else { 2 };
            }
            if seen[j as usize] != 1 || world.plots.rail_between(spot(i), spot(j)) {
                continue;
            }
            let on = here + CELL * if dx != 0 && dz != 0 { std::f32::consts::SQRT_2 } else { 1.0 };
            if on < cost[j as usize] {
                cost[j as usize] = on;
                came[j as usize] = i;
                heap.push(Reverse((key(on + left(at(j))), j)));
            }
        }
    }
    None
}

/// Cut every corner that can be cut, leaving out where they already are.
/// Each leg is tried twice as far on for as long as it stays clear, and
/// then brought back to the furthest that is.
fn taut(world: &World, corners: &[Vec2], girth: f32) -> Vec<Vec2> {
    let mut out = Vec::new();
    let mut i = 0;
    while i + 1 < corners.len() {
        let (mut good, mut leap) = (i + 1, 1);
        // Once a leg fails, narrow the gap without testing that same
        // stretch of ground again after every successful shorter leg.
        let mut limit = corners.len();
        while leap > 0 {
            let k = good + leap;
            if k < limit && clear(world, corners[i], corners[k], girth) {
                good = k;
                leap *= 2;
            } else {
                limit = limit.min(k);
                leap /= 2;
            }
        }
        out.push(corners[good]);
        i = good;
    }
    out
}
