// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Cabbages, and getting them home. They come up in the patch by the road above the
//! steep end of the village (`garden.rs`). Every household wants one, and somebody from whichever
//! has gone longest without goes up for it (`Act::Shop`), pulls a ripe one, carries it home in both
//! arms and puts it on the kitchen table. With nothing ripe nobody comes out.
//!
//! A cabbage is round (`cargo/round.rs`). A knock shakes it out of somebody's
//! arms. Where it goes then is up to the hill. Its owner runs after it.
//! A rover in the way stops it as well as a wall does, and one that turns up
//! at the door with it later is as welcome. So is one at any other door.
//!
//! [`Shopping::step`] keeps track of every household's and says when there is
//! something to be done about it. [`step`] is somebody doing it.

use super::*;
use crate::cargo::ItemKind;
use crate::garden::{RIPE, Site};

/// How far anybody walks for one, m from their door as the gull flies.
const WALK: f32 = 180.0;
/// Yesterday's has been eaten by this hour, seconds into the day.
const EATEN: f64 = 5.0 * 3600.0;
/// With this many to choose from there are two of them out for one at once.
const PLENTY: usize = 3;
/// Hours of the day that anybody goes for one.
const OPEN: std::ops::Range<f64> = 9.0..18.0;
/// Seconds of looking them over before taking one.
const CHOOSING: f32 = 2.2;
/// Seconds of clutching at the air.
const FUMBLE: f32 = 0.5;
/// Seconds bent double afterwards, and how far they have to have run for it, m.
const PUFF: f32 = 2.4;
const FAR: f32 = 9.0;
/// Nobody runs after a cabbage for longer than this, s, or further, m.
const ENOUGH: f32 = 70.0;
const GONE: f32 = 70.0;
/// How near one has to turn up for its owner to come and get it, out of
/// doors and from inside, m.
const SPOTTED: f32 = 14.0;
const DOORSTEP: f32 = 7.0;
/// When anybody comes to the door for one, seconds into the day.
const AWAKE: std::ops::Range<f64> = 6.0 * 3600.0..22.0 * 3600.0;

/// Where somebody has got to with theirs.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
#[derive(serde::Serialize, serde::Deserialize)]
pub enum Whereabouts {
    /// They have none in.
    #[default]
    Wanted,
    /// In its owner's arms.
    Arms,
    /// Out in the world by itself.
    Loose,
    /// On the kitchen table.
    Home,
}

/// One household's cabbage, or the want of one.
#[derive(Clone, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Larder {
    pub house: usize,
    /// Whoever of them is seeing to it.
    pub who: Option<usize>,
    /// Whichever it is, from when they reach for it until it is eaten.
    pub item: Option<usize>,
    pub at: Whereabouts,
    /// The day they last got hold of one.
    pub day: u32,
}

#[derive(Clone, Debug, Default)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Shopping {
    /// Every house with somebody in it, the nearest to the patch first.
    pub all: Vec<Larder>,
    /// Eaten, and nothing left but the seed: for the garden to put in.
    pub eaten: Vec<usize>,
    /// Where each one comes up, and where to stand to pull it.
    #[serde(skip)]
    patch: Vec<(Vec3, Spot)>,
}

/// What somebody has on their mind while one is theirs to get home.
#[derive(Clone, Copy, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Basket {
    pub item: usize,
    /// Seconds they have been after it, and how far they have come with it,
    /// or without.
    after: f32,
    ran: f32,
}

impl Basket {
    pub(super) fn of(item: usize) -> Basket {
        Basket { item, after: 0.0, ran: 0.0 }
    }
}

impl Shopping {
    pub fn new(world: &World, people: &[Resident]) -> Shopping {
        let site = Site::of(world);
        let homes: std::collections::BTreeSet<usize> = people.iter().filter_map(|p| p.house).collect();
        let fresh = |house| Larder { house, who: None, item: None, at: Whereabouts::Wanted, day: 0 };
        let mut all: Vec<Larder> = homes.into_iter().map(fresh).collect();
        if let Some(site) = &site {
            let walk = |c: &Larder| homes::doorstep(&world.obstacles[c.house]).distance(site.middle);
            all.sort_by(|a, b| walk(a).total_cmp(&walk(b)));
        }
        Shopping { all, eaten: Vec::new(), patch: site.as_ref().map(rows).unwrap_or_default() }
    }

    /// The same patch, for one that has been read back in.
    pub(crate) fn stand_at(&mut self, site: &Site) {
        self.patch = rows(site);
    }

    /// The one that is this thing.
    pub fn of(&self, item: usize) -> Option<&Larder> {
        self.all.iter().find(|c| c.item == Some(item))
    }

    /// Whether this one is somebody's.
    pub fn minds(&self, item: usize) -> bool {
        self.of(item).is_some()
    }

    /// What there is to be pulled that nobody has a hand on: which, and in which place.
    fn ripe(&self, items: &[Item]) -> Vec<(usize, usize)> {
        let place = |it: &Item| self.patch.iter().position(|(s, _)| s.distance(it.pos - Vec3::Y * it.half.y) < 0.09);
        items
            .iter()
            .enumerate()
            .filter(|(i, it)| it.kind == ItemKind::Cabbage && !it.carried && it.half.y >= RIPE && !self.minds(*i))
            .filter_map(|(i, it)| Some((i, place(it)?)))
            .collect()
    }

    /// Keep up with everybody's for a step. `aboard` is whether the rover
    /// has hold of a thing.
    #[allow(clippy::too_many_arguments)]
    pub fn step(&mut self, world: &World, people: &mut [Resident], items: &mut [Item], rover: &Rover, aboard: impl Fn(&[Item], usize) -> bool, clock: f64) {
        for c in &mut self.all {
            if let Some(k) = c.item {
                let had = aboard(items, k);
                self.eaten.extend(c.follow(k, world, people, &mut items[k], rover, had, clock));
            }
        }
        for i in 0..people.len() {
            if people[i].doing != Doing::At(Act::Shop) || people[i].basket.is_some() {
                continue;
            }
            let Some(n) = self.all.iter().position(|c| people[i].house == Some(c.house) && c.item.is_none()) else { continue };
            // The one they are stood at, if nobody has been quicker.
            let gap = |k: usize| items[k].pos.xz().distance(people[i].at());
            let ripe = self.ripe(items);
            if let Some(k) = ripe.iter().map(|s| s.0).filter(|&k| gap(k) < 2.0).min_by(|&a, &b| gap(a).total_cmp(&gap(b))) {
                (self.all[n].item, self.all[n].who) = (Some(k), Some(i));
                people[i].basket = Some(Basket::of(k));
                people[i].doing = Doing::Choosing(0.0);
            }
        }
        if let Some((n, i, k)) = self.at_the_door(world, people, items, rover, clock) {
            let c = &mut self.all[n];
            (c.item, c.who, c.at, c.day) = (Some(k), Some(i), Whereabouts::Loose, (clock / 86_400.0) as u32);
        }
        self.call(people, items, clock);
    }

    /// One that is nobody's, brought to the door of a household with none in:
    /// which household, who is home there, and the cabbage.
    fn at_the_door(&self, world: &World, people: &[Resident], items: &[Item], rover: &Rover, clock: f64) -> Option<(usize, usize, usize)> {
        if rover.vel.length() > 0.35 || !AWAKE.contains(&clock.rem_euclid(86_400.0)) {
            return None;
        }
        let brought = (0..items.len()).filter(|&k| {
            let it = &items[k];
            it.kind == ItemKind::Cabbage && !it.carried && it.vel.length() < 0.35 && it.pos.distance(rover.pos) < DOORSTEP && !self.minds(k) && !afloat(world, it)
        });
        brought.into_iter().find_map(|k| {
            let gap = |c: &Larder| homes::doorstep(&world.obstacles[c.house]).distance(items[k].pos.xz());
            let wanting = self.all.iter().enumerate().filter(|(_, c)| c.item.is_none() && c.at == Whereabouts::Wanted && gap(c) < DOORSTEP);
            wanting.filter_map(|(n, c)| Some((n, home(people, c.house)?, k))).min_by(|a, b| gap(&self.all[a.0]).total_cmp(&gap(&self.all[b.0])))
        })
    }

    /// Send somebody out for one from whichever household has gone longest
    /// without, if there is one to be had and nobody before them.
    pub fn call(&mut self, people: &mut [Resident], items: &[Item], clock: f64) {
        let open = OPEN.contains(&(clock.rem_euclid(86_400.0) / 3600.0));
        let going = |p: &Resident| p.drawn.is_some_and(|s| s.act == Act::Shop);
        let ripe = if open { self.ripe(items) } else { Vec::new() };
        for p in people.iter_mut().filter(|p| going(p)) {
            let c = self.all.iter().find(|c| p.house == Some(c.house));
            if !open || c.is_none_or(|c| ripe.is_empty() && c.item.is_none() || c.at != Whereabouts::Wanted) {
                p.drawn = None;
            }
        }
        let out = people.iter().filter(|p| going(p) || p.basket.is_some_and(|b| self.minds(b.item))).count();
        if ripe.is_empty() || out >= if ripe.len() >= PLENTY { 2 } else { 1 } {
            return;
        }
        let today = (clock / 86_400.0) as u32;
        // Not the one somebody else is on the way to.
        let taken = |spot: &Spot| people.iter().any(|p| p.drawn == Some(*spot));
        let Some(spot) = ripe.iter().map(|r| self.patch[r.1].1).find(|s| !taken(s)) else { return };
        let mut without: Vec<&Larder> = self.all.iter().filter(|c| c.at == Whereabouts::Wanted && c.item.is_none() && c.day != today).collect();
        without.sort_by_key(|c| c.day);
        for c in without {
            let fit = |p: &Resident| p.house == Some(c.house) && !p.young && p.after().is_none() && crate::woodpiles::idle(p) && p.door.distance(spot.at) < WALK;
            if people.iter().any(|p| p.house == Some(c.house) && going(p)) {
                continue;
            }
            if let Some(p) = people.iter_mut().find(|p| fit(p)) {
                p.drawn = Some(spot);
                return;
            }
        }
    }
}

fn rows(site: &Site) -> Vec<(Vec3, Spot)> {
    site.places.iter().copied().zip(site.beside.iter().copied()).collect()
}

/// Somebody of this household who is in, and could come to the door.
fn home(people: &[Resident], house: usize) -> Option<usize> {
    people.iter().position(|p| p.house == Some(house) && p.guest.is_none() && !p.outdoors() && p.basket.is_none())
}

/// Set down for good, where nothing is to move it.
fn stand(it: &mut Item, at: Vec3, rot: Quat) {
    (it.pos, it.rot, it.vel, it.ang, it.carried) = (at, rot, Vec3::ZERO, Vec3::ZERO, true);
}

impl Larder {
    /// Keep up with this one. What is eaten is handed back.
    #[allow(clippy::too_many_arguments)]
    fn follow(&mut self, k: usize, world: &World, people: &mut [Resident], it: &mut Item, rover: &Rover, had: bool, clock: f64) -> Option<usize> {
        let today = (clock / 86_400.0) as u32;
        let busy = self.who.is_some_and(|i| people[i].basket.is_some());
        // Cooked by now. One that never got home is anybody's.
        if self.day != today && clock.rem_euclid(86_400.0) > EATEN && matches!(self.at, Whereabouts::Home | Whereabouts::Loose) && !busy && !had {
            let home = self.at == Whereabouts::Home;
            (self.at, self.item, self.who) = (Whereabouts::Wanted, None, None);
            return home.then_some(k);
        }
        if self.at == Whereabouts::Home {
            let ob = &world.obstacles[self.house];
            stand(it, homes::out(ob, Vec2::ZERO, it.half.y), Quat::from_rotation_y(ob.yaw));
            return None;
        }
        let Some(i) = self.who else {
            (self.at, self.item) = (Whereabouts::Wanted, None);
            return None;
        };
        let p = &mut people[i];
        match self.at {
            Whereabouts::Home => {}
            // Looking it over.
            Whereabouts::Wanted => {
                if p.carrying == Some(k) {
                    (self.at, self.day) = (Whereabouts::Arms, today);
                } else if p.basket.is_none() {
                    (self.item, self.who) = (None, None);
                }
            }
            Whereabouts::Arms if p.carrying == Some(k) => {
                if !p.outdoors() {
                    (p.carrying, p.basket) = (None, None);
                    (self.at, self.who) = (Whereabouts::Home, None);
                }
            }
            // The clock has been put on: still theirs.
            Whereabouts::Arms if it.carried => {
                if !p.outdoors() {
                    (self.at, self.who) = (Whereabouts::Home, None);
                } else if p.free() {
                    p.carrying = Some(k);
                    p.basket = Some(Basket::of(k));
                    p.doing = Doing::Lugging;
                    p.path.clear();
                    it.pos = p.hands();
                }
            }
            Whereabouts::Arms => self.at = Whereabouts::Loose,
            Whereabouts::Loose => self.astray(i, k, world, people, it, rover, had, clock),
        }
        None
    }

    /// Out in the world by itself.
    #[allow(clippy::too_many_arguments)]
    fn astray(&mut self, i: usize, k: usize, world: &World, people: &mut [Resident], it: &Item, rover: &Rover, had: bool, clock: f64) {
        let p = &mut people[i];
        if p.carrying == Some(k) {
            self.at = Whereabouts::Arms;
            return;
        }
        if p.basket.is_some() || p.body.is_some() || it.carried {
            return;
        }
        // They had given it up, and there it is.
        let there = it.vel.length() < 0.35 && !afloat(world, it) && (!had || rover.vel.length() < 0.35);
        if !there {
            return;
        }
        if p.free() && p.put_off <= 0.0 && (it.pos.y - p.pos.y).abs() < 2.5 && it.pos.xz().distance(p.at()) < SPOTTED {
            p.basket = Some(Basket::of(k));
            p.doing = Doing::Chasing;
            return;
        }
        // Back at the door, for whoever is in.
        let door = homes::doorstep(&world.obstacles[self.house]);
        let near = it.pos.distance(rover.pos) < DOORSTEP && it.pos.xz().distance(door) < DOORSTEP && (it.pos.y - world.height(door.x, door.y)).abs() < 2.5;
        if near && AWAKE.contains(&clock.rem_euclid(86_400.0)) && let Some(i) = home(people, self.house) {
            people[i].fetch_in(world, k);
            self.who = Some(i);
        }
    }
}

impl Resident {
    /// Out of the door for something that has turned up at it.
    pub(super) fn fetch_in(&mut self, world: &World, item: usize) {
        self.come_out(world);
        self.basket = Some(Basket::of(item));
        self.doing = Doing::Chasing;
    }
}

/// Up against the side of a rover, or one of its wheels.
pub(super) fn against(rover: &Rover, it: &Item) -> bool {
    let q = rover.rot.inverse() * (it.pos - rover.pos) - rover.spec.body_offset;
    let half = rover.spec.body_half + Vec3::new(0.08, 0.15, 0.03);
    (q.abs() - half).max(Vec3::ZERO).length() < it.half.y + 0.04
}

/// In water deep enough to have it.
pub(super) fn afloat(world: &World, it: &Item) -> bool {
    world.tide() > it.pos.y - it.half.y * 0.5
}

/// The ones on the run, for everybody else to look at.
pub(super) fn runaways(people: &[Resident], items: &[Item]) -> Vec<Vec3> {
    people.iter().filter(|p| matches!(p.doing, Doing::Fumbling(_) | Doing::Chasing)).filter_map(|p| items.get(p.basket?.item)).map(|it| it.pos).collect()
}

/// On their feet and able to get out of a rover's way.
pub(super) fn afoot(p: &Resident) -> bool {
    matches!(p.doing, Doing::Lugging | Doing::Chasing)
}

/// Back to it, after whatever got in the way.
pub(super) fn resume(p: &mut Resident) {
    p.path.clear();
    p.target = None;
    p.doing = if p.carrying.is_some() { Doing::Lugging } else { Doing::Chasing };
}

/// Out of their arms it goes, at this speed.
pub(super) fn drop(p: &mut Resident, items: &mut [Item], vel: Vec3) {
    let Some(it) = p.carrying.take().and_then(|k| items.get_mut(k)) else { return };
    it.carried = false;
    it.kick(vel);
    if let Some(b) = &mut p.basket {
        (b.after, b.ran) = (0.0, 0.0);
    }
    p.path.clear();
    p.doing = Doing::Fumbling(0.0);
}

/// One step of getting it home. Returns how far down they are.
pub(super) fn step(p: &mut Resident, a: &mut Around, dt: f32) -> f32 {
    if let (Doing::Puffing(t), None) = (p.doing, p.basket) {
        return puff(p, t, dt);
    }
    let Some(mut b) = p.basket.filter(|b| b.item < a.items.len()) else {
        p.basket = None;
        p.target = None;
        p.doing = Doing::Walking;
        return 0.0;
    };
    let mut crouch = 0.0;
    let at = a.items[b.item].pos;
    let off = at.xz() - p.at();
    match p.doing {
        Doing::Choosing(t) => {
            // A claw can be quicker.
            if a.items[b.item].carried || off.length() > 2.2 || a.arm.held.is_some_and(|h| h.item == b.item) {
                (p.basket, p.target) = (None, None);
                p.doing = Doing::Walking;
                return 0.0;
            }
            p.speed = 0.0;
            p.turn(heading_to(off), dt);
            p.gaze = Some(at);
            if t > 0.4 * CHOOSING {
                p.reach = Some(at);
                crouch = p.stoop(at.y);
            }
            p.doing = Doing::Choosing(t + dt);
            if t > CHOOSING {
                let it = &mut a.items[b.item];
                stand(it, at, it.rot);
                p.carrying = Some(b.item);
                resume(p);
            }
        }
        Doing::Lugging => {
            b.ran += p.speed * dt;
            p.basket = Some(b);
            lug(p, a, dt);
            return 0.0;
        }
        Doing::Fumbling(t) => {
            p.gaze = Some(at);
            p.reach = Some(at);
            p.speed = (p.speed - 4.0 * dt).max(0.0);
            p.shift(a.world, dir(p.heading) * p.speed * dt);
            p.doing = if t > FUMBLE { Doing::Chasing } else { Doing::Fumbling(t + dt) };
        }
        Doing::Chasing => {
            b.after += dt;
            let it = &a.items[b.item];
            p.gaze = Some(at);
            let riding = a.arm.held.is_some_and(|h| h.item == b.item) || at.distance(a.rover.pos) < 0.9;
            let off_with_it = riding && a.rover.vel.length() > 0.5 && off.length() > 16.0;
            if it.carried || b.after > ENOUGH || off.length() > GONE || off_with_it || afloat(a.world, it) && (off.length() < 4.0 || b.after > 6.0) {
                // That is that, then.
                p.basket = None;
                p.shrug = 1.9;
                p.put_off = 45.0;
                p.doing = Doing::Puffing(0.0);
                return 0.0;
            }
            p.hurry = 1.95;
            let still = it.vel.length() < 1.4 && (!riding || a.rover.vel.length() < 0.35);
            if off.length() < 0.9 && still {
                p.doing = Doing::Scooping(0.0);
            } else {
                // To where it will be by the time they are.
                let to = at.xz() + it.vel.xz() * (off.length() / p.pace()).min(1.2) * 0.6;
                // Nobody goes round the houses after a thing that is still
                // rolling, unless a wall has already stopped them.
                if !still && p.stuck < 1.0 {
                    p.path.clear();
                } else if (b.after % 1.0) < dt && !way::clear(a.world, p.at(), to, p.radius()) {
                    p.path = path(a.world, p.at(), to, p.radius());
                }
                if p.path.len() > 1 {
                    if p.walk(a.world, p.path[0], p.corner(a.world), dt) {
                        p.path.remove(0);
                    }
                } else if a.world.dry(to.x, to.y) {
                    p.walk(a.world, to, if still { 0.75 } else { 0.4 }, dt);
                } else {
                    p.speed = (p.speed - 5.0 * dt).max(0.0);
                    p.turn(heading_to(off), dt);
                }
                b.ran += p.speed * dt;
            }
        }
        Doing::Scooping(t) => {
            let it = &mut a.items[b.item];
            if it.carried || off.length() > 1.3 || it.vel.length() > 1.8 {
                p.doing = Doing::Chasing;
            } else {
                // Still going along with it on the way down.
                p.speed = (p.speed - 3.5 * dt).max(0.0);
                if off.length() > 0.55 {
                    p.shift(a.world, off.normalize_or_zero() * p.speed * dt);
                }
                p.gaze = Some(at);
                p.reach = Some(at);
                p.turn(heading_to(off), dt);
                crouch = p.stoop(at.y);
                if p.crouch > 0.45 * crouch && off.length() < 0.95 {
                    // A hand on it.
                    it.vel *= (-7.0 * dt).exp();
                    it.ang *= (-7.0 * dt).exp();
                }
                let ready = (p.crouch - crouch).abs() < 0.12;
                p.doing = Doing::Scooping(t + if ready { dt } else { 0.0 });
                if t > 0.4 {
                    if a.arm.held.is_some_and(|h| h.item == b.item) {
                        a.arm.open();
                    }
                    stand(it, at, it.rot);
                    if it.kind == ItemKind::Umbrella {
                        // Not something to be taken home: up with it.
                        brolly::regain(p, b.item);
                        (p.basket, p.target) = (None, None);
                        p.doing = if b.ran > FAR { Doing::Puffing(0.0) } else { Doing::Walking };
                        return 0.0;
                    }
                    p.carrying = Some(b.item);
                    if b.ran > FAR { p.doing = Doing::Puffing(0.0) } else { resume(p) }
                    b.ran = 0.0;
                }
            }
        }
        Doing::Puffing(t) => {
            p.speed = 0.0;
            crouch = if p.wave > 0.0 { 0.0 } else { 0.3 };
            p.doing = Doing::Puffing(t + dt);
            if t > PUFF {
                resume(p);
            }
        }
        _ => {}
    }
    p.basket = Some(b);
    crouch
}

/// Somebody with nothing to show for it, getting their breath back.
fn puff(p: &mut Resident, t: f32, dt: f32) -> f32 {
    p.speed = 0.0;
    p.target = None;
    p.doing = if t > PUFF { Doing::Walking } else { Doing::Puffing(t + dt) };
    if p.shrug > 0.0 { 0.0 } else { 0.3 }
}

/// Home with it, by the way they would walk anyway.
fn lug(p: &mut Resident, a: &mut Around, dt: f32) {
    if p.carrying.is_none() {
        p.doing = Doing::Chasing;
        return;
    }
    let door = p.door;
    if p.at().distance(door) < 0.25 {
        p.speed = 0.0;
        p.path.clear();
        p.target = None;
        p.doing = Doing::Indoors;
        return;
    }
    if p.path.is_empty() || p.stuck > 6.0 {
        p.stuck = 0.0;
        p.path = path(a.world, p.at(), door, p.radius());
    }
    let next = p.path.first().copied().unwrap_or(door);
    if p.walk(a.world, next, p.corner(a.world), dt) && !p.path.is_empty() {
        p.path.remove(0);
    }
}
