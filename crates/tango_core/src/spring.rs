// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Kettle Spring. Hot water comes out of the hill, runs down between two
//! boulders and keeps a pool warm enough to sit in. Anything that will not go
//! through the gap between the boulders stops it, and it makes no difference
//! who put it there: the water below drains off, the pool goes cold and
//! everybody goes home. With the gap clear it all comes back.
//!
//! It starts out stopped. The gap is too tight for anybody's shoulders, and
//! just the width for a cooler.
//!
//! The ground, and how much water is on it, is `world::spring`. How people
//! take their baths is `people::soak`.

use crate::cargo::Item;
use crate::game::events::SpringEvent::{Ran, Stopped, Warmed};
use crate::game::{Event, Game};
use crate::island;
use crate::people::Act;
use crate::world::World;
use crate::world::spring::{GAP, length};
use glam::Vec3Swizzles;
use serde::{Deserialize, Serialize};

/// The tag of the stone that is in the gap to begin with.
pub const STONE: &str = "spring-stone";
/// How fast the water comes down the runnel, m/s.
const RUNS: f32 = 1.3;
/// Island seconds the pool takes to heat through, and to go cold.
const HEATS: f64 = 1800.0;
const COOLS: f64 = 5400.0;
/// Anything narrower than this the water goes round, m across.
const BULK: f32 = 0.3;
/// How long Sanna drops everything for once there is a bath to be had, island seconds.
const AT_LAST: f64 = 2.5 * 3600.0;
/// The rover gets the credit for what it is this near to, m.
const HANDY: f32 = 6.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Spring {
    /// Something is stuck in the gap.
    pub choked: bool,
    /// Down the runnel from the vent, where the water below the gap starts
    /// and where it has got to, m.
    tail: f32,
    front: f32,
    warmth: f32,
    /// When the pool was first warm enough to get into.
    pub warmed: Option<f64>,
    /// When it was last looked at.
    at: f64,
}

impl Spring {
    pub fn new(world: &World, clock: f64) -> Spring {
        let end = world.spring.as_ref().map_or(0.0, |s| length(&s.runnel));
        let spring = Spring { choked: true, tail: end, front: end, warmth: 0.0, warmed: None, at: clock };
        spring.tell(world);
        spring
    }

    /// As a save had it, if that makes any sense.
    pub fn restored(world: &World, clock: f64, saved: Spring) -> Spring {
        let fresh = Spring::new(world, clock);
        let end = fresh.front;
        if !(saved.tail.is_finite() && saved.front.is_finite() && saved.warmth.is_finite()) {
            return fresh;
        }
        let spring = Spring { tail: saved.tail.clamp(0.0, end), front: saved.front.clamp(0.0, end), warmth: saved.warmth.clamp(0.0, 1.0), at: clock, ..saved };
        spring.tell(world);
        spring
    }

    fn tell(&self, world: &World) {
        if let Some(s) = &world.spring {
            s.set((self.tail, self.front), self.warmth);
        }
    }
}

/// Whether this is stopping the water: down in the gap, and too big to go through it.
fn stops(world: &World, it: &Item) -> bool {
    let Some(s) = &world.spring else { return false };
    let off = it.pos.xz() - s.plan.gap;
    if off.length_squared() > 4.0 || it.carried || it.half.x.max(it.half.z) * 2.0 < BULK {
        return false;
    }
    let down = s.down();
    off.dot(down).abs() < GAP.y && off.dot(down.perp()).abs() < GAP.x && it.pos.y - it.half.min_element() < s.gap_bed() + 0.25
}

impl Game {
    pub(crate) fn step_spring(&mut self) {
        let world = self.world.clone();
        let Some(ground) = &world.spring else { return };
        let choked = self.items.iter().any(|it| stops(&world, it));
        let by = self.rover.pos.xz().distance(ground.plan.gap) < HANDY;
        let (gap, end) = (ground.gap_at(), length(&ground.runnel));
        let s = &mut self.spring;
        let past = (self.clock - s.at).max(0.0);
        s.at = self.clock;
        let go = (past / crate::game::TIME_RATE) as f32 * RUNS;
        if choked != s.choked {
            s.choked = choked;
            if choked {
                self.events.push(Event::Spring(Stopped(by)));
            } else {
                (s.tail, s.front) = (gap, gap);
                self.events.push(Event::Spring(Ran(by)));
            }
        }
        s.front = (s.front + go).min(end);
        if s.choked {
            // What had got through runs on down, and nothing comes after it.
            s.tail = (s.tail + go).min(end);
        }
        let hot = !s.choked && s.front >= end;
        s.warmth = (s.warmth + (past / if hot { HEATS } else { -COOLS }) as f32).clamp(0.0, 1.0);
        s.tell(&world);
        if ground.warm() && s.warmed.is_none() {
            s.warmed = Some(self.clock);
            self.events.push(Event::Spring(Warmed));
        }
    }

    /// The slab out of the way, as if somebody had been by, and with `hot`
    /// some hours ago: everybody is wherever that has them.
    pub fn free_spring(&mut self, hot: bool) -> Option<()> {
        let world = self.world.clone();
        let ground = world.spring.as_ref()?;
        let slab = island::tagged(&self.items, STONE)?;
        let to = ground.plan.gap + ground.down().perp() * 4.0;
        self.items[slab].pos = glam::Vec3::new(to.x, world.height(to.x, to.y) + 0.3, to.y);
        self.items[slab].wake();
        if hot {
            let end = length(&ground.runnel);
            self.spring = Spring { choked: false, tail: ground.gap_at(), front: end, warmth: 1.0, warmed: Some(self.clock), at: self.clock };
            self.spring.tell(&world);
            crate::people::settle(&mut self.people, &self.errands, &world, self.clock);
        }
        Some(())
    }

    /// Sanna has waited for this, and whatever else the day had in it can wait too.
    pub(crate) fn plan_spring(&mut self) {
        let Some(ground) = &self.world.spring else { return };
        if ground.warm()
            && self.spring.warmed.is_some_and(|t| self.clock - t < AT_LAST)
            && let Some(task) = self.tasks.get_mut(island::SANNA).filter(|t| t.is_none())
        {
            *task = island::bathing(&self.world, island::SANNA_SEAT).map(|spot| (spot, false));
        }
    }
}

/// What the keeper of the spring is about, when it is the spring's doing.
pub fn line(game: &Game, who: usize) -> Option<String> {
    let ground = game.world.spring.as_ref().filter(|_| who == island::SANNA)?;
    let p = &game.people[who];
    if !game.spring.choked || p.at().distance(ground.plan.pool) > 30.0 {
        return None;
    }
    Some(match p.act()? {
        Act::Hang => "folding towels nobody has used".into(),
        Act::Listen => "listening to hot water behind a stone, in a gap too tight for anybody's shoulders".into(),
        _ => "looking at a cold bath. Something is stuck between the two boulders up the runnel, and the hot water has stopped".into(),
    })
}
