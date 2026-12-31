// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The Long Swing (`island/swing.rs` is where it stands), once it has a board to sit on.
//!
//! It is a weight on two ropes and nothing more. Whoever is on it works it up by
//! leaning, whoever is behind it shoves, and so can Chompy: his snout and the rover
//! are solid to it, so what a push does depends on when it comes. One that meets it
//! on its way back stops it.
//!
//! Nobody is sent. They see that it has a seat again, or somebody tells them
//! (`news`), and come for a go: children as often as they can, anybody else once to
//! see what it is like, and then when a child of theirs is there to be pushed.

use crate::cargo::{Solid, rover_solids};
use crate::chompy::Task;
use crate::errand::idle;
use crate::game::Game;
use crate::island::swing::{Hung, OUT, UNDER};
use crate::people::aswing::Ropes;
use crate::people::news::Deed;
use crate::people::balance::mass;
use crate::people::{Act, Doing, Resident, Spot, heading_to, undercarriage};
use crate::rover::{GRAVITY, Rover, STEP};
use glam::{Vec2, Vec3, Vec3Swizzles};
use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;

/// What the board and the ropes weigh, kg.
const BARE: f32 = 5.0;
/// What the air and the knots take off it, a second, with somebody on it and without, and with
/// their heels dragging.
const RIDDEN: f32 = 0.02;
const EMPTY: f32 = 0.22;
const HEELS: f32 = 0.55;
/// The faster it goes, the more of a wind there is.
const WIND: f32 = 0.02;
/// What leaning does for it, rad/s², and the first kick off the ground, rad/s.
const LEANS: f32 = 0.085;
const KICK: f32 = 0.3;
/// Going this high, nobody holds on, radians.
pub const LOSES: f32 = 1.22;
/// Chompy leans on it this hard for every metre he is into it, N, and no harder than this. Folded up he only
/// gets in the way.
const SPRINGS: f32 = 1500.0;
const SHOVES: f32 = 190.0;
const GIVES: f32 = 30.0;
/// As near as this he has a go at it, m, and with it this near straight ahead, radians.
const TEMPTING: f32 = 2.4;
const AHEAD: f32 = 0.6;

/// How far off a seat on the ropes is seen, and somebody on it, m.
const SEEN: f32 = 80.0;
const SEEN_GOING: f32 = 130.0;
/// Nobody walks further for it, m.
const AFOOT: f32 = 230.0;
/// Minutes of the day.
const HOURS: Range<f32> = 400.0..1265.0;
/// As many as come at once, and seconds between one thinking of it and the next.
const PLACES: usize = 5;
const ASK: f32 = 4.0;
/// Seconds before anybody who cannot get there gives up.
const ASTRAY: f32 = 200.0;
/// A child has had enough of it for so long, and anybody else, island seconds.
const AGAIN: (f64, f64) = (3.0 * 3600.0, 7.0 * 3600.0);
/// Seconds of getting on or off, and of it standing still under them before they take the hint.
const CLIMBS: f32 = 0.9;
const STOPPED: f32 = 5.0;
/// Below this it is slow enough to sit down on, and to get off, radians.
const SLOW: f32 = 0.09;
/// How far off a rover gets a wave for what it did, m.
const SIGHT: f32 = 20.0;

/// What somebody who has come for a go is at.
#[derive(Clone, Copy, PartialEq, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub enum Leg {
    /// Beside it, or on the way there.
    Waiting,
    /// Going round to the front of it.
    Up,
    /// Sitting down, seconds since they stood like this.
    Mounting(f32, [Vec3; 7]),
    /// Seconds of it so far.
    Riding(f32),
    /// Seconds of getting off.
    Down(f32),
    /// They let go at the top of it: how fast they are going, and for how long they have been.
    Flying(Vec3, f32),
    /// Going round behind it, and there with their hands out: seconds.
    Round,
    Pushing(f32),
}

#[derive(Clone, Copy, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Goer {
    pub who: usize,
    pub leg: Leg,
    /// Which place beside it is theirs, and where they sit on it, m to one side.
    stand: usize,
    place: f32,
    goes: u32,
    walked: f32,
    /// Chompy has pushed them.
    pushed: bool,
}

#[derive(Clone, Debug, Default)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Swing {
    /// How far forward it is, radians, and how fast it is going.
    pub angle: f32,
    pub rate: f32,
    /// The board on it.
    pub board: Option<usize>,
    pub goers: Vec<Goer>,
    pub knows: BTreeSet<usize>,
    pub been: BTreeSet<usize>,
    left: BTreeMap<usize, f64>,
    ask: f32,
    /// Seconds it has hung still under somebody.
    still: f32,
}

impl Swing {
    /// What lasts of how it was before the game changed. The board is where it was.
    pub(crate) fn follow(&mut self, was: Swing, to: &crate::game::save::since::Moves) {
        let still = |who: BTreeSet<usize>| who.into_iter().filter_map(|p| to.person(p)).collect();
        (self.knows, self.been) = (still(was.knows), still(was.been));
        self.left = was.left.into_iter().filter_map(|(p, when)| Some((to.person(p)?, when))).collect();
    }

    pub fn busy(&self, who: usize) -> bool {
        self.goers.iter().any(|g| g.who == who)
    }

    /// How far it will go either way, radians, with the ropes this long.
    pub fn reach(&self, long: f32) -> f32 {
        (self.angle.cos() - self.rate * self.rate * long / (2.0 * GRAVITY)).clamp(-1.0, 1.0).acos()
    }

    /// Whether anybody has their feet off the ground.
    pub fn ridden(&self) -> bool {
        self.goers.iter().any(|g| matches!(g.leg, Leg::Mounting(..) | Leg::Riding(_) | Leg::Down(_)))
    }
}

/// Where to wait, from under the seat: out of the way of it, and clear of the spars.
fn beside(k: usize) -> Spot {
    let off = [(2.8, -0.6), (3.3, 0.5), (-2.8, -0.6), (-3.3, 0.5), (3.7, -1.5)][k % PLACES];
    let at = UNDER + Vec2::from(off);
    Spot { at, face: heading_to(UNDER + OUT.xz() * 0.8 - at), act: Act::Swing }
}

/// In front of the seat with their back to it.
fn before(place: f32) -> Spot {
    // Their right is the other way from the island's.
    Spot { at: UNDER + OUT.xz() * 0.62 - Vec2::X * place, face: heading_to(OUT.xz()), act: Act::Swing }
}

/// Behind it, with room for how far back it comes.
fn behind(reach: f32, long: f32) -> Vec2 {
    UNDER - OUT.xz() * (long * reach.sin() + 0.5).max(1.0)
}

/// How high they like it.
fn likes(p: &Resident) -> f32 {
    // Everybody has their own idea of that.
    let own = (p.build.height * 13.7 + p.build.tail * 3.1).fract();
    if p.young { 0.62 + 0.16 * own } else { 0.36 + 0.22 * own }
}

/// And for how long, s.
fn lasts(p: &Resident) -> f32 {
    if p.young { 34.0 } else { 27.0 }
}

impl Game {
    fn swing_work(&self) -> Option<(usize, Hung)> {
        self.works.iter().enumerate().find_map(|(k, w)| Some((k, w.hangs?)))
    }

    /// Where Chompy would have to shove to push it, if the driver is looking at it and it is near enough to try.
    pub fn swing_ahead(&self, eye: Vec3, forward: Vec3) -> Option<Vec3> {
        self.swing.board?;
        let (_, hung) = self.swing_work()?;
        let seat = hung.seat(self.swing.angle) + Hung::up(self.swing.angle) * 0.1;
        let shoulder = self.rover.pos + self.rover.rot * self.arm.spec.base;
        let way = (seat - shoulder).with_y(0.0).normalize_or(self.rover.forward());
        let meant = (seat - eye).angle_between(forward) < AHEAD && self.rover.forward().dot(way) > 0.0;
        // Through it, not up to it.
        (meant && seat.distance(shoulder) < TEMPTING).then_some(seat + way * 0.45)
    }

    /// The seat, for whoever cannot help watching it go to and fro.
    pub fn swing_seat(&self) -> Option<Vec3> {
        self.swing.board.filter(|_| self.swing.rate.abs() > 0.02 || self.swing.angle.abs() > 0.02)?;
        Some(self.swing_work()?.1.seat(self.swing.angle))
    }

    /// Whether it is short of a seat, and where that goes.
    pub(crate) fn swing_wants_board(&self) -> Option<Vec3> {
        let (k, hung) = self.swing_work()?;
        self.works[k].board(0, &self.items).is_none().then(|| hung.seat(0.0))
    }

    /// Every step: the ropes, and whoever is on them.
    pub(crate) fn step_swing(&mut self) {
        let Some(board) = self.swing.board else { return };
        let Some((_, hung)) = self.swing_work() else { return };
        if !(self.items[board].carried && hung.holds(self.items[board].pos)) {
            self.swing.board = None;
            return;
        }
        let near = self.rover.pos.distance_squared(hung.seat(self.swing.angle)) < 9.0;
        let towed = self.trailer.as_ref().is_some_and(|t| t.body.pos.distance_squared(hung.seat(self.swing.angle)) < 9.0);
        let idle = self.swing.goers.iter().all(|g| self.people[g.who].doing != Doing::Swinging);
        if idle && !near && !towed && self.swing.angle.abs() < 1e-3 && self.swing.rate.abs() < 1e-3 {
            return;
        }
        let mut goers = std::mem::take(&mut self.swing.goers);
        self.go_to_and_fro(&hung, &mut goers, near, towed);
        self.carry_goers(&hung, &mut goers);
        self.swing.goers = goers;
        let (angle, rate) = (self.swing.angle, self.swing.rate);
        let it = &mut self.items[board];
        (it.pos, it.rot) = (hung.seat(angle), Hung::lie(angle));
        (it.vel, it.ang) = (Hung::along(angle) * (rate * hung.long), Vec3::NEG_X * rate);
    }

    fn go_to_and_fro(&mut self, hung: &Hung, goers: &mut [Goer], near: bool, towed: bool) {
        let dt = STEP;
        let reach = self.swing.reach(hung.long);
        let s = &mut self.swing;
        let people = &self.people;
        let on = |g: &&Goer| matches!(g.leg, Leg::Riding(_) | Leg::Mounting(..) | Leg::Down(_));
        let kg = BARE + goers.iter().filter(on).map(|g| mass(&people[g.who].build)).sum::<f32>();
        let mut turn = -GRAVITY / hung.long * s.angle.sin();
        // Nobody sits down on a seat that is getting away from them.
        let held = goers.iter().any(|g| matches!(g.leg, Leg::Mounting(..) | Leg::Down(_)));
        let mut drag = if goers.iter().any(|g| on(&g)) { RIDDEN } else { EMPTY };
        let first = goers.iter().find(|g| matches!(g.leg, Leg::Riding(_)));
        if let Some(&Goer { who, leg: Leg::Riding(t), .. }) = first {
            let p = &people[who];
            if t > lasts(p) && !leaps(p) || p.sheltering {
                drag = HEELS;
            } else if reach < likes(p) {
                turn += LEANS * s.rate.signum() * (s.rate.abs() / 0.1).min(1.0);
            }
        }
        // Whoever is behind it, with their weight.
        for g in goers.iter().filter(|g| matches!(g.leg, Leg::Pushing(_))) {
            let p = &people[g.who];
            let gap = (hung.seat(s.angle).xz() - p.at()).dot(OUT.xz());
            if s.rate > 0.0 && gap < 0.95 && s.angle < 0.05 {
                turn += 1.5 * mass(&p.build) / (kg * hung.long);
            }
        }
        turn -= (drag + WIND * s.rate.abs()) * s.rate;
        s.rate += turn * dt;
        if held {
            s.rate -= s.rate * (6.0 * dt).min(1.0);
        }

        if near || towed {
            self.meet_the_swing(hung, goers, kg);
        }
        let s = &mut self.swing;
        s.angle += s.rate * dt;
        // The mast is in the way of going right round.
        if s.angle.abs() > 1.6 {
            (s.angle, s.rate) = (s.angle.clamp(-1.6, 1.6), 0.0);
        }
    }

    /// A rover in the way of it, or Chompy leaning on it.
    fn meet_the_swing(&mut self, hung: &Hung, goers: &mut [Goer], kg: f32) {
        let ridden = goers.iter().any(|g| matches!(g.leg, Leg::Riding(_)));
        let s = &mut self.swing;
        let (up, along) = (Hung::up(s.angle), Hung::along(s.angle));
        let seat = hung.seat(s.angle);
        // The board, and with somebody on it their back and their shins.
        let size = if ridden { 0.2 } else { 0.1 };
        let mut lumps = vec![seat + up * 0.05, seat + up * 0.05 + Vec3::X * 0.4, seat + up * 0.05 - Vec3::X * 0.4];
        if ridden {
            lumps.push(seat + along * 0.35 - up * 0.2);
        }
        let movers = [Some(&mut self.rover), self.trailer.as_mut().map(|t| &mut t.body)];
        for rover in movers.into_iter().flatten() {
            for at in &lumps {
                let Some((out, deep)) = solids(rover).iter().filter_map(|b| b.hit(*at, size, seat)).max_by(|a, b| a.1.total_cmp(&b.1)) else { continue };
                let way = out.dot(along);
                if way.abs() < 0.25 {
                    continue;
                }
                let closing = (along * s.rate * hung.long - rover.point_vel(*at)).dot(out);
                s.angle += (deep * way.signum()).clamp(-0.02, 0.02) * 0.2 / hung.long;
                if closing >= 0.0 {
                    continue;
                }
                let jolt = -1.1 * closing / (way * way / kg + 1.0 / rover.spec.mass);
                s.rate += jolt * way / (kg * hung.long);
                rover.stir();
                rover.jolt(*at, out * -jolt);
            }
        }
        // His snout goes in where there is a back to push, or from in front a pair of shins. Under an empty
        // board there is nothing.
        let grip = self.arm.grip(&self.rover);
        // Each from its middle, and how far it goes up and down from there.
        let back = if ridden { (seat + up * 0.3, 0.2) } else { (seat + up * 0.12, 0.0) };
        let shins = (seat + along * 0.3 - up * 0.2, 0.2);
        let off = |(at, tall): (Vec3, f32)| {
            let high = at.y - grip.y;
            Vec3::new((at.x - grip.x) * 0.4, high - high.clamp(-tall, tall), at.z - grip.z)
        };
        let off = [Some(back), ridden.then_some(shins)].into_iter().flatten().map(off).min_by(|a, b| a.length().total_cmp(&b.length())).unwrap();
        let deep = size + 0.12 - off.length();
        let way = off.normalize_or_zero().dot(along);
        if deep > 0.0 && way.abs() > 0.25 {
            let lunges = matches!(self.arm.chompy.task, Task::Miss(_));
            let push = (deep * SPRINGS).min(if lunges { SHOVES } else { GIVES }) * way.signum();
            s.rate += push * STEP / (kg * hung.long);
            self.rover.stir();
            self.rover.shove(grip, along * -push);
            if lunges && s.rate * push > 0.0 {
                for g in goers.iter_mut().filter(|g| matches!(g.leg, Leg::Riding(_))) {
                    g.pushed = true;
                    if s.rate.abs() > 0.3 {
                        self.people[g.who].chuckles();
                    }
                }
            }
        }
    }

    /// Everybody with their feet off the ground, or their hands on it, goes where it goes.
    fn carry_goers(&mut self, hung: &Hung, goers: &mut [Goer]) {
        let dt = STEP;
        let reach = self.swing.reach(hung.long);
        let ropes = Ropes { hung: *hung, angle: self.swing.angle, rate: self.swing.rate, reach };
        self.swing.still = if reach < 0.03 { self.swing.still + dt } else { 0.0 };
        let sat = goers.iter().filter(|g| matches!(g.leg, Leg::Mounting(..))).count();
        let mut kick = false;
        for g in goers.iter_mut() {
            let p = &mut self.people[g.who];
            if p.doing != Doing::Swinging {
                continue;
            }
            match g.leg {
                Leg::Mounting(t, from) => {
                    p.swings(&self.world, &ropes, g.place, Some((from, (t / CLIMBS).min(1.0))));
                    g.leg = Leg::Mounting(t + dt, from);
                    // Two of them go together.
                    if t > CLIMBS + 0.25 * sat as f32 {
                        (g.leg, kick) = (Leg::Riding(0.0), true);
                    }
                }
                Leg::Riding(t) => {
                    p.swings(&self.world, &ropes, g.place, None);
                    g.leg = Leg::Riding(t + dt);
                    let vel = ropes.vel();
                    if reach > LOSES && self.swing.angle > 0.7 && self.swing.rate > 0.0 {
                        p.hurled(vel);
                        g.goes = u32::MAX;
                        g.leg = Leg::Waiting;
                    } else if t > lasts(p) && leaps(p) && reach > 0.4 && self.swing.rate > 0.0 && self.swing.angle > reach * 0.55 {
                        g.leg = Leg::Flying(vel, 0.0);
                    } else if t > 3.0 && reach < SLOW && (t > lasts(p) || p.sheltering || self.swing.still > STOPPED) {
                        g.leg = Leg::Down(0.0);
                    }
                }
                Leg::Down(t) => {
                    let to = Vec2::new(UNDER.x - g.place, UNDER.y) + OUT.xz() * 0.62;
                    p.pos = Vec3::new(to.x, self.world.height(to.x, to.y), to.y);
                    p.heading = heading_to(OUT.xz());
                    let stood = p.stands(&self.world);
                    p.swings(&self.world, &ropes, g.place, Some((stood, 1.0 - (t / CLIMBS).min(1.0))));
                    g.leg = Leg::Down(t + dt);
                    if t > CLIMBS {
                        p.pos = Vec3::new(to.x, self.world.height(to.x, to.y), to.y);
                        p.disembark();
                        (g.leg, g.goes) = (Leg::Waiting, g.goes + 1);
                    }
                }
                Leg::Flying(mut vel, t) => {
                    let up = p.flies(&self.world, &mut vel, t, dt);
                    g.leg = Leg::Flying(vel, t + dt);
                    if !up {
                        p.lands(&self.world, vel);
                        (g.leg, g.goes) = (Leg::Waiting, g.goes + 1);
                    }
                }
                Leg::Pushing(t) => {
                    g.leg = Leg::Pushing(t + dt);
                    let to = behind(reach, hung.long);
                    let step = ((to - p.at()).dot(OUT.xz())).clamp(-1.1 * dt, 1.1 * dt);
                    let at = p.at() + OUT.xz() * step;
                    let seat = hung.seat(self.swing.angle);
                    // Hands to their back while it is there, and ready for it while it is not.
                    let chest = Vec3::new(at.x, p.pos.y + 0.62 * p.build.height, at.y) + OUT * 0.2 * p.build.height;
                    let back = seat + Vec3::Y * 0.2 - OUT * 0.12;
                    let near = 1.0 - ((back.distance(chest) - 0.45) / 0.5).clamp(0.0, 1.0);
                    let on = Vec3::new(at.x, self.world.height(at.x, at.y), at.y);
                    p.gaze = Some(seat + Vec3::Y * 0.6);
                    p.hauls(on, heading_to(OUT.xz()), step / dt, Some(chest.lerp(back, near)), dt);
                }
                Leg::Waiting | Leg::Up | Leg::Round => {}
            }
        }
        if kick {
            self.swing.rate += KICK;
        }
    }

    /// Ten times a second, with the rest of what there is to do (`works.rs`).
    pub(crate) fn mind_the_swing(&mut self, minute: f32, dt: f32) {
        let Some((k, hung)) = self.swing_work() else { return };
        let board = self.works[k].board(0, &self.items);
        if board != self.swing.board {
            // It has just dropped on to the ropes, and goes on a little.
            (self.swing.board, self.swing.angle) = (board, 0.0);
            self.swing.rate = if board.is_some() { 0.18 } else { 0.0 };
        }
        let mut goers = std::mem::take(&mut self.swing.goers);
        let homes: Vec<usize> = goers.iter().map(|g| &self.people[g.who]).filter(|p| p.young).filter_map(|p| p.house).collect();
        goers.retain_mut(|g| self.still_goes(g, &homes, minute, dt));
        self.take_turns(&hung, &mut goers);
        self.swing.goers = goers;
        self.swing.ask -= dt;
        if self.swing.ask <= 0.0 {
            self.swing.ask = ASK;
            self.hear_of_the_swing();
            self.somebody_wants_a_go(minute);
        }
    }

    /// Whether they are still here for it. Whoever is not has been let go of. `homes` is where the
    /// children who are here live.
    fn still_goes(&mut self, g: &mut Goer, homes: &[usize], minute: f32, dt: f32) -> bool {
        let p = &self.people[g.who];
        if p.doing == Doing::Swinging && self.swing.board.is_some() {
            return true;
        }
        if p.body.is_some() {
            // First things first.
            g.leg = Leg::Waiting;
            return true;
        }
        if p.doing == Doing::Walking {
            g.walked += dt;
        }
        let enough = if p.young { 3 } else { 1 };
        // A turn of their own is not all that somebody came for.
        let minds = !p.young && g.goes < u32::MAX && p.house.is_some_and(|h| homes.contains(&h));
        let still = p.drawn.is_some_and(|d| d.act == Act::Swing) || g.goes > 0 && p.drawn.is_none();
        let on = still && self.swing.board.is_some() && !p.sheltering && HOURS.contains(&minute) && g.walked < ASTRAY && (g.goes < enough || minds);
        let had_a_go = g.goes > 0 && std::mem::take(&mut g.pushed) && self.rover.pos.distance(p.pos) < SIGHT;
        let first = g.goes > 0 && self.swing.been.insert(g.who);
        let brought = self.swing.board.is_some_and(|b| self.items[b].brought) && self.rover.pos.distance(p.pos) < SIGHT;
        let p = &mut self.people[g.who];
        if had_a_go || first && brought {
            p.grateful();
        }
        if on {
            // Not back to where they got on: it is somebody else's go.
            if p.drawn.is_none_or(|d| g.leg == Leg::Waiting && d.at != beside(g.stand).at) {
                p.drawn = Some(beside(g.stand));
            }
            return true;
        }
        self.swing.left.insert(g.who, self.clock);
        if self.swing.board.is_none() {
            self.swing.knows.remove(&g.who);
            p.shrug = 1.9;
        }
        if p.doing == Doing::Swinging {
            p.disembark();
        } else if p.drawn.is_some_and(|d| d.act == Act::Swing) {
            p.drawn = None;
        }
        false
    }

    /// Whose go it is, and who pushes.
    fn take_turns(&mut self, hung: &Hung, goers: &mut [Goer]) {
        if self.swing.board.is_none() {
            return;
        }
        let reach = self.swing.reach(hung.long);
        let there = |people: &[Resident], g: &Goer| people[g.who].act() == Some(Act::Swing);
        let taken = goers.iter().any(|g| !matches!(g.leg, Leg::Waiting | Leg::Round | Leg::Pushing(_) | Leg::Flying(..)));
        if !taken && reach < SLOW * 2.0 {
            // Whoever has had the fewest goes, and a friend as small as they are.
            let mut next: Vec<usize> = (0..goers.len()).filter(|&i| goers[i].leg == Leg::Waiting && there(&self.people, &goers[i]) && (goers[i].goes == 0 || self.people[goers[i].who].young)).collect();
            next.sort_by_key(|&i| (goers[i].goes, goers[i].who));
            let small = |i: usize| self.people[goers[i].who].young;
            let pair = next.len() > 2 && small(next[0]) && small(next[1]);
            next.truncate(if pair { 2 } else { 1 });
            for (n, &i) in next.iter().enumerate() {
                goers[i].place = if pair { [-0.25, 0.25][n] } else { 0.0 };
                goers[i].leg = Leg::Up;
                self.people[goers[i].who].drawn = Some(before(goers[i].place));
            }
        }
        // Sat down together, or not at all.
        let up: Vec<usize> = (0..goers.len()).filter(|&i| goers[i].leg == Leg::Up).collect();
        let ready = |i: usize| there(&self.people, &goers[i]) && self.people[goers[i].who].at().distance(before(goers[i].place).at) < 0.3;
        if !up.is_empty() && up.iter().all(|&i| ready(i)) {
            for i in up {
                let p = &mut self.people[goers[i].who];
                let from = p.stands(&self.world);
                p.takes_hold();
                (goers[i].leg, goers[i].pushed) = (Leg::Mounting(0.0, from), false);
            }
        }
        let riding = goers.iter().find_map(|g| if let Leg::Riding(t) = g.leg { Some((g.who, t)) } else { None });
        let wanted = riding.is_some_and(|(who, t)| t < lasts(&self.people[who]) - 6.0 && reach < likes(&self.people[who]));
        // Not with a machine there already.
        let room = self.rover.pos.xz().distance(behind(reach, hung.long)) > 1.6;
        let helped = goers.iter().any(|g| matches!(g.leg, Leg::Round | Leg::Pushing(_)));
        if wanted && room && !helped {
            // Somebody big for choice.
            let big = |i: &usize| self.people[goers[*i].who].build.height;
            let hand = (0..goers.len()).filter(|&i| goers[i].leg == Leg::Waiting && there(&self.people, &goers[i])).max_by(|a, b| big(a).total_cmp(&big(b)));
            if let Some(i) = hand {
                goers[i].leg = Leg::Round;
                self.people[goers[i].who].drawn = Some(Spot { at: UNDER - OUT.xz() * 2.6, face: heading_to(OUT.xz()), act: Act::Swing });
            }
        }
        for g in goers.iter_mut().filter(|g| matches!(g.leg, Leg::Round | Leg::Pushing(_))) {
            let done = !room || riding.is_none_or(|(who, t)| t > lasts(&self.people[who]) - 4.0) || reach > 0.7;
            let p_there = self.people[g.who].act() == Some(Act::Swing) && self.people[g.who].at().distance(UNDER - OUT.xz() * 2.6) < 0.4;
            let p = &mut self.people[g.who];
            if done {
                if p.doing == Doing::Swinging {
                    p.disembark();
                }
                p.drawn = Some(beside(g.stand));
                g.leg = Leg::Waiting;
            } else if g.leg == Leg::Round && p_there {
                p.takes_hold();
                g.leg = Leg::Pushing(0.0);
            }
        }
    }

    fn hear_of_the_swing(&mut self) {
        let s = &mut self.swing;
        let far = if s.ridden() { SEEN_GOING } else { SEEN };
        for (i, p) in self.people.iter().enumerate() {
            let sees = s.board.is_some() && p.at().distance(UNDER) < far;
            let told = !s.been.contains(&i) && p.news.iter().any(|n| n.deed == Deed::Swung);
            if sees || told {
                s.knows.insert(i);
            }
        }
    }

    /// Whoever would most like one.
    fn somebody_wants_a_go(&mut self, minute: f32) {
        let s = &self.swing;
        if s.board.is_none() || !HOURS.contains(&(minute + 45.0)) || s.goers.len() >= PLACES {
            return;
        }
        let keen = |&i: &usize| -> Option<f32> {
            let p = &self.people[i];
            let new = !s.been.contains(&i);
            // A game of football can do without somebody who has never had a go.
            let plays = new && p.young && p.body.is_none() && !p.sheltering && p.drawn.is_some_and(|d| d.act == Act::Football) && p.doing == Doing::At(Act::Football);
            let loose_end = p.doing == Doing::Indoors || p.doing == Doing::Walking && p.bound_for().is_none_or(|b| b.1.is_none());
            if !(plays || loose_end && idle(p)) || p.rain > 0.1 || self.engaged(i) {
                return None;
            }
            let rest = if p.young { AGAIN.0 } else { AGAIN.1 };
            let far = p.at().distance(UNDER);
            if far > AFOOT || s.left.get(&i).is_some_and(|t| self.clock - t < rest) {
                return None;
            }
            let theirs = s.goers.iter().any(|g| self.people[g.who].young && self.people[g.who].house == p.house);
            (new || p.young || theirs).then_some(if p.young { 1.0 } else { 0.0 } + if theirs { 1.2 } else { 0.0 } + if new { 0.5 } else { 0.0 } - far * 0.004)
        };
        let Some((_, who)) = s.knows.iter().filter_map(|i| Some((keen(i)?, *i))).max_by(|a, b| a.0.total_cmp(&b.0)) else { return };
        self.go_swinging(who);
    }

    /// Off to wait beside it.
    pub fn go_swinging(&mut self, who: usize) -> bool {
        let Some(stand) = (0..PLACES).find(|k| self.swing.goers.iter().all(|g| g.stand != *k)) else { return false };
        self.people[who].drawn = Some(beside(stand));
        self.swing.goers.push(Goer { who, leg: Leg::Waiting, stand, place: 0.0, goes: 0, walked: 0.0, pushed: false });
        true
    }

    /// Everybody off it and hanging still: the clock has been put to some other time.
    pub(crate) fn clear_the_swing(&mut self) {
        for g in std::mem::take(&mut self.swing.goers) {
            self.people[g.who].disembark();
        }
        (self.swing.angle, self.swing.rate) = (0.0, 0.0);
    }

    /// A loose board on the ropes (tools and tests, not play).
    pub fn mend_the_swing(&mut self) -> bool {
        let Some((k, _)) = self.swing_work() else { return false };
        let put = self.works[k].places[0];
        if self.works[k].board(0, &self.items).is_none() {
            let Some(i) = self.items.iter().position(|it| it.kind == self.works[k].wants && !it.carried) else { return false };
            self.items[i].stand(put.at, put.lie);
            self.items[i].carried = true;
        }
        true
    }
}

/// Whether they would sooner let go at the top of it than wait for it to stop.
fn leaps(p: &Resident) -> bool {
    p.young && !p.sheltering
}

/// The rover, with Chompy sat up on the nose of it: the seat clears the lid and not him.
fn solids(rover: &Rover) -> [Solid; 8] {
    let s = rover_solids(rover);
    let sits = if rover.spec.bed_front > 0.0 { Vec3::new(0.08, 0.16, 0.12) } else { Vec3::ZERO };
    let chompy = Solid { centre: rover.pos + rover.rot * (crate::arm::foot(&rover.spec) + Vec3::Y * sits.y), rot: rover.rot, half: sits, rail: None };
    [undercarriage(rover), chompy, s[0], s[1], s[2], s[3], s[4], s[5]]
}
