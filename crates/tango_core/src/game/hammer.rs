// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The hammer out of the tool bin (`game/bin.rs`). Chompy holds it by the end
//! of the handle, the driver looks at something and keeps the button down,
//! and it knocks away at that. What a blow does is up to what it lands on:
//! nails a board over a hole in a wall, knocks a bent wheel nearer true, or
//! sends a loose thing on its way. A blow only counts if the head gets there.

use super::{Event, Game};
use crate::cargo::ItemKind;
use crate::chompy::{self, Task};
use crate::game::events::BinEvent::{Blow, Trued};
use crate::grime;
use crate::rover::STEP;
use crate::walls::Fix;
use glam::{Vec3, Vec3Swizzles};

/// How many blows close a hole in a wall.
pub const NAILS: f32 = 32.0;
/// How far one blow bends a wheel back, radians.
const KNOCKS: f32 = 0.012;
/// What a loose thing gets from one, N s.
const SENDS: f32 = 5.0;
/// How near the line of sight something has to be to be what is meant, m.
const NEAR_WHEEL: f32 = 0.17;
const NEAR_HOLE: f32 = 0.55;
/// How far off a hole is still the one being looked at, m.
const SIGHT: f32 = 3.0;

/// What a blow would land on.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Work {
    /// The hole in a wall: which.
    Wall(usize),
    /// One of the rover's own wheels, bent.
    Wheel(usize),
    /// A loose thing.
    Thing(usize),
    /// Nothing that is any the better for it.
    Knock,
}

/// Where the hammer would come down.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Mark {
    pub at: Vec3,
    /// Out of whatever is there.
    pub out: Vec3,
    pub on: Work,
    /// Chompy can get the head there from here.
    pub reach: bool,
    /// What the job is still short of, if it is.
    pub wants: Option<&'static str>,
}

impl Game {
    /// Chompy has the hammer, and nobody else has the arm.
    pub fn hammering(&self) -> bool {
        self.arm.chompy.on && self.arm.held.is_some_and(|h| self.items[h.item].kind == ItemKind::Hammer)
    }

    /// What somebody looking along this line means the hammer for.
    pub fn hammer_mark(&self, eye: Vec3, forward: Vec3) -> Option<Mark> {
        if !self.hammering() {
            return None;
        }
        // How far to the side of the line a point is, if it is in front.
        let aside = |p: Vec3| {
            let along = (p - eye).dot(forward);
            (along > 0.0).then(|| (p - eye - forward * along).length())
        };
        let near = |p: Vec3, by: f32| aside(p).filter(|d| *d < by);
        let r = &self.rover;
        let bent = (0..r.spec.wheels.len())
            .filter(|&i| r.wheels[i].bent.abs() > 0.01)
            .map(|i| (aside(r.hub(i)).unwrap_or(f32::MAX), i))
            .min_by(|a, b| a.0.total_cmp(&b.0));
        // Down on the top of the rim.
        let wheel = |i: usize| self.marked(r.hub(i) + Vec3::Y * r.spec.wheel_radius, Vec3::Y, Work::Wheel(i));
        if let Some((_, i)) = bent.filter(|(d, _)| *d < NEAR_WHEEL) {
            return Some(wheel(i));
        }
        let hole = (0..self.holes.len())
            .filter(|&h| self.holes[h].open())
            .filter_map(|h| {
                let mid = self.holes[h].sill(&self.world.obstacles[self.holes[h].ob]) + Vec3::Y * crate::walls::GAP.y * 0.5;
                near(mid, NEAR_HOLE).filter(|_| mid.distance(r.pos) < SIGHT).map(|d| (d, h))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0));
        if let Some((_, h)) = hole {
            let hole = &self.holes[h];
            let out = hole.facing(&self.world.obstacles[hole.ob]).0;
            // The nail that is next, or the one at the other end of the board.
            let marks = [0, 1].map(|side| self.marked(hole.nail(&self.world.obstacles[hole.ob], side), out, Work::Wall(h)));
            let mut mark = if marks[0].reach { marks[0] } else { marks[1] };
            if hole.fix == Fix::Open && self.boards_by(h).is_none() {
                mark.wants = Some("WANTS BOARDS  lay a bundle at the foot of the wall");
            }
            return Some(mark);
        }
        let past = (r.pos - eye).dot(forward).max(0.0);
        let from = eye + forward * past;
        let hit = grime::cast(&self.world, from, forward, 4.0);
        let far = hit.map_or(4.0, |h| h.far);
        let held = self.arm.held.map(|h| h.item);
        let struck = self
            .items
            .iter()
            .enumerate()
            .filter(|(i, it)| Some(*i) != held && !it.carried && !it.planted && it.pos.distance(r.pos) < 2.0 && !self.aboard(*i))
            .filter_map(|(i, it)| {
                let back = it.rot.inverse();
                let (t, face) = grime::slab(back * (from - it.pos), back * forward, it.half)?;
                (t < far + 0.05).then_some((t, i, it.rot * face))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0));
        let thing = struck.map(|(t, i, out)| self.marked(from + forward * t, out, Work::Thing(i)));
        // The view from behind is over the rover's own wheels and seldom at
        // them, so a bent one is what is meant when nothing else to hand is.
        if !thing.is_some_and(|m| m.reach)
            && let Some(mark) = bent.map(|(_, i)| wheel(i)).filter(|m| m.reach)
        {
            return Some(mark);
        }
        if thing.is_some() {
            return thing;
        }
        let hit = hit.filter(|h| h.on != grime::On::Water)?;
        Some(self.marked(hit.at, hit.normal, Work::Knock))
    }

    fn marked(&self, at: Vec3, out: Vec3, on: Work) -> Mark {
        let reach = chompy::stance(&self.arm, &self.world, &self.rover, &self.items, at, out).is_some();
        Mark { at, out, on, reach, wants: None }
    }

    /// The button is down on this, or up.
    pub fn hammer_at(&mut self, mark: Option<Mark>) {
        self.bin.mark = mark.filter(|m| m.reach && self.hammering());
        let striking = matches!(self.arm.chompy.task, Task::Strike(..));
        match self.bin.mark {
            // It works away at what it began on until that has moved on.
            Some(m) if striking => self.arm.chompy.task = Task::Strike(m.at, m.out),
            Some(m) if matches!(self.arm.chompy.task, Task::Carry | Task::Draw) => self.arm.chompy.start(Task::Strike(m.at, m.out)),
            None if striking => self.arm.chompy.start(Task::Draw),
            _ => {}
        }
    }

    /// The head has come down on what it was meant for.
    pub(super) fn land_blow(&mut self) {
        let Some(mark) = self.bin.mark else { return };
        self.events.push(Event::Bin(Blow(mark.at)));
        match mark.on {
            Work::Wall(h) => self.nail(h, 1.0 / NAILS),
            Work::Wheel(i) => {
                let w = &mut self.rover.wheels[i];
                w.bent = w.bent.signum() * (w.bent.abs() - KNOCKS).max(0.0);
                if w.bent.abs() <= 0.01 {
                    w.bent = 0.0;
                    self.events.push(Event::Bin(Trued(i)));
                }
            }
            Work::Thing(i) => {
                let way = (-mark.out).with_y(0.0).normalize_or((mark.at - self.rover.pos).with_y(0.0).normalize_or_zero());
                let down = mark.out.y > 0.7;
                // From above it only drives a thing into the ground.
                let push = if down { Vec3::NEG_Y } else { way + Vec3::Y * 0.15 };
                if let Some(it) = self.items.get_mut(i).filter(|it| !it.carried) {
                    it.shove(mark.at, push * SENDS / STEP);
                }
            }
            Work::Knock => {}
        }
        if !matches!(mark.on, Work::Wheel(_)) {
            self.scare(mark.at);
        }
    }

    /// Anybody within a hammer's length of a blow looks round at it.
    fn scare(&mut self, at: Vec3) {
        for p in self.people.iter_mut().filter(|p| p.outdoors() && p.at().distance(at.xz()) < 6.0) {
            p.gaze = Some(at);
        }
    }
}
