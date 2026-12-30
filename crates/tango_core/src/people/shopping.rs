// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Cabbages, and getting them home. There is a stall by the road above the
//! steep end of the village, and what is on it is what has come up in the patch
//! behind (`garden.rs`). Whoever has gone longest without goes up for one
//! (`Act::Shop`), takes the one they like the look of, carries it home in both
//! arms and puts it on the kitchen table. An empty stall brings nobody out.
//!
//! A cabbage is round (`cargo/round.rs`). Now and then one gets out of
//! somebody's arms on a slope, and a rover against the shins shakes it loose
//! anywhere. Where it goes then is up to the hill. Its owner runs after it.
//! A rover in the way stops it as well as a wall does, and one that turns up
//! at the door with it later is as welcome.
//!
//! [`Shopping::step`] keeps track of everybody's and says when there is
//! something to be done about it. [`step`] is somebody doing it.

use super::*;
use crate::cargo::ItemKind;
use crate::game::events::ShoppingEvent::Saved;

/// Who shops.
pub const SHOPPERS: [&str; 8] = ["Gorm", "Marit", "Runa", "Torvi", "Alma", "Birger", "Sten", "Vigdis"];

/// Yesterday's has been eaten by this hour, seconds into the day.
const EATEN: f64 = 5.0 * 3600.0;
/// With this many to choose from there are two of them out for one at once.
const PLENTY: usize = 3;
/// Hours of the day that anybody goes for one.
const OPEN: std::ops::Range<f64> = 9.0..18.0;
/// How often one gets away from somebody with a slope to cross.
const SLIPS: f32 = 0.45;
/// Steeper than this and it rolls off by itself, as a gradient.
const STEEP: f32 = 0.17;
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
/// A cabbage the rover had to do with this lately was the rover's doing, s.
const LATELY: f32 = 12.0;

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
    /// On its owner's kitchen table.
    Home,
}

/// One person's cabbage, or the want of one.
#[derive(Clone, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Purchase {
    #[serde(skip_deserializing)]
    pub name: &'static str,
    pub who: Option<usize>,
    /// Whichever it is, from when they reach for it until it is eaten.
    pub item: Option<usize>,
    pub at: Whereabouts,
    /// The day they last got hold of one.
    day: u32,
    /// The rover knocked it out of their arms.
    fault: bool,
    /// The rover has had it aboard since, and seconds since it last touched it.
    rode: bool,
    touched: f32,
}

#[derive(Clone, Debug, Default)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Shopping {
    pub all: Vec<Purchase>,
    /// Eaten, and nothing left but the seed: for the garden to put in.
    pub eaten: Vec<usize>,
    /// The boards of the stall under each place for one.
    #[serde(skip)]
    shelf: Vec<Vec3>,
}

/// What somebody has on their mind while one is theirs to get home.
#[derive(Clone, Copy, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Basket {
    pub item: usize,
    /// It will get away from them on the first steep bit.
    slips: bool,
    /// Seconds they have been after it, and how far they have come with it,
    /// or without.
    after: f32,
    ran: f32,
}

impl Basket {
    pub(super) fn of(item: usize) -> Basket {
        Basket { item, slips: false, after: 0.0, ran: 0.0 }
    }
}

impl Shopping {
    pub fn new(world: &World) -> Shopping {
        let fresh = |&name: &&'static str| Purchase { name, who: None, item: None, at: Whereabouts::Wanted, day: 0, fault: false, rode: false, touched: f32::MAX };
        let shelf = crate::garden::Site::of(world).map(|s| s.shelf).unwrap_or_default();
        Shopping { all: SHOPPERS.iter().map(fresh).collect(), eaten: Vec::new(), shelf }
    }

    /// The same stall, for one that has been read back in.
    pub(crate) fn stand_at(&mut self, shelf: Vec<Vec3>) {
        self.shelf = shelf;
    }

    /// The one that is this thing.
    pub fn of(&self, item: usize) -> Option<&Purchase> {
        self.all.iter().find(|c| c.item == Some(item))
    }

    /// Whether this one is somebody's.
    pub fn minds(&self, item: usize) -> bool {
        self.of(item).is_some()
    }

    /// What there is on the stall that nobody has a hand on: which, and in which place.
    fn on_sale(&self, people: &[Resident], items: &[Item]) -> Vec<(usize, usize)> {
        let place = |it: &Item| self.shelf.iter().position(|s| s.distance(it.pos - Vec3::Y * it.half.y) < 0.06);
        items
            .iter()
            .enumerate()
            .filter(|(i, it)| it.kind == ItemKind::Cabbage && it.carried && !self.minds(*i) && !people.iter().any(|p| p.carrying == Some(*i)))
            .filter_map(|(i, it)| Some((i, place(it)?)))
            .collect()
    }

    /// Keep up with everybody's for a step. `aboard` is whether the rover
    /// has hold of a thing.
    #[allow(clippy::too_many_arguments)]
    pub fn step(&mut self, world: &World, people: &mut [Resident], items: &mut [Item], rover: &Rover, aboard: impl Fn(&[Item], usize) -> bool, clock: f64, dt: f32, events: &mut Vec<Event>) {
        for n in 0..self.all.len() {
            let c = &mut self.all[n];
            if c.who.is_none_or(|i| people.get(i).is_none_or(|p| p.name != c.name)) {
                c.who = people.iter().position(|p| p.name == c.name);
            }
            let Some(i) = c.who else { continue };
            if let Some(k) = c.item {
                let had = aboard(items, k);
                self.eaten.extend(c.follow(i, k, world, &mut people[i], &mut items[k], rover, had, clock, dt, events));
            } else if people[i].doing == Doing::At(Act::Shop) && people[i].basket.is_none() {
                // The one they are stood at, if nobody has been quicker.
                let gap = |k: usize| items[k].pos.xz().distance(people[i].at());
                let sale = self.on_sale(people, items);
                if let Some(k) = sale.iter().map(|s| s.0).filter(|&k| gap(k) < 2.0).min_by(|&a, &b| gap(a).total_cmp(&gap(b))) {
                    let slips = company::chance(i, k, clock, 77) < SLIPS;
                    self.all[n].item = Some(k);
                    people[i].basket = Some(Basket { slips, ..Basket::of(k) });
                    people[i].doing = Doing::Choosing(0.0);
                }
            } else if let Some(k) = self.at_the_door(world, &people[i], items, rover, clock) {
                let c = &mut self.all[n];
                (c.item, c.at, c.day) = (Some(k), Whereabouts::Loose, (clock / 86_400.0) as u32);
                (c.fault, c.rode, c.touched) = (false, true, 0.0);
            }
        }
        self.call(world, people, items, clock);
    }

    /// One that is nobody's, brought to the door of somebody with none in.
    fn at_the_door(&self, world: &World, p: &Resident, items: &[Item], rover: &Rover, clock: f64) -> Option<usize> {
        if p.outdoors() || !AWAKE.contains(&clock.rem_euclid(86_400.0)) || rover.pos.xz().distance(p.door) > 2.0 * DOORSTEP || rover.vel.length() > 0.35 {
            return None;
        }
        (0..items.len()).find(|&k| {
            let it = &items[k];
            it.kind == ItemKind::Cabbage && !it.carried && it.vel.length() < 0.35 && it.pos.xz().distance(p.door) < DOORSTEP && it.pos.distance(rover.pos) < DOORSTEP && !self.minds(k) && !afloat(world, it)
        })
    }

    /// Send whoever has gone longest without out for one, if there is one to
    /// be had and nobody before them.
    pub fn call(&mut self, world: &World, people: &mut [Resident], items: &[Item], clock: f64) {
        let open = OPEN.contains(&(clock.rem_euclid(86_400.0) / 3600.0));
        let going = |p: &Resident| p.drawn.is_some_and(|s| s.act == Act::Shop);
        let sale = if open { self.on_sale(people, items) } else { Vec::new() };
        for c in &self.all {
            if (sale.is_empty() && c.item.is_none() || !open || c.at != Whereabouts::Wanted)
                && let Some(p) = people.iter_mut().find(|p| p.name == c.name && going(p))
            {
                p.drawn = None;
            }
        }
        let out = people.iter().filter(|p| going(p) || p.basket.is_some()).count();
        if out >= if sale.len() >= PLENTY { 2 } else { 1 } {
            return;
        }
        let today = (clock / 86_400.0) as u32;
        let mut without: Vec<&Purchase> = self.all.iter().filter(|c| c.at == Whereabouts::Wanted && c.day != today).collect();
        without.sort_by_key(|c| c.day);
        // Not the one somebody else is on the way to.
        let taken = |slot: usize| crate::island::stall_front(world, slot).is_some_and(|s| people.iter().any(|p| p.drawn == Some(s)));
        let Some(slot) = sale.iter().map(|s| s.1).find(|&slot| !taken(slot)) else { return };
        for c in without {
            if let Some(p) = people.iter_mut().find(|p| p.name == c.name && p.drawn.is_none() && !p.sheltering) {
                p.drawn = crate::island::stall_front(world, slot);
                return;
            }
        }
    }
}

/// Set down for good, where nothing is to move it.
fn stand(it: &mut Item, at: Vec3, rot: Quat) {
    (it.pos, it.rot, it.vel, it.ang, it.carried) = (at, rot, Vec3::ZERO, Vec3::ZERO, true);
}

impl Purchase {
    /// Keep up with this one. What is eaten is handed back.
    #[allow(clippy::too_many_arguments)]
    fn follow(&mut self, i: usize, k: usize, world: &World, p: &mut Resident, it: &mut Item, rover: &Rover, had: bool, clock: f64, dt: f32, events: &mut Vec<Event>) -> Option<usize> {
        let today = (clock / 86_400.0) as u32;
        // Cooked by now. One that never got home is anybody's.
        if self.day != today && clock.rem_euclid(86_400.0) > EATEN && matches!(self.at, Whereabouts::Home | Whereabouts::Loose) && p.basket.is_none() && !had {
            let home = self.at == Whereabouts::Home;
            (self.at, self.item) = (Whereabouts::Wanted, None);
            return home.then_some(k);
        }
        match self.at {
            // Looking it over.
            Whereabouts::Wanted => {
                if p.carrying == Some(k) {
                    (self.at, self.day) = (Whereabouts::Arms, today);
                    p.jolted = false;
                } else if p.basket.is_none() {
                    self.item = None;
                }
            }
            Whereabouts::Arms if p.carrying == Some(k) => {
                if !p.outdoors() {
                    (p.carrying, p.basket) = (None, None);
                    self.at = Whereabouts::Home;
                }
            }
            // The clock has been put on: still theirs.
            Whereabouts::Arms if it.carried => {
                if !p.outdoors() {
                    self.at = Whereabouts::Home;
                } else if p.free() {
                    p.carrying = Some(k);
                    p.basket = Some(Basket::of(k));
                    p.doing = Doing::Lugging;
                    p.path.clear();
                    it.pos = p.hands();
                }
            }
            Whereabouts::Arms => {
                self.at = Whereabouts::Loose;
                self.fault = std::mem::take(&mut p.jolted);
                (self.rode, self.touched) = (false, f32::MAX);
            }
            Whereabouts::Loose => self.astray(i, k, world, p, it, rover, had, clock, dt, events),
            Whereabouts::Home => {
                if let Some(ob) = p.house.and_then(|h| world.obstacles.get(h)) {
                    let room = rooms::Layout::of(ob);
                    let up = rooms::TABLE.y + it.half.y - 0.01;
                    stand(it, rooms::out(ob, room.table, up), Quat::from_rotation_y(ob.yaw));
                }
            }
        }
        None
    }

    /// Out in the world by itself.
    #[allow(clippy::too_many_arguments)]
    fn astray(&mut self, i: usize, k: usize, world: &World, p: &mut Resident, it: &Item, rover: &Rover, had: bool, clock: f64, dt: f32, events: &mut Vec<Event>) {
        self.touched += dt;
        let near = it.pos.distance(rover.pos);
        if had || against(rover, it) {
            self.touched = 0.0;
        }
        self.rode |= had;
        if p.carrying == Some(k) {
            // Whose doing was it that they have it back?
            if self.rode || self.touched < LATELY && near < 6.0 {
                p.wave = 2.2;
                if !self.fault {
                    events.push(Event::Shopping(Saved(i, k)));
                }
            }
            self.at = Whereabouts::Arms;
            return;
        }
        if p.basket.is_some() || p.body.is_some() || p.outdoors() && p.put_off > 0.0 || it.carried {
            return;
        }
        // They had given it up, and there it is.
        let there = it.vel.length() < 0.35 && (it.pos.y - p.pos.y).abs() < 2.5 && !afloat(world, it) && (!had || rover.vel.length() < 0.35);
        let awake = AWAKE.contains(&clock.rem_euclid(86_400.0));
        let gap = it.pos.xz().distance(p.at());
        if there && p.free() && gap < SPOTTED {
            p.basket = Some(Basket::of(k));
            p.doing = Doing::Chasing;
        } else if there && awake && !p.outdoors() && it.pos.xz().distance(p.door) < DOORSTEP && near < DOORSTEP {
            p.come_out(world);
            p.basket = Some(Basket::of(k));
            p.doing = Doing::Chasing;
        }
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
        (b.slips, b.after, b.ran) = (false, 0.0, 0.0);
    }
    p.path.clear();
    p.doing = Doing::Fumbling(0.0);
}

impl Resident {
    /// Whatever they are carrying home, the next steep bit will have it.
    pub fn slip(&mut self) {
        if let Some(b) = &mut self.basket {
            b.slips = true;
        }
    }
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
            p.speed = 0.0;
            p.turn(heading_to(off), dt);
            p.gaze = Some(at);
            p.reach = (t > 0.5 * CHOOSING).then_some(at);
            p.doing = Doing::Choosing(t + dt);
            if t > CHOOSING {
                p.carrying = Some(b.item);
                resume(p);
            }
        }
        Doing::Lugging => {
            b.ran += p.speed * dt;
            p.basket = Some(b);
            lug(p, b.slips && b.ran > 5.0, a, dt);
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
fn lug(p: &mut Resident, slips: bool, a: &mut Around, dt: f32) {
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
    let n = a.world.normal(p.pos.x, p.pos.z);
    if slips && p.speed > 0.6 && n.xz().length() > STEEP * n.y && p.at().distance(door) > 4.0 {
        let down = n.xz().normalize_or_zero() * 1.1 + dir(p.heading) * p.speed;
        drop(p, a.items, Vec3::new(down.x, 1.4, down.y));
    }
}
