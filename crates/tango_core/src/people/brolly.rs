// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Umbrellas, and the wind.
//!
//! Some houses have one by the front door. Whoever comes out of there into the
//! rain takes it, and stays out in weather that sends everybody else in. Where they
//! go in next, it stands by that door, so one left at a neighbour's is
//! the neighbour's until it rains.
//! It is a real thing with a real wind on it: they lean it into the gusts,
//! a hard one turns it inside out, and a harder one has it out of their
//! hands and away across the island, where it bowls along until something
//! stops it. They run after it (`chase` has the running). A rover in the
//! way stops it as well as anything does. A stray belongs to whoever picks it
//! up: anybody who comes across it, or whose step it has turned up on.
//!
//! What is under one is dry, whoever holds it. That goes for a neighbour
//! talking to them.
//!
//! [`Umbrellas::step`] keeps track of each one and has the wind at it.
//! [`step`] is somebody hanging on to theirs.

use crate::homes;
use super::*;
use crate::game::TIME_RATE;
use crate::weather::Weather;

/// Every umbrella on the island.
pub const TAGS: [&str; 12] = [
    "umbrella-a", "umbrella-b", "umbrella-c", "umbrella-d", "umbrella-e", "umbrella-f", "umbrella-g", "umbrella-h", "umbrella-i", "umbrella-j",
    "umbrella-k", "umbrella-l",
];

/// Along the shaft from the middle of the ball it rolls as, m: down to the
/// end of the handle, up to the rim, and up to the crown.
pub const HANDLE: f32 = 0.64;
pub const RIM: f32 = 0.16;
pub const CROWN: f32 = 0.38;
/// Half as wide as it is open, m.
pub const SPAN: f32 = 0.62;

/// Rain worth putting one up for.
const DRIZZLE: f32 = 0.05;
/// And rain no umbrella is any good in.
pub const DOWNPOUR: f32 = 0.86;
/// Wind one starts to give in, and wind that takes it, m/s.
const TURNS: f32 = 8.5;
const TAKES: f32 = 12.8;
/// Seconds of hanging on before it goes, or before it is put right.
const GOING: f32 = 1.1;
const RIGHTED: f32 = 2.6;
/// How much of a gust one takes before it turns.
const GIVES: f32 = 0.8;
/// Seconds before the wind catches the same person out again.
const CALM: f32 = 80.0;
/// How near one has to turn up for somebody to go and get it, and how near a
/// front door for somebody to come out to it, m.
const SPOTTED: f32 = 16.0;
const DOORSTEP: f32 = 5.0;
/// Seconds before a stray is fair game.
const LOST: f32 = 60.0;

/// Where an umbrella has got to.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
#[derive(serde::Serialize, serde::Deserialize)]
pub enum Keeping {
    /// Shut, beside a door.
    #[default]
    Door,
    Hand,
    /// Out in the world by itself.
    Loose,
}

#[derive(Clone, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Umbrella {
    #[serde(skip_deserializing)]
    pub tag: &'static str,
    /// The house it stands by, or stood by last.
    pub house: usize,
    /// Whoever has it, or had it last.
    pub who: Option<usize>,
    pub item: Option<usize>,
    pub at: Keeping,
    /// 0 shut .. 1 up, and 0 the right way out .. 1 inside out.
    pub up: f32,
    pub flip: f32,
    /// Seconds it has been on its own.
    astray: f32,
    /// Not looked at yet: still furled by the door.
    fresh: bool,
}

#[derive(Clone, Debug, Default)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Umbrellas {
    pub all: Vec<Umbrella>,
}

/// Somebody's hold on theirs.
#[derive(Clone, Copy, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Brolly {
    pub item: usize,
    up: f32,
    pub flip: f32,
    /// The wind where they are, m/s.
    blow: Vec2,
    /// How far they have it leant over, and how far out from themselves
    /// they are holding it, for somebody else's sake.
    lean: Vec2,
    out: Vec2,
    /// How much of a gust it has taken.
    strain: f32,
    calm: f32,
    /// This gust is going to have it.
    going: bool,
}

/// Where a held umbrella is, and the hand that has it.
#[derive(Clone, Copy, Debug)]
pub struct Held {
    pub pos: Vec3,
    pub rot: Quat,
    pub hand: Vec3,
    /// Tucked into a shoulder, with both hands wanted elsewhere.
    pub tucked: bool,
}

impl Brolly {
    fn of(item: usize) -> Brolly {
        Brolly { item, up: 0.0, flip: 0.0, blow: Vec2::ZERO, lean: Vec2::ZERO, out: Vec2::ZERO, strain: 0.0, calm: 0.0, going: false }
    }
}

/// What the weather is doing to all of them this step.
struct Blowing<'a> {
    weather: &'a Weather,
    wind: Vec2,
    clock: f64,
    dt: f32,
}

#[derive(Default, serde::Deserialize)]
pub(crate) struct SavedUmbrellas {
    #[serde(deserialize_with = "crate::game::save::since::legible")]
    all: Vec<Whereabouts>,
}

#[derive(serde::Deserialize)]
struct Whereabouts {
    tag: String,
    house: usize,
    who: Option<usize>,
    at: Keeping,
    up: f32,
    flip: f32,
    astray: f32,
}

impl Umbrellas {
    pub(crate) fn empty(&self) -> bool { self.all.is_empty() }

    /// Only a loose one needs its cargo position restored. Like a time skip,
    /// a change of build ends a walk and leaves the umbrella at the borrower's door.
    pub(crate) fn restore(&mut self, saved: &SavedUmbrellas, moves: &crate::game::save::since::Moves,
                          people: &[Resident], item: usize, tag: &str) -> bool {
        let Some(u) = self.all.iter_mut().find(|u| u.tag == tag) else { return false };
        let Some(old) = saved.all.iter().find(|u| u.tag == tag) else { return false };
        u.item = Some(item);
        u.house = moves.house(old.house).unwrap_or(u.house);
        u.who = old.who.and_then(|i| moves.person(i));
        if old.at == Keeping::Loose {
            u.at = Keeping::Loose;
            u.fresh = false;
            (u.up, u.flip, u.astray) = (old.up, old.flip, old.astray);
            return true;
        }
        if let Some(i) = u.who.filter(|_| old.at == Keeping::Hand) {
            u.stand_by(&people[i]);
        }
        false
    }

    /// Recalculate the row at each door after everybody has come home.
    pub(crate) fn place_at_doors(&mut self, world: &World, items: &mut [Item]) {
        for (n, u) in self.all.iter().enumerate() {
            if u.at == Keeping::Door && let Some(k) = u.item {
                let along = self.offset(n);
                if let Some(place) = by_the_door(world, u.house, along) {
                    set(&mut items[k], place);
                }
            }
        }
    }

    fn offset(&self, n: usize) -> f32 {
        let earlier = self.all[..n].iter().filter(|u| u.at == Keeping::Door && u.house == self.all[n].house).count();
        0.78 + 0.17 * earlier as f32
    }

    /// One each for as many houses as there are umbrellas, picked by the island.
    pub fn new(world: &World, people: &[Resident]) -> Umbrellas {
        let homes: std::collections::BTreeSet<usize> = people.iter().filter_map(|p| p.house).collect();
        let mut homes: Vec<usize> = homes.into_iter().collect();
        let luck = |h: &usize| {
            let at = world.obstacles[*h].centre;
            world.scatter(at.x as i32, at.z as i32, 1501)
        };
        homes.sort_by(|a, b| luck(a).total_cmp(&luck(b)));
        let fresh = |(house, tag)| Umbrella { tag, house, who: None, item: None, at: Keeping::Door, up: 0.0, flip: 0.0, astray: 60.0, fresh: true };
        Umbrellas { all: homes.into_iter().zip(TAGS).map(fresh).collect() }
    }

    /// The one that is this thing.
    pub fn of(&self, item: usize) -> Option<&Umbrella> {
        self.all.iter().find(|u| u.item == Some(item))
    }

    /// Put somebody's in their hand and a gust under it, or take it clean
    /// away: a short cut for trying things out.
    pub fn catch_out(&mut self, p: &mut Resident, item: usize, gone: bool) {
        let mut b = Brolly { up: 1.0, going: gone, ..p.brolly.unwrap_or(Brolly::of(item)) };
        b.calm = 0.0;
        p.brolly = Some(b);
        p.doing = Doing::Wrestling(0.0);
        if let Some(u) = self.all.iter_mut().find(|u| u.item == Some(item)) {
            u.at = Keeping::Hand;
        }
    }

    /// Keep up with every umbrella for a step. `aboard` is whether the rover
    /// has hold of a thing.
    #[allow(clippy::too_many_arguments)]
    pub fn step(&mut self, world: &World, weather: &Weather, people: &mut [Resident], items: &mut [Item], rover: &Rover, aboard: impl Fn(&[Item], usize) -> bool, clock: f64, dt: f32) {
        let air = Blowing { weather, wind: weather.wind(clock), clock, dt };
        // Coming out into the rain with nothing over them.
        let wet: Vec<usize> = (0..people.len())
            .filter(|&i| {
                let p = &people[i];
                p.rain > DRIZZLE && p.outdoors() && p.free() && p.brolly.is_none() && p.chase.is_none() && p.target != Some(Target::Home)
            })
            .collect();
        for n in 0..self.all.len() {
            let along = self.offset(n);
            let u = &mut self.all[n];
            if u.item.is_none_or(|k| items.get(k).is_none_or(|it| it.tag != u.tag)) {
                u.item = items.iter().position(|it| it.tag == u.tag);
            }
            let Some(k) = u.item else { continue };
            let had = u.at == Keeping::Loose && aboard(items, k);
            u.follow(k, world, people, &wet, along, &mut items[k], rover, had, &air);
        }
        for p in people.iter_mut() {
            p.keeps_brolly = p.house.is_some_and(|h| self.all.iter().any(|u| u.house == h && u.at == Keeping::Door));
        }
    }
}

/// Where one stands when it is shut, against the front of a house beside
/// the door. `along` keeps several from standing in one another.
fn by_the_door(world: &World, house: usize, along: f32) -> Option<(Vec3, Quat)> {
    let ob = world.obstacles.get(house)?;
    // On its point, handle to the wall.
    let lean = 0.16f32;
    let at = homes::out(ob, Vec2::new(along, ob.half.z + 0.13 + HANDLE * lean), CROWN * lean.cos() + 0.02);
    Some((at, Quat::from_rotation_y(ob.yaw) * Quat::from_rotation_x(std::f32::consts::PI - lean)))
}

/// Somewhere it stays until somebody moves it.
fn set(it: &mut Item, (at, rot): (Vec3, Quat)) {
    (it.pos, it.rot, it.vel, it.ang, it.carried) = (at, rot, Vec3::ZERO, Vec3::ZERO, true);
    // Chompy may have shut it.
    it.half = it.kind.build().0;
}

fn toward(from: f32, to: f32, by: f32) -> f32 {
    from + (to - from).clamp(-by, by)
}

impl Umbrella {
    #[allow(clippy::too_many_arguments)]
    fn follow(&mut self, k: usize, world: &World, people: &mut [Resident], wet: &[usize], along: f32, it: &mut Item, rover: &Rover, had: bool, air: &Blowing) {
        if std::mem::take(&mut self.fresh) {
            it.carried = true;
        }
        match self.at {
            Keeping::Door => {
                (self.up, self.flip) = (0.0, 0.0);
                if let Some(place) = by_the_door(world, self.house, along) {
                    set(it, place);
                }
                let step = homes::doorstep(&world.obstacles[self.house]);
                if let Some(&i) = wet.iter().find(|&&i| people[i].brolly.is_none() && people[i].at().distance(step) < 1.5) {
                    (self.at, self.who) = (Keeping::Hand, Some(i));
                    people[i].brolly = Some(Brolly::of(k));
                }
            }
            Keeping::Hand => {
                let Some(i) = self.who else {
                    self.at = Keeping::Door;
                    return;
                };
                // Whoever they are standing talking to gets half of it.
                let friend = people[i].talk.filter(|t| !t.passing()).and_then(|t| people.get(t.with)).filter(|q| q.brolly.is_none() && q.outdoors()).map(|q| q.at());
                self.in_hand(k, &mut people[i], friend, it, air);
            }
            Keeping::Loose => {
                self.astray(k, world, people, it, rover, had, air);
                if self.at == Keeping::Loose && !it.carried && self.up > 0.0 {
                    // Along the ground there is less of it, except in a gust.
                    // The one that took it goes some of the way with it.
                    let took = ((7.0 - self.astray) / 3.0).clamp(0.0, 1.0);
                    let blow = air.wind * (0.2 + 0.55 * air.weather.gust(air.clock, it.pos.xz()).max(took)) * if had { 0.3 } else { 1.0 };
                    if !had && chase::against(rover, it) {
                        // Its ribs are hooked on the rover, and it is out of the wind there.
                        it.vel *= (-3.5 * air.dt).exp();
                        it.ang *= (-3.5 * air.dt).exp();
                        bowl(it, world, blow * 0.25, air.dt);
                    } else {
                        bowl(it, world, blow, air.dt);
                    }
                }
            }
        }
    }

    fn in_hand(&mut self, k: usize, p: &mut Resident, friend: Option<Vec2>, it: &mut Item, air: &Blowing) {
        let dt = air.dt;
        let Some(mut b) = p.brolly.filter(|b| b.item == k) else {
            // It has gone out of their hands, or the clock has been put on.
            if !it.carried {
                self.at = Keeping::Loose;
                (self.up, self.astray) = (1.0, 0.0);
            } else if !p.outdoors() {
                self.stand_by(p);
            } else if p.free() {
                p.brolly = Some(Brolly::of(k));
            }
            return;
        };
        if matches!(p.doing, Doing::Sprawled(_)) {
            let vel = p.body.map_or(Vec3::ZERO, |b| b.pace());
            p.brolly = None;
            it.carried = false;
            it.kick(vel * 0.6 + Vec3::Y);
            return;
        }
        if !p.outdoors() {
            (self.up, self.flip) = (0.0, 0.0);
            p.brolly = None;
            self.stand_by(p);
            return;
        }
        b.blow = air.wind * (0.62 + 0.78 * air.weather.gust(air.clock, p.at()));
        let blow = b.blow.length();
        let wants = p.rain > if b.up > 0.5 { DRIZZLE * 0.4 } else { DRIZZLE };
        b.up = toward(b.up, if wants || b.flip > 0.0 { 1.0 } else { 0.0 }, 1.6 * dt);
        b.calm = (b.calm - dt).max(0.0);
        b.strain = if b.up < 0.9 || b.calm > 0.0 { 0.0 } else { (b.strain + if blow > TURNS { (blow - TURNS) * 0.6 * dt } else { -0.5 * dt }).max(0.0) };
        if b.strain > GIVES && p.free() && !p.perched() {
            b.strain = 0.0;
            b.going = blow > TAKES;
            p.doing = Doing::Wrestling(0.0);
        }
        let turned = matches!(p.doing, Doing::Wrestling(t) if t < RIGHTED);
        b.flip = toward(b.flip, if turned { 1.0 } else { 0.0 }, 7.0 * dt);
        // Into the wind, and never quite still in it. Turned, it goes with it.
        let beat = ((air.clock / TIME_RATE).rem_euclid(1000.0) as f32 * 23.0).sin();
        let shiver = 0.05 * beat * (blow / 9.0).min(1.3);
        let way = b.blow.normalize_or_zero();
        let lean = if b.flip > 0.3 { way * (0.9 + 3.0 * shiver) } else { -way * ((blow / 17.0).min(0.6) + shiver) };
        b.lean = b.lean.lerp(lean, 1.0 - (-6.0 * dt).exp());
        let out = friend.map_or(Vec2::ZERO, |f| (f - p.at()) * 0.5);
        b.out = b.out.lerp(out, 1.0 - (-3.5 * dt).exp());
        p.brolly = Some(b);
        (self.up, self.flip) = (b.up, b.flip);
        if let Some(held) = p.holds_brolly(&p.now(0.0)) {
            set(it, (held.pos, held.rot));
        }
    }

    /// Shut, by the door of whichever house they have gone into.
    fn stand_by(&mut self, p: &Resident) {
        self.at = Keeping::Door;
        self.house = p.house.unwrap_or(self.house);
    }

    /// Out in the world by itself.
    #[allow(clippy::too_many_arguments)]
    fn astray(&mut self, k: usize, world: &World, people: &mut [Resident], it: &mut Item, rover: &Rover, had: bool, air: &Blowing) {
        self.astray += air.dt;
        // Somebody is after it, or has it.
        if let Some(i) = people.iter().position(|p| p.chase.is_some_and(|b| b.item == k) || p.brolly.is_some_and(|b| b.item == k)) {
            self.who = Some(i);
            if people[i].brolly.is_some() {
                self.at = Keeping::Hand;
            }
            return;
        }
        let awake = (6.0 * 3600.0..22.0 * 3600.0).contains(&air.clock.rem_euclid(86_400.0));
        if !awake || it.carried || it.vel.length() > 0.6 || chase::afloat(world, it) || had && rover.vel.length() > 0.35 {
            return;
        }
        // Whoever lost it, if they come across it again. Later on, anybody, once the rover has let go of it.
        let could = |&i: &usize| {
            let p = &people[i];
            p.free() && p.chase.is_none() && p.body.is_none() && p.brolly.is_none() && p.after().is_none() && p.put_off <= 0.0 && (it.pos.y - p.pos.y).abs() < 2.5 && it.pos.xz().distance(p.at()) < SPOTTED
        };
        let others = (0..people.len()).filter(|_| self.astray > LOST && !had);
        if let Some(i) = self.who.into_iter().chain(others).find(could) {
            people[i].chase = Some(chase::Chase::of(k));
            people[i].doing = Doing::Chasing;
            self.who = Some(i);
            return;
        }
        if had {
            return;
        }
        // Or it is on somebody's step.
        let gap = |i: &usize| people[*i].house.map_or(f32::MAX, |h| homes::doorstep(&world.obstacles[h]).distance(it.pos.xz()));
        let home = |i: &usize| !people[*i].outdoors() && people[*i].chase.is_none() && gap(i) < DOORSTEP;
        if let Some(i) = (0..people.len()).filter(home).min_by(|a, b| gap(a).total_cmp(&gap(b))) {
            people[i].fetch_in(world, k);
            self.who = Some(i);
        }
    }
}

/// The wind has one that nobody is holding: along the ground, with a hop in
/// the gusts, and round to lie on its rim and its handle when it is let.
pub(crate) fn bowl(it: &mut Item, world: &World, blow: Vec2, dt: f32) {
    let rel = blow - it.vel.xz();
    let push = (rel * rel.length() * 0.3).clamp_length_max(6.5);
    let hard = push.dot(blow.normalize_or_zero()).max(0.0);
    if hard > 0.7 {
        it.wake();
    }
    if it.asleep {
        return;
    }
    it.vel += Vec3::new(push.x, 0.24 * hard, push.y) * dt;
    if it.pos.y - world.height(it.pos.x, it.pos.z) < it.half.y + 0.1 {
        let down = it.rot.inverse() * -world.normal(it.pos.x, it.pos.z);
        // Which way down is when it lies along the line from rim to handle.
        let round = Vec3::new(down.x, 0.0, down.z).normalize_or(Vec3::X) * 0.79;
        let turn = it.rot * Vec3::new(round.x, -0.613, round.z).cross(down);
        it.ang += (turn * 26.0 - it.ang * 1.6) * dt;
    }
}

/// Something that takes both hands: it goes in the crook of the neck.
fn both_hands(p: &Resident) -> bool {
    p.carrying.is_some()
        || p.supping().is_some()
        || p.reach.is_some()
        || match p.doing {
            Doing::At(_) | Doing::Walking | Doing::Pause(_) | Doing::Thanking(_) | Doing::Answering(_) | Doing::Asking(_) | Doing::Wrestling(_) | Doing::Puffing(_) => false,
            _ => true,
        }
}

impl Resident {
    /// Where their umbrella is and which hand has it, if they are stood
    /// where `now` says.
    pub fn holds_brolly(&self, now: &Bearing) -> Option<Held> {
        let b = self.brolly.filter(|_| self.outdoors())?;
        let h = self.build.height;
        let turn = |axis: Vec3| Quat::from_rotation_arc(Vec3::Y, axis);
        let grip = HANDLE - 0.06;
        if let Some(body) = &self.body {
            // Flung about with the rest of them.
            let hand = body.hands()[0];
            let axis = (body.chest() - body.pelvis()).normalize_or(Vec3::Y).lerp(Vec3::Y, 0.4).normalize_or(Vec3::Y);
            return Some(Held { pos: hand + axis * grip, rot: turn(axis), hand, tucked: false });
        }
        let flat = |v: Vec2| Vec3::new(v.x, 0.0, v.y);
        let ahead = flat(dir(now.heading));
        let right = flat(dir(now.heading).perp());
        let low = 0.24 * now.crouch;
        if both_hands(self) {
            let chest = self.sat(0.0).map_or(now.pos + (Vec3::Y * (0.82 - low) + ahead * (0.3 * now.crouch)) * h, |seat| seat.chest());
            let shoulder = chest - right * 0.16 * h;
            let axis = (Vec3::Y - ahead * 0.34 + right * 0.12 + flat(b.lean) * 0.5).normalize();
            return Some(Held { pos: shoulder + axis * grip, rot: turn(axis), hand: shoulder, tucked: true });
        }
        let k = b.up * b.up * (3.0 - 2.0 * b.up);
        let wrestling = matches!(self.doing, Doing::Wrestling(_));
        // Out to whoever else is under it, as far as an arm goes.
        // The ribs have a fixed reach. Tall islanders have to lift the
        // crook beside their cheek to make room for ears and hats.
        let high = (1.25 - (grip + RIM - 0.08) / h).clamp(0.71, 1.0);
        let far = flat(b.out.clamp_length_max(0.12 * h));
        let raised = if wrestling { Vec3::Y * (high - low - 0.08) + ahead * 0.24 } else { Vec3::Y * (high - low) + ahead * 0.15 - right * 0.18 };
        let seated = self.sat(0.0);
        let raised = if let Some(seat) = &seated {
            seat.chest() + (ahead * 0.15 - right * 0.18 + Vec3::Y * (high - 0.82)) * h
        } else {
            now.pos + raised * h
        } + far;
        let mut hung = now.pos + (Vec3::Y * 0.42 - right * 0.18 + ahead * 0.03) * h;
        if let Some(seat) = seated {
            // Keep the closed tip in front of the seat and outside the knee.
            let beside = seat.chest() + (ahead * 0.26 - right * 0.21 - Vec3::Y * 0.16) * h;
            hung = hung.lerp(beside, now.crouch);
        }
        let hand = hung.lerp(raised, k);
        let over = if b.out.length() > 0.1 { ((now.pos.xz() + b.out - raised.xz()) / (grip + RIM)).clamp_length_max(0.55) } else { Vec2::ZERO };
        let centre = (right * 0.24 - ahead * 0.15) * (1.0 - b.flip);
        let open = (Vec3::Y + centre + flat(b.lean) + flat(over)).normalize();
        // Up from pointing at the ground, by way of straight ahead.
        // Even the smallest walker has to clear the ground with the tip.
        let down = ((hung.y - now.pos.y - 0.08) / (grip + CROWN + 0.1)).clamp(0.0, 0.95).acos();
        let round = down + (std::f32::consts::PI - down) * k;
        let axis = (ahead * round.sin() - Vec3::Y * round.cos()).lerp(open, k * k * k).normalize_or(Vec3::Y);
        Some(Held { pos: hand + axis * grip, rot: turn(axis), hand, tucked: false })
    }
}

/// They have a hand on it again.
pub(super) fn regain(p: &mut Resident, item: usize) {
    p.brolly = Some(Brolly { up: 1.0, calm: CALM, ..Brolly::of(item) });
}

/// One step of having trouble with it. Returns how far down they are.
pub(super) fn step(p: &mut Resident, a: &mut Around, dt: f32) -> f32 {
    p.target = None;
    let Some(mut b) = p.brolly else {
        p.doing = Doing::Walking;
        return 0.0;
    };
    match p.doing {
        Doing::Wrestling(t) => {
            p.speed = 0.0;
            // Back to the wind and hanging on to it.
            p.turn(heading_to(b.blow.normalize_or(dir(p.heading))), dt);
            p.gaze = a.items.get(b.item).map(|it| it.pos);
            p.doing = Doing::Wrestling(t + dt);
            if b.going && t > GOING {
                if let Some(it) = a.items.get_mut(b.item) {
                    it.carried = false;
                    let off = b.blow.normalize_or(dir(p.heading)) * (b.blow.length() * 0.6).clamp(4.2, 7.5);
                    it.kick(Vec3::new(off.x, 2.8, off.y));
                }
                p.brolly = None;
                p.path.clear();
                p.chase = Some(chase::Chase::of(b.item));
                p.doing = Doing::Fumbling(0.0);
            } else if t > RIGHTED + 0.7 {
                b.calm = CALM;
                p.brolly = Some(b);
                p.doing = Doing::Walking;
            }
            0.12
        }
        _ => 0.0,
    }
}
