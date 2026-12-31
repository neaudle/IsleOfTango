// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Going round to see somebody. Whoever is at home and knows something that a
//! friend may not have heard walks over to tell them, and whoever hears that a
//! friend has been hurt, or has had their house knocked about, goes to see how they are.
//! They knock, step back and wait. If anybody is in, they come out on the step, and
//! the two of them talk until neither has anything new to say (`people::company`).
//! If nobody is, it was a walk for nothing.
//!
//! Nobody goes because of the hour. Without news nobody calls on anybody, so what
//! happens on the island, and what the rover does to it, is what sends people about.
//!
//! The caller cannot know what a friend has heard, or whether they are in. All they go by
//! is when they last had a word: whatever has happened since is worth telling. Who is a
//! friend comes of that as well (`Known::words`), and of living near by.

use crate::errand::idle;
use crate::game::Game;
use crate::homes;
use crate::island::moor::same_shore;
use crate::pasts::{Event, Hand};
use crate::people::company;
use crate::people::news::{Deed, News};
use crate::people::{Act, Doing, Resident, Spot, heading_to};
use glam::{Vec2, Vec3, Vec3Swizzles};

/// Minutes of the day between which anybody would knock at a door.
const HOURS: std::ops::Range<f32> = 480.0..1290.0;
/// Something that happened longer ago than this is not worth the walk, island seconds.
const FRESH: f64 = 10.0 * 3600.0;
/// Having been round to one house, they stay at home for this long, island seconds.
const AGAIN: f64 = 5.0 * 3600.0;
/// How far anybody goes with a story, and to see how somebody is, m as the gull flies.
const AFIELD: f32 = 200.0;
const WORRIED: f32 = 320.0;
/// After this many proper words somebody is worth going to see over a tumble.
const FRIENDS: u32 = 2;
/// How many are out at it at once, and seconds between one of them thinking of it and the next.
const OUT: usize = 6;
const ASK: f32 = 4.0;
/// Seconds before anybody who cannot get there gives up.
const ASTRAY: f32 = 420.0;
/// How far off the wall somebody stands to knock at the door, m.
const KNOCKS: f32 = 0.66;
/// Room for the broadest of them, m.
const BROAD: f32 = 0.4;
/// Seconds of knocking, and of waiting for somebody to come.
pub const RAPS: f32 = 1.7;
const WAITS: f32 = 8.0;
/// The caller is this far back from the step before the door is opened, m.
const ROOM: f32 = 1.05;
/// Neither has said anything for this long, s: that was everything. Between one story and
/// the next there is a breath of eight.
const SILENCE: f32 = 1.4;
const BREATH: f32 = 11.0;
/// After so long at it they let one another go, s.
const LONG: f32 = 110.0;
/// Seconds the one whose house it is stays out to see them off.
const FAREWELL: f32 = 2.2;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub enum Stage {
    Going,
    Knocking,
    /// Back a pace or two, with an eye on the door.
    Waiting,
    Talking,
    Parting,
}

/// Somebody on their way to a neighbour's, or there.
#[derive(Clone, Copy, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Call {
    pub who: usize,
    /// Who they hope to find in, and where.
    pub on: usize,
    pub house: usize,
    /// What it is about. If it happened to the one they are calling on, that is who tells it.
    pub tale: News,
    pub stage: Stage,
    /// Whoever came to the door.
    pub host: Option<usize>,
    /// Seconds in this stage, and seconds since either of them said anything.
    t: f32,
    quiet: f32,
}

impl Call {
    /// They want to know how somebody is, rather than having something to tell.
    pub fn worried(&self) -> bool {
        self.tale.who == self.on
    }

    fn to(&mut self, stage: Stage) {
        (self.stage, self.t, self.quiet) = (stage, 0.0, 0.0);
    }
}

#[derive(Clone, Debug, Default)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Calls {
    pub all: Vec<Call>,
    /// Who has been round to somebody's, and when.
    went: Vec<(usize, f64)>,
    ask: f32,
}

impl Calls {
    pub fn busy(&self, who: usize) -> bool {
        self.all.iter().any(|c| c.who == who || c.host == Some(who))
    }

    /// The call somebody is paying.
    pub fn by(&self, who: usize) -> Option<&Call> {
        self.all.iter().find(|c| c.who == who)
    }
}

/// At a neighbour's: where to knock, where to wait, and where the door is answered.
struct Doorway {
    knock: Vec2,
    wait: Vec2,
    step: Vec2,
}

impl Game {
    fn doorway(&self, house: usize) -> Doorway {
        let ob = &self.world.obstacles[house];
        let step = homes::doorstep(ob);
        let out = ob.dir_to_world(Vec3::Z).xz();
        // Down on the steps, or on the path at the foot of them.
        let gate = self.world.plot_of(ob).map_or(1.7, |p| p.gate().distance(step));
        let side = Vec2::new(-out.y, out.x);
        let back = gate.clamp(1.6, 1.95);
        // Something may be standing just there.
        let spots = [(back, 0.0), (1.5, 0.0), (1.5, 0.5), (1.5, -0.5), (back, 0.8), (back, -0.8), (1.25, 0.0)].map(|(far, aside)| step + out * far + side * aside);
        let wait = spots.into_iter().find(|&p| crate::people::has_room(&self.world, p, BROAD)).unwrap_or(spots[0]);
        Doorway { knock: step + out * (KNOCKS - 0.9), wait, step }
    }

    /// Where a caller waits for this door to open.
    pub fn waits_at(&self, house: usize) -> Vec2 {
        self.doorway(house).wait
    }

    /// Ten times a second, with the rest of what there is to do (`works.rs`).
    pub(crate) fn step_calls(&mut self, minute: f32, dt: f32) {
        let mut all = std::mem::take(&mut self.calls.all);
        all.retain_mut(|c| {
            let on = self.pay(c, dt);
            if !on {
                for who in [Some(c.who), c.host].into_iter().flatten() {
                    let p = &mut self.people[who];
                    p.drawn = p.drawn.filter(|d| !matches!(d.act, Act::Knock | Act::Call));
                }
            }
            on
        });
        self.calls.all = all;
        self.calls.ask -= dt;
        if self.calls.ask <= 0.0 {
            self.calls.ask = ASK;
            self.send_calling(minute);
        }
    }

    /// How one of them is getting on. False when it is over.
    fn pay(&mut self, c: &mut Call, dt: f32) -> bool {
        let p = &self.people[c.who];
        if p.body.is_some() {
            // First things first.
            return true;
        }
        let ours = |p: &Resident| p.drawn.is_some_and(|d| matches!(d.act, Act::Knock | Act::Call));
        if c.stage != Stage::Parting && (p.sheltering || !ours(p)) {
            return false;
        }
        let door = self.doorway(c.house);
        let there = p.act();
        let stood = matches!(p.doing, Doing::Walking | Doing::At(_));
        if stood && p.talk.is_none_or(|t| t.passing()) || c.stage != Stage::Going {
            c.t += dt;
        }
        match c.stage {
            Stage::Going => {
                if there == Some(Act::Knock) {
                    c.to(Stage::Knocking);
                } else if self.met(c) {
                    // They ran into one another on the way, and that was that.
                    return false;
                }
                c.t < ASTRAY
            }
            Stage::Knocking => {
                if c.t > RAPS {
                    c.to(Stage::Waiting);
                    self.people[c.who].drawn = Some(Spot { at: door.wait, face: heading_to(door.step - door.wait), act: Act::Call });
                }
                true
            }
            Stage::Waiting => {
                let back = p.at().distance(door.step) > ROOM;
                if c.host.is_none() && back && c.t > 0.8 {
                    c.host = self.answers(c);
                    if let Some(host) = c.host {
                        self.people[host].drawn = Some(Spot { at: door.step, face: heading_to(door.wait - door.step), act: Act::Call });
                    }
                }
                if let Some(host) = c.host {
                    let q = &self.people[host];
                    if there == Some(Act::Call) && q.act() == Some(Act::Call) {
                        let teller = if c.tale.who == host { host } else { c.who };
                        let other = if teller == host { c.who } else { host };
                        company::begin(&mut self.people, teller, other, c.tale, self.clock);
                        self.at_house(c.house, Hand::Person(c.who), Event::Called);
                        c.to(Stage::Talking);
                    }
                } else if c.t > WAITS {
                    // Nobody in.
                    self.people[c.who].shrug = 1.9;
                    return false;
                }
                c.t < WAITS * 3.0
            }
            Stage::Talking => {
                let Some(host) = c.host else { return false };
                let q = &self.people[host];
                if q.body.is_some() {
                    return true;
                }
                if q.sheltering || !ours(q) {
                    return false;
                }
                c.quiet = if p.talk.is_some() { 0.0 } else { c.quiet + dt };
                let more = company::more(&self.people, c.who, host, self.clock);
                if c.quiet > if more && c.t < LONG { BREATH } else { SILENCE } {
                    c.to(Stage::Parting);
                    self.people[c.who].drawn = None;
                    for who in [c.who, host] {
                        self.people[who].wave = 1.6;
                    }
                }
                true
            }
            Stage::Parting => c.t < FAREWELL,
        }
    }

    /// They have had a word since setting out.
    fn met(&self, c: &Call) -> bool {
        self.people[c.who].news.last_word(c.on).is_some_and(|t| t > c.tale.when)
    }

    /// Who comes to the door: the one they are after, or whoever else is grown up and in.
    fn answers(&self, c: &Call) -> Option<usize> {
        let can = |&i: &usize| {
            let p = &self.people[i];
            p.house == Some(c.house) && !p.outdoors() && idle(p) && !self.engaged(i) && !self.calls.busy(i)
        };
        Some(c.on).filter(can).or_else(|| (0..self.people.len()).filter(can).find(|&i| !self.people[i].young))
    }

    /// Whoever has the best reason to go, and nothing else on.
    fn send_calling(&mut self, minute: f32) {
        let now = self.clock;
        self.calls.went.retain(|w| now - w.1 < AGAIN);
        if !HOURS.contains(&minute) || self.calls.all.len() >= OUT {
            return;
        }
        let free = |&i: &usize| {
            let p = &self.people[i];
            !p.young && p.house.is_some() && !p.outdoors() && idle(p) && p.rain <= 0.1 && !self.engaged(i) && !self.calls.went.iter().any(|w| w.0 == i)
        };
        let best = (0..self.people.len()).filter(free).filter_map(|i| self.reason(i, minute)).max_by(|a, b| a.0.total_cmp(&b.0));
        if let Some((_, who, on, tale)) = best {
            self.go_calling(who, on, tale);
        }
    }

    /// Who this one would most like to go and see, what about, and how much.
    fn reason(&self, i: usize, minute: f32) -> Option<(f32, usize, usize, News)> {
        let p = &self.people[i];
        let mut best: Option<(f32, usize, usize, News)> = None;
        for (k, q) in self.people.iter().enumerate() {
            let Some(house) = q.house.filter(|&h| Some(h) != p.house) else { continue };
            let far = p.door.distance(q.door);
            if far > WORRIED || !same_shore(p.door, q.door) || self.calls.all.iter().any(|c| c.house == house) {
                continue;
            }
            let last = p.news.last_word(k).unwrap_or(f64::MIN);
            let fond = 0.2 * p.news.words(k).min(8) as f32 + 0.5 * self.world.scatter(i as i32, k as i32, 1701 + self.day());
            for n in p.news.iter().filter(|n| self.clock - n.when < FRESH && n.when > last) {
                // Children go over ten times a day. A grown-up who does has their friends to think of.
                let friend = !q.young && p.news.words(k) >= FRIENDS;
                let worried = n.who == k && (n.deed.hurts() || n.deed == Deed::Fell && friend);
                // At home they know what happens to one another.
                let theirs = self.people.get(n.who).is_some_and(|w| w.house == Some(house));
                // Somebody else's small mishaps will keep until they meet.
                let tells = !worried && !theirs && !q.young && if n.who == i { !n.deed.small() } else { n.deed.big() };
                let reach = if worried { WORRIED } else { AFIELD };
                // There and back before it is late.
                let time = minute + 0.84 * far < HOURS.end + 60.0;
                if !(worried || tells) || far > reach || !time {
                    continue;
                }
                let much = fond + 1.0 - far / reach + if worried { 1.5 } else { 0.0 } + if n.who == i { 0.4 } else { 0.0 };
                if best.is_none_or(|b| much > b.0) {
                    best = Some((much, i, k, *n));
                }
            }
        }
        best
    }

    /// Off they go to knock at somebody's door.
    pub fn go_calling(&mut self, who: usize, on: usize, tale: News) -> bool {
        let Some(house) = self.people[on].house else { return false };
        let door = self.doorway(house);
        self.people[who].drawn = Some(Spot { at: door.knock, face: heading_to(door.knock - door.step), act: Act::Knock });
        self.calls.went.push((who, self.clock));
        self.calls.all.push(Call { who, on, house, tale, stage: Stage::Going, host: None, t: 0.0, quiet: 0.0 });
        true
    }
}
