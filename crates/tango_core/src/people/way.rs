// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Finding a way on foot: along the roads for the distance, and for the last
//! few yards round whatever stands between two spots, out of a back yard
//! past the oil tank and the woodpile, along a wall to a gate.

use super::*;
use std::cmp::Reverse;
use std::collections::BinaryHeap;

/// The size of a step on the ground plan, m.
const CELL: f32 = 0.5;
/// And one for getting out from between two things that are nearly touching, m.
const FINE: f32 = 0.15;
/// How wide of the straight line it will look for a way round, m.
const MARGIN: f32 = 14.0;
/// Nearer than this it looks again in smaller steps, if there seemed no way, m.
const NEAR: f32 = 6.0;
/// No leg longer than this is worth looking round: the roads do those.
const FAR: f32 = 140.0;
/// How much ground it will look over before giving a way up as not there.
const PATIENCE: u32 = 6_000;
/// What somebody likes to leave between themselves and a wall, over and
/// above what they cannot do without, m.
const ROOM: f32 = 0.1;

/// The room they make do with next to what they are working on, however
/// wide a way they want for whatever is coming along behind.
fn close(girth: f32) -> f32 {
    girth.min(0.32) + 0.02
}

/// Nothing standing here that they would have to go round.
fn free(world: &World, p: Vec2, room: f32) -> bool {
    // A porch is walked up onto, and only its sides are in the way.
    // Nor does anybody walk off the end of a heap of earth. Nor through somebody's
    // house: whoever lives there is put inside at the door.
    world.home_at(p).is_none()
        && !world.railing(p, room) && !world.heaps.iter().any(|m| m.holds(p, 0.5 * room)) && world.obstacles_near(p.x, p.y).filter(|ob| ob.look != crate::world::Look::Porch).all(|ob| {
        let q = ob.to_local(Vec3::new(p.x, ob.centre.y, p.y)).abs();
        q.x > ob.half.x + room || q.z > ob.half.z + room || ob.centre.y + ob.half.y < world.height(p.x, p.y) + 0.2
    })
}

/// Somebody this far round can stand here, on dry ground.
pub(crate) fn fits(world: &World, p: Vec2, room: f32) -> bool {
    free(world, p, room) && world.dry(p.x, p.y)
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
        if world.rail_between(std::mem::replace(&mut was, p), p) {
            return false;
        }
        // They are stood at one end already, and mean to be at the other.
        let end = p.distance(from).min(p.distance(to));
        // A post is narrower than any water: the ground itself is slower to
        // ask about, and needs asking less often.
        end < 0.12 || (free(world, p, if end < 0.9 { close(girth) } else { girth + ROOM }) && (k % 4 != 0 || world.dry(p.x, p.y)))
    })
}

/// The corners to turn on the way round, ending at `to`. `None` if there is
/// no way, or nothing here that could find one.
pub(super) fn round(world: &World, from: Vec2, to: Vec2, girth: f32) -> Option<Vec<Vec2>> {
    if from.distance(to) > FAR {
        return None;
    }
    // Between a bench and a post it takes a closer look.
    let fine = || (from.distance(to) < NEAR).then(|| search(world, from, to, girth, FINE, NEAR)).flatten();
    search(world, from, to, girth, CELL, MARGIN).or_else(fine)
}

/// `round`, in steps of `cell` and this far to either side.
fn search(world: &World, from: Vec2, to: Vec2, girth: f32, cell: f32, margin: f32) -> Option<Vec<Vec2>> {
    let low = from.min(to) - margin;
    let size = ((from.max(to) + margin - low) / cell).ceil();
    let (w, d) = (size.x as i32 + 1, size.y as i32 + 1);
    let at = |i: i32| low + Vec2::new((i % w) as f32, (i / w) as f32) * cell;
    let near = |p: Vec2| {
        let c = ((p - low) / cell).round();
        c.y as i32 * w + c.x as i32
    };
    let (start, goal) = (near(from), near(to));
    // The first square and the last stand for where the two ends really are.
    let spot = |i: i32| if i == start { from } else if i == goal { to } else { at(i) };
    // Both ends are `margin` inside the grid. Before searching the whole
    // neighbourhood for a way into a blocked yard, check the last step.
    // Use the same clearance as the forward search at both ends.
    let open = |j| {
        let p = at(j);
        // Looking closely, any gap they fit through will do.
        let ends = cell == FINE || p.distance(from).min(p.distance(to)) < 0.9;
        // Wedged in somewhere, they can squeeze out again the way they got in.
        let squeeze = p.distance(from) < 0.45;
        fits(world, p, if squeeze { close(girth) - 0.05 } else if ends { close(girth) } else { girth + ROOM })
    };
    if start != goal && ![-1, 1, -w, w, -w - 1, -w + 1, w - 1, w + 1].into_iter().any(|offset| {
        let j = goal + offset;
        (j == start || open(j)) && !world.rail_between(spot(j), to)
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
            if seen[j as usize] != 1 || world.rail_between(spot(i), spot(j)) {
                continue;
            }
            let on = here + cell * if dx != 0 && dz != 0 { std::f32::consts::SQRT_2 } else { 1.0 };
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

/// Whether the straight way there goes over the rail of a porch.
pub(super) fn over_rail(world: &World, from: Vec2, to: Vec2) -> bool {
    let strides = (from.distance(to) / 0.4).ceil();
    let at = |k: f32| from.lerp(to, k / strides);
    (0..strides as usize).any(|k| world.rail_between(at(k as f32), at(k as f32 + 1.0)))
}

/// Suggested turns along the verge. The road network ends with the
/// destination itself, which need not be on the road.
fn verge(world: &World, from: Vec2, to: Vec2, girth: f32, route: &[Vec2]) -> Vec<Vec2> {
    let mut out: Vec<Vec2> = Vec::new();
    let n = route.len().saturating_sub(1);
    for k in 0..n {
        let along = (route[(k + 1).min(n - 1)] - route[k.saturating_sub(1)]).normalize_or_zero();
        let p = route[k] + along.perp() * 1.5;
        // The verge can run through a wall, even on a wide road.
        // Only actual destinations get to override the search's clearance.
        // Span blocked stretches in one search between walkable points.
        if out.last().is_none_or(|last| last.distance(p) > 2.5) && fits(world, p, girth + ROOM) {
            out.push(p);
        }
    }
    // No doubling back to a road when the way there is already behind us.
    while out.len() > 1 && out[1].distance(from) < out[0].distance(out[1]) {
        out.remove(0);
    }
    // Nobody wades to save a few steps: leave the road, and join it,
    // where the ground between is dry.
    let wet = |a: Vec2, b: Vec2| {
        let steps = a.distance(b).ceil() as usize;
        (1..steps).any(|k| {
            let p = a.lerp(b, k as f32 / steps as f32);
            !world.dry(p.x, p.y)
        })
    };
    while out.len() > 1 && wet(out[out.len() - 1], to) {
        out.pop();
    }
    while out.len() > 1 && wet(from, out[0]) {
        out.remove(0);
    }
    out
}

/// A straight walk or a local detour. A road point can be clear underfoot
/// but unreachable, for instance on the inside of a fence.
fn leg(world: &World, from: Vec2, to: Vec2, girth: f32, turns: &mut Vec<Vec2>) -> bool {
    if clear(world, from, to, girth) {
        turns.push(to);
    } else if let Some(corners) = round(world, from, to, girth) {
        turns.extend(corners);
    } else {
        return false;
    }
    true
}

/// A way on foot from one spot to another: straight there if it is close,
/// otherwise along the right-hand verge of the roads.
pub(super) fn path(world: &World, from: Vec2, to: Vec2, girth: f32) -> Vec<Vec2> {
    let mut turns = Vec::new();
    let distance = from.distance(to);
    let mut at = from;
    if distance >= 16.0 && !world.roads.is_empty() {
        let route = world.route(from, to);
        // Nobody goes down to the road and back to cross a field.
        let by_road = route.first().map_or(0.0, |first| from.distance(*first)) + route.windows(2).map(|w| w[0].distance(w[1])).sum::<f32>();
        if by_road > distance * 1.2 + 5.0 && leg(world, from, to, girth, &mut turns) {
            return turns;
        }
        for p in verge(world, from, to, girth, &route) {
            if leg(world, at, p, girth, &mut turns) {
                at = p;
            } else if at.distance(p) > FAR {
                // Beyond local search range, head for the road across country.
                turns.push(p);
                at = p;
            }
        }
    }
    if at.distance(to) > FAR {
        // Leave the final stretch through the yard in local search range.
        let back = (at - to).normalize();
        if let Some(p) = (1..=3).map(|k| to + back * (MARGIN * k as f32)).find(|&p| fits(world, p, girth + ROOM)) {
            turns.push(p);
            at = p;
        }
    }
    // Only the real destination is compulsory, even if they have to try
    // again when nearer.
    if !leg(world, at, to, girth, &mut turns) {
        turns.push(to);
    }
    turns
}

/// The way people would wear between two spots that are not far apart.
pub(crate) fn footway(world: &World, from: Vec2, to: Vec2) -> Option<Vec<Vec2>> {
    round(world, from, to, 0.6)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_walk_home_ends_up_the_steps_and_not_through_the_rail() {
        let world = crate::test_island::new_world();
        let shore = Vec2::new(2678.96, 2528.9);
        for plot in world.plots.all.iter().filter(|p| p.centre.distance(crate::island::village().1) < 180.0) {
            let door = plot.out(Vec2::new(0.0, plot.half.y + 0.9));
            let mut at = shore;
            for next in path(&world, shore, door, 0.3) {
                assert!(!over_rail(&world, at, next), "to {}: {at} to {next}", plot.name);
                at = next;
            }
            assert_eq!(at, door);
        }
    }
}
