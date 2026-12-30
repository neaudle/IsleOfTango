// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A journey thought out beforehand: the way through a few stops, and what
//! the land does along it. Between two stops it keeps to the roads, unless
//! a good part of it would go on getting to them. A stop put out on a
//! hillside is how to say "over the top, then".
//!
//! It is measured on the ground the wheels will meet, so what it promises is
//! what the drive is like.

use crate::world::World;
use glam::Vec2;

/// How far apart the ground is measured, m.
const EVERY: f32 = 4.0;
/// How long a stretch a slope is judged over: a bump is not a hill, m.
const OVER: f32 = 16.0;
/// Ups and downs smaller than this are not counted as climbing, m.
const BUMP: f32 = 1.0;
/// Rise over run from which a slope wants a run-up, and from which wheels on
/// loose ground mostly spin.
pub const STEEP: f32 = 0.25;
pub const SHEER: f32 = 0.45;

#[derive(Clone, Copy, Debug)]
pub struct Step {
    pub at: Vec2,
    pub height: f32,
    /// Metres from the start.
    pub along: f32,
    /// Rise over run hereabouts, up being more than nothing.
    pub grade: f32,
    pub road: bool,
    pub water: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Journey {
    pub steps: Vec<Step>,
    pub metres: f32,
    pub up: f32,
    pub down: f32,
    /// The steepest of it, either way.
    pub steepest: f32,
    /// How much of it is off the road, m.
    pub rough: f32,
    pub water: bool,
    /// The lowest ground on it, m. Below 0 the tide has a say in it (`tide::bare`).
    pub lowest: f32,
    /// Water on this route that the tide cannot clear.
    pub crosses_lake: bool,
}

/// The way from one stop to the next.
fn leg(world: &World, from: Vec2, to: Vec2) -> Vec<Vec2> {
    let road = world.route(from, to);
    let straight = from.distance(to);
    let walk = match road.as_slice() {
        [first, .., last, _] => from.distance(*first) + last.distance(to),
        _ => return vec![from, to],
    };
    if walk * 3.0 >= straight {
        return vec![from, to];
    }
    std::iter::once(from).chain(road).collect()
}

impl Journey {
    pub fn through(world: &World, stops: &[Vec2]) -> Journey {
        let mut line: Vec<Vec2> = Vec::new();
        for pair in stops.windows(2) {
            line.extend(leg(world, pair[0], pair[1]));
        }
        line.dedup_by(|a, b| a.distance(*b) < 0.01);
        let mut all = Journey::default();
        if line.len() < 2 {
            return all;
        }
        all.lowest = f32::MAX;
        let mut put = |at: Vec2, along: f32| {
            let ground = world.ground(at.x, at.y);
            all.lowest = all.lowest.min(ground.height);
            all.crosses_lake |= ground.water.is_some() && world.lake_at(at.x, at.y).is_some();
            let road = !world.off_road(at.x, at.y, 0.0);
            all.steps.push(Step { at, height: ground.height.max(ground.water.unwrap_or(f32::MIN)), along, grade: 0.0, road, water: ground.water.is_some() });
        };
        let (mut along, mut next) = (0.0, 0.0);
        for pair in line.windows(2) {
            let long = pair[0].distance(pair[1]);
            while next <= along + long {
                put(pair[0].lerp(pair[1], (next - along) / long), next);
                next += EVERY;
            }
            along += long;
        }
        put(line[line.len() - 1], along);
        all.metres = along;
        all.measure();
        all
    }

    fn measure(&mut self) {
        let n = self.steps.len();
        let reach = (OVER / EVERY * 0.5) as usize;
        for k in 0..n {
            let (a, b) = (self.steps[k.saturating_sub(reach)], self.steps[(k + reach).min(n - 1)]);
            // The two ends are judged over a shorter stretch, but never over a stride.
            self.steps[k].grade = (b.height - a.height) / (b.along - a.along).max(EVERY * 2.0);
        }
        self.steepest = self.steps.iter().map(|s| s.grade.abs()).fold(0.0, f32::max);
        self.water = self.steps.iter().any(|s| s.water);
        self.rough = self.steps.windows(2).filter(|w| !w[1].road).map(|w| w[1].along - w[0].along).sum();
        let mut from = self.steps[0].height;
        for s in &self.steps {
            let by = s.height - from;
            if by.abs() >= BUMP {
                if by > 0.0 { self.up += by } else { self.down -= by }
                from = s.height;
            }
        }
    }
}
