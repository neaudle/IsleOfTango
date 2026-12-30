// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Sorrel's sheep. They spend the night in the pen at Ramsfold and the day
//! on the walk, the open brow of the hill behind it. Nothing about them is scripted
//! beyond the hours: each one keeps near the others, keeps clear of
//! anything on wheels that is moving, goes after Sorrel when she comes for
//! them morning and evening, comes to anything good to eat that is lying
//! about, and wants to be home when the light goes. A rover can therefore
//! part them, drive them, lose one and bring it back, or lead the lot of
//! them somewhere by the stomach.

use crate::cargo::Item;
use crate::game::events::FlockEvent::{Fed, Followed, Herded};
use crate::game::Event;
use crate::island::{FOLD_ALONG, FOLD_SOUTH, PEN, PEN_HALF, SORREL};
use crate::people::{Resident, heading_to};
use crate::rover::Rover;
use crate::world::World;
use glam::{Vec2, Vec3, Vec3Swizzles};
use serde::{Deserialize, Serialize};

/// The middle of the walk, up the hill behind the pen.
pub const WALK: Vec2 = Vec2::new(PEN.x - FOLD_SOUTH.x * 48.0 + FOLD_ALONG.x * 10.0, PEN.y - FOLD_SOUTH.y * 48.0 + FOLD_ALONG.y * 10.0);
/// How far from its middle they graze, m.
pub const WALK_REACH: f32 = 20.0;
/// Sorrel comes to the gate for them, island minutes.
pub const OUT: f32 = 6.0 * 60.0 + 50.0;
/// By now they are on the walk whether she took them or not.
pub const GRAZING: f32 = 7.0 * 60.0 + 50.0;
/// She comes up the hill to fetch them down.
pub const CALL: f32 = 18.0 * 60.0 + 10.0;
/// They make for the pen of their own accord.
pub const FOLD: f32 = 19.0 * 60.0 + 5.0;
/// How near she has to be for one of them to go after her, m.
const HEARS: f32 = 45.0;
/// Further than this from where the flock belongs is astray, m.
const ASTRAY: f32 = 50.0;
/// Further than this she has lost sight of the others, and stays where she is.
const SIGHT: f32 = 48.0;
/// The dark ewe will not follow wheels further from home than this, m.
const NERVE: f32 = 220.0;

/// They get wind of something to eat from this far off, m.
const SMELLS: f32 = 40.0;
/// Lying this far from where it belongs, it was brought, m.
const BROUGHT: f32 = 8.0;

/// What one of them is up to, for anybody watching.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Doing {
    /// Head down, a step now and then.
    #[default]
    Grazing,
    /// Head up, chewing, looking at something.
    Standing,
    /// Folded up on the ground.
    Lying,
    /// Going somewhere at a walk.
    Walking,
    /// Getting away from something.
    Running,
    /// Trailing after a rover out of plain curiosity.
    Following,
}

#[derive(Clone, Debug)]
pub struct Sheep {
    /// Feet on the ground here.
    pub pos: Vec3,
    /// Radians clockwise from north, like everything else.
    pub heading: f32,
    pub speed: f32,
    /// Metres walked: the window times their legs by it.
    pub stride: f32,
    pub doing: Doing,
    /// What has their attention, if anything.
    pub gaze: Option<Vec3>,
    /// 1 for a grown ewe, less for a lamb.
    pub size: f32,
    /// The dark one with the bell: wheels do not worry her much.
    pub bold: bool,
    /// A lamb keeps by its mother.
    pub mother: Option<usize>,
    /// Too far from the others to be called part of the flock.
    pub astray: bool,
    /// 0 calm .. 1 bolting.
    fear: f32,
    flee: Vec2,
    /// Seconds she will keep trailing a rover that has stopped.
    follow: f32,
    wander: Vec2,
    /// Where she settled when she lost the others.
    anchor: Vec2,
    /// Between bites: head down, or up and chewing.
    idle: Doing,
    timer: f32,
    stuck: f32,
    far: f32,
    /// Something drove or led her within the last little while.
    moved_by_rover: f32,
    rng: u32,
}

#[derive(Clone, Copy, Serialize, Deserialize)]
pub struct SheepSave {
    pub pos: [f32; 2],
    pub heading: f32,
}

#[derive(Clone, Default, Serialize, Deserialize)]
pub struct FlockSave {
    pub sheep: Vec<SheepSave>,
    pub followed: bool,
    #[serde(default)]
    pub fed: bool,
}

pub struct Flock {
    pub sheep: Vec<Sheep>,
    /// The dark ewe has trailed after the rover at least once.
    pub followed: bool,
    /// They have come to something it brought them at least once.
    pub fed: bool,
    carry: f32,
}

fn dir(heading: f32) -> Vec2 {
    Vec2::new(heading.sin(), -heading.cos())
}

fn wrap(a: f32) -> f32 {
    (a + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI
}

/// A point in the pen's own frame: along the road, and south towards it.
fn local(p: Vec2) -> Vec2 {
    let d = p - PEN;
    Vec2::new(d.dot(FOLD_ALONG), d.dot(FOLD_SOUTH))
}

fn from_local(l: Vec2) -> Vec2 {
    PEN + FOLD_ALONG * l.x + FOLD_SOUTH * l.y
}

/// Inside the rails?
pub fn in_pen(p: Vec2) -> bool {
    let l = local(p).abs();
    l.x < PEN_HALF.x && l.y < PEN_HALF.y
}

/// Where each of them lies down at night.
fn slot(i: usize) -> Vec2 {
    from_local(Vec2::new(-4.2 + (i % 4) as f32 * 2.7, -2.9 + (i / 4) as f32 * 2.3))
}

/// Does the straight line from `a` to `b` (pen frame) pass through the pen?
fn crosses(a: Vec2, b: Vec2) -> bool {
    let h = PEN_HALF + Vec2::splat(0.7);
    let d = b - a;
    let (mut t0, mut t1) = (0.0f32, 1.0f32);
    for (p, q, lim) in [(a.x, d.x, h.x), (a.y, d.y, h.y)] {
        if q.abs() < 1e-5 {
            if p.abs() > lim {
                return false;
            }
            continue;
        }
        let (u, v) = ((-lim - p) / q, (lim - p) / q);
        t0 = t0.max(u.min(v));
        t1 = t1.min(u.max(v));
    }
    t0 < t1
}

/// The next point to make for on the way from `at` to `to`: straight
/// there, unless the pen's rails are in the way, and then by the gate or
/// round a corner.
fn via(at: Vec2, to: Vec2) -> Vec2 {
    let (a, t) = (local(at), local(to));
    let (hx, hy) = (PEN_HALF.x, PEN_HALF.y);
    let inside = |l: Vec2| l.x.abs() < hx && l.y.abs() < hy;
    let gate_in = Vec2::new(0.0, hy - 1.1);
    let gate_out = Vec2::new(0.0, hy + 1.4);
    let side = |x: f32| if x < 0.0 { -1.0 } else { 1.0 };
    let next = match (inside(a), inside(t)) {
        (true, true) => t,
        (true, false) => {
            if a.x.abs() < 0.6 && a.y > hy - 1.7 {
                gate_out
            } else {
                gate_in
            }
        }
        (false, true) => {
            if a.x.abs() < 0.6 && a.y > hy {
                gate_in
            } else if a.y > hy + 0.8 {
                gate_out
            } else if a.x.abs() < hx + 1.2 {
                // Behind the pen: out to one side first.
                Vec2::new(side(a.x) * (hx + 1.7), a.y.min(-hy - 1.0))
            } else {
                Vec2::new(side(a.x) * (hx + 1.7), hy + 1.6)
            }
        }
        (false, false) => {
            if !crosses(a, t) {
                t
            } else if a.x.abs() < hx + 1.2 {
                // In front of it or behind it: along the rails to the nearer end.
                let s = side(if (a.x + t.x).abs() > 0.5 { a.x + t.x } else { a.x });
                Vec2::new(s * (hx + 1.7), if a.y > 0.0 { a.y.max(hy + 1.0) } else { a.y.min(-hy - 1.0) })
            } else {
                Vec2::new(side(a.x) * (hx + 1.7), side(t.y) * (hy + 1.7))
            }
        }
    };
    from_local(next)
}

/// A way on foot from one spot to another that goes round the pen, not through its rails.
pub fn round_pen(from: Vec2, to: Vec2) -> Vec<Vec2> {
    // Most of the island is nowhere near it, and that far off its own
    // measure of where things are is out by a step.
    let clear = |p: Vec2| p.distance(from_local(Vec2::ZERO)) > from.distance(to) + 2.0 * PEN_HALF.length() + 4.0;
    if clear(from) && clear(to) {
        return vec![to];
    }
    let mut out = Vec::new();
    let mut at = from;
    for _ in 0..6 {
        let next = via(at, to);
        out.push(next);
        if next.distance(to) < 0.01 {
            return out;
        }
        at = next;
    }
    out.push(to);
    out
}

/// Where the flock belongs at this minute, for one of them standing at `at`.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Ground {
    Pen,
    Around(Vec2, f32),
}

fn ground(minute: f32, shepherd: Option<Vec2>, at: Vec2) -> (Ground, bool) {
    let called = (OUT..GRAZING).contains(&minute) || (CALL..FOLD).contains(&minute);
    if let Some(s) = shepherd.filter(|s| called && s.distance(at) < HEARS) {
        return (Ground::Around(s, 5.5), true);
    }
    if !(OUT + 30.0..FOLD).contains(&minute) {
        return (Ground::Pen, false);
    }
    (Ground::Around(WALK, WALK_REACH), false)
}

impl Sheep {
    pub fn at(&self) -> Vec2 {
        self.pos.xz()
    }

    pub fn radius(&self) -> f32 {
        0.3 * self.size
    }

    /// Is something frightening her right now?
    pub fn frightened(&self) -> bool {
        self.fear > 0.08
    }

    fn roll(&mut self) -> f32 {
        self.rng = self.rng.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (self.rng >> 8) as f32 / (1u32 << 24) as f32
    }

    /// Move across the ground, kept out of walls and out of the water.
    fn shift(&mut self, world: &World, by: Vec2) -> bool {
        let mut at = self.at() + by;
        let margin = self.radius();
        for ob in world.obstacles_near(at.x, at.y) {
            if ob.centre.y + ob.half.y < self.pos.y + 0.2 {
                continue;
            }
            let q = ob.to_local(Vec3::new(at.x, ob.centre.y, at.y));
            let room = Vec2::new(ob.half.x + margin - q.x.abs(), ob.half.z + margin - q.z.abs());
            if room.x <= 0.0 || room.y <= 0.0 {
                continue;
            }
            let out = if room.x < room.y { Vec3::X * q.x.signum() * room.x } else { Vec3::Z * q.z.signum() * room.y };
            let out = ob.dir_to_world(out);
            at += Vec2::new(out.x, out.z);
        }
        let g = world.ground(at.x, at.y);
        if g.water.is_some() || !at.is_finite() {
            return false;
        }
        self.stride += (at - self.at()).length();
        self.pos = Vec3::new(at.x, g.height, at.y);
        true
    }
}

impl Flock {
    /// Eight ewes and two lambs, wherever the hour has them.
    pub fn new(world: &World, minute: f32) -> Flock {
        let mut sheep: Vec<Sheep> = (0..10usize)
            .map(|i| Sheep {
                pos: Vec3::ZERO,
                heading: 0.0,
                speed: 0.0,
                stride: i as f32 * 0.37,
                doing: Doing::Grazing,
                gaze: None,
                size: [1.0, 1.06, 0.95, 1.0, 0.92, 1.08, 1.0, 0.97, 0.56, 0.52][i],
                bold: i == 3,
                mother: match i {
                    8 => Some(1),
                    9 => Some(6),
                    _ => None,
                },
                astray: false,
                fear: 0.0,
                flee: Vec2::ZERO,
                follow: 0.0,
                wander: Vec2::ZERO,
                anchor: Vec2::ZERO,
                idle: Doing::Grazing,
                timer: 0.0,
                stuck: 0.0,
                far: 0.0,
                moved_by_rover: 0.0,
                rng: 0x9e37_79b9u32.wrapping_mul(i as u32 + 1) ^ world.seed,
            })
            .collect();
        for s in &mut sheep {
            s.roll();
        }
        let mut flock = Flock { sheep, followed: false, fed: false, carry: 0.0 };
        flock.settle(world, minute);
        flock
    }

    /// Stand them where this hour has them.
    pub fn settle(&mut self, world: &World, minute: f32) {
        let penned = !(OUT + 30.0..FOLD).contains(&minute);
        for (i, s) in self.sheep.iter_mut().enumerate() {
            let at = if penned {
                slot(i)
            } else {
                let (a, r) = (s.roll() * std::f32::consts::TAU, s.roll().sqrt() * WALK_REACH * 0.8);
                WALK + Vec2::new(a.cos(), a.sin()) * r
            };
            s.pos = Vec3::new(at.x, world.height(at.x, at.y), at.y);
            s.heading = s.roll() * std::f32::consts::TAU;
            s.speed = 0.0;
            s.fear = 0.0;
            s.follow = 0.0;
            s.wander = at;
            s.timer = s.roll() * 6.0;
            s.astray = false;
            s.far = 0.0;
            s.doing = Doing::Grazing;
        }
        // Lambs start beside their mothers.
        for i in 0..self.sheep.len() {
            if let Some(m) = self.sheep[i].mother.filter(|_| !penned) {
                let at = self.sheep[m].at() + Vec2::new(0.8, 0.5);
                self.sheep[i].pos = Vec3::new(at.x, world.height(at.x, at.y), at.y);
                self.sheep[i].wander = at;
            }
        }
    }

    pub fn save(&self) -> FlockSave {
        FlockSave { sheep: self.sheep.iter().map(|s| SheepSave { pos: s.at().to_array(), heading: s.heading }).collect(), followed: self.followed, fed: self.fed }
    }

    pub fn restore(&mut self, world: &World, save: &FlockSave) {
        (self.followed, self.fed) = (save.followed, save.fed);
        for (s, was) in self.sheep.iter_mut().zip(&save.sheep) {
            let at = Vec2::from(was.pos);
            if at.is_finite() && was.heading.is_finite() && world.dry(at.x, at.y) {
                s.pos = Vec3::new(at.x, world.height(at.x, at.y), at.y);
                s.heading = was.heading;
                s.wander = at;
            }
        }
    }

    /// How many are too far from the rest to count as with them.
    pub fn astray(&self) -> usize {
        self.sheep.iter().filter(|s| s.astray).count()
    }

    /// How many are inside the rails.
    pub fn penned(&self) -> usize {
        self.sheep.iter().filter(|s| in_pen(s.at())).count()
    }

    /// The middle of the flock.
    pub fn centre(&self) -> Vec3 {
        self.sheep.iter().map(|s| s.pos).sum::<Vec3>() / self.sheep.len().max(1) as f32
    }

    /// One step of the island's clock. `rovers` are every machine on wheels
    /// that could worry them, the player's first. True if the player's rover
    /// ran into one of them hard.
    pub fn step(&mut self, world: &World, rovers: &mut [&mut Rover], people: &[Resident], items: &[Item], minute: f32, dt: f32, events: &mut Vec<Event>) -> bool {
        let mut hit = false;
        // They are solid, and heavier than a cooler: every step, for the ones in reach.
        for (k, rover) in rovers.iter_mut().enumerate() {
            for s in &mut self.sheep {
                if s.pos.distance_squared(rover.pos) < 6.0 {
                    hit |= touch(s, world, rover, dt) && k == 0;
                }
            }
        }
        // What they make of it all is slower: sixty times a second with a
        // rover about, a few times a second with nobody there to see.
        self.carry += dt;
        let player = rovers.first().map(|r| r.pos);
        let seen = player.is_some_and(|p| self.sheep.iter().any(|s| s.pos.distance_squared(p) < 500.0 * 500.0));
        let every = if seen { 1.0 / 60.0 } else { 0.25 };
        if self.carry < every {
            return hit;
        }
        let dt = self.carry;
        self.carry = 0.0;
        let shepherd = people.get(SORREL).filter(|p| p.outdoors()).map(|p| p.at());
        let walkers: Vec<Vec2> = people.iter().filter(|p| p.outdoors()).map(|p| p.at()).collect();
        let spots: Vec<Vec2> = self.sheep.iter().map(|s| s.at()).collect();
        let sizes: Vec<f32> = self.sheep.iter().map(|s| s.size).collect();
        let loose = || items.iter().filter(|it| !it.carried && it.sunk <= 0.0);
        // Something to eat, how far back from it they stand, and whether it
        // was brought.
        let fodder: Vec<(Vec2, f32, bool)> = loose().filter(|it| it.kind.fodder() && it.vel.length() < 1.2).map(|it| (it.pos.xz(), it.half.x + 0.75, it.pos.distance(it.home.0) > BROUGHT)).collect();
        // And anything big enough to flatten one of them, on its way down a hill.
        let rolling: Vec<(Vec3, Vec2)> = loose().filter(|it| it.kind.round().is_some_and(|r| r > 0.4) && it.vel.xz().length() > 2.0).map(|it| (it.pos, it.vel.xz())).collect();
        let mut eating = 0;
        let night = !(5.0 * 60.0 + 40.0..20.0 * 60.0 + 30.0).contains(&minute);
        let noon = (12.5 * 60.0..14.5 * 60.0).contains(&minute);
        for i in 0..self.sheep.len() {
            let at = spots[i];
            let mother = self.sheep[i].mother.map(|m| spots[m]);
            let s = &mut self.sheep[i];
            let calm = s.bold || s.mother.is_some();
            // Anything on wheels.
            let mut flee = Vec2::ZERO;
            let mut fright = 0.0f32;
            s.gaze = None;
            let mut lure: Option<Vec2> = None;
            for r in rovers.iter() {
                let rel = at - r.pos.xz();
                let d = rel.length();
                if (r.pos.y - s.pos.y).abs() > 3.5 || d > 30.0 {
                    continue;
                }
                let v = r.vel.xz();
                let pace = v.length();
                if d < 6.0 || (d < 15.0 && pace > 0.3) {
                    s.gaze = Some(r.pos);
                }
                let zone = if pace < 0.4 { 0.95 } else { (3.2 + 1.5 * pace).min(16.0) * if s.bold { 0.4 } else { 1.0 } };
                if d < zone {
                    let away = rel / d.max(0.01);
                    // Off to the side of the line it is taking, if it is coming.
                    let side = if pace > 0.4 && rel.dot(v) > 0.0 { (rel - v * (rel.dot(v) / (pace * pace))).normalize_or_zero() } else { Vec2::ZERO };
                    let near = 1.0 - d / zone;
                    flee += (away + side * 0.7) * near;
                    fright = fright.max(if pace < 0.4 { 0.12 } else { (near * (0.45 + 0.13 * pace)).min(1.0) });
                }
                if s.bold && (0.3..2.6).contains(&pace) && (1.2..12.0).contains(&d) {
                    lure = Some(r.pos.xz());
                    s.follow = 8.0;
                } else if s.bold && s.follow > 0.0 && d < 14.0 {
                    lure = Some(r.pos.xz());
                }
            }
            for (p, v) in &rolling {
                let rel = at - p.xz();
                let (d, ahead) = (rel.length(), rel.dot(*v));
                if d < 12.0 && ahead > 0.0 {
                    s.gaze = Some(*p);
                    // Off its line, to whichever side of that she is already.
                    let aside = rel - *v * (ahead / v.length_squared());
                    flee += aside.normalize_or(v.perp().normalize_or_zero()) + rel / d.max(0.01) * 0.3;
                    fright = fright.max(1.0 - 0.5 * d / 12.0);
                }
            }
            if fright > 0.0 {
                s.fear = s.fear.max(fright);
                s.flee = flee.normalize_or_zero();
                if fright > 0.2 {
                    s.moved_by_rover = 60.0;
                }
            }
            s.fear = (s.fear - 0.45 * dt).max(0.0);
            s.follow = (s.follow - dt).max(0.0);
            s.moved_by_rover = (s.moved_by_rover - dt).max(0.0);
            let (flock_home, led) = ground(minute, shepherd, at);
            // Out of sight of the others by day, she stays and grazes where she has got to.
            let home = match flock_home {
                Ground::Around(c, _) if !led && c.distance(at) > SIGHT => {
                    if s.anchor.distance(at) > 7.0 {
                        s.anchor = at;
                    }
                    Ground::Around(s.anchor, 7.5)
                }
                _ => flock_home,
            };
            // What she wants: a direction, a pace, and what it looks like.
            let (mut want, mut pace) = (Vec2::ZERO, 0.0);
            let doing;
            let hungry = !led && !night && home != Ground::Pen;
            let food = fodder.iter().filter(|_| hungry).map(|f| (f.0.distance(at), f)).filter(|(d, _)| *d < SMELLS).min_by(|a, b| a.0.total_cmp(&b.0));
            if s.frightened() {
                // Away from it, and in among the others.
                let mut mates: Vec<(f32, Vec2)> = spots.iter().enumerate().filter(|(j, _)| *j != i).map(|(_, p)| (p.distance(at), *p)).filter(|(d, _)| *d < 18.0).collect();
                mates.sort_by(|a, b| a.0.total_cmp(&b.0));
                let n = mates.len().min(3);
                let huddle = if n > 0 {
                    let mid = mates[..n].iter().map(|m| m.1).sum::<Vec2>() / n as f32;
                    if mid.distance(at) > 1.8 { (mid - at).normalize_or_zero() * 0.6 } else { Vec2::ZERO }
                } else {
                    Vec2::ZERO
                };
                want = (s.flee + huddle).normalize_or_zero();
                pace = 1.1 + 3.4 * s.fear;
                doing = if s.fear > 0.3 { Doing::Running } else { Doing::Walking };
            } else if let Some(to) = lure.filter(|to| !led && !night && minute < FOLD && to.distance(PEN) < NERVE) {
                let gap = to - at;
                let d = gap.length();
                s.moved_by_rover = 60.0;
                doing = Doing::Following;
                if d > 2.1 {
                    want = gap / d;
                    pace = if d > 5.0 { 2.5 } else { 1.3 };
                }
                if !self.followed && d < 6.0 {
                    self.followed = true;
                    events.push(Event::Flock(Followed));
                }
            } else if let Some((d, &(food, room, brought))) = food {
                // Up to it, then head down until something disturbs her.
                (s.wander, s.anchor, s.timer) = (at, at, 0.0);
                if brought {
                    s.moved_by_rover = 60.0;
                }
                if d > room + 1.6 || d > room && s.doing != Doing::Grazing {
                    want = (via(at, food) - at).normalize_or_zero();
                    pace = if d > 9.0 { 1.9 } else { 1.0 };
                    doing = Doing::Walking;
                } else {
                    doing = Doing::Grazing;
                    let off = wrap(heading_to(food - at) - s.heading);
                    s.heading = wrap(s.heading + off.clamp(-1.5 * dt, 1.5 * dt));
                    eating += brought as usize;
                }
            } else if let Some(m) = mother.filter(|m| m.distance(at) > 2.6) {
                let to = via(at, m);
                want = (to - at).normalize_or_zero();
                pace = if m.distance(at) > 6.0 { 2.8 } else { 1.5 };
                doing = Doing::Walking;
            } else {
                let (centre, reach) = match home {
                    Ground::Pen => (slot(i), 0.7),
                    Ground::Around(c, r) => (c, r),
                };
                let off = centre.distance(at);
                let outside = match home {
                    Ground::Pen => !in_pen(at) || off > 3.5,
                    Ground::Around(..) => off > reach,
                };
                if outside {
                    // On her way to where the flock is.
                    let to = via(at, centre);
                    want = (to - at).normalize_or_zero();
                    pace = if led && off > 11.0 { 2.3 } else if led { 1.35 } else { 1.15 };
                    doing = Doing::Walking;
                    s.wander = at;
                    s.timer = 0.0;
                } else {
                    // At home on this ground: a bite, a step, a look round, a lie down.
                    s.timer -= dt;
                    let lie = (night && home == Ground::Pen) || (noon && !led && i % 3 == 0);
                    if s.timer <= 0.0 {
                        let (a, r, t) = (s.roll() * std::f32::consts::TAU, 1.5 + s.roll() * 5.0, s.roll());
                        let to = at + Vec2::new(a.cos(), a.sin()) * r;
                        let to = if to.distance(centre) > reach * 0.92 { at + (centre - at).normalize_or_zero() * r } else { to };
                        s.wander = match home {
                            Ground::Pen => slot(i),
                            Ground::Around(..) => to,
                        };
                        s.timer = 5.0 + t * 16.0;
                        s.idle = if t > 0.72 { Doing::Standing } else { Doing::Grazing };
                    }
                    let gap = s.wander - at;
                    doing = if lie { Doing::Lying } else if s.idle == Doing::Standing || s.gaze.is_some() && !calm { Doing::Standing } else { Doing::Grazing };
                    if gap.length() > 0.5 && doing == Doing::Grazing {
                        want = gap.normalize();
                        pace = 0.32;
                    }
                    if doing == Doing::Grazing || doing == Doing::Lying {
                        s.gaze = s.gaze.filter(|g| g.xz().distance(at) < 4.0);
                    }
                }
            }
            // Room between them, and round anybody on foot.
            let mut apart = Vec2::ZERO;
            for (j, p) in spots.iter().enumerate() {
                let gap = at - *p;
                let d = gap.length();
                let room = 0.62 * (sizes[i] + sizes[j]) * 0.5 + 0.1;
                if j != i && d < room && d > 1e-3 {
                    apart += gap / d * (room - d);
                }
            }
            let s = &mut self.sheep[i];
            for p in &walkers {
                let gap = at - *p;
                let d = gap.length();
                if d < 0.8 && d > 1e-3 {
                    apart += gap / d * (0.8 - d);
                }
            }
            let before = at;
            if want != Vec2::ZERO && pace > 0.0 {
                let off = wrap(heading_to(want) - s.heading);
                let rate = if pace > 2.0 { 5.0 } else { 2.6 };
                s.heading = wrap(s.heading + off.clamp(-rate * dt, rate * dt));
                let aim = pace * (1.0 - 0.8 * (off.abs() / 1.4).min(1.0));
                s.speed += (aim - s.speed).clamp(-6.0 * dt, 5.0 * dt);
            } else {
                s.speed = (s.speed - 5.0 * dt).max(0.0);
            }
            let mut by = dir(s.heading) * s.speed * dt + apart * (6.0 * dt).min(0.5);
            // Something solid in the way of somewhere she means to go: try round it.
            if s.stuck > 0.8 && want != Vec2::ZERO {
                let turn = if (s.stuck / 3.0) as u32 % 2 == 0 { 1.0 } else { -1.0 };
                by += Vec2::new(-want.y, want.x) * turn * pace.max(0.6) * dt;
            }
            if !s.shift(world, by) {
                // Water: no further that way.
                s.speed = 0.0;
                s.heading = wrap(s.heading + std::f32::consts::PI * 0.6);
                s.timer = 0.0;
                s.wander = at;
            }
            let made = s.at().distance(before);
            s.stuck = if pace > 0.5 && made < 0.3 * pace * dt { s.stuck + dt } else { (s.stuck - 2.0 * dt).max(0.0) };
            s.doing = doing;
            // Astray: a good way from both the pen and the walk, for a while.
            let off = s.at().distance(PEN).min(s.at().distance(WALK));
            s.far = if off > ASTRAY { s.far + dt } else { 0.0 };
            if s.far > 6.0 {
                s.astray = true;
            } else if s.astray && off < WALK_REACH + 6.0 {
                s.astray = false;
                if s.moved_by_rover > 0.0 {
                    events.push(Event::Flock(Herded(i)));
                }
            }
        }
        if eating >= 3 && !self.fed {
            self.fed = true;
            events.push(Event::Flock(Fed));
        }
        hit
    }
}

/// A sheep and a rover are both solid. True if it ran into her hard.
fn touch(s: &mut Sheep, world: &World, rover: &mut Rover, dt: f32) -> bool {
    let (o, h) = rover.spec.hull();
    let (nose, tail) = (o.z - h.z - 0.03, o.z + h.z + 0.03);
    let wide = h.x + 0.08;
    let local = rover.rot.inverse() * (Vec3::new(s.pos.x, rover.pos.y, s.pos.z) - rover.pos);
    let q = Vec3::new(local.x.clamp(-wide, wide), 0.0, local.z.clamp(nose, tail));
    let gap = Vec3::new(local.x - q.x, 0.0, local.z - q.z);
    let depth = s.radius() - gap.length();
    if depth <= 0.0 || rover.pos.y - s.pos.y > 0.9 * s.size + 0.4 {
        return false;
    }
    let n = rover.rot * if gap.length() > 1e-4 { gap.normalize() } else { Vec3::NEG_Z };
    let n = Vec3::new(n.x, 0.0, n.z).normalize_or_zero();
    let contact = rover.pos + rover.rot * q;
    let closing = rover.point_vel(contact).dot(n);
    // A lamb gives way; a ewe mostly does not.
    let firm = if s.size < 0.7 { 0.35 } else { 1.0 };
    rover.shove(contact, -n * (9000.0 * depth + 260.0 * closing.max(0.0)).min(4200.0) * firm);
    s.shift(world, Vec2::new(n.x, n.z) * depth.min(1.2 * dt));
    if closing > 0.6 {
        s.fear = s.fear.max((closing / 2.5).min(1.0));
        s.flee = Vec2::new(n.x, n.z);
        s.moved_by_rover = 60.0;
    }
    closing > 2.2
}
