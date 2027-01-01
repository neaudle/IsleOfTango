// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The sheep at Woolgather (`island/woolgather.rs`).
//!
//! Each of them goes by what is near it. Anything loud or coming straight at them is to be
//! got away from, with the others and not alone, so a rover behind them drives them and one
//! that is too quick scatters them. One that creeps off ahead of them is another matter: the
//! old ewe with the bell is curious, and where she goes the rest go. Nothing tells them about the
//! fold. They end up in it because of the walls, or because she walked in.
//!
//! The ram takes a parked rover for a rival.
//!
//! Biscuit, one of the lambs, wanders off. Away from the others it is cargo like any other
//! (`ItemKind::Lamb`): Chompy can carry it, it rides on the rack, and it can be flung. Near them it
//! gets down and runs to its mother.

use crate::cargo::{ADRIFT, Item, ItemKind};
use crate::game::{DAY, DUSK, Game, sun_height};
use crate::hearing;
use crate::island::woolgather::{self as place, FOLD, GRASS, RANGE};
use crate::pasts::{Event, Hand};
use crate::people::{Act, Spot, heading_to};
use crate::rover::{Rover, STEP};
use crate::world::World;
use glam::{Quat, Vec2, Vec3, Vec3Swizzles};

pub const LAMB: &str = "biscuit";
/// Whose they are.
pub const KEEPER: &str = "Hedda";
/// Where Biscuit gets to, one after another: the workbench at the Shoulder, the bath, the
/// beach, the falls and the pass.
pub const STRAYS: [Vec2; 5] = [Vec2::new(2945.0, 2274.6), Vec2::new(2713.0, 2301.4), Vec2::new(2908.0, 2553.0), Vec2::new(2760.0, 2060.0), Vec2::new(2841.0, 1725.5)];
/// Island seconds at home before it is off again, and how far the rover has to be to miss it, m.
const STAYS: f64 = 1.2 * DAY;
const UNSEEN: f32 = 110.0;
/// A lamb set down this near to the others goes to them, m.
const HOMES: f32 = 15.0;
/// How near her step a rover has to stop for the keeper to come out to it, m.
const CALLS: f32 = 14.0;
/// How long it takes to get its legs under it, s.
const GATHERS: f32 = 0.7;

/// How often they make up their minds, s. Further from the rover than this, m, they only move as often.
const BEAT: f32 = 0.1;
const NEAR: f32 = 120.0;
/// Walking and flat out, m/s.
const WALK: f32 = 0.8;
const FLEES: (f32, f32) = (1.5, 5.4);
/// How big a grown one is round the middle, m, and what it weighs, kg.
const ROUND: f32 = 0.3;
const HEAVY: f32 = 42.0;
/// They keep about this far apart, m.
const APART: f32 = 1.0;
/// How near the bell ewe comes to have a look, m.
const LOOKS: f32 = 1.7;
/// How close the ram puts up with a rover, m, and for how long it has to stand there, s.
const RIVAL: f32 = 6.0;
const PATIENCE: f32 = 3.5;
const PAWS: f32 = 1.3;
const CHARGES: f32 = 4.8;
/// What it gives a rover, N s.
const BUTT: f32 = 24.0;
/// Seconds of thinking well of itself afterwards.
const SMUG: f32 = 70.0;
/// Island seconds a fleece takes to grow back, and how long after they are in the keeper gets to them.
const GROWS: f64 = 7.0 * DAY;
const SHEARS: f64 = 1.5 * 3600.0;
/// When they go out to grass again, minute of the day.
const OUT: f32 = 450.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub enum Sort {
    Ewe,
    /// The old one with the bell.
    Bell,
    Ram,
    Lamb,
    /// The lamb that is not always there.
    Biscuit,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub enum Doing {
    Grazing,
    Looking,
    Walking,
    Running,
    Lying,
    /// Scraping at the ground with its head down.
    Pawing,
    Charging,
}

#[derive(Clone, Copy, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Sheep {
    pub sort: Sort,
    pub pos: Vec2,
    /// Radians clockwise from north.
    pub heading: f32,
    pub vel: Vec2,
    /// How far off the ground it is, m, and how fast that changes.
    pub up: f32,
    rise: f32,
    pub doing: Doing,
    /// Seconds left of that.
    left: f32,
    /// 1 is a full-grown one.
    pub size: f32,
    /// How badly it wants to be somewhere else, 0 to 1.
    pub fear: f32,
    to: Vec2,
    want: Vec2,
}

impl Sheep {
    pub fn small(&self) -> bool {
        matches!(self.sort, Sort::Lamb | Sort::Biscuit)
    }

    fn hop(&mut self, rise: f32) {
        if self.up <= 0.0 {
            self.rise = rise;
        }
    }

    fn begin(&mut self, doing: Doing, left: f32) {
        (self.doing, self.left) = (doing, left);
    }
}

#[derive(Clone, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Flock {
    pub all: Vec<Sheep>,
    /// Biscuit is off somewhere, as cargo.
    pub stray: bool,
    /// Where it was off to last, and when it goes again.
    spot: usize,
    off_at: f64,
    /// Seconds it has stood by the others, and been out of its depth.
    stood: f32,
    wet: f32,
    /// Since when they have all been in the fold.
    pub folded: Option<f64>,
    /// When they were last shorn.
    shorn: Option<f64>,
    /// The day the keeper last had cause to thank anybody for that.
    thanked: Option<u32>,
    /// Seconds a rover has stood by the ram, and before it cares again.
    irked: f32,
    smug: f32,
    beat: f32,
    seed: u32,
}

/// Which way to go to get that way round whatever is there.
fn round(world: &World, from: Vec2, want: Vec2, size: f32) -> Vec2 {
    let (fast, way) = (want.length(), want.normalize_or_zero());
    if fast < 0.01 {
        return Vec2::ZERO;
    }
    let girth = ROUND * size;
    let free = |p: Vec2| {
        world.dry(p.x, p.y)
            && world.obstacles_near(p.x, p.y).all(|ob| {
                let q = ob.to_local(Vec3::new(p.x, ob.centre.y, p.y)).abs();
                q.x > ob.half.x + girth || q.z > ob.half.z + girth
            })
    };
    let ahead = 0.35 + 0.2 * fast;
    for turn in [0.0_f32, 0.4, -0.4, 0.8, -0.8, 1.2, -1.2, 1.6, -1.6, 2.2, -2.2] {
        let way = Vec2::from_angle(turn).rotate(way);
        if free(from + way * ahead) && free(from + way * ahead * 0.5) {
            return way * fast * (1.0 - 0.25 * turn.abs()).max(0.4);
        }
    }
    Vec2::ZERO
}

impl Flock {
    pub fn new(world: &World) -> Option<Flock> {
        world.place_named(place::WOOLGATHER)?;
        let sorts = [Sort::Bell, Sort::Ram].into_iter().chain([Sort::Ewe; 9]).chain([Sort::Lamb; 2]).chain([Sort::Biscuit]);
        let mut flock = Flock {
            all: Vec::new(),
            stray: true,
            spot: 0,
            off_at: 0.0,
            stood: 0.0,
            wet: 0.0,
            folded: None,
            shorn: None,
            thanked: None,
            irked: 0.0,
            smug: 0.0,
            beat: 0.0,
            seed: world.seed ^ 0x5eed,
        };
        for (i, sort) in sorts.enumerate() {
            // Spread over the grass the way a handful of seed lands.
            let at = GRASS + Vec2::from_angle(i as f32 * 2.4) * (2.5 + 2.6 * (i as f32).sqrt());
            let size = match sort {
                Sort::Ram => 1.12,
                Sort::Bell => 1.04,
                Sort::Ewe => 0.92 + 0.1 * flock.random(),
                Sort::Lamb | Sort::Biscuit => 0.52,
            };
            let (heading, left) = (flock.random() * std::f32::consts::TAU, 1.0 + 6.0 * flock.random());
            flock.all.push(Sheep { sort, pos: at, heading, vel: Vec2::ZERO, up: 0.0, rise: 0.0, doing: Doing::Grazing, left, size, fear: 0.0, to: at, want: Vec2::ZERO });
        }
        Some(flock)
    }

    fn random(&mut self) -> f32 {
        self.seed = self.seed.wrapping_mul(1664525).wrapping_add(1013904223);
        (self.seed >> 8) as f32 / 16777216.0
    }

    /// Everyone there is to see here just now. The stray is somewhere else.
    pub fn there(&self) -> impl Iterator<Item = (usize, &Sheep)> {
        self.all.iter().enumerate().filter(|(_, s)| !(self.stray && s.sort == Sort::Biscuit))
    }

    /// The middle of them.
    pub fn middle(&self) -> Vec2 {
        let (sum, n) = self.there().fold((Vec2::ZERO, 0.0), |(sum, n), (_, s)| (sum + s.pos, n + 1.0));
        sum / f32::max(n, 1.0)
    }

    pub fn inside(&self) -> usize {
        self.there().filter(|(_, s)| place::inside(s.pos, 0.0)).count()
    }

    /// How much wool there is on them: 0 just shorn to 1.
    pub fn fleece(&self, clock: f64) -> f32 {
        self.shorn.map_or(1.0, |at| ((clock - at) / GROWS).clamp(0.0, 1.0) as f32)
    }

    /// What lasts when the game has changed. Where they stood was nothing to anybody.
    pub(crate) fn follow(&mut self, was: Flock) {
        (self.stray, self.spot, self.off_at, self.shorn, self.thanked) = (was.stray, was.spot % STRAYS.len(), was.off_at, was.shorn, was.thanked);
    }

    fn think(&mut self, rover: &Rover, night: bool, minute: f32) {
        let from = rover.pos.xz();
        let (going, pace) = (rover.vel.xz(), rover.vel.xz().length());
        let heard = hearing::rolls(rover);
        let middle = self.middle();
        let was = self.all.clone();
        let here: Vec<usize> = self.there().map(|(i, _)| i).collect();
        let bell = was[0];
        // Home for the night, until somebody lets the day in.
        let home = self.folded.is_some();
        // With most of them in there, that is where the others want to be.
        let most = self.inside() * 2 > here.len();
        for &i in &here {
            let (roll, long, turn) = (self.random(), self.random(), self.random() * std::f32::consts::TAU);
            let s = &mut self.all[i];
            let (off, gap) = (s.pos - from, s.pos.distance(from));
            let away = off.normalize_or(Vec2::X);
            let closing = going.dot(away);
            // What it does not like the sound of, and what is coming at it.
            let reach = if rover.alight() > 0.0 || rover.kicks() {
                heard * 0.8
            } else if closing > 0.35 || pace > 3.0 {
                3.6 + 1.6 * pace
            } else if pace > 0.3 {
                1.1
            } else {
                0.0
            };
            let pressed = if gap < reach { ((reach - gap) / reach * 1.3).min(1.0) } else { 0.0 };
            let caught = here.iter().filter(|&&k| k != i && was[k].doing == Doing::Running && was[k].pos.distance(s.pos) < 4.5).map(|&k| was[k].fear * 0.7).fold(0.0, f32::max);
            s.fear = (s.fear - 0.45 * BEAT).max(0.0).max(pressed).max(if s.fear > 0.05 || pressed > 0.0 || caught > 0.35 { caught } else { 0.0 });
            s.left -= BEAT;
            let mut crowd = Vec2::ZERO;
            let mut along = Vec2::ZERO;
            for &k in here.iter().filter(|&&k| k != i) {
                let d = s.pos - was[k].pos;
                let room = APART * (s.size + was[k].size) * 0.5;
                if d.length() < room {
                    crowd += d.normalize_or(Vec2::from_angle(turn)) * (1.0 - d.length() / room);
                }
                if d.length() < 5.0 {
                    along += was[k].vel;
                }
            }
            let inside = place::inside(s.pos, 0.2);
            // Nobody stands on ceremony with a ram that has made up its mind.
            if s.sort == Sort::Ram && matches!(s.doing, Doing::Pawing | Doing::Charging) && pressed < 0.75 {
                s.want = Vec2::ZERO;
                match s.doing {
                    Doing::Pawing if gap > RIVAL * 1.6 => s.begin(Doing::Looking, 2.0),
                    Doing::Pawing if s.left <= 0.0 => s.begin(Doing::Charging, 2.6),
                    Doing::Charging if s.left <= 0.0 => {
                        s.begin(Doing::Looking, 2.5);
                        self.smug = SMUG * 0.3;
                    }
                    Doing::Charging => s.want = -away * CHARGES,
                    _ => {}
                }
                s.to = from;
                continue;
            }
            if s.fear > 0.12 {
                if s.doing != Doing::Running {
                    s.begin(Doing::Running, 1.0);
                    // Straight up, all four feet, before it has thought where to.
                    if pressed > 0.5 {
                        s.hop(1.5 + 0.6 * roll);
                    }
                }
                let together = (middle - s.pos).clamp_length_max(6.0) / 6.0;
                let way = away * (0.35 + 1.5 * pressed) + together * 0.75 + along.normalize_or_zero() * 0.55 + crowd * 0.9;
                // The way in is the way out of this, for one between the walls already.
                let drawn = place::mouth() + Vec2::NEG_Y * 1.6 - s.pos;
                let between = s.pos.y > place::mouth().y - 0.6 && drawn.length() < 10.0 && drawn.normalize_or_zero().dot(Vec2::NEG_Y) > 0.72 && away.y < 0.25;
                let way = if inside && pressed < 0.3 { crowd } else if between { way.normalize_or_zero() * 0.5 + drawn.normalize_or_zero() * 1.1 } else { way };
                let fast = FLEES.0 + (FLEES.1 - FLEES.0) * s.fear.powf(1.4);
                s.want = way.normalize_or_zero() * fast * if inside && pressed < 0.3 { 0.3 } else { 1.0 };
                continue;
            }
            if s.doing == Doing::Running {
                s.begin(Doing::Looking, 1.0 + 2.0 * long);
                s.to = s.pos;
            }
            // Where there is something to go for.
            let curious = s.sort == Sort::Bell && !(most && inside && !place::inside(from, 0.0)) && !night && gap < 16.0 && pace < 1.9 && closing < 0.35;
            let after_her = s.sort != Sort::Bell && s.sort != Sort::Ram && !night && bell.vel.length() > 0.4 && bell.fear < 0.1 && s.pos.distance(bell.pos) > 2.2 && s.pos.distance(bell.pos) < 22.0;
            let mother = s.small().then(|| was[if s.sort == Sort::Biscuit { 0 } else { 2 + i % 4 }].pos).filter(|at| at.distance(s.pos) > 2.2);
            let near = if home || (inside || most) && gap < 60.0 { FOLD } else { GRASS };
            let strayed = if near == FOLD { !inside || !home && s.pos.y > FOLD.y + 1.4 } else { s.pos.distance(near) > RANGE };
            let (to, fast) = if curious && gap > LOOKS + 0.3 {
                (Some(from + away * LOOKS), (0.5 + 0.35 * (gap - LOOKS)).min(1.7))
            } else if curious {
                s.want = Vec2::ZERO;
                s.to = from;
                if s.doing != Doing::Looking {
                    s.begin(Doing::Looking, 1.0);
                }
                continue;
            } else if let Some(at) = mother {
                (Some(at), if at.distance(s.pos) > 5.0 { 2.6 } else { 1.1 })
            } else if after_her {
                (Some(bell.pos), 1.3)
            } else if strayed && s.doing != Doing::Lying {
                (Some(if near == FOLD { place::way_in(s.pos) } else { near }), if most { WALK * 1.5 } else { WALK })
            } else {
                (None, WALK)
            };
            if let Some(to) = to {
                s.to = to;
                s.begin(Doing::Walking, 1.5);
                s.want = (to - s.pos).normalize_or_zero() * fast + crowd * 0.8;
                continue;
            }
            if s.doing == Doing::Walking {
                let to = s.to - s.pos;
                s.want = to.clamp_length_max(1.0) * WALK * 0.7 + crowd * 0.8;
                if to.length() < 0.4 || s.left <= 0.0 {
                    s.begin(Doing::Grazing, 3.0 + 7.0 * long);
                }
                continue;
            }
            s.want = if crowd.length() > 0.3 { crowd * 0.6 } else { Vec2::ZERO };
            if s.left > 0.0 {
                continue;
            }
            let rests = night || home && !(OUT..1080.0).contains(&minute);
            if rests && roll < 0.8 {
                s.begin(Doing::Lying, 20.0 + 40.0 * long);
            } else if roll < 0.5 {
                let (middle, far) = if near == FOLD { (FOLD, 1.8) } else { (s.pos.lerp(near, 0.12).lerp(middle, 0.15), 1.5 + 3.5 * long) };
                s.to = middle + Vec2::from_angle(turn) * far;
                s.begin(Doing::Walking, 6.0);
            } else if roll < 0.7 {
                s.begin(Doing::Looking, 1.5 + 2.5 * long);
                // Lambs go up in the air for no reason at all.
                if s.small() {
                    s.hop(1.9);
                }
            } else {
                s.begin(Doing::Grazing, 4.0 + 9.0 * long);
            }
        }
        self.mind_the_rival(rover, night);
    }

    /// A rover that stands about near the ram is asking for it.
    fn mind_the_rival(&mut self, rover: &Rover, night: bool) {
        self.smug = (self.smug - BEAT).max(0.0);
        let ram = &mut self.all[1];
        let gap = ram.pos.distance(rover.pos.xz());
        let idle = gap < RIVAL && rover.vel.length() < 0.6 && ram.fear < 0.1 && !night && self.smug == 0.0;
        self.irked = if idle { self.irked + BEAT } else { (self.irked - BEAT).max(0.0) };
        if self.irked > PATIENCE && !matches!(ram.doing, Doing::Pawing | Doing::Charging) {
            self.irked = 0.0;
            ram.begin(Doing::Pawing, PAWS);
        }
    }

    fn walk(&mut self, world: &World, dt: f32) {
        let stray = self.stray;
        for s in self.all.iter_mut().filter(|s| !(stray && s.sort == Sort::Biscuit)) {
            if s.want != Vec2::ZERO || s.vel != Vec2::ZERO {
                let want = round(world, s.pos, s.want, s.size);
                let grip = if s.up > 0.0 { 0.0 } else { 7.0 };
                s.vel += (want - s.vel).clamp_length_max(grip * dt);
                let next = s.pos + s.vel * dt;
                // Whatever threw it there, never through a wall or into the sea.
                let girth = ROUND * s.size * 0.8;
                let blocked = !world.dry(next.x, next.y)
                    || world.obstacles_near(next.x, next.y).any(|ob| {
                        let q = ob.to_local(Vec3::new(next.x, ob.centre.y, next.y)).abs();
                        let before = ob.to_local(Vec3::new(s.pos.x, ob.centre.y, s.pos.y)).abs();
                        let deep = |q: Vec3| (ob.half.x + girth - q.x).min(ob.half.z + girth - q.z);
                        deep(q) > 0.0 && deep(q) > deep(before)
                    });
                if blocked {
                    s.vel = Vec2::ZERO;
                } else {
                    s.pos = next;
                }
            }
            let faces = match s.doing {
                _ if s.vel.length() > 0.15 => s.vel,
                Doing::Looking | Doing::Pawing if s.to.distance(s.pos) > 0.5 => s.to - s.pos,
                _ => Vec2::ZERO,
            };
            if faces != Vec2::ZERO {
                let off = (heading_to(faces) - s.heading + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
                let most = (2.5 + 2.0 * s.vel.length()) * dt;
                s.heading += off.clamp(-most, most);
            }
            if s.up > 0.0 || s.rise > 0.0 {
                s.rise -= 9.81 * dt;
                s.up = (s.up + s.rise * dt).max(0.0);
                if s.up == 0.0 {
                    s.rise = 0.0;
                }
            }
        }
    }

    /// They are as solid as it is, and a good deal heavier.
    fn meet(&mut self, rover: &mut Rover) {
        let (o, h) = rover.spec.hull();
        let reach = rover.spec.reach() + 0.6;
        let stray = self.stray;
        for s in self.all.iter_mut().filter(|s| !(stray && s.sort == Sort::Biscuit)) {
            let level = rover.pos.y;
            if s.pos.distance(rover.pos.xz()) > reach {
                continue;
            }
            let at = Vec3::new(s.pos.x, level, s.pos.y);
            let local = rover.rot.inverse() * (at - rover.pos) - o;
            let near = local.clamp(-h, h);
            let p = rover.pos + rover.rot * (o + near);
            let out = (at - p).xz();
            let (gap, n) = (out.length(), out.normalize_or((at - rover.pos).xz().normalize_or(Vec2::X)));
            let girth = ROUND * s.size;
            if gap >= girth {
                continue;
            }
            s.pos += n * (girth - gap).min(0.02);
            let closing = (rover.point_vel(p).xz() - s.vel).dot(n);
            if closing <= 0.0 {
                continue;
            }
            let mass = HEAVY * s.size.powi(3);
            let both = mass * rover.spec.mass / (mass + rover.spec.mass);
            let charge = s.sort == Sort::Ram && s.doing == Doing::Charging;
            let push = if charge { BUTT } else { closing * both };
            rover.stir();
            let middle = rover.centre_of_mass();
            // Level with the middle of it, so that it is sent off and not over.
            rover.jolt(Vec3::new(p.x, middle.y, p.z), Vec3::new(-n.x, 0.0, -n.y) * push);
            if charge {
                rover.jolt(middle, Vec3::Y * push * 0.9);
            }
            s.vel += n * if charge { 1.2 } else { push / mass };
            if charge {
                s.begin(Doing::Looking, 4.0);
                s.to = rover.pos.xz();
                self.smug = SMUG;
            } else if closing > 1.5 {
                // No harm done, and a great deal of wool.
                s.fear = 1.0;
                s.hop((0.9 + 0.35 * closing).min(2.8));
            }
        }
    }
}

impl Game {
    pub(crate) fn step_flock(&mut self) {
        let Some(mut flock) = self.flock.take() else { return };
        flock.beat += STEP;
        let thinks = flock.beat >= BEAT;
        if thinks {
            flock.beat -= BEAT;
            let minute = self.minute_of_day();
            let night = sun_height(minute) < DUSK * 0.3;
            flock.think(&self.rover, night, minute);
        }
        let near = flock.middle().distance(self.rover.pos.xz()) < NEAR;
        if near {
            flock.walk(&self.world, STEP);
            flock.meet(&mut self.rover);
        } else if thinks {
            flock.walk(&self.world, BEAT);
        }
        if thinks {
            self.mind_the_fold(&mut flock);
            self.mind_the_lamb(&mut flock);
            self.keeper_comes_out();
        }
        self.flock = Some(flock);
    }

    fn keeper(&self) -> Option<(usize, usize)> {
        let who = self.people.iter().position(|p| p.name == KEEPER)?;
        Some((who, self.people[who].lives_at()?))
    }

    /// Out on the step for a rover that stops by, if she has it to thank for something. A wall is
    /// mended in front of whoever lives behind it, but all of this was up on the hill.
    fn keeper_comes_out(&mut self) {
        let Some((who, house)) = self.keeper() else { return };
        let owes = self.talk.owes(house, &[Event::Found, Event::Folded]);
        let p = &self.people[who];
        let waiting = p.drawn.is_some_and(|s| s.act == Act::Stand);
        if !owes && !waiting {
            return;
        }
        let at = self.waits_at(house);
        let gap = at.distance(self.rover.pos.xz());
        if waiting {
            let talks = self.talk.now.as_ref().is_some_and(|s| s.who == who);
            if p.drawn.is_some_and(|s| s.at == at) && !talks && (!owes || gap > CALLS * 1.5) {
                self.people[who].drawn = None;
            }
        } else if gap < CALLS && self.rover.vel.length() < 0.5 && p.doing == crate::people::Doing::Indoors && crate::errand::idle(p) && p.news.rover() != Some(false) && !self.engaged(who) {
            self.people[who].drawn = Some(Spot { at, face: heading_to(self.rover.pos.xz() - at), act: Act::Stand });
        }
    }

    /// Whether they are all in, and what comes of that.
    fn mind_the_fold(&mut self, flock: &mut Flock) {
        let (clock, minute) = (self.clock, self.minute_of_day());
        let all = flock.inside() == flock.there().count();
        match flock.folded {
            None if all => {
                flock.folded = Some(clock);
                let helped = self.rover.pos.xz().distance(FOLD) < 60.0;
                if helped && flock.thanked != Some(self.day())
                    && let Some((who, house)) = self.keeper()
                {
                    flock.thanked = Some(self.day());
                    self.at_house(house, Hand::Person(who), Event::Folded);
                }
            }
            // Out in the morning, or if they have been driven out again.
            Some(since) if clock - since > 6.0 * 3600.0 && (OUT..OUT + 60.0).contains(&minute) || flock.inside() * 2 < flock.there().count() => flock.folded = None,
            Some(since) => {
                let alone = self.rover.pos.xz().distance(FOLD) > 60.0;
                if alone && clock - since > SHEARS && (OUT..1260.0).contains(&minute) && flock.fleece(clock) > 0.8 {
                    flock.shorn = Some(clock);
                    if let Some((who, house)) = self.keeper() {
                        self.at_house(house, Hand::Person(who), Event::Shorn);
                    }
                }
            }
            None => {}
        }
    }

    /// Where Biscuit is, as cargo, while it is off by itself.
    pub fn stray_lamb(&self) -> Option<usize> {
        self.flock.as_ref().filter(|f| f.stray)?;
        crate::island::tagged(&self.items, LAMB)
    }

    fn mind_the_lamb(&mut self, flock: &mut Flock) {
        let Some(i) = crate::island::tagged(&self.items, LAMB) else { return };
        let me = flock.all.len() - 1;
        let rover = self.rover.pos.xz();
        if !flock.stray {
            let next = STRAYS[(flock.spot + 1) % STRAYS.len()];
            let unseen = flock.all[me].pos.distance(rover) > UNSEEN && next.distance(rover) > UNSEEN;
            if self.clock > flock.off_at && unseen && flock.folded.is_none() {
                flock.spot = (flock.spot + 1) % STRAYS.len();
                flock.stray = true;
                self.stand_lamb(i, next);
            } else if self.items[i].pos != ADRIFT || !self.items[i].carried {
                self.items[i].stand(ADRIFT, Quat::IDENTITY);
                self.items[i].carried = true;
            }
            return;
        }
        let it = &self.items[i];
        let (at, held) = (it.pos.xz(), self.arm.held.is_some_and(|h| h.item == i));
        let loose = !held && !self.aboard(i) && !self.on_trailer(i);
        let wet = self.world.water_level(at.x, at.y) > it.pos.y - 0.05;
        flock.wet = if wet && loose { flock.wet + BEAT } else { 0.0 };
        // It swims better than it looks, and goes ashore where it was.
        if flock.wet > 12.0 || it.carried || it.pos == ADRIFT {
            flock.wet = 0.0;
            self.stand_lamb(i, STRAYS[flock.spot % STRAYS.len()]);
            return;
        }
        let down = loose && it.vel.length() < 0.25 && it.ang.length() < 0.6 && it.pos.y - self.world.height(at.x, at.y) < 0.5 && !wet;
        flock.stood = if down { flock.stood + BEAT } else { 0.0 };
        if flock.stood < GATHERS {
            return;
        }
        if flock.there().any(|(_, s)| s.pos.distance(at) < HOMES) || at.distance(GRASS) < RANGE || place::inside(at, 0.0) {
            self.lamb_is_home(flock, i, me);
        } else if (it.rot * Vec3::Y).y < 0.85 {
            // Up on its feet again, whatever that was.
            let ahead = (it.rot * Vec3::NEG_Z).xz();
            let n = self.world.normal(at.x, at.y);
            let rot = Quat::from_rotation_arc(Vec3::Y, n) * Quat::from_rotation_y(-heading_to(ahead.normalize_or(Vec2::NEG_Y)));
            let pos = Vec3::new(at.x, self.world.height(at.x, at.y), at.y) + n * (it.half.y + 0.002);
            self.items[i].stand(pos, rot);
        }
    }

    fn stand_lamb(&mut self, i: usize, at: Vec2) {
        let lies = Item::on_ground(ItemKind::Lamb, &self.world, at.x, at.y, 2.4);
        self.items[i].stand(lies.pos, lies.rot);
        self.items[i].carried = false;
        (self.items[i].favour, self.items[i].brought) = (0.0, false);
    }

    /// Down off the rover, and over to its mother as fast as it can go.
    fn lamb_is_home(&mut self, flock: &mut Flock, i: usize, me: usize) {
        let brought = self.brought(i);
        let it = &mut self.items[i];
        let (at, ahead) = (it.pos.xz(), (it.rot * Vec3::NEG_Z).xz());
        it.stand(ADRIFT, Quat::IDENTITY);
        (it.carried, it.brought, it.favour) = (true, false, 0.0);
        flock.stray = false;
        flock.stood = 0.0;
        flock.off_at = self.clock + STAYS;
        let mother = flock.all[0].pos;
        let lamb = &mut flock.all[me];
        (lamb.pos, lamb.heading, lamb.vel, lamb.up, lamb.fear) = (at, heading_to(ahead.normalize_or(Vec2::NEG_Y)), Vec2::ZERO, 0.0, 0.0);
        lamb.begin(Doing::Looking, 0.3);
        lamb.to = mother;
        flock.all[me].hop(2.3);
        // She has heard it, wherever she is.
        flock.all[0].begin(Doing::Looking, 3.0);
        flock.all[0].to = at;
        if brought && let Some((who, house)) = self.keeper() {
            self.at_house(house, Hand::Person(who), Event::Found);
        }
    }

    /// The lamb, if it wants fetching: whose it is, which it is and where it belongs.
    pub(crate) fn lamb_missed(&self) -> Option<(usize, usize, Vec3)> {
        let i = self.stray_lamb()?;
        let (_, house) = self.keeper()?;
        Some((house, i, self.lamb_belongs()?))
    }

    pub(crate) fn lamb_belongs(&self) -> Option<Vec3> {
        self.flock.as_ref()?;
        let at = place::mouth();
        Some(Vec3::new(at.x, self.world.height(at.x, at.y), at.y))
    }
}
