// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Public works: things the island goes without until somebody hauls in what
//! they are made of. So far that means bridges.
//!
//! A site is where there could be a [`Span`](crate::world::spans::Span) and
//! three loads of timber that are lying somewhere else. Any of them that gets
//! to the site is stacked by the end of the road, whoever brought it, and is
//! good for a third of the floor. The road-mender nails that down a board at
//! a time while there is light to see by, and the world's floor grows under
//! them. Once it meets the far bank everybody's way over is the bridge.
//!
//! Nobody has to do any of it. A neighbour brings a load every few days if
//! the rover does not.
//!
//! For another bridge add its ends to `Layout::spans`, a board for it
//! (`Look::Works`) where the island is set out, and a line to [`SITES`].

use crate::board::Trip;
use crate::cargo::ItemKind;
use crate::drift::AWAY;
use crate::game::events::WorksEvent::{Built, Stacked};
use crate::game::{DAY, Event, Game};
use crate::inspect::{Card, cap, item_now, metres, who};
use crate::island;
use crate::people::{Act, Chore, Doing, Put, Spot, heading_to};
use crate::world::World;
use crate::world::spans::{BOARD, HALF};
use glam::{Quat, Vec2, Vec3, Vec3Swizzles};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::OnceLock;

/// Who lays the floors.
pub const MENDER: &str = "Brynja";

pub const LOADS: usize = 3;

/// One load of timber and where it is lying.
pub struct Load {
    /// What saves call it. For good.
    pub tag: &'static str,
    pub at: Vec2,
    pub yaw: f32,
    /// What a job board says of it: from where, to where. One without has
    /// been forgotten about, and is there to be come across.
    pub sign: Option<[&'static str; 2]>,
    /// Where it is, for anybody who asks.
    pub lies: &'static str,
    pub note: &'static str,
}

pub struct Site {
    /// The name of its span.
    pub name: &'static str,
    /// The middle of the stack, and where to stand to put something on it.
    pub pile: Vec2,
    pub stand: Vec2,
    pub loads: [Load; LOADS],
    pub about: &'static str,
}

pub const SITES: [Site; 1] = [Site {
    name: "Kelp Bridge",
    pile: Vec2::new(2091.0, 2553.9),
    stand: Vec2::new(2091.0, 2555.2),
    loads: [
        Load {
            tag: "kelp-baulks-depot",
            at: Vec2::new(2602.4, 2373.4),
            yaw: 0.1,
            sign: Some(["DEPOT", "KELP FORD"]),
            lies: "in the yard at the depot",
            note: "It came over on the ferry for the bridge, and got as far as the depot.",
        },
        Load {
            tag: "kelp-baulks-mill",
            at: Vec2::new(1695.6, 1925.4),
            yaw: 0.29,
            sign: Some(["STAVEWICK", "KELP FORD"]),
            lies: "in the timber yard at Stavewick",
            note: "Heart spruce, sawn for the bridge. The people who sawed it have to come through the water to deliver it.",
        },
        Load {
            tag: "kelp-baulks-wreck",
            at: Vec2::new(2146.0, 2621.0),
            yaw: 0.9,
            sign: None,
            lies: "on the black sand, somewhere below where the burn comes out",
            note: "There are old bolt holes all along it. The last bridge at Kelp Ford went out to sea one night, and this much of it thought better of it.",
        },
    ],
    about: "The burn comes up over the road whenever it rains on the hill. The last bridge went out to sea.",
}];

/// How long it takes to lay one board, island s.
const EACH: f64 = 105.0;
/// How far off the site somebody at it knows that a load has come, m.
const NOTICE: f32 = 36.0;
/// How long a site waits for the rover before a neighbour brings a load.
const EVERY: f64 = 3.0 * DAY;
/// Light enough to hit a nail by, minutes of the day.
const HOURS: std::ops::Range<f32> = 330.0..1275.0;
/// Nothing comes or goes by itself nearer the rover than this, m.
const UNSEEN: f32 = 90.0;
/// Boards laid before whoever is laying them moves up.
const SHUFFLE: u32 = 3;

/// A load that has got to the site.
#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub struct Came {
    pub t: f64,
    /// The rover had it aboard on the way.
    pub by_rover: bool,
}

/// How far along one site is.
#[derive(Clone, Debug)]
pub struct Work {
    /// Its place in `SITES` and in the world's spans.
    pub site: usize,
    pub span: usize,
    /// All the boards it takes.
    boards: u32,
    pub came: [Option<Came>; LOADS],
    rode: [bool; LOADS],
    /// Boards down, and a part of the next one.
    pub laid: f64,
    /// When anything last came.
    since: f64,
    /// When the last board went down.
    pub done: Option<f64>,
    trips: [OnceLock<Trip>; LOADS],
}

#[derive(Clone, Debug, Default)]
pub struct Works {
    pub all: Vec<Work>,
    clock: f64,
}

#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Saved {
    #[serde(default)]
    sites: BTreeMap<String, WorkSave>,
}

#[derive(Clone, Serialize, Deserialize)]
struct WorkSave {
    /// By tag.
    #[serde(default)]
    came: BTreeMap<String, Came>,
    #[serde(default)]
    rode: Vec<String>,
    /// The share of it that is laid, however many boards that comes to.
    laid: f64,
    since: f64,
    #[serde(default)]
    done: Option<f64>,
}

impl Work {
    pub fn site(&self) -> &'static Site {
        &SITES[self.site]
    }
    /// Boards there has been timber for.
    fn covered(&self) -> f64 {
        (self.boards as usize * self.came.iter().flatten().count()) as f64 / LOADS as f64
    }
    /// How much of the timber that has come is still in the stack, in loads.
    pub fn stacked(&self) -> f64 {
        (self.covered() - self.laid).max(0.0) * LOADS as f64 / self.boards as f64
    }
    fn tell(&self, world: &World) {
        world.spans[self.span].set_laid(self.laid as u32);
    }
}

impl Works {
    pub fn new(world: &World, clock: f64) -> Works {
        let find = |(site, s): (usize, &Site)| {
            let span = world.spans.iter().position(|p| p.name == s.name)?;
            Some(Work { site, span, boards: world.spans[span].boards(), came: [None; LOADS], rode: [false; LOADS], laid: 0.0, since: clock, done: None, trips: Default::default() })
        };
        let works = Works { all: SITES.iter().enumerate().filter_map(find).collect(), clock };
        works.all.iter().for_each(|w| w.tell(world));
        works
    }

    pub fn save(&self) -> Saved {
        let one = |w: &Work| {
            let loads = || w.site().loads.iter().enumerate();
            let saved = WorkSave {
                came: loads().filter_map(|(k, l)| Some((l.tag.to_string(), w.came[k]?))).collect(),
                rode: loads().filter(|(k, _)| w.rode[*k]).map(|(_, l)| l.tag.to_string()).collect(),
                laid: w.laid / w.boards as f64,
                since: w.since,
                done: w.done,
            };
            (w.site().name.to_string(), saved)
        };
        Saved { sites: self.all.iter().map(one).collect() }
    }

    pub fn restore(&mut self, world: &World, saved: &Saved) {
        for w in &mut self.all {
            let Some(s) = saved.sites.get(w.site().name) else { continue };
            for (k, l) in w.site().loads.iter().enumerate() {
                w.came[k] = s.came.get(l.tag).copied();
                w.rode[k] = s.rode.iter().any(|t| t == l.tag);
            }
            let share = if s.laid.is_finite() { s.laid.clamp(0.0, 1.0) } else { 0.0 };
            // A whisker over, so that so many boards come back as so many.
            w.laid = (share * w.boards as f64 + 1e-6).min(w.covered());
            (w.since, w.done) = (s.since, s.done);
            if w.done.is_some() {
                (w.came, w.laid) = (w.came.map(|c| c.or(Some(Came { t: s.since, by_rover: false }))), w.boards as f64);
            }
            w.tell(world);
        }
    }

    /// Which load of which work a thing is, if it has not got there yet.
    pub fn wants(&self, tag: &str) -> Option<(usize, usize)> {
        self.all.iter().enumerate().find_map(|(w, work)| {
            let k = work.site().loads.iter().position(|l| l.tag == tag)?;
            work.came[k].is_none().then_some((w, k))
        })
    }

    /// Every load a job board has a card for: which work, and which of its.
    pub fn posted(&self) -> impl Iterator<Item = (usize, usize)> + '_ {
        self.all.iter().enumerate().flat_map(|(w, work)| work.site().loads.iter().enumerate().filter(|(_, l)| l.sign.is_some()).map(move |(k, _)| (w, k)))
    }

    pub fn trip(&self, world: &World, w: usize, k: usize) -> Trip {
        let work = &self.all[w];
        *work.trips[k].get_or_init(|| Trip::between(world, work.site().loads[k].at, work.site().pile))
    }
}

/// Where whoever is laying the floor kneels to put down the next board: on
/// the last of it, first to one side and then to the other.
fn nailing(world: &World, w: &Work) -> Spot {
    let span = &world.spans[w.span];
    let rows = w.laid as u32 / SHUFFLE;
    let side = if rows.is_multiple_of(2) { -0.45 } else { 0.45 };
    Spot { at: span.at(side, (rows * SHUFFLE) as f32 * BOARD - 0.5), face: heading_to(span.way()), act: Act::Mend }
}

/// Where the next load goes: on top of what is there.
fn top(world: &World, w: &Work) -> Vec3 {
    let at = w.site().pile;
    let half = ItemKind::Baulk.build().0;
    Vec3::new(at.x, world.height(at.x, at.y) + BEARERS + half.y * (1.0 + 2.0 * w.stacked().ceil() as f32) + 0.02, at.y)
}

/// How high the stack is kept off the wet ground, m.
pub const BEARERS: f32 = 0.1;

/// The turn of everything in the stack: along the end of the road.
pub fn lie(world: &World, w: &Work) -> f32 {
    let way = world.spans[w.span].way();
    way.x.atan2(way.y)
}

impl Game {
    /// Who lays the floors.
    pub fn road_mender(&self) -> Option<usize> {
        self.people.iter().position(|p| p.name == MENDER).filter(|_| !self.works.all.is_empty())
    }

    /// Who would stack which timber, and whether there is a floor to lay.
    pub(crate) fn plan_works(&mut self) {
        let Some(me) = self.road_mender() else { return };
        let world = self.world.clone();
        let light = HOURS.contains(&self.minute_of_day());
        for w in self.works.all.iter().filter(|w| w.done.is_none()) {
            let site = w.site();
            for (k, load) in site.loads.iter().enumerate() {
                if w.came[k].is_some() {
                    continue;
                }
                let Some(i) = island::tagged(&self.items, load.tag) else { continue };
                let it = &self.items[i];
                let at = it.pos.xz();
                let holding = self.people[me].carrying == Some(i);
                if !holding && (it.carried || at.distance(site.pile) > NOTICE) {
                    continue;
                }
                // One that has just been driven up is worth coming out for.
                if light
                    && !holding
                    && it.vel.length() < 0.35
                    && let Some(task) = self.tasks.get_mut(me).filter(|t| t.is_none())
                {
                    let near = at.distance(site.stand) < 11.0;
                    let from = if near { site.stand } else { at + (site.stand - at).normalize_or_zero() * 1.3 };
                    *task = Some((Spot { at: from, face: heading_to(at - from), act: Act::Stand }, true));
                }
                let to = Put::Shelf { at: top(&world, w), stand: site.stand, lie: Quat::from_rotation_y(lie(&world, w)) };
                self.chores.push(Chore { who: me, item: i, to, shelved: false });
            }
            if light
                && w.covered() > w.laid
                && self.people[me].carrying.is_none()
                && let Some(task) = self.tasks.get_mut(me).filter(|t| t.is_none())
            {
                *task = Some((nailing(&world, w), true));
            }
        }
    }

    /// Once a second: timber arrives, and boards go down.
    pub(crate) fn mind_works(&mut self) {
        let clock = self.clock;
        // A clock that has been put on, rather than run on, lays nothing.
        let gone = Some(clock - self.works.clock).filter(|d| (0.0..1800.0).contains(d)).unwrap_or(0.0);
        self.works.clock = clock;
        let Some(me) = self.road_mender() else { return };
        for w in 0..self.works.all.len() {
            self.receive_timber(w, me);
            if self.works.all[w].done.is_none() {
                self.lay_boards(w, me, gone);
            }
        }
    }

    fn receive_timber(&mut self, w: usize, me: usize) {
        let world = self.world.clone();
        let site = self.works.all[w].site();
        for (k, load) in site.loads.iter().enumerate() {
            let Some(i) = island::tagged(&self.items, load.tag) else { continue };
            if self.works.all[w].came[k].is_some() {
                // It is a stack, or a floor.
                let it = &mut self.items[i];
                (it.pos, it.vel, it.ang, it.carried, it.planted) = (AWAY, Vec3::ZERO, Vec3::ZERO, true, false);
                continue;
            }
            let (held, aboard) = (self.people.iter().any(|p| p.carrying == Some(i)), self.aboard(i));
            let it = &mut self.items[i];
            self.works.all[w].rode[k] |= aboard;
            if held || aboard || !it.carried {
                continue;
            }
            if it.pos.xz().distance(site.pile) > 0.3 || (it.pos.y - top(&world, &self.works.all[w]).y).abs() > 0.4 {
                // Left in mid-air by somebody called away.
                it.carried = false;
                it.wake();
                continue;
            }
            let by_rover = self.works.all[w].rode[k];
            self.stack(w, k, by_rover);
            self.people[me].wave = 1.8;
            if by_rover {
                let trip = self.works.trip(&world, w, k);
                self.put_in_book(me, 2 + (trip.metres / 700.0 + trip.climb / 60.0).round() as u32);
            }
        }
        // Nobody has been near it for days: a neighbour with a barrow has.
        let work = &self.works.all[w];
        let rover = self.rover.pos.xz();
        if work.done.is_none() && self.clock - work.since > EVERY && work.stacked() < 0.05 && site.pile.distance(rover) > UNSEEN {
            let there = |k: &usize| {
                let it = island::tagged(&self.items, site.loads[*k].tag).map(|i| &self.items[i]);
                work.came[*k].is_none() && it.is_some_and(|it| !it.carried && it.pos.xz().distance(rover) > UNSEEN)
            };
            if let Some(k) = (0..LOADS).find(there) {
                self.stack(w, k, false);
            }
        }
    }

    /// A load is on the stack, and is a load no longer.
    fn stack(&mut self, w: usize, k: usize, by_rover: bool) {
        let t = self.clock;
        let work = &mut self.works.all[w];
        (work.came[k], work.since) = (Some(Came { t, by_rover }), t);
        if let Some(i) = island::tagged(&self.items, work.site().loads[k].tag) {
            let it = &mut self.items[i];
            (it.pos, it.vel, it.ang, it.carried, it.planted) = (AWAY, Vec3::ZERO, Vec3::ZERO, true, false);
        }
        if let Some(me) = self.road_mender() {
            self.events.push(Event::Works(Stacked(me, w, by_rover)));
        }
    }

    fn lay_boards(&mut self, w: usize, me: usize, gone: f64) {
        let world = self.world.clone();
        let work = &self.works.all[w];
        let span = &world.spans[work.span];
        let (boards, was) = (work.boards, work.laid);
        let (spot, p) = (nailing(&world, work), &self.people[me]);
        if p.doing != Doing::At(Act::Mend) || p.at().distance(spot.at) > 0.8 || p.talk.is_some_and(|t| !t.passing) {
            return;
        }
        let laid = (was + gone / EACH).min(work.covered());
        // Nobody nails a floor down over the top of a cooler.
        let edge = span.reach();
        let under = |at: Vec3| {
            let q = span.local(at.xz());
            q.x.abs() < HALF + 0.6 && (edge - 0.1..edge + 1.5).contains(&q.y) && at.y < span.level(q.y) + 0.8
        };
        if laid as u32 > was as u32 && (under(self.rover.pos) || self.bot.as_ref().is_some_and(|b| under(b.rover.pos))) {
            return;
        }
        let work = &mut self.works.all[w];
        work.laid = laid;
        work.tell(&world);
        if laid as u32 >= boards {
            (work.done, work.since) = (Some(self.clock), self.clock);
            self.people[me].wave = 2.5;
            self.events.push(Event::Works(Built(me, w)));
        }
    }

    /// Bring one load, or build what there is timber for, there and then
    /// (tools and tests).
    pub fn hurry_works(&mut self, w: usize, loads: usize, share: f64) {
        for k in 0..loads.min(LOADS) {
            if self.works.all[w].came[k].is_none() {
                self.stack(w, k, true);
            }
        }
        let world = self.world.clone();
        let work = &mut self.works.all[w];
        work.laid = (share * work.boards as f64).min(work.covered());
        work.done = (work.laid as u32 >= work.boards).then_some(self.clock);
        work.tell(&world);
    }
}

/// What a site has somebody doing, if that is what they are about.
pub fn line(game: &Game, who: usize) -> Option<String> {
    if game.road_mender() != Some(who) {
        return None;
    }
    let (spot, _) = game.tasks.get(who).copied().flatten()?;
    let p = &game.people[who];
    let there = matches!(p.doing, Doing::At(_)) && p.at().distance(spot.at) < 1.5;
    if spot.act != Act::Mend || !there && p.doing != Doing::Walking {
        return None;
    }
    let w = game.works.all.iter().find(|w| w.done.is_none() && nailing(&game.world, w).at.distance(spot.at) < 1.5)?;
    Some(format!("{} {}", if there { "nailing down" } else { "off to nail down" }, format_args!("the floor of {}", w.site().name)))
}

/// The board beside a bridge.
pub(crate) fn notice(game: &Game, span: usize, card: &mut Card) {
    let Some(w) = game.works.all.iter().find(|w| w.span == span) else { return };
    let (site, me) = (w.site(), game.road_mender());
    let mender = me.map_or("somebody".into(), |k| who(game, k));
    card.title = site.name.into();
    let mine = w.came.iter().flatten().filter(|c| c.by_rover).count();
    if let Some(t) = w.done {
        card.kind = "Three loads of spruce and a great many nails".into();
        card.now.push(format!("Open. The last board went down on day {}.", (t / DAY) as u32 + 1));
        card.about.push(format!("{} laid it.", cap(&mender)));
        card.about.push(match mine {
            0 => "The neighbours brought the timber.".into(),
            LOADS => "Every stick of it came on your rover.".into(),
            1 => "One load of it came on your rover.".into(),
            n => format!("{n} loads of it came on your rover."),
        });
        return;
    }
    let span = &game.world.spans[span];
    card.kind = "A bridge that is not here yet".into();
    card.now.push(match (span.laid(), w.stacked() > 0.02) {
        (0, false) => "It wants three loads of timber.".into(),
        (0, true) => "The first of the timber is here.".into(),
        (_, true) => format!("{} of {} m of floor laid, and timber for more.", span.reach().round(), span.long().round()),
        (_, false) => format!("{} of {} m of floor laid. No timber left.", span.reach().round(), span.long().round()),
    });
    for (k, load) in site.loads.iter().enumerate().filter(|(k, _)| w.came[*k].is_none()) {
        let aboard = island::tagged(&game.items, load.tag).is_some_and(|i| game.aboard(i));
        card.now.push(if aboard { "You have a load of it with you.".into() } else { format!("Still to come: the timber {}, {} by road.", load.lies, metres(game.works.trip(&game.world, w.site, k).metres)) });
    }
    card.about.push(site.about.into());
    card.about.push(format!("Leave timber anywhere near and {mender} stacks it and nails it down."));
    if mine > 0 {
        card.about.push(format!("You have brought {mine} of the three loads."));
    }
}

/// What there is to know about one load.
pub(crate) fn about(game: &Game, item: usize, card: &mut Card) {
    let Some((w, k)) = game.works.wants(game.items[item].tag) else { return };
    let site = game.works.all[w].site();
    card.now.push(format!("Meant for {}, where the Point Road goes through the burn.", site.name));
    card.about.push(site.loads[k].note.into());
}

/// A job card for one load.
pub(crate) fn job_card(game: &Game, w: usize, k: usize, card: &mut Card) {
    let site = game.works.all[w].site();
    card.title = "Bridge timber".into();
    card.kind = format!("For {}, {}", game.road_mender().map_or("the road".into(), |p| game.people[p].name.to_string()), site.name);
    if let Some(i) = island::tagged(&game.items, site.loads[k].tag) {
        card.now.push(if game.items[i].pos.distance(game.items[i].home.0) < 1.5 { format!("It is {}.", site.loads[k].lies) } else { item_now(game, i) });
    }
    card.about.push("One of three loads for a bridge over the burn. Leave it by the end of the road and it gets built in.".into());
}
