// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Leaving the ground. Anywhere the rover does it, off anything, whoever sees
//! it makes something of it: they cheer one that comes down on its wheels and
//! laugh at one that does not. They cheer for what they have not seen
//! bettered. After that a wave will do.
//!
//! Somebody who saw a good one paces it out, from where it left the ground to
//! where it came down, and leaves a stake there with the metres on it. The
//! stake only moves for a longer one from the same place. Word gets round like
//! any other (`people::news`), and people who have heard come and
//! watch when the rover is back there.
//!
//! With nobody looking, it never happened.

use crate::errand::idle;
use crate::game::{DUSK, Game, sun_height};
use crate::hearing::hidden;
use crate::people::news::{self, Deed};
use crate::people::{Act, Doing, Resident, Spot, heading_to};
use crate::rover::{Rover, STEP};
use crate::world::World;
use glam::{Vec2, Vec3, Vec3Swizzles};

/// Less than this is only a bump in the road, m and s.
const LEAST: f32 = 3.0;
const AIR: f32 = 0.3;
/// And less than this is not worth a stake, m.
const STAKED: f32 = 4.0;
/// Further than this and only the far end of it is gone to, m.
const TREK: f32 = 30.0;
/// It has to be longer by this much to move one, m.
const BETTER: f32 = 0.1;
/// Seconds after coming down before anybody knows how it went, and before
/// they stop waiting for it to lie still.
const SETTLED: f32 = 0.7;
const ENOUGH: f32 = 4.0;
/// How far off anybody sees a rover up in the air, m.
const SIGHT: f32 = 45.0;
/// Two leaps that start this near each other are from the same place, m.
const SAME: f32 = 12.0;
/// How many places have a stake at once.
const PLACES: usize = 12;
/// Nobody spends longer than this getting to one end of it or the other, s.
const PATIENCE: f32 = 150.0;
/// Seconds stood where it left the ground, seconds down on their knees at the
/// other end, and how far into that the stake is in.
const LOOKS: f32 = 1.2;
const PLANTS: f32 = 2.6;
const IN: f32 = 1.7;
/// The rover is there for more of the same if it is this near for this long,
/// and has gone if it is further off than that, m and s.
const ABOUT: f32 = 45.0;
const STAYS: f32 = 5.0;
const GONE: f32 = 75.0;
/// How far anybody comes to watch, m, and how many do.
const ROUND: f32 = 110.0;
const CROWD: usize = 5;
/// With nothing to see for this long they go home, s, and do not come out
/// again for it for so long, island seconds.
const BORED: f32 = 100.0;
const AGAIN: f64 = 2.0 * 3600.0;

/// One that has been seen through to the end.
#[derive(Clone, Copy, PartialEq, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Leap {
    /// Where it left the ground and where it met it again.
    pub from: Vec3,
    pub to: Vec3,
    /// Along the ground between them, m.
    pub long: f32,
    /// Seconds in the air.
    pub air: f32,
    /// It did not end up on its wheels, or not on land.
    pub flop: bool,
    /// Went upside down in flight, even on a standing jump.
    #[serde(default)]
    pub inverted: bool,
    /// How many people saw.
    pub seen: usize,
}

#[derive(Clone, Copy, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
struct Flight {
    from: Vec3,
    at: Vec3,
    air: f32,
    #[serde(default)]
    started_upright: bool,
    #[serde(default)]
    inverted: bool,
}

/// What somebody has put where the longest one from a place came down.
#[derive(Clone, Copy, PartialEq, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Stake {
    pub at: Vec2,
    /// Unit vector the way it was going.
    pub way: Vec2,
    pub from: Vec2,
    pub to: Vec2,
    pub long: f32,
    /// Island seconds.
    pub since: f64,
}

/// Somebody measuring one.
#[derive(Clone, Copy, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Pacing {
    pub who: usize,
    stake: Stake,
    start: Spot,
    end: Spot,
    /// Seconds on this leg of it, and seconds stood at the end of the leg.
    t: f32,
    there: f32,
}

/// Whether anybody is standing about waiting for the next.
#[derive(Clone, Copy, Debug, Default)]
#[derive(serde::Serialize, serde::Deserialize)]
struct Waiting {
    /// Where they expect it, by where it left the ground.
    from: Option<Vec2>,
    /// Seconds the rover has been about, and seconds since it did anything.
    about: f32,
    quiet: f32,
    /// They have had enough of it until then.
    weary: f64,
}

#[derive(Clone, Debug, Default)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Leaps {
    up: Option<Flight>,
    /// Down again, and how many seconds ago.
    down: Option<(Leap, f32)>,
    /// The last that came to anything.
    pub last: Option<Leap>,
    pub stakes: Vec<Stake>,
    pub pacing: Option<Pacing>,
    waiting: Waiting,
    timer: f32,
}

/// Some of it is on the ground, if not a wheel.
fn touching(world: &World, r: &Rover) -> bool {
    let (middle, half) = r.spec.hull();
    r.grounded_wheels() > 0
        || (0..8).any(|k| {
            let side = |bit: i32| if k & bit == 0 { -1.0 } else { 1.0 };
            let corner = r.pos + r.rot * (middle + half * Vec3::new(side(1), side(2), side(4)));
            corner.y < world.height(corner.x, corner.z) + 0.02
        })
}

/// They have heard nothing against it.
fn takes_to_it(p: &Resident) -> bool {
    p.news.rover() != Some(false)
}

fn drawn_to(p: &Resident, act: Act) -> bool {
    p.drawn.is_some_and(|s| s.act == act)
}

impl Leaps {
    /// Follow the rover for a step. A leap, once it is clear how it went.
    fn follow(&mut self, world: &World, r: &Rover) -> Option<Leap> {
        // Fetched away, or set down somewhere else.
        if self.up.is_some_and(|f| f.at.distance(r.pos) > 0.5) || self.down.is_some_and(|(l, t)| l.to.distance(r.pos) > 5.0 + 30.0 * t) {
            (self.up, self.down) = (None, None);
        }
        let flying = !r.swimming() && !touching(world, r);
        match (&mut self.up, flying) {
            (None, true) => self.up = Some(Flight {
                from: r.pos, at: r.pos, air: 0.0, started_upright: r.up().y > 0.5, inverted: false,
            }),
            (Some(f), true) => {
                (f.at, f.air) = (r.pos, f.air + STEP);
                f.inverted |= f.started_upright && r.up().y < -0.8;
            }
            (Some(f), false) => {
                let long = f.from.xz().distance(r.pos.xz());
                // It may bounce, and that is still the same leap.
                if (long >= LEAST || f.inverted) && f.air >= AIR && self.down.is_none_or(|(l, _)| l.long < long) {
                    self.down = Some((Leap { from: f.from, to: r.pos, long, air: f.air, flop: false, inverted: f.inverted, seen: 0 }, 0.0));
                }
                self.up = None;
            }
            (None, false) => {}
        }
        let (leap, t) = self.down.as_mut()?;
        *t += STEP;
        let still = r.tipped() && r.vel.length() < 1.0 || r.swimming() || r.up().y > 0.7 && r.grounded_wheels() > 1;
        if *t < SETTLED || !still && *t < ENOUGH {
            return None;
        }
        leap.flop = r.tipped() || r.swimming();
        let done = *leap;
        self.down = None;
        Some(done)
    }
}

/// Somewhere to stand by `at`: there, or out to one side or the other of the way it went.
fn beside(world: &World, p: &Resident, at: Vec2, way: Vec2, off_road: bool) -> Option<Vec2> {
    let out = way.perp();
    let spots = (0..14i32).map(|k| at + out * (0.45 * ((k + 1) / 2) as f32 * if k % 2 == 0 { 1.0 } else { -1.0 }));
    spots.into_iter().find(|&s| p.can_stand(world, s) && (!off_road || world.off_road(s.x, s.y, 0.4)))
}

impl Game {
    /// Every step, once the rover has moved.
    pub(crate) fn step_leaps(&mut self) {
        if let Some(leap) = self.leaps.follow(&self.world, &self.rover) {
            self.make_something_of(leap);
        }
        self.leaps.timer -= STEP;
        if self.leaps.timer <= 0.0 {
            self.leaps.timer = 0.1;
            self.pace_it_out(0.1);
            self.come_and_watch(0.1);
        }
    }

    /// Whoever saw that.
    fn make_something_of(&mut self, mut leap: Leap) {
        let world = &self.world;
        let high = leap.from.lerp(leap.to, 0.5) + Vec3::Y * 0.8;
        let sees = |p: &Resident| {
            let gap = p.pos.distance(leap.to);
            p.outdoors() && p.body.is_none() && gap < SIGHT && [high, leap.to + Vec3::Y * 0.4].iter().any(|&at| !hidden(world, p.face_at(), at))
        };
        let mut saw: Vec<usize> = (0..self.people.len()).filter(|&i| sees(&self.people[i])).collect();
        saw.sort_by(|&a, &b| self.people[a].pos.distance(leap.to).total_cmp(&self.people[b].pos.distance(leap.to)));
        leap.seen = saw.len();
        self.leaps.last = Some(leap);
        if saw.is_empty() {
            return;
        }
        let at = self.rover.pos + Vec3::Y * 0.2;
        for &i in &saw {
            let p = &mut self.people[i];
            // A wreck is funny whatever anybody thinks of the driver.
            if leap.flop {
                p.laugh_at(at);
            } else if takes_to_it(p) {
                p.cheer(at, leap.long, leap.inverted);
            }
        }
        news::flew(&mut self.people, &saw, if leap.flop { Deed::Flopped } else { Deed::Flew }, leap.to, self.clock);
        self.leaps.waiting.quiet = 0.0;
        if !leap.flop && leap.long >= STAKED {
            self.see_it_measured(leap, &saw);
        }
    }

    /// The nearest who saw it and can get to both ends of it.
    fn see_it_measured(&mut self, leap: Leap, saw: &[usize]) {
        let (from, to) = (leap.from.xz(), leap.to.xz());
        let way = (to - from).normalize_or(Vec2::X);
        let beaten = |s: &Stake| s.from.distance(from) < SAME && s.long + BETTER >= leap.long;
        if self.leaps.stakes.iter().any(beaten) || self.leaps.pacing.is_some_and(|p| beaten(&p.stake)) {
            return;
        }
        // Whoever was still measuring the last one from here starts again.
        let already = self.leaps.pacing.filter(|p| p.stake.from.distance(from) < SAME).map(|p| p.who);
        if self.leaps.pacing.is_some() && already.is_none() {
            return;
        }
        let could = |i: usize| {
            let p = &self.people[i];
            // A game can spare one of them for a minute.
            let loose = p.drawn.is_none_or(|s| matches!(s.act, Act::Watch | Act::Football));
            let up = matches!(p.doing, Doing::Walking | Doing::At(_) | Doing::Football | Doing::Cheering(_));
            loose && up && !p.sheltering && takes_to_it(p) && p.carrying.is_none() && p.chase.is_none() && !self.engaged(i)
        };
        let Some(who) = already.or_else(|| saw.iter().copied().find(|&i| could(i))) else { return };
        let (world, p) = (&self.world, &self.people[who]);
        let Some(start) = beside(world, p, from, way, false) else { return };
        let short = to - way * 0.55;
        let Some(end) = beside(world, p, short, way, true).or_else(|| beside(world, p, short, way, false)) else { return };
        let stake = Stake { at: end + way * 0.55, way, from, to, long: leap.long, since: self.clock };
        let face = heading_to(way);
        let (start, end) = (Spot { at: start, face, act: Act::Pace }, Spot { at: end, face, act: Act::Plant });
        // Nobody goes all the way back to the start of a very long one: they saw where that was.
        self.people[who].drawn = Some(if leap.long > TREK { end } else { start });
        self.leaps.pacing = Some(Pacing { who, stake, start, end, t: 0.0, there: 0.0 });
    }

    /// From one end to the other, and the stake in at the far one.
    fn pace_it_out(&mut self, dt: f32) {
        let Some(mut m) = self.leaps.pacing else { return };
        let p = &mut self.people[m.who];
        m.t += dt;
        let mine = p.drawn == Some(m.start) || p.drawn == Some(m.end);
        if !mine || p.sheltering || m.t > PATIENCE {
            if mine {
                p.drawn = None;
            }
            self.leaps.pacing = None;
            return;
        }
        let arrived = p.act().is_some() && p.act() == p.drawn.map(|s| s.act);
        m.there = if arrived { m.there + dt } else { 0.0 };
        if p.drawn == Some(m.start) {
            if m.there >= LOOKS {
                p.drawn = Some(m.end);
                (m.t, m.there) = (0.0, 0.0);
            }
        } else if m.there >= IN {
            let near = |s: &Stake| s.from.distance(m.stake.from) < SAME;
            if !self.leaps.stakes.iter().any(|s| near(s) && s.long >= m.stake.long) {
                self.leaps.stakes.retain(|s| !near(s));
                if self.leaps.stakes.len() >= PLACES {
                    self.leaps.stakes.remove(0);
                }
                self.leaps.stakes.push(m.stake);
            }
            if m.there >= PLANTS {
                (p.drawn, p.nod) = (None, 1.4);
                self.leaps.pacing = None;
                return;
            }
        }
        self.leaps.pacing = Some(m);
    }

    /// Who comes out to see whether it will do it again, and when they go home.
    fn come_and_watch(&mut self, dt: f32) {
        let here = self.rover.pos.xz();
        let was = self.leaps.waiting.from;
        let far = if was.is_some() { GONE } else { ABOUT };
        let this = |s: &&Stake| s.from.distance(here) < far && was.is_none_or(|w| w.distance(s.from) < SAME);
        let stake = self.leaps.stakes.iter().filter(this).min_by(|a, b| a.from.distance(here).total_cmp(&b.from.distance(here))).copied();
        let fine = sun_height(self.minute_of_day()) > DUSK && self.sky.rain < 0.1;
        let w = &mut self.leaps.waiting;
        let bored = was.is_some() && w.quiet > BORED;
        let Some(stake) = stake.filter(|_| fine && !bored && self.clock >= w.weary) else {
            if was.is_some() {
                *w = Waiting { weary: if bored { self.clock + AGAIN } else { w.weary }, ..Default::default() };
                self.people.iter_mut().filter(|p| drawn_to(p, Act::Watch)).for_each(|p| p.drawn = None);
            }
            w.about = 0.0;
            return;
        };
        let before = w.about;
        w.about += dt;
        if was.is_none() {
            w.quiet = 0.0;
            if w.about < STAYS {
                return;
            }
        }
        w.from = Some(stake.from);
        w.quiet += dt;
        // One at a time, a couple of seconds apart.
        let next = (before / 2.0) as u32 != (w.about / 2.0) as u32;
        if !next || self.people.iter().filter(|p| drawn_to(p, Act::Watch)).count() >= CROWD {
            return;
        }
        let heard = |p: &Resident| p.news.iter().any(|n| n.deed == Deed::Flew && n.at.xz().distance(stake.to) < SAME * 2.0);
        let near = |i: &usize| self.people[*i].at().distance(stake.to);
        let comes = |i: &usize| {
            let p = &self.people[*i];
            idle(p) && takes_to_it(p) && heard(p) && matches!(p.doing, Doing::Indoors | Doing::Walking) && near(i) < ROUND && !self.engaged(*i)
        };
        let Some(who) = (0..self.people.len()).filter(comes).min_by(|a, b| near(a).total_cmp(&near(b))) else { return };
        if let Some(spot) = self.ringside(who, &stake) {
            self.people[who].drawn = Some(spot);
        }
    }

    /// Well out to one side of where it goes over, with room to either hand.
    fn ringside(&self, who: usize, stake: &Stake) -> Option<Spot> {
        let (p, out) = (&self.people[who], stake.way.perp());
        let middle = if stake.long > TREK { stake.to - stake.way * 6.0 } else { stake.from.lerp(stake.to, 0.7) };
        // Whichever side they come from.
        let side = if (p.at() - middle).dot(out) < 0.0 { -1.0 } else { 1.0 };
        let taken = |s: Vec2| self.people.iter().any(|q| q.drawn.is_some_and(|d| d.at.distance(s) < 1.0));
        let row = |far: f32| [0.0, 1.3, -1.3, 2.6, -2.6].map(|on| middle + out * far + stake.way * on);
        let mut spots = [side * 5.5, side * 6.7, side * -5.5, side * -6.7].into_iter().flat_map(row);
        let at = spots.find(|&s| !taken(s) && p.can_stand(&self.world, s) && self.world.off_road(s.x, s.y, 0.3))?;
        Some(Spot { at, face: heading_to(middle - at), act: Act::Watch })
    }
}
