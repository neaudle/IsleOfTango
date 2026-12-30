// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A journey thought out beforehand: the way through a few stops, and what is
//! in the way. Between two stops it keeps to the roads, unless a good part of
//! it would go on getting to them. A stop out on a hillside is how to say
//! "over the top, then".
//!
//! It is measured on the ground the wheels will meet, as it is just now: the
//! river may be up, and a bridge has the boards that somebody has laid.

use crate::island::nab::Bridge;
use crate::tide;
use crate::world::World;
use glam::{Vec2, Vec3Swizzles};

/// How far apart the ground is measured, m.
const EVERY: f32 = 4.0;
/// How long a stretch a slope is judged over: a bump is not a hill, m.
const OVER: f32 = 16.0;
/// Ups and downs smaller than this are not counted as climbing, m.
const BUMP: f32 = 1.0;
/// Rise over run from which wheels on loose ground mostly spin.
pub const STEEP: f32 = 0.38;
/// Water less deep than this is only a splash, m.
const SPLASH: f32 = 0.06;
/// The same trouble again within this is the same trouble, m.
const AGAIN: f32 = 60.0;

/// Something on the way that wants thinking about.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Snag {
    /// Through the river, this deep.
    Ford(f32),
    /// Over ground this high, that the tide covers and clears.
    Tide(f32),
    /// Water no tide clears.
    Water,
    /// This many boards short.
    Bridge(usize),
    /// Rise over run at the worst of it.
    Steep(f32),
}

impl Snag {
    /// The same sort of thing, but worse.
    fn worse(self, than: Snag) -> bool {
        match (self, than) {
            (Snag::Ford(a), Snag::Ford(b)) | (Snag::Steep(a), Snag::Steep(b)) => a > b,
            (Snag::Tide(a), Snag::Tide(b)) => a < b,
            _ => false,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Step {
    pub at: Vec2,
    pub height: f32,
    /// Metres from the start.
    pub along: f32,
    /// Rise over run hereabouts, up being more than nothing.
    pub grade: f32,
    pub road: bool,
    snag: Option<Snag>,
}

impl Step {
    pub fn snag(&self) -> Option<Snag> {
        self.snag.or((self.grade.abs() >= STEEP).then_some(Snag::Steep(self.grade.abs())))
    }
}

#[derive(Clone, Debug, Default)]
pub struct Journey {
    pub steps: Vec<Step>,
    pub metres: f32,
    pub up: f32,
}

/// The way from one stop to the next.
fn leg(world: &World, from: Vec2, to: Vec2) -> Vec<Vec2> {
    let road = world.route(from, to);
    let [first, .., last, _] = road.as_slice() else { return vec![from, to] };
    if (from.distance(*first) + last.distance(to)) * 3.0 >= from.distance(to) {
        return vec![from, to];
    }
    std::iter::once(from).chain(road).collect()
}

fn step(world: &World, bridge: Option<&Bridge>, at: Vec2, along: f32) -> Step {
    let on = |height, road, snag| Step { at, height, along, grade: 0.0, road, snag };
    if let Some((bridge, s)) = bridge.and_then(|b| Some((b, b.over(at)?))) {
        let (from, to) = bridge.hole();
        let short = if (from - EVERY..to + EVERY).contains(&s) { bridge.short(world) } else { 0 };
        return on(bridge.at(s, 0.0, 0.0).y, true, (short > 0).then_some(Snag::Bridge(short)));
    }
    let ground = world.ground(at.x, at.y);
    let river = world.river_at(at.x, at.y).is_some();
    let lake = world.lake_at(at.x, at.y).is_some();
    let snag = if ground.height < -SPLASH && !lake && !river {
        // What the tide does here is so whether or not it is in just now.
        Some(if ground.height > SPLASH - tide::RANGE { Snag::Tide(ground.height) } else { Snag::Water })
    } else {
        let deep = ground.water.map(|w| w - ground.height).filter(|d| *d > SPLASH);
        deep.map(|d| if river { Snag::Ford(d) } else { Snag::Water })
    };
    on(ground.height.max(ground.water.unwrap_or(f32::MIN)), !world.off_road(at.x, at.y, 0.0), snag)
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
        let bridge = Bridge::of(world);
        let (mut along, mut next) = (0.0, 0.0);
        for pair in line.windows(2) {
            let long = pair[0].distance(pair[1]);
            while next <= along + long {
                all.steps.push(step(world, bridge.as_ref(), pair[0].lerp(pair[1], (next - along) / long), next));
                next += EVERY;
            }
            along += long;
        }
        if next - EVERY < along {
            all.steps.push(step(world, bridge.as_ref(), line[line.len() - 1], along));
        }
        all.metres = along;
        all.measure();
        all
    }

    fn measure(&mut self) {
        let n = self.steps.len();
        let reach = (OVER / EVERY * 0.5) as usize;
        for k in 0..n {
            let (a, b) = (self.steps[k.saturating_sub(reach)], self.steps[(k + reach).min(n - 1)]);
            self.steps[k].grade = (b.height - a.height) / (b.along - a.along).max(EVERY * 2.0);
        }
        let mut from = self.steps[0].height;
        for s in &self.steps {
            let by = s.height - from;
            if by.abs() >= BUMP {
                self.up += by.max(0.0);
                from = s.height;
            }
        }
    }

    /// Everything in the way, once each however often the way goes through it:
    /// where, and the worst of it.
    pub fn snags(&self) -> Vec<(Vec2, Snag)> {
        let mut all: Vec<(Vec2, Snag)> = Vec::new();
        // Which of them the way was last in, and where.
        let (mut within, mut last) = (0, 0.0);
        for s in &self.steps {
            let Some(snag) = s.snag() else { continue };
            let alike = |was: &(Vec2, Snag)| std::mem::discriminant(&was.1) == std::mem::discriminant(&snag);
            let still = s.along - last < AGAIN && all.get(within).is_some_and(alike);
            let been = || all.iter().position(|was| alike(was) && was.0.distance(s.at) < AGAIN);
            within = if still { within } else { been().unwrap_or(all.len()) };
            match all.get_mut(within) {
                None => all.push((s.at, snag)),
                Some(was) if snag.worse(was.1) => *was = (s.at, snag),
                Some(_) => {}
            }
            last = s.along;
        }
        all
    }
}

impl Bridge {
    /// How far along it this spot is, if it is on it.
    fn over(&self, p: Vec2) -> Option<f32> {
        let (a, b) = (self.at(0.0, 0.0, 0.0).xz(), self.at(self.long, 0.0, 0.0).xz());
        let way = (b - a) / self.long;
        let (s, side) = ((p - a).dot(way), (p - a).perp_dot(way).abs());
        ((0.0..=self.long).contains(&s) && side < 2.0).then_some(s)
    }
}
