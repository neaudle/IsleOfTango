//! An armful of shopping going down in the lane, as it is seen.
//!
//! The island decides and records a spill whole (`sim_core::spill`): who
//! walked into whom, what each body took, what left the arms and what
//! became of every thing. This plays it at the pace of people, whatever
//! speed the island's clock is running at: the carrier walks the last
//! steps in, the two meet, each is pushed by exactly what the island says
//! (`tumble`), and the goods leave the arms as loose bodies that fall,
//! bounce, skid and roll on the real ground. Then whoever the island says
//! stooped goes from thing to thing and picks it up, a helper hands
//! theirs over, and everyone walks back to where the island has them.
//!
//! The same module draws an armful being carried at all: the goods a
//! walker has in their arms are the units in their inventory, stacked
//! against the chest with both paws under them.
//!
//! Nothing here decides anything. A thing the island wrote off keeps
//! rolling, lies broken or goes off on the wind; a thing it says was saved
//! comes to rest within reach and is picked up by the one it names.
use crate::bridge::*;
use crate::labour::{self, Acted};
use bevy::prelude::*;
use sim_core::spill::{Fate, Shape, Spill, Why, shape};
use std::collections::HashMap;
use std::sync::Mutex;

/// Real seconds one island minute lasts while stories play.
const SECONDS_A_MINUTE: f64 = 6.;
/// Metres the carrier is seen to walk before it happens, and their pace.
const LEAD: f32 = 2.6;
const PACE: f32 = 1.3;
/// How close two bodies' middles come.
const REACH: f32 = 0.5;
/// Walking over to a thing, bending for it, and how near is near enough.
const FETCH: f32 = 1.2;
const STOOP: f32 = 1.0;
const NEAR: f32 = 0.55;
/// Handing an armful back.
const GIVE: f32 = 1.1;
const G: f32 = 9.81;
/// A spill older than this many island minutes is over, seen or not.
const STALE: f64 = 12.;
/// Goods are drawn a little over life size, to be read from a lane away.
const SIZE: f32 = 1.2;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Lying {
    /// Still in the carrier's arms.
    Held,
    /// In the air or on the ground.
    Loose,
    /// In this actor's arms (an index into the run's actors).
    Taken(usize),
    /// In pieces, split or flat, where it lies.
    Spoiled,
    /// Out of sight.
    Gone,
}

#[derive(Clone, Copy, Debug)]
struct Thing {
    item: usize,
    fate: Fate,
    shape: Shape,
    at: Vec3,
    vel: Vec3,
    turn: Quat,
    /// Radians a second about `axis` while it tumbles in the air.
    spin: f32,
    axis: Vec3,
    lying: Lying,
    /// Seconds it has lain still.
    still: f32,
    /// Seconds since it left the arms.
    out: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Phase {
    /// Walking in, or standing where they stood.
    Lead,
    /// Fighting for balance, or on the ground.
    Reel,
    /// Walking over to this thing.
    Seek(usize),
    /// Bending for it: seconds in.
    Stoop(usize, f32),
    /// Walking their armful over to the carrier, then handing it across.
    Carry,
    Give(f32),
    /// Standing by.
    Stand(f32),
    /// Walking back to where the island has them.
    Back,
    Released,
}

#[derive(Clone, Copy, Debug)]
struct Actor {
    who: usize,
    at: Vec3,
    face: Vec3,
    walking: bool,
    phase: Phase,
    /// Whether the island says they pick things up.
    picks: bool,
}

/// What a thing that came to grief leaves on the ground.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Stain {
    Preserve,
    Tomato,
    Flour,
}

#[derive(Clone)]
struct Run {
    serial: u32,
    seen: f64,
    clock: f32,
    /// When the two met, once they have.
    hit: Option<f32>,
    /// Where they meet and the way the carrier comes.
    spot: Vec3,
    along: Vec3,
    /// Downhill, as the island has it.
    fall: Vec3,
    wind: Vec3,
    why: Why,
    jolt: [f32; 2],
    down: [bool; 2],
    things: Vec<Thing>,
    actors: Vec<Actor>,
    stains: Vec<(Vec3, Stain)>,
    /// Pushes still to be given: who, the change of speed, and from where.
    pushes: Vec<(usize, Vec3, Vec3)>,
    /// Seconds this run has still to catch up, come upon late.
    behind: f32,
    done: bool,
}

static RUNS: Mutex<Option<HashMap<u32, Run>>> = Mutex::new(None);
/// A moment held for a still (`rehearse`), in seconds; none while it is
/// not a number.
static HELD: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(u32::MAX);

/// Hold every spill at this many seconds in, for a rehearsed still.
pub(crate) fn hold(seconds: f32) {
    HELD.store(seconds.to_bits(), std::sync::atomic::Ordering::Relaxed);
}

fn held() -> Option<f32> {
    let held = f32::from_bits(HELD.load(std::sync::atomic::Ordering::Relaxed));
    (!held.is_nan()).then_some(held)
}

fn mix(a: u64, b: u64) -> u64 {
    let mut x = a.wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ b.wrapping_mul(0xc2b2_ae3d_27d4_eb4f);
    x ^= x >> 29;
    x = x.wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x ^ (x >> 32)
}

/// A number from -1 to 1 that is always the same for the same thing.
fn rand(serial: u32, k: usize, salt: u64) -> f32 {
    (mix(u64::from(serial) * 977 + k as u64, salt) % 2001) as f32 / 1000. - 1.
}

fn ss(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0., 1.);
    t * t * (3. - 2. * t)
}

fn flat(v: Vec3) -> Vec3 {
    v.with_y(0.)
}

/// The ground people stand on at `p`: the land, or a road laid over it.
fn ground(feed: &Feed, p: Vec3) -> Vec3 {
    crate::roadbed::stand(feed, crate::ground_walker(feed, p))
}

/// How big a thing is: the radius it rolls or rests on.
fn radius(shape: Shape) -> f32 {
    SIZE * match shape {
        Shape::Round => 0.07,
        Shape::Sack => 0.1,
        Shape::Flat => 0.04,
        Shape::Light => 0.05,
    }
}

/// Where the `k`th thing of an armful sits, from the middle of the two
/// paws: two abreast, built up toward the chin.
fn stacked(k: usize, face: Vec3) -> Vec3 {
    let across = Vec3::new(-face.z, 0., face.x);
    let (row, side) = ((k / 2) as f32, if k % 2 == 0 { -1. } else { 1. });
    across * (side * 0.085 * SIZE) + Vec3::Y * (0.06 + row * 0.13 * SIZE) - face * (0.05 + row * 0.015)
}

/// Where the middle of someone's paws is when they hold an armful, when
/// the figure itself cannot be asked.
fn chest(at: Vec3, face: Vec3) -> Vec3 {
    at + Vec3::Y * 1.12 + face * 0.42
}

impl Run {
    fn new(feed: &Feed, s: &Spill, began: f64) -> Option<Self> {
        let poses = &feed.view.poses;
        if s.who >= poses.len() || s.other.is_some_and(|j| j >= poses.len()) {
            return None;
        }
        let place = ground(feed, crate::scene::world(s.place));
        let along = Vec3::new(s.heading[0] as f32, 0., s.heading[1] as f32).normalize_or(Vec3::X);
        let stood = |i: usize| ground(feed, crate::island_base(feed, i).0);
        // Where the two meet: the end of the lane the carrier walked,
        // which the other has just set out along the other way. They come
        // at each other a little off square, as people passing do.
        let across = Vec3::new(-along.z, 0., along.x);
        let (spot, start, their) = match s.other.filter(|_| s.why == Why::Bump) {
            Some(j) => {
                let spot = place - along * (REACH * 0.5);
                let theirs = spot + along * (LEAD + REACH) + across * 0.14;
                (spot, spot - along * LEAD, Some((j, theirs, -along, theirs)))
            }
            None => (place, place - along * LEAD, None),
        };
        let mut actors = vec![Actor {
            who: s.who,
            at: ground(feed, start),
            face: along,
            walking: true,
            phase: if s.why == Why::Bot { Phase::Reel } else { Phase::Lead },
            picks: true,
        }];
        if let Some((j, from, face, _)) = their {
            actors.push(Actor { who: j, at: ground(feed, from), face, walking: true, phase: Phase::Lead, picks: s.helped });
        } else if let Some(j) = s.other {
            // Somebody near enough to be caught at as the feet went.
            actors.push(Actor { who: j, at: stood(j), face: -along, walking: false, phase: Phase::Lead, picks: s.helped });
        }
        for &h in &s.helpers {
            if h < poses.len() && Some(h) != s.other {
                actors.push(Actor { who: h, at: stood(h), face: -along, walking: false, phase: Phase::Lead, picks: true });
            }
        }
        let things = s
            .goods
            .iter()
            .map(|g| Thing {
                item: g.item,
                fate: g.fate,
                shape: shape(&feed.data.items[g.item].key),
                at: spot,
                vel: Vec3::ZERO,
                turn: Quat::IDENTITY,
                spin: 0.,
                axis: Vec3::X,
                lying: Lying::Held,
                still: 0.,
                out: 0.,
            })
            .collect();
        // Downhill is back the way they came if the lane rose under them.
        let fall = if s.grade >= 0. { -along } else { along };
        let blow = crate::water::wind_kmh(feed) / 3.6;
        let bearing = rand(s.serial, 0, 91) * 3.1;
        let mut run = Run {
            serial: s.serial,
            seen: began,
            clock: 0.,
            hit: None,
            spot,
            along,
            fall,
            wind: Vec3::new(bearing.cos(), 0., bearing.sin()) * blow.max(4.),
            why: s.why,
            jolt: s.jolt,
            down: s.down,
            things,
            actors,
            stains: vec![],
            pushes: vec![],
            behind: 0.,
            done: false,
        };
        if s.why == Why::Bot {
            run.strike(feed);
        }
        Some(run)
    }

    /// Where an actor's armful sits this frame, by the things in it.
    fn arms(&self, k: usize) -> Vec3 {
        let a = &self.actors[k];
        chest(a.at, a.face)
    }

    /// The two meet: each takes what the island says, and the arms open.
    fn strike(&mut self, feed: &Feed) {
        self.hit = Some(self.clock);
        if self.why != Why::Bot {
            let who = self.actors[0].who;
            // The carrier is thrown back the way they came (or, on ice,
            // sits down behind their own feet); the other, the way the
            // carrier was going.
            let pushes: Vec<(usize, Vec3, bool, f32)> = self
                .actors
                .iter()
                .take(2)
                .enumerate()
                .map(|(k, a)| {
                    let way = if k == 0 { -self.along } else { (flat(a.at - self.actors[0].at)).normalize_or(self.along) };
                    (a.who, way, self.down[k], self.jolt[k])
                })
                .collect();
            for (k, (i, way, down, jolt)) in pushes.into_iter().enumerate() {
                if jolt <= 0. || (k == 1 && flat(self.actors[1].at - self.actors[0].at).length() > 1.6) {
                    continue;
                }
                // The island has said whether this puts them down; the
                // push is made hard or soft enough to agree.
                let mut dv = way * jolt;
                for _ in 0..12 {
                    if crate::tumble::would_fall(feed, i, dv) == down {
                        break;
                    }
                    dv *= if down { 1.2 } else { 0.82 };
                }
                let from = if i == who { self.spot + self.along } else { self.actors[0].at };
                self.pushes.push((i, dv, from));
            }
        }
        // Everything out of the arms at once, each its own way.
        let (from, face) = (self.arms(0), self.actors[0].face);
        let across = Vec3::new(-face.z, 0., face.x);
        let carry = if self.down[0] { 0.4 } else { 1. };
        for (k, t) in self.things.iter_mut().enumerate() {
            let r = |salt: u64| rand(self.serial, k, salt);
            t.at = from + stacked(k, face);
            t.vel = face * (carry * (0.9 + 0.9 * r(1).abs())) + across * (1.3 * r(2)) + Vec3::Y * (1.6 + 1.1 * r(3).abs());
            t.axis = Vec3::new(r(4), r(5) * 0.4, r(6)).normalize_or(Vec3::X);
            t.spin = 5. + 6. * r(7).abs();
            t.lying = Lying::Loose;
        }
    }

    /// One step of the goods: flight, the ground, and what each then does.
    fn tumble(&mut self, feed: &Feed, h: f32) {
        let spot = self.spot;
        // A height to ask the ground from: a thing in the air is still over the lane.
        let level = spot.y;
        for k in 0..self.things.len() {
            let t = &mut self.things[k];
            if t.lying != Lying::Loose {
                continue;
            }
            t.out += h;
            let r = radius(t.shape);
            let floor = ground(feed, t.at.with_y(level)).y + r;
            let airborne = t.at.y > floor + 0.004 || t.vel.y > 0.3;
            if airborne {
                t.vel.y -= G * h;
                if t.fate == Fate::Blown && t.out > 0.25 {
                    // Next to no weight: the wind has it before it lands.
                    t.vel += (self.wind + Vec3::Y * 11. - t.vel * 0.9) * h;
                }
                t.at += t.vel * h;
                t.turn = Quat::from_axis_angle(t.axis, t.spin * h) * t.turn;
                let floor = ground(feed, t.at.with_y(level)).y + r;
                if t.at.y <= floor && t.vel.y < 0. {
                    t.at.y = floor;
                    let hard = -t.vel.y;
                    match t.fate {
                        Fate::Broke if hard > 1. => {
                            let stain = if feed.data.items[t.item].key == "ripe-tomatoes" { Stain::Tomato } else { Stain::Preserve };
                            self.stains.push((t.at.with_y(floor - r), stain));
                            t.lying = Lying::Spoiled;
                            t.vel = Vec3::ZERO;
                            continue;
                        }
                        Fate::Trodden => {
                            // It lies where it fell until a foot finds it.
                            t.lying = Lying::Spoiled;
                            t.vel = Vec3::ZERO;
                            t.turn = Quat::IDENTITY;
                            continue;
                        }
                        Fate::Burst if hard > 1. => {
                            self.stains.push((t.at.with_y(floor - r), Stain::Flour));
                            t.lying = Lying::Spoiled;
                            t.vel = Vec3::ZERO;
                            t.turn = Quat::from_rotation_z(1.45);
                            continue;
                        }
                        _ => {}
                    }
                    let (bounce, grip) = match t.shape {
                        Shape::Round => (0.38, 0.8),
                        Shape::Sack => (0.04, 0.25),
                        Shape::Flat => (0.16, 0.5),
                        Shape::Light => (0.1, 0.4),
                    };
                    t.vel.y = if hard > 0.7 { hard * bounce } else { 0. };
                    t.vel.x *= grip;
                    t.vel.z *= grip;
                    t.spin *= 0.5;
                }
                if t.fate == Fate::Blown && t.out > 5. {
                    t.lying = Lying::Gone;
                }
                continue;
            }
            // On the ground. The slope under it, from the ground itself.
            t.at.y = floor;
            t.vel.y = 0.;
            let e = 0.35;
            let lift = |d: Vec3| ground(feed, (t.at + d).with_y(level)).y;
            let slope = Vec3::new(lift(Vec3::X * e) - lift(-Vec3::X * e), 0., lift(Vec3::Z * e) - lift(-Vec3::Z * e)) / (2. * e);
            let speed = t.vel.length();
            let away = flat(t.at - spot);
            match (t.shape, t.fate) {
                (Shape::Round, Fate::Rolled) => {
                    // The lane takes it: the real slope, and at least the
                    // fall the island measured along the way they came.
                    let pull = -slope * G * 0.7 + self.fall * 0.9;
                    t.vel += (pull - t.vel * 0.12) * h;
                }
                (Shape::Round, _) => {
                    // Rolls a little and is stopped by the ruts before it
                    // gets out of reach.
                    let drag = 1.1 + 2.5 * ss(1.6, 3.2, away.length());
                    t.vel += -slope * G * 0.25 * h;
                    let slowed = (speed - drag * h).max(0.);
                    t.vel = t.vel.normalize_or_zero() * slowed;
                }
                _ => {
                    let slowed = (speed - 4.5 * h).max(0.);
                    t.vel = t.vel.normalize_or_zero() * slowed;
                }
            }
            let step = flat(t.vel) * h;
            t.at += step;
            if t.shape == Shape::Round && step.length_squared() > 0. {
                let axle = Vec3::Y.cross(step.normalize());
                t.turn = Quat::from_axis_angle(axle, step.length() / r) * t.turn;
            }
            t.still = if t.vel.length() < 0.05 { t.still + h } else { 0. };
            if t.fate == Fate::Rolled && (away.length() > 24. || t.out > 16.) {
                t.lying = Lying::Gone;
            }
        }
    }

    /// The thing this actor goes for next: the nearest of the ones the
    /// island says they picked up, once it has stopped moving.
    fn next_for(&self, k: usize) -> Option<usize> {
        let who = self.actors[k].who;
        let at = self.actors[k].at;
        self.things
            .iter()
            .enumerate()
            .filter(|(_, t)| t.lying == Lying::Loose && t.fate == Fate::Saved(who))
            .filter(|(_, t)| t.still > 0.25 || t.out > 3.5)
            .min_by(|a, b| a.1.at.distance_squared(at).total_cmp(&b.1.at.distance_squared(at)))
            .map(|(n, _)| n)
    }

    fn waiting_for(&self, k: usize) -> bool {
        let who = self.actors[k].who;
        self.things.iter().any(|t| t.lying == Lying::Loose && t.fate == Fate::Saved(who))
    }

    fn walk(&mut self, feed: &Feed, k: usize, to: Vec3, pace: f32, stop: f32, h: f32) -> bool {
        let a = &mut self.actors[k];
        let gap = flat(to - a.at);
        let far = gap.length();
        if far <= stop + 0.02 {
            a.walking = false;
            return true;
        }
        let way = gap / far;
        a.face = way;
        a.at = ground(feed, a.at + way * (pace * h).min(far - stop));
        a.walking = true;
        false
    }

    /// One step of the people in it.
    fn people(&mut self, feed: &Feed, h: f32) {
        // The carrier comes in, and the two meet.
        if self.hit.is_none() {
            let to = self.spot;
            let arrived = self.walk(feed, 0, to, PACE, 0.02, h);
            if self.actors.len() > 1 && self.actors[1].walking {
                let far = flat(self.spot - self.actors[0].at).length();
                let across = Vec3::new(-self.along.z, 0., self.along.x);
                let theirs = self.spot + self.along * (REACH + far) + across * 0.14;
                self.actors[1].at = ground(feed, theirs);
            }
            if arrived {
                self.strike(feed);
                for a in &mut self.actors {
                    a.walking = false;
                    if a.phase == Phase::Lead {
                        a.phase = Phase::Reel;
                    }
                }
            }
            return;
        }
        let since = self.clock - self.hit.unwrap_or(0.);
        let carrier = self.actors[0].at;
        for k in 0..self.actors.len() {
            let who = self.actors[k].who;
            match self.actors[k].phase {
                Phase::Lead | Phase::Released => {}
                Phase::Reel => {
                    // Wherever the push takes them is where they now are.
                    if let Some(b) = crate::tumble::body(feed, who) {
                        let root = b.root();
                        self.actors[k].at = Vec3::new(root.x, self.actors[k].at.y, root.y);
                    }
                    let steady = !crate::tumble::busy(feed, who);
                    if steady && since > if k == 0 { 1.4 } else { 1.9 + 0.5 * k as f32 } {
                        self.actors[k].phase = if self.actors[k].picks { Phase::Stand(0.) } else { Phase::Stand(-3.) };
                        if k > 0 {
                            self.actors[k].face = flat(carrier - self.actors[k].at).normalize_or(self.actors[k].face);
                        }
                    }
                }
                Phase::Stand(t) => {
                    self.actors[k].phase = Phase::Stand(t + h);
                    self.actors[k].walking = false;
                    if !self.actors[k].picks {
                        // Watches a moment, and goes back to their own day.
                        if t >= 0. {
                            self.actors[k].phase = Phase::Back;
                        }
                    } else if let Some(n) = self.next_for(k) {
                        self.actors[k].phase = Phase::Seek(n);
                    } else if !self.waiting_for(k) {
                        let holding = self.things.iter().any(|t| t.lying == Lying::Taken(k));
                        let others = (1..self.actors.len()).any(|j| {
                            self.actors[j].picks && !matches!(self.actors[j].phase, Phase::Back | Phase::Released)
                        });
                        if k > 0 && holding {
                            self.actors[k].phase = Phase::Carry;
                        } else if k > 0 || (!others && t > 0.6) {
                            self.actors[k].phase = Phase::Back;
                        } else if let Some(j) = (1..self.actors.len()).find(|&j| self.actors[j].picks) {
                            self.actors[k].face = flat(self.actors[j].at - self.actors[k].at).normalize_or(self.actors[k].face);
                        }
                    }
                }
                Phase::Seek(n) => {
                    if self.things[n].lying != Lying::Loose {
                        self.actors[k].phase = Phase::Stand(0.);
                    } else if self.walk(feed, k, self.things[n].at, FETCH, NEAR, h) {
                        self.actors[k].phase = Phase::Stoop(n, 0.);
                    }
                }
                Phase::Stoop(n, t) => {
                    let t = t + h;
                    self.actors[k].phase = Phase::Stoop(n, t);
                    if t > STOOP * 0.55 && self.things[n].lying == Lying::Loose {
                        self.things[n].lying = Lying::Taken(k);
                    }
                    if t >= STOOP {
                        self.actors[k].phase = Phase::Stand(0.);
                    }
                }
                Phase::Carry => {
                    if self.walk(feed, k, carrier, FETCH, 0.95, h) {
                        self.actors[k].phase = Phase::Give(0.);
                    }
                }
                Phase::Give(t) => {
                    let t = t + h;
                    self.actors[k].phase = Phase::Give(t);
                    self.actors[k].face = flat(carrier - self.actors[k].at).normalize_or(self.actors[k].face);
                    if matches!(self.actors[0].phase, Phase::Stand(_)) {
                        self.actors[0].face = -self.actors[k].face;
                    }
                    if t > GIVE * 0.6 {
                        for thing in &mut self.things {
                            if thing.lying == Lying::Taken(k) {
                                thing.lying = Lying::Taken(0);
                            }
                        }
                    }
                    if t >= GIVE {
                        self.actors[k].phase = Phase::Stand(0.);
                    }
                }
                Phase::Back => {
                    // The island has had them walking on all this while:
                    // they go after where it has them, at the rate the
                    // island's clock is running.
                    let (home, heading, _) = crate::island_base(feed, who);
                    let far = flat(home - self.actors[k].at).length();
                    let rate = match feed.view.speed {
                        0 | u32::MAX => 1.,
                        speed => speed.min(20) as f32,
                    };
                    let pace = if far > 8. { 2.4 } else { 1.4 } * rate;
                    if self.walk(feed, k, home, pace, 0.2, h) {
                        if let Some(heading) = heading {
                            self.actors[k].face = Vec3::new(heading.cos() as f32, 0., heading.sin() as f32);
                        }
                        self.actors[k].phase = Phase::Released;
                    }
                }
            }
        }
        self.done = self.actors.iter().all(|a| a.phase == Phase::Released);
    }

    fn step(&mut self, feed: &Feed, dt: f32) {
        let n = (dt * 120.).ceil().max(1.) as usize;
        let h = dt / n as f32;
        for _ in 0..n {
            self.clock += h;
            self.tumble(feed, h);
            self.people(feed, h);
        }
    }

    fn actor(&self, who: usize) -> Option<(usize, &Actor)> {
        self.actors.iter().enumerate().find(|(_, a)| a.who == who && a.phase != Phase::Released)
    }
}

/// Play every spill the island has under way. Runs before anything asks
/// where anybody is.
pub fn run(feed: Res<Feed>) {
    play(&feed);
}

fn play(feed: &Feed) {
    let speed = feed.view.speed;
    let now = crate::tempo::seconds();
    let clock = feed.view.visual_time();
    let spills = &feed.view.spills;
    let frozen = held().is_some();
    let mut first = true;
    // Nothing that asks where anybody is may be called with the runs held,
    // since the answer is in them: pushes are given between passes.
    loop {
        let mut pushes = vec![];
        let mut more = false;
        let h = 1. / 60.;
        {
            let Ok(mut runs) = RUNS.lock() else { return };
            let runs = runs.get_or_insert_with(HashMap::new);
            if speed != u32::MAX && speed > 20 {
                runs.clear();
                return;
            }
            if first {
                runs.retain(|serial, _| spills.iter().any(|s| s.serial == *serial));
            }
            for s in spills.iter() {
                let age = clock - s.at as f64;
                if age < 0. {
                    // A scene being shown again from before it happened.
                    runs.remove(&s.serial);
                    continue;
                }
                if !runs.contains_key(&s.serial) {
                    if age > STALE || now == 0. && !frozen {
                        continue;
                    }
                    let Some(mut run) = Run::new(feed, s, now) else { continue };
                    // Come upon late, it is as far along as it would be.
                    run.behind = held().unwrap_or((age * SECONDS_A_MINUTE) as f32).min(90.);
                    runs.insert(s.serial, run);
                }
                let run = runs.get_mut(&s.serial).unwrap();
                if run.behind > 0. {
                    let step = run.behind.min(h);
                    run.step(feed, step);
                    run.behind -= step;
                    more |= run.behind > 0.;
                    run.seen = now;
                } else if first && !run.done && !frozen && speed != u32::MAX && speed != 0 {
                    let dt = ((now - run.seen) as f32).clamp(0., 0.1);
                    run.step(feed, dt);
                    run.seen = now;
                } else {
                    run.seen = now;
                }
                pushes.append(&mut run.pushes);
            }
        }
        for (who, dv, from) in pushes {
            crate::tumble::push(feed, who, dv, from);
        }
        if !more {
            break;
        }
        if frozen {
            crate::tumble::advance(feed, h);
        }
        first = false;
    }
}

/// Where someone in a spill is, the way they face (the island's
/// convention) and whether they are walking; `base_pose` asks first.
pub fn pose(_feed: &Feed, i: usize) -> Option<(Vec3, Option<f64>, bool)> {
    let runs = RUNS.lock().ok()?;
    let runs = runs.as_ref()?;
    runs.values().filter(|r| !r.done).find_map(|r| {
        let (k, a) = r.actor(i)?;
        // Someone standing where the island has them is left to it until
        // they are walked into.
        if a.phase == Phase::Lead && k > 0 && !a.walking {
            return None;
        }
        Some((a.at, Some(f64::from(a.face.z.atan2(a.face.x))), a.walking))
    })
}

/// The units a walker has in their arms, if they are out with an armful.
fn carried(feed: &Feed, i: usize) -> Option<&[usize]> {
    let a = feed.view.poses.get(i)?;
    if a.seat.is_some() || a.chore.is_some() || a.duty.is_some() || a.voyage.is_some() {
        return None;
    }
    if !matches!(a.act, sim_core::Act::Travel | sim_core::Act::Wait | sim_core::Act::Talk) {
        return None;
    }
    feed.view.armfuls.iter().find(|(who, _)| *who == i).map(|(_, units)| units.as_slice())
}

/// How many things this resident has against their chest this frame.
fn in_arms(feed: &Feed, i: usize) -> usize {
    let Ok(runs) = RUNS.lock() else { return 0 };
    match runs.as_ref() {
        Some(runs) => in_arms_of(feed, runs, i),
        None => carried(feed, i).map_or(0, <[usize]>::len),
    }
}

fn in_arms_of(feed: &Feed, runs: &HashMap<u32, Run>, i: usize) -> usize {
    let own = carried(feed, i).map_or(0, <[usize]>::len);
    for r in runs.values().filter(|r| !r.done) {
        if let Some((k, _)) = r.actor(i) {
            let taken = r.things.iter().filter(|t| t.lying == Lying::Taken(k)).count();
            if k > 0 {
                return taken;
            }
            // The carrier still has what never fell, under whatever of
            // the rest is in their arms now.
            let fell = r.things.iter().filter(|t| matches!(t.fate, Fate::Saved(_))).count();
            let held = r.things.iter().filter(|t| t.lying == Lying::Held).count();
            return own.saturating_sub(fell) + held + taken;
        }
    }
    own
}

/// Both paws under an armful, in `labour`'s hand places.
const HUG: [Vec3; 2] = [Vec3::new(-0.17, -0.66, 0.4), Vec3::new(0.17, -0.66, 0.4)];
const LOOSE: Vec3 = Vec3::new(-0.4, -0.92, 0.04);
const REACHED: Vec3 = Vec3::new(0.3, -2.2, 0.42);

/// What the back and arms of someone carrying, dropping or picking up are
/// doing this frame.
pub fn body(feed: &Feed, i: usize) -> Option<Acted> {
    if crate::tumble::busy(feed, i) {
        return None;
    }
    let person = &feed.data.people[i];
    if person.machine.is_some() || crate::figure::resident_kind(&feed.data, person) == crate::figure::FigureKind::Dragon {
        return None;
    }
    let full = in_arms(feed, i) > 0;
    let phase = RUNS.lock().ok().and_then(|runs| {
        runs.as_ref()?.values().filter(|r| !r.done).find_map(|r| r.actor(i).map(|(_, a)| a.phase))
    });
    let hug = |k: usize| if full { HUG[k] } else if k == 0 { LOOSE } else { Vec3::new(-LOOSE.x, LOOSE.y, LOOSE.z) };
    match phase {
        Some(Phase::Stoop(_, t)) => {
            let f = ss(0., 0.5, t / STOOP) * (1. - ss(0.72, 1., t / STOOP));
            // One paw goes down for it; the other keeps what it has.
            Some(labour::posed(0.86 * f, 0., hug(0), hug(1).lerp(REACHED, f)))
        }
        Some(Phase::Give(t)) => {
            let f = ss(0., 0.4, t / GIVE) * (1. - ss(0.7, 1., t / GIVE));
            let out = Vec3::new(0., 0.05, 0.25) * f;
            Some(labour::posed(0.12 * f, 0., HUG[0] + out, HUG[1] + out))
        }
        _ if full => {
            // The load rides a little on each step.
            let step = (crate::tempo::seconds() as f32 * 5.4 + i as f32).sin() * 0.012;
            Some(labour::posed(-0.05, 0., HUG[0] + Vec3::Y * step, HUG[1] - Vec3::Y * step))
        }
        _ => None,
    }
}

/// What is going on, in a line for under the picture.
pub fn caption(feed: &Feed, i: usize) -> Option<String> {
    let runs = RUNS.lock().ok()?;
    let r = runs.as_ref()?.values().filter(|r| !r.done).find(|r| r.actor(i).is_some())?;
    let first = |who: usize| feed.data.people[who].name.split_whitespace().next().unwrap_or("").to_owned();
    let who = first(r.actors[0].who);
    let loose = r.things.iter().filter(|t| t.lying == Lying::Loose && matches!(t.fate, Fate::Saved(_))).count();
    let rolling = r.things.iter().any(|t| t.lying == Lying::Loose && t.fate == Fate::Rolled);
    Some(match r.hit {
        None => format!("{who} is coming home with an armful."),
        Some(hit) if r.clock - hit < 2.2 => format!("{who}'s shopping is all over the road."),
        Some(_) if rolling => "One of them is still going.".to_string(),
        Some(_) if loose > 0 => {
            let pickers = r.actors.iter().filter(|a| a.picks).count();
            if pickers > 1 {
                format!("{who} and {} pick it up.", first(r.actors.iter().skip(1).find(|a| a.picks)?.who))
            } else {
                format!("{who} picks it up alone.")
            }
        }
        Some(_) => format!("{who} has it all back."),
    })
}

/// The middle of a spill under way nearest `aim`, where it happens and
/// the way the carrier came, with who is in it.
pub fn nearest(feed: &Feed, aim: Vec3) -> Option<(usize, Option<usize>, Vec3, Vec3)> {
    let _ = feed;
    let runs = RUNS.lock().ok()?;
    runs.as_ref()?
        .values()
        .min_by(|a, b| a.spot.distance_squared(aim).total_cmp(&b.spot.distance_squared(aim)))
        .map(|r| (r.actors[0].who, r.actors.get(1).map(|a| a.who), r.spot, r.along))
}

/// A line for the rehearsal's log: where each run has got to.
pub fn report() -> String {
    let Ok(runs) = RUNS.lock() else { return String::new() };
    let Some(runs) = runs.as_ref() else { return "no spill is being played".into() };
    runs.values()
        .map(|r| {
            format!(
                "spill {} at {:.1}s (met at {:?}): {:?}; things {:?}",
                r.serial,
                r.clock,
                r.hit,
                r.actors.iter().map(|a| (a.who, a.phase)).collect::<Vec<_>>(),
                r.things.iter().map(|t| (t.lying, t.fate)).collect::<Vec<_>>()
            )
        })
        .collect::<Vec<_>>()
        .join("; ")
}

/// A thing of a spill, or of an armful being carried.
#[derive(Component, Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Piece {
    /// The `n`th thing of spill `serial`.
    Fallen(u32, usize),
    /// The `n`th thing in this walker's arms, and which item it is.
    Carried(usize, usize, usize),
    /// What a spoiled thing left on the ground.
    Mark(u32, usize),
}

const MODELS: [(&str, &str); 12] = [
    ("potato-flour", "models/tango/food/rye_flour.glb#Scene0"),
    ("coarse-salt", "models/tango/food/coarse_salt.glb#Scene0"),
    ("berry-preserve", "models/tango/food/berry_preserve.glb#Scene0"),
    ("smoked-fish", "models/tango/food/smoked_fish.glb#Scene0"),
    ("dried-kelp", "models/tango/food/dried_kelp.glb#Scene0"),
    ("rice", "models/tango/food/rice.glb#Scene0"),
    ("luncheon-meat", "models/tango/food/luncheon_meat.glb#Scene0"),
    ("stove-wood", "models/tango/goods/stove_wood.glb#Scene0"),
    ("lye-soap", "models/tango/goods/lye_soap.glb#Scene0"),
    ("tarred-twine", "models/tango/goods/tarred_twine.glb#Scene0"),
    ("tool-oil", "models/tango/goods/tool_oil.glb#Scene0"),
    ("salad-greens", "models/tango/food/meal_greens.glb#Scene0"),
];

/// How much smaller than its shelf model a thing is drawn in the arms:
/// a sack that stands at the knee is carried as a bag.
fn carried_scale(key: &str) -> f32 {
    SIZE * match key {
        "rice" => 0.22,
        "potato-flour" | "coarse-salt" => 0.36,
        "lye-soap" => 0.45,
        "stove-wood" => 0.5,
        "dried-kelp" | "smoked-fish" => 0.6,
        "salad-greens" => 0.5,
        _ => 0.8,
    }
}

#[derive(Default)]
pub struct Stock {
    ball: Option<Handle<Mesh>>,
    disc: Option<Handle<Mesh>>,
    paints: HashMap<u32, Handle<StandardMaterial>>,
}

/// Draw every armful and every spill: what is in the arms, what is in the
/// air or lying in the road, and what a broken thing left there.
#[allow(clippy::too_many_arguments)]
pub fn loads(
    mut commands: Commands,
    feed: Res<Feed>,
    server: Res<AssetServer>,
    mut pieces: Query<(Entity, &Piece, &mut Transform, &mut Visibility)>,
    right: Query<(&crate::activity::Grip, &GlobalTransform)>,
    left: Query<(&crate::household_goods::LeftHouseholdGrip, &GlobalTransform)>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut stock: Local<Stock>,
) {
    // A copy, so that asking where anybody stands (which asks the runs)
    // is never done with them held.
    let runs: HashMap<u32, Run> = RUNS.lock().ok().and_then(|runs| runs.clone()).unwrap_or_default();
    let runs = &runs;
    // Where the middle of someone's two paws is, and the way they face.
    let paws = |who: usize, at: Vec3, face: Vec3| {
        let r = right.iter().find(|(g, _)| g.0 == who).map(|(_, t)| t.translation());
        let l = left.iter().find(|(g, _)| g.0 == who).map(|(_, t)| t.translation());
        match (l, r) {
            (Some(l), Some(r)) if l.distance(r) < 0.9 && l.midpoint(r).distance(chest(at, face)) < 0.9 => l.midpoint(r),
            _ => chest(at, face),
        }
    };
    let mut want: HashMap<Piece, (usize, Transform, bool)> = HashMap::new();
    let mut in_run: Vec<usize> = vec![];
    for r in runs.values() {
        // What each actor has against their chest, bottom first.
        let mut held: Vec<usize> = vec![0; r.actors.len()];
        let carrier = &r.actors[0];
        let kept = if r.done { 0 } else { in_arms_of(&feed, runs, carrier.who) };
        let fallen_in_arms = r.things.iter().filter(|t| matches!(t.lying, Lying::Held | Lying::Taken(0))).count();
        // Things that never fell stay at the bottom of the carrier's pile.
        held[0] = kept.saturating_sub(fallen_in_arms);
        if !r.done {
            in_run.extend(r.actors.iter().filter(|a| a.phase != Phase::Released).map(|a| a.who));
            if let Some(units) = carried(&feed, carrier.who) {
                let base = paws(carrier.who, carrier.at, carrier.face);
                for (n, &item) in units.iter().take(held[0]).enumerate() {
                    let at = base + stacked(n, carrier.face);
                    let turn = Quat::from_rotation_y(-carrier.face.z.atan2(carrier.face.x) + n as f32 * 1.7);
                    let scale = Vec3::splat(carried_scale(&feed.data.items[item].key));
                    want.insert(Piece::Carried(carrier.who, n, item), (item, Transform::from_translation(at).with_rotation(turn).with_scale(scale), true));
                }
            }
        }
        for (n, t) in r.things.iter().enumerate() {
            let key = &feed.data.items[t.item].key;
            let shown = !matches!(t.lying, Lying::Gone) && !(t.lying == Lying::Spoiled && t.fate == Fate::Broke) && !r.done;
            let tr = match t.lying {
                Lying::Held | Lying::Taken(_) => {
                    let k = if let Lying::Taken(k) = t.lying { k } else { 0 };
                    let a = &r.actors[k];
                    let slot = held[k];
                    held[k] += 1;
                    let base = paws(a.who, a.at, a.face);
                    // Mid-stoop, the thing comes up with the paw.
                    let lift = match a.phase {
                        Phase::Stoop(m, s) if m == n => ss(0.55, 1., s / STOOP),
                        _ => 1.,
                    };
                    let up = base + stacked(slot, a.face);
                    let at = t.at.lerp(up, lift);
                    Transform::from_translation(at)
                        .with_rotation(Quat::from_rotation_y(-a.face.z.atan2(a.face.x) + n as f32 * 1.7))
                        .with_scale(Vec3::splat(carried_scale(key)))
                }
                _ => Transform::from_translation(t.at - Vec3::Y * radius(t.shape) * if t.shape == Shape::Round { 0. } else { 1. })
                    .with_rotation(t.turn)
                    .with_scale(Vec3::splat(carried_scale(key))),
            };
            want.insert(Piece::Fallen(r.serial, n), (t.item, tr, shown));
        }
        for (n, (at, _)) in r.stains.iter().enumerate() {
            want.insert(Piece::Mark(r.serial, n), (0, Transform::from_translation(*at + Vec3::Y * 0.012), true));
        }
    }
    // Everyone else out with an armful.
    for (who, units) in &feed.view.armfuls {
        if in_run.contains(who) || carried(&feed, *who).is_none() {
            continue;
        }
        let (at, heading, _) = crate::sample_pose(&feed, *who);
        let Some(heading) = heading else { continue };
        let face = Vec3::new(heading.cos() as f32, 0., heading.sin() as f32);
        let base = paws(*who, at, face);
        for (n, &item) in units.iter().enumerate() {
            let key = &feed.data.items[item].key;
            let tr = Transform::from_translation(base + stacked(n, face))
                .with_rotation(Quat::from_rotation_y(-heading as f32 + n as f32 * 1.7))
                .with_scale(Vec3::splat(carried_scale(key)));
            want.insert(Piece::Carried(*who, n, item), (item, tr, true));
        }
    }
    for (entity, piece, mut tr, mut vis) in &mut pieces {
        match want.remove(piece) {
            Some((_, to, shown)) => {
                if matches!(piece, Piece::Mark(..)) {
                    tr.translation = to.translation;
                } else {
                    *tr = to;
                }
                *vis = if shown { Visibility::Visible } else { Visibility::Hidden };
            }
            None => commands.entity(entity).despawn(),
        }
    }
    for (piece, (item, tr, shown)) in want {
        let vis = if shown { Visibility::Visible } else { Visibility::Hidden };
        if let Piece::Mark(serial, n) = piece {
            let Some(&(_, stain)) = runs.get(&serial).and_then(|r| r.stains.get(n)) else { continue };
            let (colour, wide) = match stain {
                Stain::Preserve => (0x6a1230, 0.2),
                Stain::Tomato => (0xb22a1c, 0.1),
                Stain::Flour => (0xe9e2cf, 0.34),
            };
            let disc = stock.disc.get_or_insert_with(|| meshes.add(Cylinder::new(1., 0.01))).clone();
            let ball = stock.ball.get_or_insert_with(|| meshes.add(Sphere::new(1.))).clone();
            let mut paint = |colour: u32, rough: f32| {
                stock
                    .paints
                    .entry(colour)
                    .or_insert_with(|| {
                        materials.add(StandardMaterial {
                            base_color: Color::srgb_u8((colour >> 16) as u8, (colour >> 8) as u8, colour as u8),
                            perceptual_roughness: rough,
                            ..default()
                        })
                    })
                    .clone()
            };
            let (main, glass) = (paint(colour, if stain == Stain::Flour { 0.95 } else { 0.35 }), paint(0xcfe0d6, 0.2));
            commands.spawn((piece, tr, vis)).with_children(|c| {
                // A splash with lobes, not a coin.
                for k in 0..5 {
                    let turn = k as f32 * 1.9 + serial as f32;
                    let out = if k == 0 { 0. } else { wide * 0.7 };
                    let size = if k == 0 { wide } else { wide * (0.35 + 0.12 * (k % 3) as f32) };
                    c.spawn((
                        Mesh3d(disc.clone()),
                        MeshMaterial3d(main.clone()),
                        Transform::from_xyz(turn.cos() * out, k as f32 * 0.001, turn.sin() * out).with_scale(Vec3::new(size, 1., size * 0.8)),
                    ));
                }
                if stain == Stain::Preserve {
                    // What is left of the jar.
                    for k in 0..4 {
                        let turn = k as f32 * 1.4 + 0.6;
                        c.spawn((
                            Mesh3d(ball.clone()),
                            MeshMaterial3d(glass.clone()),
                            Transform::from_xyz(turn.cos() * 0.09, 0.02, turn.sin() * 0.09).with_scale(Vec3::new(0.035, 0.012, 0.02)),
                        ));
                    }
                }
            });
            continue;
        }
        let key = feed.data.items[item].key.as_str();
        match MODELS.iter().find(|(k, _)| *k == key) {
            Some((_, path)) => {
                commands.spawn((piece, SceneRoot(server.load(*path)), tr, vis));
            }
            None => {
                // A tomato, a bunch of basil: a small round thing of its
                // own colour.
                let colour = if key == "ripe-tomatoes" { 0xc8321e } else { 0x4f7a3a };
                let ball = stock.ball.get_or_insert_with(|| meshes.add(Sphere::new(1.))).clone();
                let paint = stock
                    .paints
                    .entry(colour)
                    .or_insert_with(|| {
                        materials.add(StandardMaterial {
                            base_color: Color::srgb_u8((colour >> 16) as u8, (colour >> 8) as u8, colour as u8),
                            perceptual_roughness: 0.5,
                            ..default()
                        })
                    })
                    .clone();
                commands.spawn((piece, tr, vis)).with_children(|c| {
                    c.spawn((Mesh3d(ball), MeshMaterial3d(paint), Transform::from_scale(Vec3::splat(0.055))));
                });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_armful_is_built_two_abreast_toward_the_chin() {
        let face = Vec3::X;
        let (a, b, c) = (stacked(0, face), stacked(1, face), stacked(2, face));
        assert!((a.z + b.z).abs() < 1e-5 && a.z != b.z, "side by side");
        assert!(c.y > a.y + 0.1 && (c.z - a.z).abs() < 1e-5, "the third on top of the first");
        // Higher things lean back against the chest.
        assert!(stacked(6, face).x < a.x);
    }

    /// The game's own island just after a spill, played to held moments
    /// the way a rehearsed still is: the things go down, whoever is to
    /// pick them up does, and everybody is given back to the island.
    #[test]
    fn a_spill_is_played_through_to_the_last_thing_picked_up() {
        let feed = Feed::from_sim(42, sim_core::Sim::new(42, sim_core::EVERYONE), 3620);
        // The island's days may be rearranged under this; then there is
        // nothing here to play.
        let Some(s) = feed.view.spills.iter().find(|s| s.closed.is_none()).cloned() else { return };
        let played = |seconds: f32| {
            if let Ok(mut runs) = RUNS.lock() {
                *runs = None;
            }
            crate::tumble::clear(&feed);
            hold(seconds);
            play(&feed);
            let runs = RUNS.lock().unwrap();
            runs.as_ref().and_then(|runs| runs.get(&s.serial).cloned()).expect("the spill is being played")
        };
        let early = played(0.5);
        assert!(early.hit.is_none() && early.things.iter().all(|t| t.lying == Lying::Held), "{}", report());
        let late = played(40.);
        hold(f32::NAN);
        assert!(late.hit.is_some());
        assert!(late.actors.iter().all(|a| a.phase == Phase::Released), "{:?}", late.actors.iter().map(|a| a.phase).collect::<Vec<_>>());
        for t in &late.things {
            match t.fate {
                Fate::Saved(_) => assert_eq!(t.lying, Lying::Taken(0), "what was saved is back in the carrier's arms"),
                _ => assert!(matches!(t.lying, Lying::Spoiled | Lying::Gone), "{:?} {:?}", t.fate, t.lying),
            }
        }
    }

    #[test]
    fn the_same_spill_throws_its_things_the_same_way() {
        assert_eq!(rand(7, 2, 1), rand(7, 2, 1));
        assert_ne!(rand(7, 2, 1), rand(7, 3, 1));
        assert!((0..200).all(|k| rand(3, k, 5).abs() <= 1.));
    }
}
