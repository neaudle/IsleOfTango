// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Asking the rover. Somebody who lacks a thing they cannot lay hands on, and sees or
//! hears a rover go by, comes out and waves to it. If it stops they show it and tell it what
//! they are after, where that goes and where they last saw one (`people::ask`, `talk.rs`).
//!
//! What anybody lacks is only what the island is short of (`Game::lacks`): a board for a hole in
//! a wall or in a boat, a ball for the green. What happens when the thing turns up is up to
//! whatever wanted it, and is the same whoever brings it.
//!
//! It goes the other way as well: hold something up to somebody, or to their door, and they show
//! what they make of it (`showing.rs`).
//!
//! Nobody knows by magic where things are. They remember where they have seen them
//! (`Sight`), and one that has been moved since is not there any more.

use crate::cargo::ItemKind;
use crate::game::{DUSK, Game};
use crate::hearing;
use crate::island::moor::same_shore;
use crate::people::ask::Plea;
use crate::people::{Act, Doing, Spot, heading_to};
use crate::showing::HeldUp;
use glam::{Vec2, Vec3, Vec3Swizzles};
use std::ops::Range;

/// How far off a rover is worth coming out to, m, and how far off it has gone by.
const PASSING: f32 = 24.0;
const GONE: f32 = 34.0;
/// It has stopped for them this near, m, and going no faster than this, m/s.
const STOPS: f32 = 9.0;
pub(crate) const STANDS: f32 = 0.5;
/// They come this far to one that has, m, and take no longer over it than this, s.
const COMES: f32 = 16.0;
const COMING: f32 = 9.0;
/// A driver nobody has spoken to yet is worth crossing the yard for, from this far off, m, and
/// taking this long over it, s.
const WELCOME: f32 = 48.0;
const CROSSING: f32 = 45.0;
/// Within this much of straight ahead of it, across for every metre along, the driver can see them.
const AHEAD: f32 = 0.55;
/// And no further off than this, or their hands are too small to follow, m.
const CLOSE: f32 = 6.2;
/// Seconds of waving at one that does not stop.
const WAVES: f32 = 26.0;
/// Before they ask for the same thing again, having told it and having missed it, island seconds.
const TOLD: f64 = 6.0 * 3600.0;
const MISSED: f64 = 1200.0;
/// Seconds between looks round.
const LOOK: f32 = 0.4;
const NOTES: f32 = 1.0;
/// Minutes of the day when anybody asks, and the rain they do it in.
pub(crate) const HOURS: Range<f32> = 420.0..1230.0;
const DRY: f32 = 0.1;
/// Children this far from a green are the ones who play there, m.
pub(crate) const LOCAL: f32 = 320.0;
/// How far off somebody out of doors sees what is lying about, m, and how near they have to
/// go to see that it is not there now.
const SEES: f32 = 30.0;
const CHECKS: f32 = 10.0;
/// Room for the broadest of them, m.
const BROAD: f32 = 0.4;
/// They know what lies this near their own door when the island begins, m.
const ROUND_HOME: f32 = 170.0;
/// As many things as anybody bears in mind.
const MINDS: usize = 12;

/// Where somebody last saw a thing.
#[derive(Clone, Copy, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
struct Sight {
    who: usize,
    item: usize,
    at: Vec3,
}

/// Somebody out to stop the rover.
#[derive(Clone, Copy, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Ask {
    pub who: usize,
    goes: Vec3,
    /// The rover had stopped, and they have begun to show it.
    pub telling: bool,
    t: f32,
    /// Seconds since it stopped.
    stood: f32,
    /// They want nothing, and are being shown this.
    #[serde(default)]
    pub(crate) shown: Option<usize>,
}

#[derive(Clone, Copy, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
struct Asked {
    goes: Vec3,
    brought: bool,
    /// It stopped to be shown when it had none, so that one it has since is for them.
    sent: bool,
    until: f64,
}

#[derive(Clone, Debug, Default)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Asking {
    pub now: Option<Ask>,
    asked: Vec<Asked>,
    sights: Vec<Sight>,
    /// What everybody knew to begin with is in there.
    begun: bool,
    look: f32,
    note: f32,
    #[serde(default)]
    pub(crate) up: HeldUp,
}

/// Read memories independently of the gesture or cargo being shown in an old save.
/// Requests belong to the repair site. Sightings belong to an observer and a
/// particular object, and can be out of date even when both still exist.
#[derive(serde::Deserialize)]
pub(crate) struct Memories {
    #[serde(default, deserialize_with = "crate::game::save::since::legible")]
    asked: Vec<Asked>,
    #[serde(default, deserialize_with = "crate::game::save::since::legible")]
    sights: Vec<Sight>,
    #[serde(default)]
    begun: bool,
}

impl Asking {
    pub(crate) fn follow(&mut self, was: Memories, moves: &crate::game::save::since::Moves, clock: f64) {
        self.asked = was.asked.into_iter()
            .filter(|a| a.goes.is_finite() && a.until.is_finite() && a.until > clock)
            .collect();
        self.sights = was.sights.into_iter().filter_map(|s| {
            let who = moves.person(s.who)?;
            let item = moves.item(s.item)?;
            s.at.is_finite().then_some(Sight { who, item, at: s.at })
        }).collect();
        // Repeating the initial survey would reveal things moved while nobody watched.
        self.begun = was.begun;
    }

    /// Whether the driver was shown what is wanted here before having one. What was on the rack
    /// already is only the driver's to give.
    pub(crate) fn sent_for(&self, goes: Vec3) -> bool {
        self.asked.iter().any(|a| a.sent && a.goes.distance(goes) < 0.1)
    }

    pub fn busy(&self, who: usize) -> bool {
        self.now.is_some_and(|a| a.who == who)
    }
}

/// Who a lack is felt by.
#[derive(Clone, Copy, PartialEq, Debug)]
enum By {
    House(usize),
    /// Whoever plays there.
    Children(Vec2),
}

/// Something wanted somewhere that nobody can lay hands on.
#[derive(Clone, Copy, Debug)]
struct Lack {
    what: ItemKind,
    /// If only the one will do.
    item: Option<usize>,
    goes: Vec3,
    by: By,
}

impl Game {
    /// Everything anybody is short of just now.
    fn lacks(&self) -> Vec<Lack> {
        if !HOURS.contains(&self.minute_of_day()) {
            return Vec::new();
        }
        let boards = self.wants_boards().into_iter().chain(self.boats_want_boards());
        let dry = boards.filter(|(_, at)| self.sky_at(at.xz()).rain <= DRY);
        let mut all: Vec<Lack> = dry.map(|(house, goes)| Lack { what: ItemKind::Plank, item: None, goes, by: By::House(house) }).collect();
        all.extend(self.boats_want_engines().into_iter().map(|(house, goes)| Lack { what: ItemKind::Engine, item: None, goes, by: By::House(house) }));
        let made = self.makings_want().into_iter().filter(|(_, _, at)| self.sky_at(at.xz()).rain <= DRY);
        all.extend(made.map(|(house, what, goes)| Lack { what, item: None, goes, by: By::House(house) }));
        if let Some((house, lamb, goes)) = self.lamb_missed() {
            all.push(Lack { what: ItemKind::Lamb, item: Some(lamb), goes, by: By::House(house) });
        }
        if self.light() > DUSK {
            all.extend(self.balls_missed().into_iter().map(|(ball, at)| {
                let goes = Vec3::new(at.x, self.world.height(at.x, at.y), at.y);
                Lack { what: ItemKind::Ball, item: Some(ball), goes, by: By::Children(at) }
            }));
        }
        all
    }

    /// The rover has what is wanted.
    fn has_one(&self, l: &Lack) -> bool {
        (0..self.items.len()).any(|i| self.items[i].kind == l.what && l.item.is_none_or(|it| it == i) && self.aboard(i))
    }

    /// Ten times a second, with the rest of what there is to do (`works.rs`).
    pub(crate) fn step_asking(&mut self, dt: f32) {
        if self.people.is_empty() {
            return;
        }
        self.asking.note -= dt;
        if self.asking.note <= 0.0 {
            self.asking.note = NOTES;
            self.see_what_lies_about();
        }
        self.mind_what_is_held(dt);
        if let Some(mut ask) = self.asking.now {
            let comes = if self.talk.stranger() { WELCOME } else { COMES };
            let stopped = self.rover.vel.length() < STANDS && self.people[ask.who].pos.distance(self.rover.pos) < comes;
            (ask.t, ask.stood) = if stopped { (ask.t, ask.stood + dt) } else { (ask.t + dt, 0.0) };
            self.asking.now = self.carry_on_asking(&mut ask).then_some(ask);
            if self.asking.now.is_none() {
                let p = &mut self.people[ask.who];
                p.drawn = p.drawn.filter(|s| s.act != Act::Ask);
                p.plea = None;
                self.asking.look = LOOK;
            }
            return;
        }
        // A deliberate question from the driver gets first refusal, even after a conversation.
        self.somebody_is_shown();
        self.asking.look -= dt;
        if self.asking.look <= 0.0 {
            self.asking.look = LOOK;
            if self.open_to_invitation() {
                self.somebody_asks();
            }
        }
    }

    /// How it is going. False when it is over.
    fn carry_on_asking(&mut self, ask: &mut Ask) -> bool {
        if let Some(item) = ask.shown
            && let Some(shown) = self.people[ask.who].plea.as_mut().and_then(|plea| plea.shown.as_mut())
        {
            shown.thing = self.items[item].pos;
        }
        let p = &self.people[ask.who];
        // Not of one that has done them harm since.
        if p.news.rover() == Some(false) {
            return false;
        }
        if ask.telling {
            return matches!(p.doing, Doing::Asking(_));
        }
        let lack = match ask.shown {
            // Put away again, or off with it, before anybody got there.
            Some(item) if ask.stood == 0.0 || self.arm.held.is_none_or(|h| h.item != item) => return false,
            Some(_) => None,
            None => {
                let Some(lack) = self.lacks().into_iter().find(|l| l.goes.distance(ask.goes) < 0.1) else { return false };
                Some(lack)
            }
        };
        // On the way out of the door there is nothing to be asked yet.
        if p.outdoors() && !p.could_ask() {
            return false;
        }
        let near = p.pos.distance(self.rover.pos);
        let brought = lack.is_some_and(|l| self.has_one(&l));
        let (gone, coming) = if self.talk.stranger() { (WELCOME + 10.0, CROSSING) } else { (GONE, COMING) };
        if near > gone || ask.t > WAVES || ask.stood > coming + COMING {
            self.people[ask.who].shrug = 1.9;
            if lack.is_some() {
                self.has_asked(ask.goes, brought, MISSED);
            }
            return false;
        }
        // Round to where whoever is driving can see their hands.
        let come = if ask.stood > 0.0 && p.outdoors() && !self.in_view(p.at()) { self.out_in_front(ask.who) } else { None };
        if let Some(at) = come.filter(|_| ask.stood < coming) {
            let p = &mut self.people[ask.who];
            // One place, however the rover rocks on its springs.
            if p.drawn.is_none_or(|s| s.act != Act::Ask || s.at.distance(at) > 0.8) {
                p.drawn = Some(Spot { at, face: heading_to(self.rover.pos.xz() - at), act: Act::Ask });
            }
            return true;
        }
        if p.outdoors() && near < STOPS && ask.stood > 0.0 && p.noticed() {
            let plea = lack.map(|l| Plea { what: l.what, goes: l.goes, seen: self.recalls(ask.who, l.what, l.item, l.goes), brought, shown: None });
            let p = &mut self.people[ask.who];
            p.drawn = p.drawn.filter(|s| s.act != Act::Ask);
            p.plea = plea.or(p.plea);
            p.plead();
            ask.telling = true;
            if lack.is_some() {
                self.has_asked(ask.goes, brought, TOLD);
            }
            return true;
        }
        let rover = self.rover.pos.xz();
        let p = &mut self.people[ask.who];
        let at = p.at();
        if let Some(s) = p.drawn.as_mut().filter(|s| s.act == Act::Ask) {
            s.face = heading_to(rover - at);
        }
        true
    }

    /// Whether somebody there is in front of the driver.
    fn in_view(&self, at: Vec2) -> bool {
        let (off, way) = (at - self.rover.pos.xz(), self.rover.forward().xz().normalize_or_zero());
        let along = off.dot(way);
        (2.5..CLOSE).contains(&along) && off.dot(way.perp()).abs() < along * AHEAD
    }

    /// Where they would stand for that, on the side they are already. Nobody leaves a boat they are painting for it.
    fn out_in_front(&self, who: usize) -> Option<Vec2> {
        let p = &self.people[who];
        if p.doing == Doing::At(Act::Paint) {
            return None;
        }
        let (from, way) = (self.rover.pos.xz(), self.rover.forward().xz().normalize_or_zero());
        let side = if (p.at() - from).dot(way.perp()) < 0.0 { -1.0 } else { 1.0 };
        let spots = [(4.6, 1.7), (4.6, 0.9), (5.6, 2.2), (3.8, 1.5), (4.6, -1.0)].map(|(on, out)| from + way * on + way.perp() * out * side);
        spots.into_iter().find(|&s| {
            let y = self.world.height(s.x, s.y);
            p.can_stand(&self.world, s) && !hearing::hidden(&self.world, Vec3::new(s.x, y + 1.0, s.y), self.rover.pos + Vec3::Y * 0.4)
        })
    }

    fn has_asked(&mut self, goes: Vec3, brought: bool, rest: f64) {
        let sent = self.asking.sent_for(goes) || rest == TOLD && !brought;
        self.asking.asked.retain(|a| a.goes.distance(goes) > 0.1);
        self.asking.asked.push(Asked { goes, brought, sent, until: self.clock + rest });
    }

    /// Whoever has noticed the rover go by, and could do with it.
    fn somebody_asks(&mut self) {
        let clock = self.clock;
        self.asking.asked.retain(|a| a.until > clock);
        if self.rover.tipped() || self.rover.swimming() {
            return;
        }
        let passing = if self.talk.stranger() { WELCOME } else { PASSING };
        // If a neighbour already asked for siding, let that delivery play out.
        // A board on the returning rover is no reason to call it over again.
        let wall = |at: Vec3| self.siding.open().any(|g| self.siding.bays[g.bay].put.at.distance(at) < 0.1);
        let waiting = |at: Vec3| self.asking.asked.iter().any(|a| a.goes.distance(at) < 2.0 * PASSING && wall(a.goes));
        let mut best: Option<(f32, usize, Lack, bool)> = None;
        for lack in self.lacks() {
            if lack.what == ItemKind::Plank && wall(lack.goes) && waiting(lack.goes) {
                continue;
            }
            let brought = self.has_one(&lack);
            // Turning up with one is worth a word whatever has been said.
            if self.asking.asked.iter().any(|a| a.goes.distance(lack.goes) < 0.1 && (a.brought || !brought)) {
                continue;
            }
            for (who, p) in self.people.iter().enumerate() {
                let theirs = match lack.by {
                    By::House(house) => !p.young && p.house == Some(house),
                    By::Children(green) => p.young && p.door.distance(green) < LOCAL && same_shore(p.door, green),
                };
                let far = p.pos.distance(self.rover.pos);
                // A long way from home they have other things on their mind.
                let theirs = theirs && p.at().distance(lack.goes.xz()) < LOCAL;
                if theirs && far < passing && best.is_none_or(|b| far < b.0) && self.minds_the_rover(who, far) {
                    best = Some((far, who, lack, brought));
                }
            }
        }
        let Some((_, who, lack, brought)) = best else { return };
        let seen = self.recalls(who, lack.what, lack.item, lack.goes);
        self.goes_over(who, Plea { what: lack.what, goes: lack.goes, seen, brought, shown: None }, None);
    }

    /// Down on the steps of this house or the path at the foot of them, where there is room to stand.
    pub fn waits_at(&self, house: usize) -> Vec2 {
        let ob = &self.world.obstacles[house];
        let step = crate::homes::doorstep(ob);
        let out = ob.dir_to_world(Vec3::Z).xz();
        let gate = self.world.plot_of(ob).map_or(1.7, |p| p.gate().distance(step));
        let side = Vec2::new(-out.y, out.x);
        let back = gate.clamp(1.6, 1.95);
        // Something may be standing just there.
        let spots = [(back, 0.0), (1.5, 0.0), (1.5, 0.5), (1.5, -0.5), (back, 0.8), (back, -0.8), (1.25, 0.0)].map(|(far, aside)| step + out * far + side * aside);
        spots.into_iter().find(|&p| crate::people::has_room(&self.world, p, BROAD)).unwrap_or(spots[0])
    }

    /// Out to the rover, or stopped on their way, to tell it that with their hands.
    pub(crate) fn goes_over(&mut self, who: usize, plea: Plea, shown: Option<usize>) {
        let p = &self.people[who];
        let at = match p.house.filter(|_| !p.outdoors()) {
            Some(house) => Some(self.waits_at(house)),
            None => (p.doing == Doing::Walking).then(|| p.at()),
        };
        let rover = self.rover.pos.xz();
        let spot = at.map(|at| Spot { at, face: heading_to(rover - at), act: Act::Ask });
        let p = &mut self.people[who];
        p.drawn = spot.or(p.drawn);
        p.plea = Some(plea);
        self.asking.now = Some(Ask { who, goes: plea.goes, telling: false, t: 0.0, stood: 0.0, shown });
    }

    /// They know it is there, think no ill of it and have nothing better to do.
    pub(crate) fn minds_the_rover(&self, who: usize, far: f32) -> bool {
        let p = &self.people[who];
        if p.news.rover() == Some(false) || p.sheltering {
            return false;
        }
        if p.outdoors() {
            let at_it = matches!(p.doing, Doing::At(Act::Football | Act::Paint));
            return p.noticed() && p.could_ask() && (at_it || p.doing == Doing::Walking && p.drawn.is_none() && !self.engaged(who));
        }
        // Through the window, or the wall.
        let eye = Vec3::new(p.door.x, self.world.height(p.door.x, p.door.y) + p.build.height * 0.9, p.door.y);
        let rover = self.rover.pos + Vec3::Y * 0.3;
        crate::errand::idle(p) && !self.engaged(who) && (eye.y - rover.y).abs() < 5.0 && (far < hearing::rolls(&self.rover) || !hearing::hidden(&self.world, eye, rover))
    }

    /// Where they last saw one of these: they, or anybody they live with.
    pub(crate) fn recalls(&self, who: usize, what: ItemKind, item: Option<usize>, goes: Vec3) -> Option<Vec3> {
        // Somebody has always seen a lamb go by.
        if what == ItemKind::Lamb {
            return item.map(|i| self.items[i].pos);
        }
        let home = self.people[who].house;
        let ours = |s: &&Sight| s.who == who || home.is_some() && self.people[s.who].house == home;
        let such = |s: &&Sight| self.items[s.item].kind == what && item.is_none_or(|it| it == s.item);
        // What they have nailed on to something themselves is not lying about where it was.
        let told = self.asking.sights.iter().filter(ours).filter(such).filter(|s| !self.makings.has(s.item));
        if item.is_some() {
            return told.last().map(|s| s.at);
        }
        // Not what is lying there for somebody else's wall or boat.
        let spare = told.filter(|s| what != ItemKind::Plank || (
            !self.bespoke(s.at, goes) && !self.siding.errands.spoken(s.item)
                && !self.siding.has(s.item) && !self.boats.has(s.item) && !self.in_a_work(s.item)
        ));
        spare.min_by(|a, b| a.at.distance(goes).total_cmp(&b.at.distance(goes))).map(|s| s.at)
    }

    /// Everybody out of doors takes in what there is lying about, and what is not where it was.
    fn see_what_lies_about(&mut self) {
        let mut sights = std::mem::take(&mut self.asking.sights);
        let sort = |i: &usize| matches!(self.items[*i].kind, ItemKind::Plank | ItemKind::Ball | ItemKind::Timber | ItemKind::Engine);
        let lies: Vec<usize> = (0..self.items.len()).filter(sort).filter(|&i| !self.items[i].carried && !self.aboard(i)).collect();
        let first = !std::mem::replace(&mut self.asking.begun, true);
        for (who, p) in self.people.iter().enumerate() {
            if !first && !p.outdoors() {
                continue;
            }
            let (from, far) = if first { (p.door, ROUND_HOME) } else { (p.at(), SEES) };
            // It has gone, whoever took it.
            sights.retain(|s| s.who != who || s.at.xz().distance(from) > CHECKS || lies.contains(&s.item) && self.items[s.item].pos.distance(s.at) < 1.0);
            for &item in &lies {
                let at = self.items[item].pos;
                // Whoever has something on the go knows where there is more of what it wants.
                let kind = self.items[item].kind;
                let theirs = first && same_shore(at.xz(), from) && (self.makes_of(who, kind)
                    || kind == ItemKind::Engine && self.boats.all.iter().any(|b| b.house.is_some() && b.house == p.lives_at()));
                if !theirs && at.xz().distance_squared(from) > far * far || sights.iter().any(|s| s.who == who && s.item == item && s.at.distance(at) < 1.0) {
                    continue;
                }
                if !first && hearing::hidden(&self.world, p.face_at(), at + Vec3::Y * 0.3) {
                    continue;
                }
                sights.retain(|s| s.who != who || s.item != item);
                sights.push(Sight { who, item, at });
                if sights.iter().filter(|s| s.who == who).count() > MINDS
                    && let Some(oldest) = sights.iter().position(|s| s.who == who && self.items[s.item].kind != ItemKind::Engine)
                {
                    sights.remove(oldest);
                }
            }
        }
        self.asking.sights = sights;
    }
}
