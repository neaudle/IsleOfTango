// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Paint. It is in open tins that stand about, and it gets out of them the way it would:
//! tip one and it pours, knock one or throw it and it goes everywhere. From there it is one rule.
//! Whatever is where it lands has it on, and whatever goes through it while it is wet takes some along:
//! wheels and feet print it on the ground, and a rover going fast through it is splashed up the side.
//!
//! On the ground it is in `marks.rs`, where weather wears it off. Deep water has it off a machine, and
//! anybody who has it on them washes at home.
//!
//! An empty tin is stood back full where it came from, once nobody is there to see it.

use crate::cargo::{Item, ItemKind};
use crate::game::{Game, TIME_RATE};
use crate::noise::{hash2, noise, rand01};
use crate::rover::{Rover, STEP};
use crate::world::{Look, World};
use glam::{Vec2, Vec3, Vec3Swizzles};
use std::collections::BTreeMap;
use std::f32::consts::TAU;

/// One tin: its name, its paint (counted from 1, as on the ground) and where it stands.
pub struct Pot {
    pub tag: &'static str,
    pub hue: u8,
    pub at: Vec2,
}

const fn pot(tag: &'static str, hue: u8, x: f32, z: f32) -> Pot {
    Pot { tag, hue, at: Vec2::new(x, z) }
}

pub const POTS: [Pot; 5] = [
    // In the depot yard, a little way off from the rover.
    pot("paint-pink", 1, 2594.8, 2374.6),
    // By the boat on the beach.
    pot("paint-blue", 2, 2652.6, 2519.4),
    // By the trestles on the Quay.
    pot("paint-yellow", 3, 2547.4, 2503.4),
    // By the bench over the bay.
    pot("paint-orange", 4, 2938.8, 2274.2),
    // By the swing.
    pot("paint-white", 5, 2552.2, 2409.4),
];

/// What each paint looks like. The first is `hue` 1.
pub const COLOURS: [u32; 5] = [0xf0528f, 0x2453c6, 0xf4b71c, 0xe8502a, 0xf3efe2];

/// What an empty tin weighs, and the paint in a full one, kg.
const TIN: f32 = 0.5;
const HOLDS: f32 = 2.1;
/// How far a whole tinful goes on the ground, as the half width of a puddle, m.
const SPREADS: f32 = 0.95;
/// Leaning over further than this it pours, as a cosine, and how fast, tins a second.
const BRIM: f32 = 0.45;
const POURS: f32 = 0.55;
/// It pours in glugs, this long, s.
const GLUG: f32 = 0.12;
/// A knock of this many m/s slops some over the edge. One of this many has a good deal of it out.
const SLOPS: f32 = 1.5;
const BURSTS: f32 = 3.0;
/// How long a knock may take, s.
const SUDDEN: f32 = 0.1;
/// How long a puddle is wet, island s.
const DRIES: f64 = 5.0 * 3600.0;
/// How far a tyre goes before what it took along is all on the road, and a foot, m.
const ROLLS_OUT: f32 = 42.0;
const WALKS_OUT: f32 = 24.0;
/// Metres of clean ground or seconds of island time to lose the slippery
/// outer layer. Scrubbing the tread sheds it even when barely moving.
const CLEANS: f32 = 7.0;
const SETS: f32 = 900.0;
/// How far past its own edge it splashes whoever stands there, m, and how far off it is funny.
const SPLASHES: f32 = 0.3;
const FUNNY: f32 = 16.0;
/// Fast enough through it to throw it up, m/s.
const THROWS: f32 = 2.2;
/// A tin is seen to with the rover this far from it and from where it goes, m.
const UNSEEN: f32 = 70.0;
/// As much of it as is kept account of.
const PUDDLES: usize = 32;
pub const BLOTS: usize = 24;
const SMEARS: usize = 48;

/// How much paint is in a tin, 0 to 1.
pub fn inside(it: &Item) -> f32 {
    ((it.mass - TIN) / HOLDS).clamp(0.0, 1.0)
}

/// Which paint is in it.
pub fn hue_of(tag: &str) -> u8 {
    POTS.iter().find(|p| p.tag == tag).map_or(1, |p| p.hue)
}

/// Some of one paint, on something.
#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Daub {
    pub hue: u8,
    /// How much, 0..1.
    pub much: f32,
}

/// Paint still wet on the ground.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Puddle {
    pub at: Vec2,
    pub r: f32,
    pub hue: u8,
    /// When it was spilt.
    pub when: f64,
}

impl Puddle {
    /// Spatter covers only part of the tread. On soft ground the tyre
    /// pushes through the painted surface into the clean layer underneath.
    fn film(&self, now: f64, sink: f32) -> f32 {
        let fresh = (1.0 - (now - self.when) / DRIES).clamp(0.0, 1.0) as f32;
        fresh * (self.r / 0.35).min(1.0) * (0.012 / (0.012 + sink))
    }
}

/// A splash of it on a machine, in that machine's own frame.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Blot {
    pub at: Vec3,
    pub r: f32,
    pub hue: u8,
}

/// A splash of it on a wall or down a rock.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Smear {
    pub at: Vec3,
    pub out: Vec3,
    pub r: f32,
    pub hue: u8,
    pub when: f64,
}

/// It going through the air, for whoever is watching. Nothing goes by it.
#[derive(Clone, Copy, Debug)]
pub struct Splash {
    pub at: Vec3,
    pub way: Vec3,
    pub hue: u8,
    pub size: f32,
    /// Island time, s.
    pub when: f64,
}

/// What prints it: where it last did, and what it has left.
#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
struct Tread {
    last: Vec2,
    right: bool,
    has: Daub,
}

#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct Paint {
    pub puddles: Vec<Puddle>,
    /// On the rover, and on the trailer.
    pub blots: [Vec<Blot>; 2],
    pub smears: Vec<Smear>,
    /// Who has it all over them.
    pub worn: BTreeMap<usize, Daub>,
    #[serde(deserialize_with = "crate::game::save::since::legible_or_new")]
    wheels: [Vec<Tread>; 2],
    soles: BTreeMap<usize, Tread>,
    /// How fast each tin was going a moment ago, by its place in `POTS`.
    was: [Option<Vec3>; POTS.len()],
    #[serde(skip)]
    pub splashes: Vec<Splash>,
    soaks: f32,
    beat: f32,
}

impl Paint {
    /// What a wheel has on it. The trailer is machine 1.
    pub fn on_wheel(&self, machine: usize, wheel: usize) -> Daub {
        self.wheels[machine].get(wheel).map_or_else(Daub::default, |t| t.has)
    }

    /// The wet paint at a spot.
    fn wet(&self, at: Vec2) -> Option<&Puddle> {
        self.puddles.iter().rev().find(|p| {
            let off = at - p.at;
            let reach = 1.15 * p.r + 0.04;
            off.length_squared() < reach * reach && off.length() < p.r * edge(off, seed(p.at)) + 0.04
        })
    }

    pub(crate) fn follow(&mut self, was: Paint, to: &crate::game::save::since::Moves) {
        let sound = |hue: u8| (1..=COLOURS.len() as u8).contains(&hue);
        self.puddles = was.puddles.into_iter().filter(|p| sound(p.hue)).collect();
        self.blots = was.blots.map(|all| all.into_iter().filter(|b| sound(b.hue)).collect());
        self.smears = was.smears.into_iter().filter(|s| sound(s.hue)).collect();
        self.worn = was.worn.into_iter().filter(|(_, d)| sound(d.hue)).filter_map(|(who, d)| Some((to.person(who)?, d))).collect();
    }
}

fn seed(at: Vec2) -> u32 {
    hash2((at.x * 16.0) as i32, (at.y * 16.0) as i32, 0x9a1)
}

/// How far out a puddle comes this way, as a share of its size: it has lobes.
fn edge(off: Vec2, seed: u32) -> f32 {
    let way = off.normalize_or(Vec2::X) * 1.9 + 40.0;
    0.78 + 0.37 * noise(way.x, way.y, seed)
}

/// Lay a puddle on the ground, with the drops that went further.
fn lay(world: &World, p: &Puddle) {
    let seed = seed(p.at);
    let marks = &world.marks;
    marks.daub(p.at, p.r * 1.15, p.hue, |q| ((p.r * edge(q - p.at, seed) - q.distance(p.at)) / 0.07 + 0.5).min(1.0));
    for k in 0..(4.0 + p.r * 9.0) as i32 {
        let (turn, far) = (rand01(k, 1, seed) * TAU, 1.0 + 0.75 * rand01(k, 2, seed));
        let at = p.at + Vec2::from_angle(turn) * p.r * far;
        let r = 0.04 + 0.07 * rand01(k, 3, seed) * p.r.min(1.0);
        marks.daub(at, r + 0.06, p.hue, |q| ((r - q.distance(at)) / 0.05 + 0.5).min(1.0));
    }
}

/// The nearest place on a machine's body, in its own frame, and how far off that is.
fn nearest(r: &Rover, p: Vec3) -> (Vec3, f32) {
    let local = r.rot.inverse() * (p - r.pos);
    let (o, h) = (r.spec.body_offset, r.spec.body_half);
    let at = local.clamp(o - h, o + h);
    (at, at.distance(local))
}

fn keep<T>(all: &mut Vec<T>, most: usize, one: T) {
    if all.len() >= most {
        all.remove(0);
    }
    all.push(one);
}

/// Another splash on a machine. Where there is that paint already it is no more to look at, and
/// with no room for it the least of them goes: a tinful is not to be lost under flecks off the road.
fn coat(all: &mut Vec<Blot>, one: Blot) {
    let under = all.iter().rev().find(|b| b.at.distance(one.at) < b.r);
    if under.is_some_and(|b| b.hue == one.hue && b.at.distance(one.at) + one.r * 0.6 < b.r) {
        return;
    }
    if all.len() >= BLOTS
        && let Some(least) = (0..all.len()).min_by(|&a, &b| all[a].r.total_cmp(&all[b].r))
    {
        all.remove(least);
    }
    all.push(one);
}

impl Game {
    pub(crate) fn step_paint(&mut self) {
        self.mind_the_tins();
        self.tread_paint();
        self.paint.beat += STEP;
        if self.paint.beat > 0.25 {
            self.paint.beat = 0.0;
            self.dry_paint();
        }
    }

    /// What gets out of the tins this step.
    fn mind_the_tins(&mut self) {
        let Some(first) = self.items.iter().position(|it| it.kind == ItemKind::PaintPot) else { return };
        for (n, pot) in POTS.iter().enumerate() {
            let Some(i) = self.tin(pot.tag, first + n) else { continue };
            let it = &self.items[i];
            let in_claw = self.arm.held.is_some_and(|h| h.item == i);
            let up = (it.rot * Vec3::Y).y;
            if it.asleep && !in_claw && up > BRIM {
                self.paint.was[n] = None;
                continue;
            }
            let (vel, full) = (it.vel, inside(it));
            let was = self.paint.was[n].unwrap_or(vel);
            self.paint.was[n] = Some(was.lerp(vel, 1.0 - (-STEP / SUDDEN).exp()));
            if self.fling.lifts(i) {
                // Pressed down in the tin all the way up. It is the ground that has it out.
                self.paint.was[n] = Some(vel);
                continue;
            }
            if full <= 0.0 {
                continue;
            }
            let mouth = it.pos + it.rot * Vec3::Y * it.half.y;
            let knock = was.distance(vel);
            // Chompy has a firm hold, and gives with whatever he swings.
            if !in_claw && knock > BURSTS {
                // It was going one way until something stopped it, or stood there until something hit it.
                let way = if was.length() > vel.length() { was } else { vel };
                let out = (0.35 + 0.13 * (knock - BURSTS)).clamp(0.4, 1.0) * full;
                self.paint.was[n] = Some(vel);
                self.spill(i, out.max(0.25).min(full), mouth, way);
            } else if (self.clock / TIME_RATE / GLUG as f64).fract() < (STEP / GLUG) as f64 {
                if up < BRIM {
                    self.spill(i, (POURS * GLUG).min(full), mouth, vel * 0.5);
                } else if !in_claw && knock > SLOPS && full > 0.5 {
                    self.spill(i, 0.05, mouth, vel);
                }
            }
        }
    }

    /// Where a tin is in the list: most likely where it always was.
    fn tin(&self, tag: &str, likely: usize) -> Option<usize> {
        let is = |i: &usize| self.items.get(*i).is_some_and(|it| it.tag == tag);
        Some(likely).filter(is).or_else(|| (0..self.items.len()).find(is))
    }

    /// This much of a tinful, out of the tin and on to whatever is there.
    fn spill(&mut self, item: usize, much: f32, from: Vec3, way: Vec3) {
        let it = &mut self.items[item];
        it.mass = (it.mass - much * HOLDS).max(TIN);
        if inside(it) < 0.04 {
            it.mass = TIN;
        }
        let hue = hue_of(&it.tag);
        self.splash(hue, much, from, way);
    }

    /// Paint coming down here, going `way`.
    pub fn splash(&mut self, hue: u8, much: f32, from: Vec3, way: Vec3) {
        let world = self.world.clone();
        let now = self.clock;
        let r = SPREADS * much.sqrt();
        keep(&mut self.paint.splashes, 16, Splash { at: from, way, hue, size: r, when: now });
        // Whatever it comes down on top of keeps most of it off the ground.
        let mut caught = false;
        for (m, body) in std::iter::once(&self.rover).chain(self.trailer.as_ref().map(|t| &t.body)).enumerate() {
            let (at, off) = nearest(body, from);
            if off < 0.2 + r * 0.7 {
                let over = body.rot.inverse() * (from - body.pos) - body.spec.body_offset;
                let above = off < 0.35 && over.y > body.spec.body_half.y * 0.6;
                caught |= above;
                coat(&mut self.paint.blots[m], Blot { at, r: (r * if above { 0.62 } else { 0.4 }).clamp(0.06, 0.45), hue });
            }
        }
        let bare = |look: Look| !matches!(look, Look::Vault | Look::Span | Look::Trestle | Look::Willow);
        let wall = world.solids_near(from.x, from.z).filter(|ob| bare(ob.look)).map(|ob| crate::touch::outside(ob, from));
        if let Some((far, out)) = wall.filter(|(far, out)| *far < 0.12 + r * 0.4 && out.y < 0.8).min_by(|a, b| a.0.total_cmp(&b.0))
            && much > 0.1
        {
            keep(&mut self.paint.smears, SMEARS, Smear { at: from - out * far, out, r: (r * 0.75).clamp(0.12, 0.7), hue, when: now });
        }
        let ground = world.ground(from.x, from.z);
        let under = ground.water.is_some_and(|w| w > ground.height + 0.02);
        if !under && from.y - ground.height < 2.5 {
            let at = from.xz() + (way.xz() * 0.09).clamp_length_max(0.6);
            self.puddle(hue, much * if caught { 0.3 } else { 1.0 }, at);
        }
        self.splatter(hue, from, r + SPLASHES, much > 0.12);
    }

    /// Paint on the ground: another puddle, or more of the one there is.
    fn puddle(&mut self, hue: u8, much: f32, at: Vec2) {
        let more = SPREADS * SPREADS * much;
        let now = self.clock;
        let same = self.paint.puddles.iter_mut().find(|p| p.hue == hue && now - p.when < 600.0 && p.at.distance(at) < p.r.max(0.25));
        if let Some(p) = same {
            p.r = (p.r * p.r + more).sqrt();
            p.when = now;
            lay(&self.world, p);
        } else {
            let p = Puddle { at, r: more.sqrt().max(0.1), hue, when: now };
            lay(&self.world, &p);
            keep(&mut self.paint.puddles, PUDDLES, p);
        }
    }

    /// Whoever is within reach has it on them, and everybody who saw that is delighted.
    fn splatter(&mut self, hue: u8, from: Vec3, reach: f32, much: bool) {
        let mut hit = Vec::new();
        for (who, p) in self.people.iter().enumerate().filter(|(_, p)| p.outdoors()) {
            let level = (-0.6..p.build.height + 0.6).contains(&(from.y - p.pos.y));
            if level && p.at().distance(from.xz()) - 0.2 < reach && self.paint.worn.get(&who).is_none_or(|d| d.hue != hue) {
                hit.push(who);
            }
        }
        for &who in &hit {
            self.paint.worn.insert(who, Daub { hue, much: 1.0 });
        }
        if hit.is_empty() && !much {
            return;
        }
        let at = hit.first().map_or(from, |&who| self.people[who].pos + Vec3::Y * self.people[who].build.height * 0.7);
        for (who, p) in self.people.iter_mut().enumerate().filter(|(_, p)| p.outdoors() && p.pos.distance(from) < FUNNY) {
            p.laugh_at(if hit.contains(&who) { from } else { at });
        }
    }

    /// Wheels and feet, through it and out the other side.
    fn tread_paint(&mut self) {
        let puddles = !self.paint.puddles.is_empty();
        let mut thrown = Vec::new();
        let paint = &mut self.paint;
        for (m, body) in std::iter::once(&mut self.rover).chain(self.trailer.as_mut().map(|t| &mut t.body)).enumerate() {
            paint.wheels[m].resize(body.wheels.len(), Tread::default());
            for i in 0..body.wheels.len() {
                let was = paint.wheels[m][i];
                let w = body.wheels[i];
                if !puddles && was.has.much <= 0.0 && w.film <= 0.0 {
                    continue;
                }
                if body.spec.wheels[i].tyre.is_none() {
                    paint.wheels[m][i] = Tread::default();
                    continue;
                }
                let at = body.foot(i).xz();
                let gone = at.distance(was.last);
                let pace = body.point_vel(body.hub(i)).length();
                let scrub = if w.grounded { pace + w.slip } else { 0.0 };
                body.wheels[i].film = (w.film - STEP * (scrub / CLEANS + TIME_RATE as f32 / SETS)).max(0.0);
                // Also check a still tyre: someone may have tipped a tin over it.
                if gone < 0.06 && paint.beat + STEP <= 0.25 {
                    continue;
                }
                if gone >= 0.06 {
                    paint.wheels[m][i].last = at;
                }
                if !w.grounded {
                    continue;
                }
                let pickup = paint.wet(at).map(|p| (p.hue, p.film(self.clock, w.surface.sink())));
                if let Some((hue, film)) = pickup {
                    if w.film == 0.0 && film > 0.0 {
                        body.stir();
                    }
                    body.wheels[i].film = body.wheels[i].film.max(film);
                    paint.wheels[m][i].has = Daub { hue, much: 1.0 };
                } else if was.has.much > 0.0 {
                    if self.world.ground(at.x, at.y).water.is_some() {
                        paint.wheels[m][i].has = Daub::default();
                        body.wheels[i].film = 0.0;
                        continue;
                    }
                    if (0.06..0.6).contains(&gone) {
                        roll(&self.world, was.has, was.last, at, body.spec.wheels[i].half());
                        paint.wheels[m][i].has.much = (was.has.much - gone / ROLLS_OUT).max(0.0);
                    }
                }
                // Even out of the puddle a spinning wheel flings the last wet
                // paint up its side. The spray dies away as the tread bites.
                let film = body.wheels[i].film;
                let spin = w.spin.abs() * body.spec.wheels[i].radius();
                let chance = if pickup.is_some() { 0.3 } else { 0.14 * film * (w.slip / THROWS).min(1.0) };
                let hue = paint.wheels[m][i].has.hue;
                if hue != 0 && spin > THROWS && rand01((at.x * 50.0) as i32, (at.y * 50.0) as i32, 0x9a2) < chance {
                    thrown.push((m, i, hue, spin));
                }
            }
        }
        for (m, i, hue, pace) in thrown {
            self.throw_up(m, i, hue, pace);
        }
        self.walk_paint(puddles);
    }

    /// A wet wheel spins fast enough to send paint up the side.
    fn throw_up(&mut self, m: usize, i: usize, hue: u8, pace: f32) {
        let body = if m == 0 { &self.rover } else { &self.trailer.as_ref().expect("its own wheel").body };
        let (hub, side) = (body.hub_local(i), body.spec.wheels[i].attach.x.signum());
        let (o, h) = (body.spec.body_offset, body.spec.body_half);
        let r = |k: i32| rand01(i as i32 + k * 31, (self.clock * 8.0) as i32, 0x9a4);
        // Further up the faster it goes, and mostly behind the wheel.
        let up = (r(1) * pace * 0.16).min(1.0);
        let at = Vec3::new(o.x + side * h.x, o.y + h.y * (up * 1.7 - 0.8), (hub.z + 0.05 + 0.24 * r(2)).clamp(o.z - h.z, o.z + h.z));
        let blot = Blot { at, r: 0.045 + 0.07 * r(3), hue };
        let from = body.hub(i);
        let slip = body.wheels[i].skid.map_or(Vec3::ZERO, |s| s.velocity);
        let way = body.vel * 0.35 + slip * 0.65 + body.rot * Vec3::X * side * 1.4 + Vec3::Y * 1.2;
        coat(&mut self.paint.blots[m], blot);
        keep(&mut self.paint.splashes, 16, Splash { at: from, way, hue, size: 0.3, when: self.clock });
        self.splatter(hue, from, (0.35 + pace * 0.1).min(1.4), false);
    }

    fn walk_paint(&mut self, puddles: bool) {
        let (world, paint) = (&self.world, &mut self.paint);
        if !puddles && paint.soles.is_empty() {
            return;
        }
        for (who, p) in self.people.iter().enumerate() {
            let was = paint.soles.get(&who).copied();
            if !p.outdoors() {
                if was.is_some() {
                    paint.soles.remove(&who);
                }
                continue;
            }
            let at = p.at();
            if let Some(hue) = puddles.then(|| paint.wet(at)).flatten().map(|p| p.hue) {
                paint.soles.insert(who, Tread { last: at, right: was.is_some_and(|w| w.right), has: Daub { hue, much: 1.0 } });
                continue;
            }
            let Some(t) = was else { continue };
            let (gone, step) = (at.distance(t.last), p.build.height * 0.38);
            if gone < step {
                continue;
            }
            let way = (at - t.last) / gone;
            let foot = at + Vec2::new(-way.y, way.x) * p.build.height * if t.right { 0.055 } else { -0.055 };
            if gone < step + 0.6 && world.ground(foot.x, foot.y).water.is_none() {
                let half = Vec2::new(0.036, 0.075) * p.build.height;
                world.marks.daub(foot, half.y + 0.06, t.has.hue, |q| {
                    let d = q - foot;
                    let out = (Vec2::new(d.perp_dot(way), d.dot(way)) / half).length();
                    ((1.0 - out) * half.x / 0.05 + 0.5).clamp(0.0, 1.0) * (0.2 + 0.8 * t.has.much)
                });
            }
            let left = t.has.much - gone / WALKS_OUT;
            if left > 0.0 {
                paint.soles.insert(who, Tread { last: at, right: !t.right, has: Daub { much: left, ..t.has } });
            } else {
                paint.soles.remove(&who);
            }
        }
    }

    /// Four times a second: what has dried, what has washed off, and which tins want seeing to.
    fn dry_paint(&mut self) {
        let now = self.clock;
        let (paint, world) = (&mut self.paint, &self.world);
        paint.splashes.retain(|s| (0.0..3.0 * TIME_RATE).contains(&(now - s.when)));
        paint.puddles.retain(|p| now - p.when < DRIES && world.water_level(p.at.x, p.at.y) < world.height(p.at.x, p.at.y));
        // A wall is out of the worst of the weather.
        paint.smears.retain(|s| now - s.when < 5.0 * crate::game::DAY);
        let people = &self.people;
        paint.worn.retain(|&who, _| people.get(who).is_some_and(|p| p.outdoors()));
        let deep = |r: &Rover| world.water_level(r.pos.x, r.pos.z) > r.pos.y - r.spec.body_half.y * 0.3;
        let wet = [deep(&self.rover), self.trailer.as_ref().is_some_and(|t| deep(&t.body))];
        paint.soaks = if wet.contains(&true) { paint.soaks + 0.25 } else { 0.0 };
        if paint.soaks > 1.0 {
            for (all, _) in paint.blots.iter_mut().zip(wet).filter(|(all, wet)| *wet && !all.is_empty()) {
                all.remove(0);
            }
        }
        for pot in &POTS {
            let Some(i) = self.tin(pot.tag, usize::MAX) else { continue };
            let it = &self.items[i];
            let away = |at: Vec2| at.distance(self.rover.pos.xz()) > UNSEEN;
            let lost = self.world.water_level(it.pos.x, it.pos.z) > it.pos.y;
            if it.carried || !(inside(it) < 0.3 || lost) || !away(it.pos.xz()) || !away(pot.at) || self.aboard(i) {
                continue;
            }
            let full = Item::on_ground(ItemKind::PaintPot, &self.world, pot.at.x, pot.at.y, pot.at.x);
            self.items[i].mass = full.mass;
            self.items[i].stand(full.pos, full.rot);
        }
    }
}

/// What a tyre this wide leaves of the paint it has on.
fn roll(world: &World, has: Daub, from: Vec2, to: Vec2, half: f32) {
    let gone = from.distance(to);
    let dir = (to - from) / gone;
    world.marks.daub((from + to) * 0.5, gone + half, has.hue, |q| {
        let d = q - from;
        if !(0.0..gone + 0.03).contains(&d.dot(dir)) {
            return 0.0;
        }
        // It thins out in patches.
        let bare = rand01((q.x * 16.0) as i32, (q.y * 16.0) as i32, 0x9a3);
        let on = ((half + 0.015 - d.perp_dot(dir).abs()) / 0.05).clamp(0.0, 1.0);
        if bare > has.much * 1.5 + 0.1 { 0.0 } else { on * (0.25 + 0.75 * has.much) }
    });
}
