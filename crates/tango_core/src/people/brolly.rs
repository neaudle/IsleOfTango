// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Umbrellas, and the wind.
//!
//! Some people keep one by the front door. If it is raining as they come
//! out they take it, and stay out in weather that sends everybody else in.
//! It is a real thing with a real wind on it: they lean it into the gusts,
//! a hard one turns it inside out, and a harder one has it out of their
//! hands and away across the island, where it bowls along until something
//! stops it. They run after it (`shopping` has the running). A rover in the
//! way stops it as well as anything does.
//!
//! What is under one is dry, whoever holds it. That goes for a neighbour
//! talking to them, and for the lens of a rover parked in the rain.
//!
//! [`Umbrellas::step`] keeps track of each one and has the wind at it.
//! [`step`] is somebody with their hands full of it.

use super::*;
use crate::game::TIME_RATE;
use crate::game::events::PeopleEvent::MadeUp;
use crate::game::events::UmbrellaEvent::{Saved, Sheltered};
use crate::weather::Weather;
use std::collections::BTreeMap;

/// Who keeps one, and what saves call it.
pub const OWNERS: [(&str, &str); 14] = [
    ("Alma", "alma-umbrella"),
    ("Bo", "bo-umbrella"),
    ("Dagny", "dagny-umbrella"),
    ("Fen", "fen-umbrella"),
    ("Greta", "greta-umbrella"),
    ("Haru", "haru-umbrella"),
    ("Hesper", "hesper-umbrella"),
    ("Iver", "iver-umbrella"),
    ("Jory", "jory-umbrella"),
    ("Mirren", "mirren-umbrella"),
    ("Pell", "pell-umbrella"),
    ("Signe", "signe-umbrella"),
    ("Solveig", "solveig-umbrella"),
    ("Toma", "toma-umbrella"),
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
/// How often one that has turned is lost, wind or no wind.
const LOST: f32 = 0.35;
/// Seconds before the wind catches the same person out again.
const CALM: f32 = 80.0;
/// Umbrellas that were never seen again are replaced at this hour, seconds
/// into the day.
const DAWN: f64 = 5.0 * 3600.0;
/// How near one has to turn up for whoever lost it to go and get it, m.
const SPOTTED: f32 = 16.0;
/// The rover had to do with it this lately, s.
const LATELY: f32 = 12.0;
/// How near a parked rover has to be to be taken pity on, m.
const PITY: f32 = 7.0;
/// Seconds of standing over it, and longer for one that is owed it.
const SHIELD: f32 = 16.0;
const OWED: f32 = 26.0;
/// Seconds until they might do it again.
const AGAIN: f32 = 240.0;

/// Where an umbrella has got to.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub enum Keeping {
    /// Shut, beside its owner's door.
    #[default]
    Door,
    Hand,
    /// Out in the world by itself.
    Loose,
}

#[derive(Clone, Debug)]
pub struct Umbrella {
    pub tag: &'static str,
    name: &'static str,
    pub who: Option<usize>,
    pub item: Option<usize>,
    pub at: Keeping,
    /// 0 shut .. 1 up, and 0 the right way out .. 1 inside out.
    pub up: f32,
    pub flip: f32,
    /// The day it was last looked for.
    day: u32,
    /// The rover has had it aboard since it got away, and seconds since it
    /// last touched it.
    rode: bool,
    touched: f32,
    /// Seconds it has been on its own.
    astray: f32,
    /// Just back from a save, which does not say what is held and what is loose.
    fresh: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Umbrellas {
    pub all: Vec<Umbrella>,
    /// One of them is between the rain and the rover's lens.
    pub over_lens: bool,
}

/// What a save keeps of it. Where it lies is its own business.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct UmbrellaSave {
    #[serde(default)]
    at: Keeping,
    #[serde(default)]
    day: u32,
    #[serde(default)]
    rode: bool,
}

/// Somebody's hold on theirs.
#[derive(Clone, Copy, Debug)]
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
    /// How much of a gust it has taken, and how much it will.
    strain: f32,
    gives: f32,
    calm: f32,
    /// This gust is going to have it.
    going: bool,
    /// They have the rover to thank for still having it.
    owes: bool,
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
    fn of(item: usize, gives: f32) -> Brolly {
        Brolly { item, up: 0.0, flip: 0.0, blow: Vec2::ZERO, lean: Vec2::ZERO, out: Vec2::ZERO, strain: 0.0, gives, calm: 0.0, going: false, owes: false }
    }
}

/// What the weather is doing to all of them this step.
struct Blowing<'a> {
    weather: &'a Weather,
    wind: Vec2,
    clock: f64,
    dt: f32,
}

impl Umbrellas {
    pub fn new() -> Umbrellas {
        let fresh = |&(name, tag): &(&'static str, &'static str)| Umbrella { tag, name, who: None, item: None, at: Keeping::Door, up: 0.0, flip: 0.0, day: 0, rode: false, touched: f32::MAX, astray: 60.0, fresh: true };
        Umbrellas { all: OWNERS.iter().map(fresh).collect(), over_lens: false }
    }

    pub fn save(&self) -> BTreeMap<String, UmbrellaSave> {
        self.all.iter().map(|u| (u.tag.to_string(), UmbrellaSave { at: u.at, day: u.day, rode: u.rode })).collect()
    }

    pub fn restore(&mut self, saved: &BTreeMap<String, UmbrellaSave>) {
        for u in &mut self.all {
            if let Some(s) = saved.get(u.tag) {
                (u.at, u.day, u.rode) = (s.at, s.day, s.rode);
            }
        }
    }

    /// The one that is this thing.
    pub fn of(&self, item: usize) -> Option<&Umbrella> {
        self.all.iter().find(|u| u.item == Some(item))
    }

    /// Put somebody's in their hand and a gust under it, or take it clean
    /// away: a short cut for trying things out.
    pub fn catch_out(&mut self, p: &mut Resident, item: usize, gone: bool) {
        let mut b = Brolly { up: 1.0, going: gone, ..p.brolly.unwrap_or(Brolly::of(item, 0.8)) };
        b.calm = 0.0;
        p.brolly = Some(b);
        p.doing = Doing::Wrestling(0.0);
        if let Some(u) = self.all.iter_mut().find(|u| u.item == Some(item)) {
            u.at = Keeping::Hand;
        }
    }

    /// Put somebody's up, with the rover to thank for it if it is.
    pub fn hand(&mut self, p: &mut Resident, item: usize, owes: bool) {
        p.brolly = Some(Brolly { up: 1.0, calm: CALM, owes, ..Brolly::of(item, 0.8) });
        p.put_off = 0.0;
        if let Some(u) = self.all.iter_mut().find(|u| u.item == Some(item)) {
            u.at = Keeping::Hand;
        }
    }

    /// Keep up with every umbrella for a step. `aboard` is whether the rover
    /// has hold of a thing.
    #[allow(clippy::too_many_arguments)]
    pub fn step(&mut self, world: &World, weather: &Weather, people: &mut [Resident], items: &mut [Item], rover: &Rover, aboard: impl Fn(&[Item], usize) -> bool, clock: f64, dt: f32, events: &mut Vec<Event>) {
        let air = Blowing { weather, wind: weather.wind(clock), clock, dt };
        let lens = young::lens(rover);
        self.over_lens = false;
        let mut shielded = people.iter().any(|p| matches!(p.doing, Doing::Shielding(_)));
        for u in &mut self.all {
            if u.item.is_none_or(|k| items.get(k).is_none_or(|it| it.tag != u.tag)) {
                u.item = items.iter().position(|it| it.tag == u.tag);
            }
            if u.who.is_none_or(|i| people.get(i).is_none_or(|p| p.name != u.name)) {
                u.who = people.iter().position(|p| p.name == u.name);
            }
            let (Some(k), Some(i)) = (u.item, u.who) else { continue };
            let had = aboard(items, k);
            // Whoever they are standing talking to gets half of it.
            let friend = people[i].talk.filter(|t| !t.passing).and_then(|t| people.get(t.with)).filter(|q| q.brolly.is_none() && q.outdoors()).map(|q| q.at());
            u.follow(i, k, world, &mut people[i], friend, &mut items[k], rover, had, &air, events);
            let p = &mut people[i];
            p.keeps_brolly = u.at == Keeping::Door;
            if !shielded && p.takes_pity(rover, lens, i, clock) {
                shielded = true;
                p.doing = Doing::Shielding(0.0);
                p.path.clear();
                p.on_way = 0.0;
            }
            // Whoever is holding it, or if nobody is.
            let it = &items[k];
            self.over_lens |= u.up > 0.7 && u.flip < 0.5 && (0.0..3.0).contains(&(it.pos.y - lens.y)) && it.pos.xz().distance(lens.xz()) < SPAN - 0.08 && (it.rot * Vec3::Y).y > 0.5;
        }
    }
}

/// Where one stands when it is shut, against the front of a house beside
/// the door. `along` keeps several from standing in one another.
fn by_the_door(world: &World, house: usize, along: f32) -> Option<(Vec3, Quat)> {
    let ob = world.obstacles.get(house)?;
    // On its point, handle to the wall.
    let lean = 0.16f32;
    let at = rooms::out(ob, Vec2::new(along, ob.half.z + 0.13 + HANDLE * lean), CROWN * lean.cos() + 0.02);
    Some((at, Quat::from_rotation_y(ob.yaw) * Quat::from_rotation_x(std::f32::consts::PI - lean)))
}

/// Somewhere it stays until somebody moves it.
fn set(it: &mut Item, (at, rot): (Vec3, Quat)) {
    (it.pos, it.rot, it.vel, it.ang, it.carried) = (at, rot, Vec3::ZERO, Vec3::ZERO, true);
}

fn toward(from: f32, to: f32, by: f32) -> f32 {
    from + (to - from).clamp(-by, by)
}

impl Umbrella {
    #[allow(clippy::too_many_arguments)]
    fn follow(&mut self, i: usize, k: usize, world: &World, p: &mut Resident, friend: Option<Vec2>, it: &mut Item, rover: &Rover, had: bool, air: &Blowing, events: &mut Vec<Event>) {
        if let Some(home) = p.house.and_then(|h| by_the_door(world, h, 0.78)) {
            it.home = home;
        }
        if std::mem::take(&mut self.fresh) {
            it.carried = self.at != Keeping::Loose;
            self.up = if self.at == Keeping::Loose { 1.0 } else { 0.0 };
        }
        // Somebody finds it in a hedge, sooner or later.
        let today = (air.clock / 86_400.0) as u32;
        if self.day != today && air.clock.rem_euclid(86_400.0) > DAWN {
            self.day = today;
            if self.at == Keeping::Loose && !had && p.basket.is_none() && it.pos.distance(rover.pos) > 40.0 {
                self.at = Keeping::Door;
            }
        }
        match self.at {
            Keeping::Door => {
                (self.up, self.flip) = (0.0, 0.0);
                let home = it.home;
                set(it, home);
                if p.outdoors() && p.free() && !p.riding() && p.rain > DRIZZLE && p.at().distance(p.door) < 1.5 {
                    self.at = Keeping::Hand;
                    p.brolly = Some(Brolly::of(k, 0.45 + 0.8 * company::chance(i, k, air.clock, 91)));
                }
            }
            Keeping::Hand => self.in_hand(i, k, world, p, friend, it, rover, air),
            Keeping::Loose => {
                self.up = 1.0;
                self.astray(i, k, world, p, it, rover, had, air, events);
                if self.at == Keeping::Loose && !it.carried {
                    // Along the ground there is less of it, except in a gust.
                    // The one that took it goes some of the way with it.
                    let took = ((7.0 - self.astray) / 3.0).clamp(0.0, 1.0);
                    let blow = air.wind * (0.2 + 0.55 * air.weather.gust(air.clock, it.pos.xz()).max(took)) * if had { 0.3 } else { 1.0 };
                    if !had && self.touched < 0.3 {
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

    #[allow(clippy::too_many_arguments)]
    fn in_hand(&mut self, i: usize, k: usize, world: &World, p: &mut Resident, friend: Option<Vec2>, it: &mut Item, rover: &Rover, air: &Blowing) {
        let dt = air.dt;
        let Some(mut b) = p.brolly.filter(|b| b.item == k) else {
            // It has gone out of their hands, or they are back from a save,
            // or the clock has been put on.
            if !it.carried {
                self.at = Keeping::Loose;
                (self.rode, self.touched, self.astray) = (false, f32::MAX, 0.0);
            } else if !p.outdoors() {
                self.at = Keeping::Door;
            } else if p.free() || p.in_truck() {
                p.brolly = Some(Brolly::of(k, 0.8));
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
            // In the row outside the pub, with everybody else's.
            let n = OWNERS.iter().position(|o| o.1 == self.tag).unwrap_or(0);
            let row = p.visiting.and_then(|(house, _)| by_the_door(world, house, 0.85 + 0.13 * (n % 5) as f32));
            if let Some(row) = row {
                set(it, row);
                p.brolly = Some(Brolly { up: 0.0, flip: 0.0, ..b });
            } else {
                p.brolly = None;
                self.at = Keeping::Door;
            }
            return;
        }
        b.blow = air.wind * (0.62 + 0.78 * air.weather.gust(air.clock, p.at()));
        let blow = b.blow.length();
        // Up in the bed of the truck, but there is no room for one in the cab.
        let wants = p.rain > if b.up > 0.5 { DRIZZLE * 0.4 } else { DRIZZLE } && !p.in_the_cab();
        b.up = toward(b.up, if wants || b.flip > 0.0 { 1.0 } else { 0.0 }, 1.6 * dt);
        b.calm = (b.calm - dt).max(0.0);
        b.strain = if b.up < 0.9 || b.calm > 0.0 { 0.0 } else { (b.strain + if blow > TURNS { (blow - TURNS) * 0.6 * dt } else { -0.5 * dt }).max(0.0) };
        if b.strain > b.gives && p.free() && p.seat < 0.1 {
            b.strain = 0.0;
            b.going = blow > TAKES || company::chance(i, k, air.clock, 92) < LOST;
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
        let out = match p.doing {
            Doing::Shielding(t) if t > 0.0 => young::lens(rover).xz() - p.at(),
            _ => friend.map_or(Vec2::ZERO, |f| (f - p.at()) * 0.5),
        };
        b.out = b.out.lerp(out, 1.0 - (-3.5 * dt).exp());
        p.brolly = Some(b);
        (self.up, self.flip) = (b.up, b.flip);
        if let Some(held) = p.holds_brolly(&p.now(0.0)) {
            set(it, (held.pos, held.rot));
        }
    }

    /// Out in the world by itself.
    #[allow(clippy::too_many_arguments)]
    fn astray(&mut self, i: usize, k: usize, world: &World, p: &mut Resident, it: &mut Item, rover: &Rover, had: bool, air: &Blowing, events: &mut Vec<Event>) {
        self.touched += air.dt;
        self.astray += air.dt;
        if had || shopping::against(rover, it) {
            self.touched = 0.0;
        }
        self.rode |= had;
        if let Some(b) = p.brolly.as_mut().filter(|b| b.item == k) {
            // Whose doing was it that they have it back?
            if self.rode || self.touched < LATELY && it.pos.distance(rover.pos) < 9.0 {
                b.owes = true;
                p.wave = 2.2;
                p.put_off = 0.0;
                events.push(Event::Umbrella(Saved(i, k)));
                if p.make_up() {
                    events.push(Event::People(MadeUp(i)));
                }
            }
            self.at = Keeping::Hand;
            return;
        }
        // Fished out of the sea and stood back where it lives.
        if it.pos.distance(it.home.0) < 0.1 {
            self.at = Keeping::Door;
            return;
        }
        if p.basket.is_some() || p.body.is_some() || it.carried || !p.free() || p.put_off > 0.0 || p.travelling() || p.brolly.is_some() {
            return;
        }
        // They had given it up, and there it is.
        let there = it.vel.length() < 0.6 && (it.pos.y - p.pos.y).abs() < 2.5 && !shopping::afloat(world, it) && (!had || rover.vel.length() < 0.35);
        let awake = (6.0 * 3600.0..22.0 * 3600.0).contains(&air.clock.rem_euclid(86_400.0));
        if there && awake && it.pos.xz().distance(p.at()) < SPOTTED {
            p.basket = Some(shopping::Basket::of(k));
            p.doing = Doing::Chasing;
        }
    }
}

/// The wind has one that nobody is holding: along the ground, with a hop in
/// the gusts, and round to lie on its rim and its handle when it is let.
fn bowl(it: &mut Item, world: &World, blow: Vec2, dt: f32) {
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
        || p.reach.is_some()
        || match p.doing {
            Doing::At(act) => matches!(act, Act::Sort | Act::Sand | Act::Saw | Act::Split | Act::Paint | Act::Fish | Act::Tinker | Act::Mend | Act::Warm | Act::Hang) && p.talk.is_none_or(|t| t.passing),
            Doing::Walking | Doing::Pause(_) | Doing::Thanking(_) | Doing::Answering(_) | Doing::Wrestling(_) | Doing::Shielding(_) | Doing::Puffing(_) | Doing::Asking(_) => false,
            Doing::ToInvite | Doing::Inviting(_) | Doing::Leading(_) | Doing::Showing(_) => false,
            _ => true,
        }
}

impl Resident {
    /// Stand over a rover left out in the rain? Somebody who owes it will.
    fn takes_pity(&self, rover: &Rover, lens: Vec3, me: usize, clock: f64) -> bool {
        let Some(b) = self.brolly else { return false };
        let up = b.up > 0.95 && b.flip == 0.0 && self.rain > DRIZZLE;
        let left_out = rover.vel.length() < 0.2 && !rover.tipped() && !rover.flooded && self.level_with(rover);
        let idle = self.free() && self.job.is_none() && self.talk.is_none() && self.seat < 0.1 && self.wave == 0.0 && self.put_off == 0.0 && !self.travelling();
        up && left_out && idle && lens.xz().distance(self.at()) < PITY && self.noticed() && self.cross == 0.0 && !self.sour() && (b.owes || self.met && company::chance(me, b.item, clock, 93) < 0.6)
    }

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
        let low = 0.24 * now.crouch + 0.26 * now.seat;
        if both_hands(self) {
            let shoulder = now.pos + (Vec3::Y * (0.8 - low) - right * 0.13 + ahead * (0.3 * now.crouch - 0.02)) * h;
            let axis = (Vec3::Y - ahead * 0.34 + right * 0.12 + flat(b.lean) * 0.5).normalize();
            return Some(Held { pos: shoulder + axis * 0.3, rot: turn(axis), hand: shoulder, tucked: true });
        }
        let k = b.up * b.up * (3.0 - 2.0 * b.up);
        let shielding = matches!(self.doing, Doing::Shielding(_));
        let wrestling = matches!(self.doing, Doing::Wrestling(_));
        // Out to whoever else is under it, as far as an arm goes.
        let far = flat(b.out.clamp_length_max(0.3 * h)) * 0.8;
        let raised = if wrestling { Vec3::Y * (0.6 - low) + ahead * 0.2 } else { Vec3::Y * (if shielding { 0.67 } else { 0.68 } - low) + ahead * 0.1 - right * 0.07 };
        let raised = now.pos + raised * h + far;
        let hung = now.pos + (Vec3::Y * 0.42 - right * 0.18 + ahead * 0.03) * h;
        let hand = hung.lerp(raised, k);
        let over = if b.out.length() > 0.1 { ((now.pos.xz() + b.out - raised.xz()) / (grip + RIM)).clamp_length_max(0.55) } else { Vec2::ZERO };
        let open = (Vec3::Y + flat(b.lean * if shielding { 0.4 } else { 1.0 }) + flat(over)).normalize();
        // Up from pointing at the ground, by way of straight ahead.
        let round = std::f32::consts::PI * k;
        let axis = (ahead * round.sin() - Vec3::Y * round.cos()).lerp(open, k * k * k).normalize_or(Vec3::Y);
        Some(Held { pos: hand + axis * grip, rot: turn(axis), hand, tucked: false })
    }
}

/// They have a hand on it again.
pub(super) fn regain(p: &mut Resident, item: usize) {
    p.brolly = Some(Brolly { up: 1.0, calm: CALM, ..Brolly::of(item, 0.8) });
}

/// One step of having trouble with it, or of holding it over something.
/// Returns how far down they are.
pub(super) fn step(p: &mut Resident, me: usize, a: &mut Around, dt: f32, events: &mut Vec<Event>) -> f32 {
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
                p.basket = Some(shopping::Basket::of(b.item));
                p.doing = Doing::Fumbling(0.0);
            } else if t > RIGHTED + 0.7 {
                b.calm = CALM;
                p.brolly = Some(b);
                p.doing = Doing::Walking;
            }
            0.12
        }
        Doing::Shielding(t) => {
            let r = &*a.rover;
            let lens = young::lens(r);
            let ahead = r.forward().xz().normalize_or(Vec2::NEG_Y);
            let side = ahead.perp();
            let near = if (p.at() - r.pos.xz()).dot(side) < 0.0 { -0.84 } else { 0.84 };
            let to = lens.xz() + side * near + ahead * 0.1;
            let done = t > if b.owes { OWED } else { SHIELD };
            let gone = r.vel.length() > 1.7 || r.tipped() || r.flooded || lens.xz().distance(p.at()) > PITY + 1.5;
            p.on_way += dt;
            if done || gone || p.rain < DRIZZLE * 0.4 || b.flip > 0.0 || p.cross > 0.0 || t == 0.0 && p.on_way > 14.0 {
                if done {
                    p.wave = 1.8;
                }
                b.owes &= t == 0.0;
                p.brolly = Some(b);
                p.put_off = AGAIN;
                p.path.clear();
                p.doing = Doing::Walking;
                return 0.0;
            }
            p.gaze = Some(r.pos + Vec3::Y * 0.15);
            p.hurry = 1.25;
            // Along beside it, if it goes no faster than they can.
            let there = p.walk(a.world, to, if t > 0.0 { 0.35 } else { 0.16 }, dt);
            if there {
                p.speed = 0.0;
                p.turn(heading_to(lens.xz() + ahead * 0.5 - p.at()), dt);
            }
            if there || t > 0.0 {
                if t == 0.0 {
                    events.push(Event::Umbrella(Sheltered(me)));
                }
                p.doing = Doing::Shielding(t + dt);
            }
            if there { 0.3 } else { 0.0 }
        }
        _ => 0.0,
    }
}
