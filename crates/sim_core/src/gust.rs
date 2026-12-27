//! A gust, an open umbrella, and whoever is holding it.
//!
//! Islanders put an umbrella up in rain when the wind is not too much for
//! one. The wind does not always agree. A gust is so many metres a second
//! of air for a few seconds, and an open canopy is most of a square metre
//! for it to push on, so what happens is a matter of weights: the push
//! against the ribs (which fold the wrong way when it is more than they
//! can take), against the paw on the handle (which opens when it is more
//! than that paw can hold), and against the body under it, which is
//! walked sideways and now and then sat down.
//!
//! An umbrella out of the hand is a light round thing in a strong wind. It
//! bowls along the lane on its rim, hops when the gust lifts it, curls
//! into the lee of a building and lies there until the wind finds it
//! again, is held flat against a windward wall, goes up onto a roof or
//! out over the water. Its owner runs after it on wet ground at the pace
//! of their own legs, grabs when they are near enough and misses when it
//! is going faster than they are; someone coming the other way may put a
//! foot on it, step out of its way or never see it at all.
//!
//! All of that is played out by `Flight`, a tick at a time, from where the
//! walker really was, in the wind the island really has, among the walls
//! and the people who were really there. Nothing is picked beforehand.
//!
//! What must stay true:
//! - The umbrella is the walker's own, by serial, and is somewhere all the
//!   time: in the hand, in the bag, lying where it fetched up, or brought
//!   back to the door. One the sea has is past use.
//! - Nobody's day is rewritten. The island says when it was over; the
//!   picture (`sim_preview::gust`) steps the same `Flight` and decides
//!   nothing.
use super::*;
use crate::dialogue::Line;
use crate::geography::ground::{Ground, SEA_LEVEL};
use crate::stories::Told;
use std::fmt::Write;

pub const SYSTEM: &str = "street";
/// How many the island keeps.
const KEPT: usize = 40;
/// Steps of the flight in a second.
pub const HZ: f32 = 30.;
const DT: f32 = 1. / HZ;
/// No flight is followed longer than this.
const LONGEST: f32 = 75.;
/// Wind, km/h, below which nothing is taken from anybody.
const CALM: u64 = 26;
/// The quiet between two on the whole island.
const APART: Minute = 20;
/// How long someone who has had one go keeps it shut in a wind.
const SHY: Minute = 14 * 1440;
/// The wind someone like that will still open it in.
pub(crate) const SHY_WIND: u64 = 24;
/// How far round a walker walls and people are looked for.
const NEAR: f32 = 70.;
/// A roof's eaves.
const EAVES: f32 = 3.1;
/// Between gusts the air is this much of what the mast reads.
const LULL: f32 = 0.62;
/// The wind that keeps an open umbrella bowling along the ground, and the
/// wind that gets one going again once its handle has dug in.
const ROLLS: f32 = 6.;
const ROUSE: f32 = 7.;
/// Going over, lying there and getting up again, in seconds.
const DOWN: f32 = 4.4;
/// How long an owner goes on running after it.
const PATIENCE: f32 = 32.;

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct V {
    pub x: f32,
    pub y: f32,
}

impl V {
    pub const ZERO: V = V { x: 0., y: 0. };
    pub fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }
    pub fn len(self) -> f32 {
        self.x.hypot(self.y)
    }
    pub fn dot(self, o: V) -> f32 {
        self.x * o.x + self.y * o.y
    }
    pub fn unit(self) -> V {
        let l = self.len();
        if l > 1e-5 { self * (1. / l) } else { V::ZERO }
    }
    pub fn perp(self) -> V {
        V::new(-self.y, self.x)
    }
}
impl std::ops::Add for V {
    type Output = V;
    fn add(self, o: V) -> V {
        V::new(self.x + o.x, self.y + o.y)
    }
}
impl std::ops::Sub for V {
    type Output = V;
    fn sub(self, o: V) -> V {
        V::new(self.x - o.x, self.y - o.y)
    }
}
impl std::ops::Mul<f32> for V {
    type Output = V;
    fn mul(self, k: f32) -> V {
        V::new(self.x * k, self.y * k)
    }
}

/// What a body brings to it.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Build {
    /// Kilograms.
    pub mass: f32,
    /// Newtons one paw keeps hold of.
    pub grip: f32,
    /// Flat out on a dry road, metres a second.
    pub pace: f32,
    /// Cuts a corner at full tilt and dives for things.
    pub rash: bool,
}

impl Build {
    pub fn of(p: &Person) -> Self {
        let wide = match p.build.as_str() {
            "broad" => 1.18,
            "narrow" => 0.86,
            _ => 1.,
        };
        let (mass, grip, pace) = match p.age {
            0..=12 => {
                let grown = 0.55 + 0.035 * p.age as f32;
                (70. * grown * grown * grown * 1.15, 30. + 2. * p.age as f32, 3. + 0.06 * p.age as f32)
            }
            13..=59 => (70., 104., 4.6),
            _ => (66., 70., 3.1),
        };
        Build { mass: mass * wide, grip: grip * wide, pace: pace * (1.12 - 0.12 * wide), rash: p.age < 25 || p.duty < 40 }
    }
}

/// Somebody else walking there when it happened.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Other {
    pub who: Id,
    /// Metres from the walker, east and south.
    pub at: V,
    /// The way they were walking.
    pub going: V,
    /// The kind to go after somebody else's umbrella.
    pub keen: bool,
    pub build: Build,
}

/// Everything the flight starts from.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Launch {
    /// Where the walker was (east, south, up).
    pub origin: [f64; 3],
    /// The way they were walking.
    pub going: V,
    /// The air's own speed at the height of a hand, metres a second, east
    /// and south, before the gust.
    pub wind: V,
    /// How many times that the gust is at its height.
    pub peak: f32,
    pub seed: u64,
    pub owner: Build,
    /// Whether the walker gets the canopy round into it in time.
    pub braces: bool,
    /// The push, in newtons, that folds this umbrella's ribs back.
    pub stiff: f32,
    /// Where the sea stands, metres.
    pub sea: f32,
    #[serde(default)]
    pub others: Vec<Other>,
}

/// A building's ground floor, as the flight meets it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wall {
    pub room: Id,
    pub centre: V,
    pub half: V,
    cos: f32,
    sin: f32,
}

impl Wall {
    pub(crate) fn local(&self, p: V) -> V {
        let d = p - self.centre;
        V::new(d.x * self.cos - d.y * self.sin, d.x * self.sin + d.y * self.cos)
    }
    pub(crate) fn world(&self, l: V) -> V {
        V::new(l.x * self.cos + l.y * self.sin, -l.x * self.sin + l.y * self.cos)
    }
    pub(crate) fn holds(&self, p: V, grown: f32) -> bool {
        let l = self.local(p);
        l.x.abs() < self.half.x + grown && l.y.abs() < self.half.y + grown
    }
    /// Whether the straight way from `a` to `b` goes through it.
    pub(crate) fn crosses(&self, a: V, b: V, grown: f32) -> bool {
        let (la, lb) = (self.local(a), self.local(b));
        let (mut t0, mut t1) = (0f32, 1f32);
        for (s, e, h) in [(la.x, lb.x, self.half.x + grown), (la.y, lb.y, self.half.y + grown)] {
            let d = e - s;
            if d.abs() < 1e-6 {
                if s.abs() > h {
                    return false;
                }
            } else {
                let (u, v) = ((-h - s) / d, (h - s) / d);
                t0 = t0.max(u.min(v));
                t1 = t1.min(u.max(v));
            }
        }
        t0 < t1
    }
    /// The nearest way out for something inside it: where, and the way
    /// the wall faces there.
    pub(crate) fn out(&self, p: V, grown: f32) -> (V, V) {
        let l = self.local(p);
        let (px, py) = (self.half.x + grown - l.x.abs(), self.half.y + grown - l.y.abs());
        let (l, n) = if px < py {
            let s = if l.x < 0. { -1. } else { 1. };
            (V::new(s * (self.half.x + grown), l.y), V::new(s, 0.))
        } else {
            let s = if l.y < 0. { -1. } else { 1. };
            (V::new(l.x, s * (self.half.y + grown)), V::new(0., s))
        };
        (self.centre + self.world(l), self.world(n))
    }
    pub(crate) fn corners(&self, grown: f32) -> [V; 4] {
        let (hx, hy) = (self.half.x + grown, self.half.y + grown);
        [(-1., -1.), (1., -1.), (1., 1.), (-1., 1.)].map(|(a, b): (f32, f32)| self.centre + self.world(V::new(a * hx, b * hy)))
    }
}

/// The buildings near a place, in metres from it.
pub fn walls_near(d: &Content, origin: [f64; 3]) -> Vec<Wall> {
    walls_within(d, origin, NEAR + 20.)
}

/// The buildings within `reach` metres of a place.
pub fn walls_within(d: &Content, origin: [f64; 3], reach: f32) -> Vec<Wall> {
    d.rooms
        .iter()
        .enumerate()
        .filter(|(_, r)| !r.outdoor && r.building != "outside" && r.z == 0.)
        .filter_map(|(j, r)| {
            let yaw = d.yaw(j);
            let centre = V::new((r.x - origin[0]) as f32, (r.y - origin[1]) as f32);
            (yaw.is_finite() && centre.len() < reach).then(|| Wall {
                room: j,
                centre,
                half: V::new(r.width as f32 / 2., r.depth as f32 / 2.),
                cos: yaw.cos() as f32,
                sin: yaw.sin() as f32,
            })
        })
        .collect()
}

/// Where the umbrella is in all this.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Brolly {
    /// Up, in its owner's hand.
    Held,
    /// In the hand, inside out.
    Inverted,
    /// Going with the wind.
    Loose,
    /// Lying where the wind left it.
    Still,
    /// Held flat against a wall of this room by the wind.
    Pinned(Id),
    /// Round somebody who never saw it (a slot).
    Snagged(usize),
    /// In somebody's hands (a slot).
    Caught(usize),
    /// On the roof of this room.
    Roof(Id),
    Sea,
}

/// Something that happened in it, for whoever tells it.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Happening {
    Inverted,
    /// Out of the hand.
    Wrenched,
    /// The walker hung on and was sat down.
    Dragged,
    Hop,
    Wall(Id),
    Pinned(Id),
    /// Came off a wall again.
    Freed,
    /// Lay down in a lee.
    Lay,
    /// Got up and went on.
    Rose,
    Roof(Id),
    Sea,
    /// A grab that closed on air (a slot).
    Lunge(usize),
    /// Dived for it and landed (a slot).
    Dive(usize),
    /// Feet went on the wet at a turn (a slot).
    Slip(usize),
    /// Somebody saw it coming and went for it (a slot).
    Joined(usize),
    /// Somebody stepped out of its way (a slot).
    Dodged(usize),
    Snagged(usize),
    Caught(usize),
    /// Given back to its owner by this slot.
    Handed(usize),
    GaveUp,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// Walking on, none the wiser.
    Walking,
    /// Standing, looking at it.
    Watching,
    Chasing,
    /// Going over to whoever has it.
    Meeting,
    /// Holding it.
    Holding,
}

/// A body in it: slot 0 is the owner, the rest are `Launch::others`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Runner {
    pub at: V,
    pub vel: V,
    pub facing: V,
    pub mode: Mode,
    /// Seconds still on the ground.
    pub down: f32,
    /// Seconds still off balance after a grab or a knock.
    pub stumble: f32,
    /// Seconds before another grab.
    cool: f32,
    /// How long they have been looking at it.
    noticed: f32,
    start: V,
    pub ran: f32,
    pub lunges: u8,
    pub slips: u8,
}

/// One gust and everything after it, a tick at a time.
#[derive(Clone, Debug)]
pub struct Flight {
    pub launch: Launch,
    pub walls: Vec<Wall>,
    pub tick: u32,
    pub state: Brolly,
    pub at: V,
    /// Height of its middle above the ground.
    pub h: f32,
    pub vel: V,
    pub vh: f32,
    /// How far it has rolled, for whoever draws it turning.
    pub rolled: f32,
    /// How far it went from the hand.
    pub went: f32,
    pub runners: Vec<Runner>,
    pub seen: Vec<(u32, Happening)>,
    /// The tick it left the hand.
    pub loose: Option<u32>,
    /// The tick everything was settled.
    pub over: Option<u32>,
    braced: bool,
    clings: bool,
    pin: f32,
    hop: f32,
    settle: f32,
    phases: [f32; 4],
}

fn smooth(x: f32) -> f32 {
    let x = x.clamp(0., 1.);
    x * x * (3. - 2. * x)
}

impl Flight {
    pub fn new(launch: Launch, walls: Vec<Wall>) -> Self {
        let phase = |k: u64| (draw(launch.seed, k as Id, 77) % 6283) as f32 / 1000.;
        let phases = [phase(1), phase(2), phase(3), phase(4)];
        let mut runners = vec![Runner {
            at: V::ZERO,
            vel: launch.going * 1.3,
            facing: launch.going,
            mode: Mode::Walking,
            down: 0.,
            stumble: 0.,
            cool: 0.,
            noticed: 0.,
            start: V::ZERO,
            ran: 0.,
            lunges: 0,
            slips: 0,
        }];
        runners.extend(launch.others.iter().map(|o| Runner {
            at: o.at,
            vel: o.going * 1.3,
            facing: o.going,
            mode: Mode::Walking,
            down: 0.,
            stumble: 0.,
            cool: 0.,
            noticed: 0.,
            start: o.at,
            ran: 0.,
            lunges: 0,
            slips: 0,
        }));
        let clings = launch.owner.rash && draw(launch.seed, 5, 78) % 100 < 45;
        Flight {
            walls,
            tick: 0,
            state: Brolly::Held,
            at: V::ZERO,
            h: 1.9,
            vel: V::ZERO,
            vh: 0.,
            rolled: 0.,
            went: 0.,
            runners,
            seen: vec![],
            loose: None,
            over: None,
            braced: false,
            clings,
            pin: 0.,
            hop: 0.,
            settle: 0.,
            phases,
            launch,
        }
    }

    pub fn seconds(&self) -> f32 {
        self.tick as f32 * DT
    }

    pub fn build(&self, slot: usize) -> Build {
        if slot == 0 { self.launch.owner } else { self.launch.others[slot - 1].build }
    }

    /// Whose slot this resident has, if they are in it.
    pub fn slot(&self, who: Id, owner: Id) -> Option<usize> {
        if who == owner {
            return Some(0);
        }
        self.launch.others.iter().position(|o| o.who == who).map(|k| k + 1)
    }

    /// How hard it is blowing, as a multiple of the wind before the gust.
    pub fn gust(&self, t: f32) -> f32 {
        let [a, b, c, _] = self.phases;
        // The gust that starts it, then others at their own intervals.
        let first = smooth(t / 0.9) * (1. - 0.85 * smooth((t - 2.6) / 2.4));
        let later = (((t - 4.) / 8.5 * std::f32::consts::TAU + a).sin().max(0.)).powi(3) * smooth((t - 4.) / 2.) * 0.75;
        let flutter = 0.1 * (t * 2.3 + b).sin() + 0.06 * (t * 5.1 + c).sin();
        (LULL + (self.launch.peak - LULL) * first.max(later) + flutter).max(0.35)
    }

    /// The open air's velocity at a moment.
    pub fn air(&self, t: f32) -> V {
        let [_, b, c, d] = self.phases;
        let veer = 0.22 * (t * 0.5 + d).sin() + 0.1 * (t * 1.3 + b + c).sin();
        let (s, k) = veer.sin_cos();
        let w = self.launch.wind;
        V::new(w.x * k - w.y * s, w.x * s + w.y * k) * self.gust(t)
    }

    /// The air where something is: a building just upwind takes most of it.
    fn air_at(&self, p: V, h: f32, t: f32) -> V {
        let w = self.air(t);
        if h > EAVES {
            return w;
        }
        let up = p - w.unit() * 7.;
        if self.walls.iter().any(|wall| !wall.holds(p, 0.2) && wall.crosses(p, up, 0.)) { w * 0.28 } else { w }
    }

    fn note(&mut self, h: Happening) {
        self.seen.push((self.tick, h));
    }

    /// The way round a building toward `to`.
    fn steer(&self, from: V, to: V) -> V {
        let Some(wall) = self.walls.iter().filter(|w| !w.holds(to, 0.7) && w.crosses(from, to, 0.45)).min_by(|a, b| (a.centre - from).len().total_cmp(&(b.centre - from).len())) else {
            return to;
        };
        wall.corners(0.95)
            .into_iter()
            .filter(|&c| !wall.crosses(from, c, 0.4))
            .min_by(|&a, &b| ((a - from).len() + (to - a).len()).total_cmp(&((b - from).len() + (to - b).len())))
            .unwrap_or(to)
    }

    fn let_go(&mut self, w: V) {
        self.state = Brolly::Loose;
        self.loose = Some(self.tick);
        self.at = self.runners[0].at + w.unit() * 0.4;
        self.h = 1.9;
        self.vel = w * 0.45;
        self.vh = 1.2;
        self.runners[0].mode = Mode::Chasing;
        self.runners[0].cool = 0.55;
    }

    /// One tick. `wet` says whether a place (metres from the walker) is
    /// under water.
    pub fn step(&mut self, wet: &dyn Fn(V) -> bool) {
        if self.over.is_some() {
            return;
        }
        self.tick += 1;
        let t = self.seconds();
        match self.state {
            Brolly::Held | Brolly::Inverted => self.in_hand(t),
            _ => {
                self.fly(t, wet);
                self.people(t, wet);
            }
        }
        if t >= LONGEST && self.over.is_none() {
            if self.state == Brolly::Loose || self.state == Brolly::Still || matches!(self.state, Brolly::Pinned(_)) {
                self.note(Happening::GaveUp);
            }
            self.over = Some(self.tick);
        }
    }

    /// The gust against the canopy, the ribs, the paw and the body.
    fn in_hand(&mut self, t: f32) {
        let w = self.air(t);
        let speed = w.len();
        let owner = self.launch.owner;
        if self.state == Brolly::Inverted {
            // Stood in the lane, hauling it the right way round.
            let r = &mut self.runners[0];
            r.vel = r.vel * (1. - 5. * DT).max(0.);
            r.at = r.at + r.vel * DT;
            self.settle += DT;
            if self.settle > 3.2 {
                self.over = Some(self.tick);
            }
            return;
        }
        if self.launch.braces && t > 0.35 {
            self.braced = true;
        }
        // Most of a square metre, edge on to it once it is turned round.
        let push = 0.7 * speed * speed * if self.braced { 0.4 } else { 1. };
        let grip = owner.grip * if self.clings { 1.65 } else { 1. };
        let r = &mut self.runners[0];
        // The body is pushed and steps to stay under itself.
        let walk = self.launch.going * 1.3 * (1. - smooth(push / 60.));
        r.vel = r.vel + ((walk - r.vel) * 3. + w.unit() * (push / owner.mass)) * DT;
        r.at = r.at + r.vel * DT;
        if push > 25. {
            r.facing = (r.facing + (w.unit() * -1. - r.facing) * (2. * DT)).unit();
        }
        let aside = (r.vel - walk).dot(w.unit());
        if !self.braced && push > self.launch.stiff && self.launch.stiff <= grip {
            self.state = Brolly::Inverted;
            self.runners[0].stumble = 0.6;
            self.note(Happening::Inverted);
        } else if push > grip {
            self.note(Happening::Wrenched);
            self.let_go(w);
        } else if self.clings && aside > if owner.mass < 45. { 0.8 } else { 1.15 } {
            // Hung on with both paws and went with it.
            self.note(Happening::Dragged);
            self.runners[0].down = DOWN;
            self.runners[0].slips += 1;
            self.let_go(w);
        } else if t > 5.5 {
            // It blew itself out and the umbrella is still up.
            self.over = Some(self.tick);
        }
    }

    /// The umbrella by itself.
    fn fly(&mut self, t: f32, wet: &dyn Fn(V) -> bool) {
        let w = self.air_at(self.at, self.h, t);
        let speed = w.len();
        self.hop = (self.hop - DT).max(0.);
        match self.state {
            Brolly::Loose => {}
            Brolly::Still => {
                if speed > ROUSE {
                    self.state = Brolly::Loose;
                    self.note(Happening::Rose);
                }
                return;
            }
            Brolly::Pinned(room) => {
                // Held there for as long as the wind leans on the wall.
                let Some(wall) = self.walls.iter().find(|x| x.room == room) else { return };
                let (_, n) = wall.out(self.at, 0.3);
                if self.air(t).dot(n) > -2.4 {
                    self.state = Brolly::Loose;
                    self.pin = 0.;
                    self.vel = V::ZERO;
                    self.note(Happening::Freed);
                }
                return;
            }
            _ => return,
        }
        let from = self.at;
        if self.h > 0.02 || self.vh > 0. {
            // In the air it is the wind's.
            self.vel = self.vel + (w - self.vel) * (2.2 * DT);
            let flutter = 0.9 + 0.3 * (t * 3.7 + self.phases[2]).sin();
            let lift = 9.8 * ((w - self.vel).len() / 9.).powi(2) * flutter * (1. - self.h / 5.).max(0.);
            self.vh += (-9.8 - self.vh * 4. + lift) * DT;
        } else {
            // On the ground it bowls along on its rim, in curves.
            self.vh = 0.;
            if speed > ROLLS {
                let curl = w.unit().perp() * (1.3 * (t * 1.1 + self.phases[3]).sin() * speed / 8.);
                self.vel = self.vel + ((w * 0.45 - self.vel) * 3. + curl) * DT;
                if speed > 8.2 && self.hop <= 0. && (t * 3.7 + self.phases[2]).sin() > 0.55 {
                    self.vh = 1.4 + 0.3 * (speed - 8.);
                    self.hop = 1.3;
                    self.note(Happening::Hop);
                }
            } else {
                let v = self.vel.len();
                self.vel = if v > 2.6 * DT { self.vel * (1. - 2.6 * DT / v) } else { V::ZERO };
                if v < 0.15 {
                    self.settle += DT;
                    if self.settle > 0.5 {
                        self.state = Brolly::Still;
                        self.settle = 0.;
                        self.note(Happening::Lay);
                        return;
                    }
                } else {
                    self.settle = 0.;
                }
            }
        }
        self.at = self.at + self.vel * DT;
        self.h = (self.h + self.vh * DT).max(0.);
        // Walls.
        let mut pressed = false;
        for k in 0..self.walls.len() {
            let wall = self.walls[k];
            if !wall.holds(self.at, 0.3) {
                continue;
            }
            if self.h >= EAVES {
                if wall.holds(self.at, -0.4) && self.vh <= 0. && self.h < EAVES + 0.25 {
                    self.state = Brolly::Roof(wall.room);
                    self.note(Happening::Roof(wall.room));
                    return;
                }
                continue;
            }
            let (out, n) = wall.out(self.at, 0.3);
            self.at = out;
            let into = self.vel.dot(n);
            if into < -2. && self.pin == 0. {
                self.note(Happening::Wall(wall.room));
            }
            if into < 0. {
                self.vel = self.vel - n * (into * 1.2);
            }
            // Held flat when the wind is square on to the wall.
            let open = self.air(t);
            let (lean, along) = (-open.dot(n), open.dot(n.perp()).abs());
            if lean > 3. && lean > 1.3 * along {
                pressed = true;
                self.pin += DT;
                if self.pin > 0.45 {
                    self.state = Brolly::Pinned(wall.room);
                    self.vel = V::ZERO;
                    self.vh = 0.;
                    self.h = self.h.clamp(0.45, 1.3);
                    self.note(Happening::Pinned(wall.room));
                    return;
                }
            }
        }
        if !pressed {
            self.pin = 0.;
        }
        let moved = (self.at - from).len();
        self.rolled += moved;
        self.went += moved;
        if self.h < 0.15 && wet(self.at) {
            self.state = Brolly::Sea;
            self.note(Happening::Sea);
        }
    }

    /// Everybody on their feet.
    fn people(&mut self, t: f32, wet: &dyn Fn(V) -> bool) {
        let since = (self.tick - self.loose.unwrap_or(self.tick)) as f32 * DT;
        let free = matches!(self.state, Brolly::Loose | Brolly::Still | Brolly::Pinned(_));
        for k in 0..self.runners.len() {
            let build = self.build(k);
            let mut r = self.runners[k];
            r.cool = (r.cool - DT).max(0.);
            r.stumble = (r.stumble - DT).max(0.);
            if r.down > 0. {
                r.down = (r.down - DT).max(0.);
                r.vel = r.vel * (1. - 4. * DT).max(0.);
                r.at = r.at + r.vel * DT;
                self.runners[k] = r;
                continue;
            }
            let to = self.at - r.at;
            let far = to.len();
            // Somebody walking along sees it, or hears the shout.
            if k > 0 && r.mode == Mode::Walking && free {
                let ahead = to.unit().dot(r.facing) > 0.15;
                if far < 18. && (ahead || since > 1.6) {
                    r.noticed += DT;
                }
                if r.noticed > 0.45 {
                    if self.launch.others[k - 1].keen {
                        r.mode = Mode::Chasing;
                        self.note(Happening::Joined(k));
                    } else {
                        r.mode = Mode::Watching;
                    }
                }
            }
            let mut want = V::ZERO;
            match r.mode {
                Mode::Walking => want = r.facing * 1.3,
                Mode::Holding => {}
                Mode::Watching => {
                    r.facing = (r.facing + (to.unit() - r.facing) * (4. * DT)).unit();
                    // Out of its way, if it is coming at them.
                    let closing = self.vel.dot(to.unit() * -1.);
                    if k > 0 && self.state == Brolly::Loose && far < 4.5 && closing > 1.5 {
                        let side = self.vel.unit().perp();
                        let side = if side.dot(to) > 0. { side * -1. } else { side };
                        want = side * 2.2;
                        if r.cool <= 0. {
                            r.cool = 4.;
                            self.note(Happening::Dodged(k));
                        }
                    }
                }
                Mode::Meeting => {
                    let (Brolly::Caught(j) | Brolly::Snagged(j)) = self.state else {
                        r.mode = Mode::Watching;
                        self.runners[k] = r;
                        continue;
                    };
                    let them = self.runners[j].at - r.at;
                    r.facing = them.unit();
                    if them.len() > 1.15 {
                        let aim = self.steer(r.at, self.runners[j].at) - r.at;
                        want = aim.unit() * 2.2f32.min(build.pace);
                    } else if self.state == Brolly::Caught(j) && self.runners[j].stumble <= 0. {
                        self.note(Happening::Handed(j));
                        self.state = Brolly::Caught(0);
                        r.mode = Mode::Holding;
                        self.runners[j].mode = Mode::Watching;
                        self.settle = 0.;
                    }
                }
                Mode::Chasing => {
                    if !free {
                        // Somebody has it, or nobody ever will.
                        r.mode = match self.state {
                            Brolly::Caught(j) | Brolly::Snagged(j) if k == 0 && j != 0 => Mode::Meeting,
                            Brolly::Caught(j) if j == k => Mode::Holding,
                            _ => Mode::Watching,
                        };
                        self.runners[k] = r;
                        continue;
                    }
                    let moving = self.state == Brolly::Loose;
                    let lead = if moving { (far / build.pace).min(1.1) } else { 0. };
                    let mark = self.at + self.vel * lead;
                    // A helper does not leave their own errand far behind.
                    if k > 0 && ((mark - r.start).len() > 16. || since > 25.) {
                        r.mode = Mode::Watching;
                        self.runners[k] = r;
                        continue;
                    }
                    let aim = self.steer(r.at, mark) - r.at;
                    let mut pace = build.pace * if r.stumble > 0. { 0.35 } else { 1. };
                    if !moving && far < 2.5 {
                        pace = pace.min(1. + far);
                    }
                    // A hard turn at a run on wet ground.
                    let going = r.vel.len();
                    if going > 3.3 && r.vel.unit().dot(aim.unit()) < 0.2 {
                        if build.rash && r.stumble <= 0. {
                            r.down = DOWN;
                            r.slips += 1;
                            r.vel = r.vel * 0.6;
                            self.note(Happening::Slip(k));
                            self.runners[k] = r;
                            continue;
                        }
                        pace = 1.4;
                    }
                    want = aim.unit() * pace;
                    r.facing = (r.facing + (aim.unit() - r.facing) * (8. * DT)).unit();
                    // Within reach.
                    if far < 0.95 && self.h < 2. && since > 0.3 {
                        let rel = (self.vel - r.vel).len();
                        let stamp = self.h < 0.25;
                        let there = matches!(self.state, Brolly::Loose | Brolly::Still | Brolly::Pinned(_));
                        if !there {
                        } else if !moving || rel < if stamp { 3.4 } else { 2.3 } {
                            self.state = Brolly::Caught(k);
                            self.vel = V::ZERO;
                            self.vh = 0.;
                            self.settle = 0.;
                            r.mode = Mode::Holding;
                            self.note(Happening::Caught(k));
                        } else if r.cool <= 0. {
                            r.cool = 1.6;
                            r.lunges += 1;
                            if build.rash && going > 3.6 {
                                r.down = DOWN;
                                self.note(Happening::Dive(k));
                            } else {
                                r.stumble = 0.9;
                                self.note(Happening::Lunge(k));
                            }
                        }
                    }
                }
            }
            // Legs: so much change of speed in a second on a wet road.
            let dv = want - r.vel;
            let most = 4.2 * DT;
            r.vel = if dv.len() > most { r.vel + dv.unit() * most } else { want };
            let next = r.at + r.vel * DT;
            if wet(next) {
                // Nobody follows an umbrella into the sea.
                r.vel = V::ZERO;
                if r.mode == Mode::Chasing && self.state == Brolly::Sea {
                    r.mode = Mode::Watching;
                }
            } else {
                r.ran += if r.mode == Mode::Chasing { (next - r.at).len() } else { 0. };
                r.at = next;
            }
            for wall in &self.walls {
                if wall.holds(r.at, 0.35) {
                    r.at = wall.out(r.at, 0.35).0;
                }
            }
            self.runners[k] = r;
        }
        // The umbrella meets somebody who was not looking.
        if self.state == Brolly::Loose && self.h < 1.9 {
            let hit = (1..self.runners.len()).find(|&k| {
                let r = &self.runners[k];
                r.mode == Mode::Walking && r.down <= 0. && (r.at - self.at).len() < 0.55
            });
            if let Some(k) = hit {
                let push = self.vel * 0.12;
                self.state = Brolly::Snagged(k);
                self.vel = V::ZERO;
                self.vh = 0.;
                self.settle = 0.;
                let r = &mut self.runners[k];
                r.vel = r.vel * 0.2 + push;
                r.stumble = 1.6;
                r.mode = Mode::Holding;
                self.note(Happening::Snagged(k));
            }
        }
        // How it ends.
        match self.state {
            Brolly::Snagged(k) => {
                // They get it off their head and find they are holding it.
                if self.runners[k].stumble <= 0. {
                    self.state = Brolly::Caught(k);
                }
                if self.runners[0].mode == Mode::Chasing || self.runners[0].mode == Mode::Watching {
                    self.runners[0].mode = Mode::Meeting;
                }
            }
            Brolly::Caught(0) => {
                self.settle += DT;
                if self.settle > 1.4 {
                    self.over = Some(self.tick);
                }
            }
            Brolly::Caught(_) => {
                if self.runners[0].mode != Mode::Meeting && self.runners[0].down <= 0. {
                    self.runners[0].mode = Mode::Meeting;
                }
            }
            Brolly::Sea | Brolly::Roof(_) => {
                self.settle += DT;
                for r in &mut self.runners {
                    if r.mode == Mode::Chasing && (r.at - self.at).len() < 6. {
                        r.mode = Mode::Watching;
                    }
                }
                if self.settle > 4. || self.runners[0].mode == Mode::Watching && self.settle > 2. {
                    self.over = Some(self.tick);
                }
            }
            _ => {
                let owner = &self.runners[0];
                let gap = (self.at - owner.at).len();
                if since > PATIENCE || gap > 60. || since > 10. && gap > 30. {
                    self.note(Happening::GaveUp);
                    self.runners[0].mode = Mode::Watching;
                    self.over = Some(self.tick);
                }
            }
        }
        let _ = t;
    }

    /// Run it to the end.
    pub fn play(&mut self, wet: &dyn Fn(V) -> bool) {
        while self.over.is_none() {
            self.step(wet);
        }
    }
}

/// How it came out.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum End {
    /// Inside out, and still in the hand.
    Inverted,
    /// Run down by its owner.
    Caught,
    /// Stopped by this resident, who gave it back.
    Stopped(Id),
    /// Went round this resident, who gave it back.
    Wrapped(Id),
    /// On this room's roof.
    Roof(Id),
    /// Left held against this room's wall.
    Wall(Id),
    /// Left lying, or still going.
    Left,
    Sea,
}

impl End {
    pub fn lodged(self) -> bool {
        matches!(self, End::Roof(_) | End::Wall(_) | End::Left)
    }
    pub fn helper(self) -> Option<Id> {
        match self {
            End::Stopped(j) | End::Wrapped(j) => Some(j),
            _ => None,
        }
    }
}

/// One umbrella the wind had a go at.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Gust {
    pub serial: u32,
    /// The umbrella.
    pub thing: u32,
    pub who: Id,
    /// The place they were walking into.
    pub room: Id,
    pub at: Minute,
    /// When it was over in the lane.
    pub until: Minute,
    pub launch: Launch,
    pub end: End,
    /// How long it took, in ticks, and how far the umbrella went.
    pub ticks: u32,
    pub went: f32,
    /// How far its owner ran, and what that cost.
    pub ran: f32,
    pub lunges: u8,
    pub slips: u8,
    /// Where it fetched up, metres from where it started (east, south, up).
    pub rest: [f32; 3],
    pub event: u64,
    #[serde(default)]
    pub closed: Option<u64>,
    /// Who brought it back from where it lodged, and the event.
    #[serde(default)]
    pub returned: Option<(Id, u64)>,
}

impl Gust {
    /// The flight as it began: step it to see it again.
    pub fn flight(&self, d: &Content) -> Flight {
        Flight::new(self.launch.clone(), walls_near(d, self.launch.origin))
    }
    /// Whether the umbrella is still lying where the wind left it.
    pub fn lying(&self) -> bool {
        self.end.lodged() && self.returned.is_none()
    }
    pub fn loose(&self) -> bool {
        self.end != End::Inverted
    }
    /// Where it fetched up, in the island's frame.
    pub fn resting(&self) -> [f64; 3] {
        let o = self.launch.origin;
        [o[0] + self.rest[0] as f64, o[1] + self.rest[1] as f64, self.rest[2] as f64]
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Gusts {
    #[serde(default)]
    pub all: Vec<Gust>,
    #[serde(default)]
    next: u32,
    #[serde(default)]
    last: Minute,
    /// Who keeps theirs shut in a wind, and until when.
    #[serde(default)]
    shy: BTreeMap<Id, Minute>,
}

impl Gusts {
    pub fn is_empty(&self) -> bool {
        self.all.is_empty() && self.next == 0
    }
}

fn first(name: &str) -> &str {
    name.split(' ').next().unwrap_or(name)
}

/// Whether a place, in metres from `origin`, is under water.
pub fn water<'a>(ground: &'a Ground, origin: [f64; 3], sea: f32) -> impl Fn(V) -> bool + 'a {
    move |p: V| ground.height(origin[0] + p.x as f64, origin[1] + p.y as f64) < sea as f64 - 0.15
}

fn metres(x: f32) -> String {
    let m = (x / 5.).round() as i32 * 5;
    if m < 10 { "a few metres".into() } else { format!("{m} metres") }
}

impl Sim {
    /// Every umbrella the wind has had a go at that the island remembers.
    pub fn gusts(&self) -> &[Gust] {
        &self.s.gusts.all
    }

    /// Whether this resident has had theirs taken lately.
    pub(crate) fn gust_shy(&self, i: Id) -> bool {
        self.s.gusts.shy.get(&i).is_some_and(|&until| self.s.clock.now < until)
    }

    /// Each minute: wet, windy walks under an umbrella are looked at, what
    /// is over in the lane is closed, and what lodged somewhere is found.
    pub(crate) fn update_gusts(&mut self) {
        let now = self.s.clock.now;
        for k in 0..self.s.gusts.all.len() {
            let g = &self.s.gusts.all[k];
            if g.closed.is_none() && now >= g.until {
                self.close_gust(k);
            }
            let g = &self.s.gusts.all[k];
            let due = g.closed.is_some() && g.lying() && now >= (g.at / 1440 + 1) * 1440 + 8 * 60 && now % 10 == 0;
            if due {
                self.find_gust(k);
            }
        }
        let weather = self.weather();
        if !weather.precip || weather.wind_kmh < CALM || now < self.s.gusts.last + APART && self.s.gusts.last > 0 {
            return;
        }
        let seed = self.s.seed;
        let hard = ((weather.wind_kmh - CALM + 2) as f32 / 14.).min(1.3);
        let odds = (260. * hard * hard) as u64;
        for i in 0..self.agents.len() {
            let a = self.get(i);
            if a.act != Travel || a.start >= now || a.end <= now || draw(seed, i, now ^ 0x6057) % 10_000 >= odds {
                continue;
            }
            if self.open_umbrella(i).is_some() && self.on_foot(i) && self.gust_hits(i) {
                break;
            }
        }
    }

    /// A gust finds this walker. Whether anything comes of it is the
    /// flight's to say; `true` if the island has something to remember.
    fn gust_hits(&mut self, i: Id) -> bool {
        let now = self.s.clock.now;
        let seed = self.s.seed;
        let d = &self.s.data;
        let a = self.get(i);
        let Some(thing) = self.open_umbrella(i) else { return false };
        let leg = d.travel_leg(a.room, a.target, a.crossing);
        let span = (a.end - a.start) as f64;
        let t = (now - a.start) as f64 / span;
        let (origin, _) = leg.sample(t);
        let (ahead, _) = leg.sample((t + 0.5 / span).min(1.));
        let going = V::new((ahead[0] - origin[0]) as f32, (ahead[1] - origin[1]) as f32).unit();
        if going == V::ZERO || leg.length() < 25. {
            return false;
        }
        let ground = Ground::new(seed, d);
        let sea = (SEA_LEVEL + crate::tides::tide_height(now)) as f32;
        // Out on the pier or in a boat there is nothing to play it on.
        if ground.height(origin[0], origin[1]) < sea as f64 + 0.3 {
            return false;
        }
        let weather = self.weather();
        let from = self.wind_from_deg_at(now);
        let bare = self.wind_exposure_from(origin[0], origin[1], from).clamp(0.5, 1.1);
        let bearing = from.to_radians();
        // Down among the houses, at the height of a hand, it is a little over
        // half of what the mast reads.
        let mean = weather.wind_kmh as f32 / 3.6 * 0.58 * bare as f32;
        let wind = V::new(-bearing.sin() as f32, bearing.cos() as f32) * mean;
        let roll = |salt: u64| draw(seed, i, now ^ salt.wrapping_mul(0x51ed));
        let p = &d.people[i];
        let worn = {
            let left = self.thing(thing).map_or(0, |t| t.left).max(0) as f32;
            let uses = self.item_of(thing).map_or(40, |item| item.uses).max(1) as f32;
            (left / uses).clamp(0., 1.)
        };
        let bond = |x: Id, y: Id| self.get(x).bonds.get(&y).map_or(0, |b| b.trust - 2 * b.rivalry);
        let others: Vec<Other> = (0..self.agents.len())
            .filter(|&j| j != i && self.on_foot(j))
            .filter_map(|j| {
                let b = self.get(j);
                if b.act != Travel || b.start > now || b.end <= now || b.room == b.target {
                    return None;
                }
                let leg = d.travel_leg(b.room, b.target, b.crossing);
                let span = (b.end - b.start) as f64;
                let t = (now - b.start) as f64 / span;
                let (here, _) = leg.sample(t);
                let at = V::new((here[0] - origin[0]) as f32, (here[1] - origin[1]) as f32);
                if at.len() > NEAR || at.len() < 1. {
                    return None;
                }
                let (next, _) = leg.sample((t + 0.5 / span).min(1.));
                let going = V::new((next[0] - here[0]) as f32, (next[1] - here[1]) as f32).unit();
                let q = &d.people[j];
                let free = self.armful(j) == 0 && b.carrying.is_none() && b.carried.is_none();
                Some(Other { who: j, at, going, keen: free && q.age >= 8 && q.community + 2 * bond(j, i) >= 52, build: Build::of(q) })
            })
            .take(6)
            .collect();
        let launch = Launch {
            origin,
            going,
            wind,
            peak: 1.45 + (roll(1) % 70) as f32 / 100.,
            seed: roll(2),
            owner: Build::of(p),
            braces: roll(3) % 100 < 28 + p.age.min(45) as u64,
            stiff: 44. + 52. * worn + (roll(4) % 14) as f32,
            sea,
            others,
        };
        let mut flight = Flight::new(launch.clone(), walls_near(d, origin));
        flight.play(&water(&ground, origin, sea));
        let end = match flight.state {
            Brolly::Held => return false,
            Brolly::Inverted => End::Inverted,
            Brolly::Sea => End::Sea,
            Brolly::Roof(room) => End::Roof(room),
            Brolly::Pinned(room) => End::Wall(room),
            Brolly::Loose | Brolly::Still | Brolly::Snagged(_) => End::Left,
            Brolly::Caught(k) => {
                let by = flight
                    .seen
                    .iter()
                    .rev()
                    .find_map(|&(_, h)| match h {
                        Happening::Handed(k) => Some(k),
                        _ => None,
                    })
                    .or(Some(k).filter(|&k| k > 0));
                let wrapped = flight.seen.iter().any(|&(_, h)| matches!(h, Happening::Snagged(k) if Some(k) == by));
                match by.map(|k| launch.others[k - 1].who) {
                    Some(j) if wrapped => End::Wrapped(j),
                    Some(j) => End::Stopped(j),
                    None => End::Caught,
                }
            }
        };
        let has = |want: fn(&Happening) -> bool| flight.seen.iter().any(|(_, h)| want(h));
        let room = a.target;
        let name = first(&p.name).to_string();
        let place = d.rooms[room].spoken();
        let detail = if end == End::Inverted {
            format!("A gust got under {name}'s umbrella on the way into {place} and turned it inside out.")
        } else if has(|h| matches!(h, Happening::Dragged)) {
            format!(
                "A gust caught {name}'s umbrella on the way into {place}. {name} hung on with both paws, went a few steps with it and sat down in the wet. The umbrella went on alone."
            )
        } else {
            format!("A gust took the umbrella clean out of {name}'s hand on the way into {place}.")
        };
        let serial = self.s.gusts.next;
        let peer = end.helper();
        let event = self.log(i, SYSTEM, "a gust took the umbrella", peer, detail, Payload::Gust { serial }, vec![]);
        // Out of the hand it is in the lane, whoever's it is.
        if end != End::Inverted {
            self.edit(i).open_umbrella = None;
            self.set_place(thing, Place::Room(room));
        }
        let owner = flight.runners[0];
        self.s.gusts.next += 1;
        self.s.gusts.last = now;
        self.s.gusts.shy.insert(i, now + SHY);
        self.s.gusts.all.push(Gust {
            serial,
            thing,
            who: i,
            room,
            at: now,
            // Stories run ten island minutes to the real one, and the
            // picture plays this at the pace of people.
            until: now + 1 + (flight.seconds() / 6.).ceil() as Minute,
            launch,
            end,
            ticks: flight.tick,
            went: flight.went,
            ran: owner.ran,
            lunges: owner.lunges,
            slips: owner.slips,
            rest: [flight.at.x, flight.at.y, flight.h],
            event,
            closed: None,
            returned: None,
        });
        if self.s.gusts.all.len() > KEPT {
            self.s.gusts.all.remove(0);
        }
        true
    }

    /// Back into its owner's bag, if it will go.
    fn pocket_umbrella(&mut self, i: Id, thing: u32) {
        let Some(from) = self.thing(thing).map(|t| t.place) else { return };
        let bag = self.bag_pockets(i).find(|&bag| self.container_room_for(bag, self.thing_item(thing)) > 0);
        if !bag.is_some_and(|bag| self.transfer_thing(thing, from, Place::Stored(bag), i)) {
            let home = self.s.data.people[i].home;
            self.set_place(thing, Place::Room(home));
        }
    }

    /// It is over in the lane: what it cost, and what was said.
    fn close_gust(&mut self, k: usize) {
        let g = self.s.gusts.all[k].clone();
        let d = &self.s.data;
        let name = |i: Id| first(&d.people[i].name).to_string();
        let who = name(g.who);
        let place = d.rooms[g.room].spoken();
        let pick = (draw(self.s.seed, g.who, g.at ^ 0x9a1) % 3) as usize;
        let mut said: Vec<Line> = vec![];
        let mut say = |who: Id, text: &str| said.push(Line { who, text: text.to_string() });
        let after = |g: &Gust| {
            let mut text = String::new();
            if g.lunges > 0 {
                write!(text, ", at the {} grab", ["second", "third", "fourth", "fifth"][(g.lunges as usize - 1).min(3)]).unwrap();
            }
            if g.slips > 0 {
                text.push_str(if g.lunges > 0 { " and after one sit-down on the wet road" } else { ", after one sit-down on the wet road" });
            }
            text
        };
        let building = |room: Id| d.rooms[room].spoken();
        let detail = match g.end {
            End::Inverted => {
                say(g.who, ["Two ribs. Two.", "Well, that's that one.", "Every time. Every time I think it's dropped."][pick]);
                format!("{who} hauled it the right way round again, two ribs the worse, and went on into {place} in the rain with it shut.")
            }
            End::Caught => {
                if g.lunges >= 2 {
                    say(g.who, ["Stand still, you.", "Got you. Got you.", "Three goes. For an umbrella."][pick]);
                }
                format!("{who} ran it down after {}{}.", metres(g.went), after(&g))
            }
            End::Stopped(j) => {
                say(j, ["Yours, I think.", "It was making for the harbour.", "I put a foot on it. Sorry about the foot."][pick]);
                say(g.who, ["Thank you. It nearly had me over.", "Thank you. I'd have been after it till dark.", "Bless you. Is it in one piece?"][pick]);
                format!("{} saw it coming and stopped it, {} from where it started, and held it until {who} got there{}.", name(j), metres(g.went), after(&g))
            }
            End::Wrapped(j) => {
                say(g.who, ["Sorry! Sorry. It got away from me.", "Are you all right? It just went.", "That's mine. I am so sorry."][pick]);
                say(j, ["It found me. I wasn't even looking.", "I thought the sky had fallen in.", "Take it. Hold it tighter."][pick]);
                format!("It went {} down the wind and wrapped itself round {}, who never saw it coming. {} got out of it and handed it back.", metres(g.went), name(j), name(j))
            }
            End::Roof(room) => {
                say(g.who, ["Well. It's not coming down for me.", "Of course. The roof.", "That's a ladder, that is."][pick]);
                format!("It went up over the lane and came down on the roof of {}. {who} stood and looked at it, and went on in the rain.", building(room))
            }
            End::Wall(room) => {
                format!("The wind held it flat against the wall of {} and {who}, {} behind it, gave it up and went on in the rain.", building(room), metres((g.went - g.ran).max(10.)))
            }
            End::Left => {
                format!("{who} went {} after it{} and gave it up. It was still going.", metres(g.ran), after(&g))
            }
            End::Sea => {
                say(g.who, ["That's the sea's now.", "Gone. Look at it go.", "It floats. I didn't know they floated."][pick]);
                format!("It went {} and out over the water off {place}. {who} watched it go from the edge.", metres(g.went))
            }
        };
        let event = self.log(g.who, SYSTEM, "after the umbrella", g.end.helper(), detail, Payload::Gust { serial: g.serial }, vec![g.event]);
        if let Some(e) = self.s.event_mut(event) {
            e.said = said;
        }
        self.s.gusts.all[k].closed = Some(event);
        match g.end {
            End::Inverted => {
                // Ribs do not go back as good as they were.
                let left = self.thing(g.thing).map_or(0, |t| t.left);
                self.things.set::<things::Durability>(g.thing, |value| value.0 = (left - 8).max(0));
                self.stow_umbrella(g.who, g.room);
                self.remember(g.who, event, format!("The wind turned my umbrella inside out going into {place}."));
            }
            End::Caught => {
                self.pocket_umbrella(g.who, g.thing);
                self.remember(g.who, event, format!("I chased my umbrella {} through the rain.", metres(g.went)));
            }
            End::Stopped(j) | End::Wrapped(j) => {
                self.pocket_umbrella(g.who, g.thing);
                let wrapped = matches!(g.end, End::Wrapped(_));
                for (x, y, by) in [(g.who, j, 2), (j, g.who, if wrapped { 0 } else { 1 })] {
                    let b = self.edit(x).bonds.entry(y).or_default();
                    b.trust = (b.trust + by).min(40);
                    b.familiar += 1;
                }
                let (mine, theirs) = (name_of(&self.s.data, g.who), name_of(&self.s.data, j));
                self.remember(g.who, event, format!("{theirs} gave me back my umbrella when the wind had it."));
                self.remember(
                    j,
                    event,
                    if wrapped { format!("{mine}'s umbrella came out of the rain and wrapped itself round me.") } else { format!("I stopped {mine}'s umbrella going down the wind.") },
                );
            }
            End::Roof(_) | End::Wall(_) | End::Left => {
                self.remember(g.who, event, format!("The wind took my umbrella going into {place} and I had to leave it."));
            }
            End::Sea => {
                self.things.set::<things::Durability>(g.thing, |value| value.0 = 0);
                self.remember(g.who, event, format!("The wind took my umbrella out to sea off {place}."));
            }
        }
    }

    /// The day after, somebody finds what lodged and takes it round.
    fn find_gust(&mut self, k: usize) {
        let g = self.s.gusts.all[k].clone();
        let now = self.s.clock.now;
        if now > g.at + 4 * 1440 {
            // Nobody came across it: its owner goes back for it.
            self.pocket_umbrella(g.who, g.thing);
            self.s.gusts.all[k].returned = Some((g.who, g.closed.unwrap_or(g.event)));
            return;
        }
        if self.weather().precip {
            return;
        }
        let d = &self.s.data;
        let spot = g.resting();
        let lodged = match g.end {
            End::Roof(room) | End::Wall(room) => Some(room),
            _ => None,
        };
        // Whoever lives under it, else whoever lives nearest and is up.
        let finder = (0..self.agents.len())
            .filter(|&j| {
                let (p, a) = (&d.people[j], self.get(j));
                j != g.who && self.on_foot(j) && p.age >= 14 && a.act != Sleep && a.room == p.home
            })
            .min_by(|&x, &y| {
                let far = |j: Id| {
                    let home = &d.rooms[d.people[j].home];
                    if lodged.is_some_and(|room| room == d.people[j].home || d.rooms[room].building == home.building) {
                        return -1.;
                    }
                    (home.x - spot[0]).hypot(home.y - spot[1])
                };
                far(x).total_cmp(&far(y))
            });
        let Some(j) = finder else { return };
        let home = &d.rooms[d.people[j].home];
        if (home.x - spot[0]).hypot(home.y - spot[1]) > 400. {
            return;
        }
        let (who, by) = (first(&d.people[g.who].name).to_string(), first(&d.people[j].name).to_string());
        let detail = match g.end {
            End::Roof(room) => format!("{by} got {who}'s umbrella down off the roof of {} with a clothes prop and left it at {who}'s door.", d.rooms[room].spoken()),
            End::Wall(room) => format!("{by} found {who}'s umbrella against the wall of {}, shook the water out of it and left it at {who}'s door.", d.rooms[room].spoken()),
            _ => format!("{by} found {who}'s umbrella lying out past {}, and left it at {who}'s door.", d.rooms[g.room].spoken()),
        };
        let event = self.log(j, SYSTEM, "brought the umbrella back", Some(g.who), detail, Payload::Gust { serial: g.serial }, vec![g.closed.unwrap_or(g.event)]);
        self.pocket_umbrella(g.who, g.thing);
        let b = self.edit(g.who).bonds.entry(j).or_default();
        b.trust = (b.trust + 2).min(40);
        b.familiar += 1;
        self.remember(g.who, event, format!("{by} brought my umbrella back after the wind had it."));
        self.remember(j, event, format!("I took {who}'s umbrella back after the wind left it by us."));
        self.s.gusts.all[k].returned = Some((j, event));
    }

    /// The Chronicle's account of each.
    pub fn gust_told(&self, needle: &str) -> Vec<Told> {
        let d = &self.s.data;
        self.s
            .gusts
            .all
            .iter()
            .filter_map(|g| {
                let closed = g.closed?;
                // One blown inside out is a bad minute, not a story.
                if g.end == End::Inverted {
                    return None;
                }
                let name = |i: Id| first(&d.people[i].name).to_string();
                let who = name(g.who);
                let place = d.rooms[g.room].spoken();
                let mut cited = vec![g.event, closed];
                let after = g.returned.map(|(_, e)| e).filter(|e| !cited.contains(e));
                cited.extend(after);
                let mut story = String::new();
                for &event in &cited {
                    let Some(e) = self.s.event(event) else { continue };
                    if !story.is_empty() {
                        story.push(' ');
                    }
                    story.push_str(&e.detail);
                    for line in &e.said {
                        write!(story, " “{}”", line.text).unwrap();
                    }
                }
                let headline = match (g.returned, g.end) {
                    (Some((j, _)), _) if j == g.who => format!("The wind took {who}'s umbrella, and {who} went back for it"),
                    (Some((j, _)), _) => format!("The wind took {who}'s umbrella and {} brought it home", name(j)),
                    (_, End::Caught) if g.slips > 0 => format!("{who} went down chasing an umbrella, and got it"),
                    (_, End::Caught) => format!("{who} ran down an umbrella in the rain"),
                    (_, End::Stopped(j)) => format!("{} stopped {who}'s umbrella going down the wind", name(j)),
                    (_, End::Wrapped(j)) => format!("{who}'s umbrella found {}", name(j)),
                    (_, End::Roof(room)) => format!("{who}'s umbrella is on the roof of {}", d.rooms[room].spoken()),
                    (_, End::Wall(_) | End::Left) => format!("The wind had {who}'s umbrella"),
                    (_, End::Sea) => format!("{who}'s umbrella went out to sea"),
                    (_, End::Inverted) => unreachable!(),
                };
                if !story.to_lowercase().contains(needle) && !headline.to_lowercase().contains(needle) && !place.to_lowercase().contains(needle) {
                    return None;
                }
                let mut people = vec![g.who];
                people.extend(g.end.helper());
                people.extend(g.returned.map(|(j, _)| j).filter(|j| !people.contains(j)));
                let names: Vec<&str> = people.iter().map(|&i| d.people[i].name.as_str()).collect();
                let last = *cited.last().unwrap();
                let day = self.s.event(last).map_or(g.at, |e| e.time) / 1440;
                Some(Told {
                    opening: g.event,
                    last,
                    day,
                    category: "In the wind",
                    headline,
                    story: crate::stories::brief(&story, &names),
                    cited,
                    people,
                    rooms: vec![g.room],
                })
            })
            .collect()
    }
}

fn name_of(d: &Content, i: Id) -> String {
    first(&d.people[i].name).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn body(mass: f32, grip: f32, pace: f32, rash: bool) -> Build {
        Build { mass, grip, pace, rash }
    }

    fn launch(wind: f32, peak: f32, stiff: f32, owner: Build, braces: bool, seed: u64) -> Launch {
        Launch { origin: [0., 0., 0.], going: V::new(0., 1.), wind: V::new(wind, 0.), peak, seed, owner, braces, stiff, sea: -3., others: vec![] }
    }

    const DRY: fn(V) -> bool = |_| false;

    #[test]
    fn a_gust_is_weighed_against_the_ribs_the_paw_and_the_body() {
        let adult = body(70., 104., 4.6, false);
        // A light wind and a small gust: nothing.
        let mut calm = Flight::new(launch(5., 1.5, 80., adult, false, 1), vec![]);
        calm.play(&DRY);
        assert_eq!(calm.state, Brolly::Held);
        // A hard gust on tired ribs folds them before the paw opens.
        let mut old = Flight::new(launch(8., 2., 50., adult, false, 1), vec![]);
        old.play(&DRY);
        assert_eq!(old.state, Brolly::Inverted);
        // The same gust on a stiff new one is more than a child can hold.
        let child = body(30., 46., 3.4, false);
        let mut small = Flight::new(launch(8., 2., 110., child, false, 1), vec![]);
        small.play(&DRY);
        assert!(small.loose.is_some(), "{:?}", small.state);
        // Turned into the wind in time, a grown paw keeps it.
        let mut braced = Flight::new(launch(8., 2., 70., adult, true, 1), vec![]);
        braced.play(&DRY);
        assert_eq!(braced.state, Brolly::Held);
    }

    #[test]
    fn an_umbrella_out_of_the_hand_goes_down_the_wind_and_is_run_after() {
        let child = body(30., 46., 3.4, false);
        let mut ends = std::collections::BTreeMap::<String, usize>::new();
        for seed in 0..40 {
            let mut f = Flight::new(launch(5.5 + (seed % 4) as f32 * 0.6, 1.9, 120., child, false, seed), vec![]);
            f.play(&DRY);
            assert!(f.loose.is_some());
            // It went east with the wind, and its owner after it.
            assert!(f.at.x > 3., "seed {seed}: {:?}", f.at);
            assert!(f.runners[0].at.x > 1., "seed {seed}");
            assert!(f.seconds() <= LONGEST + 1.);
            *ends.entry(format!("{:?}", f.state).split('(').next().unwrap().to_string()).or_default() += 1;
            // The same start steps the same way.
            let mut again = Flight::new(f.launch.clone(), vec![]);
            again.play(&DRY);
            assert_eq!((again.tick, again.at, again.state), (f.tick, f.at, f.state));
        }
        assert!(ends.get("Caught").copied().unwrap_or(0) > 5, "{ends:?}");
    }

    #[test]
    fn walls_roofs_water_and_people_are_in_its_way() {
        let child = body(30., 46., 3.4, false);
        // A house square across the wind, twelve metres down it.
        let wall = Wall { room: 7, centre: V::new(14., 0.), half: V::new(2., 9.), cos: 1., sin: 0. };
        let mut pinned = 0;
        for seed in 0..20 {
            let mut f = Flight::new(launch(8., 1.9, 120., child, false, seed), vec![wall]);
            f.play(&DRY);
            assert!(!wall.holds(f.at, 0.) || matches!(f.state, Brolly::Roof(7)), "seed {seed}: inside the house at {:?}", f.at);
            assert!(f.runners.iter().all(|r| !wall.holds(r.at, 0.)));
            pinned += f.seen.iter().any(|(_, h)| matches!(h, Happening::Pinned(7) | Happening::Wall(7))) as usize;
        }
        assert!(pinned > 10, "the wall was met {pinned} times in 20");
        // The sea twenty metres down the wind keeps what reaches it.
        let mut drowned = 0;
        for seed in 0..20 {
            let mut f = Flight::new(launch(9., 2.1, 120., child, false, seed), vec![]);
            f.play(&|p: V| p.x > 20.);
            drowned += (f.state == Brolly::Sea) as usize;
            assert!(f.runners[0].at.x <= 20.1, "seed {seed}: the owner is in the sea");
        }
        assert!(drowned > 8, "{drowned}");
        // Somebody walking up the wind toward it, who is the kind to.
        let mut stopped = 0;
        let mut wrapped = 0;
        for seed in 0..30 {
            let mut l = launch(8., 1.9, 120., child, false, seed);
            let keen = seed % 2 == 0;
            // The keen one is coming toward it; the other has their back to it.
            let going = if keen { V::new(-1., 0.) } else { V::new(1., 0.) };
            l.others.push(Other { who: 9, at: V::new(if keen { 22. } else { 6. }, 0.4), going, keen, build: body(70., 104., 4.6, false) });
            let mut f = Flight::new(l, vec![]);
            f.play(&DRY);
            stopped += f.seen.iter().any(|(_, h)| matches!(h, Happening::Handed(1))) as usize;
            wrapped += f.seen.iter().any(|(_, h)| matches!(h, Happening::Snagged(1))) as usize;
        }
        assert!(stopped >= 2, "stopped {stopped}, wrapped {wrapped}");
        assert!(wrapped > 0, "stopped {stopped}, wrapped {wrapped}");
    }

    #[test]
    #[ignore]
    fn trace_a_flight() {
        for (wind, owner) in [(6.5, body(70., 60., 4.6, false)), (8., body(30., 46., 3.4, true))] {
            let mut f = Flight::new(launch(wind, 1.9, 120., owner, false, 3), vec![]);
            while f.over.is_none() {
                f.step(&DRY);
                if f.tick % 30 == 0 {
                    let r = f.runners[0];
                    println!(
                        "t {:>4.1} gust {:.2} {:?} at ({:>5.1},{:>5.1}) h {:.1} v {:.1} | owner ({:>5.1},{:>5.1}) v {:.1} {:?} down {:.1}",
                        f.seconds(), f.gust(f.seconds()), f.state, f.at.x, f.at.y, f.h, f.vel.len(), r.at.x, r.at.y, r.vel.len(), r.mode, r.down
                    );
                }
            }
            println!("{:?}\n", f.seen);
        }
    }

    /// What a month of weather does with the island's umbrellas:
    /// cargo test -p sim_core --lib a_month_of_umbrellas -- --ignored --nocapture
    #[test]
    #[ignore]
    fn a_month_of_umbrellas() {
        let mut sim = Sim::new(42, crate::EVERYONE);
        let mut seen = 0;
        for minute in 1..=30 * 1440 {
            sim.advance(minute);
            let fresh: Vec<_> = sim
                .s
                .events
                .iter()
                .filter(|e| e.id >= seen && matches!(e.payload, Payload::Gust { .. }))
                .map(|e| (e.id, e.time, e.kind.clone(), e.detail.clone(), e.said.iter().map(|l| l.text.clone()).collect::<Vec<_>>()))
                .collect();
            for (id, t, kind, detail, said) in fresh {
                seen = id + 1;
                println!("day {} {:02}:{:02} minute {t} {kind}: {detail} {said:?}", t / 1440, t % 1440 / 60, t % 60);
            }
        }
        let mut ends = std::collections::BTreeMap::<String, usize>::new();
        for g in sim.gusts() {
            *ends.entry(format!("{:?}", g.end).split('(').next().unwrap().to_string()).or_default() += 1;
        }
        for g in sim.gusts() {
            let mut f = g.flight(&sim.s.data);
            let ground = Ground::new(sim.s.seed, &sim.s.data);
            f.play(&water(&ground, g.launch.origin, g.launch.sea));
            println!(
                "#{} minute {} x {:.0} z {:.0} wind {:.1} peak {:.2} others {} walls {} went {:.0} ran {:.0} secs {:.0} {:?} {:?}",
                g.serial,
                g.at,
                g.launch.origin[0],
                g.launch.origin[1],
                g.launch.wind.len(),
                g.launch.peak,
                g.launch.others.len(),
                f.walls.len(),
                g.went,
                g.ran,
                f.seconds(),
                g.end,
                f.seen.iter().filter(|(_, h)| *h != Happening::Hop).collect::<Vec<_>>()
            );
        }
        println!("{} in all, kept {}: {ends:?}", sim.s.gusts.next, sim.gusts().len());
    }

    #[test]
    fn the_island_remembers_what_the_wind_did_with_an_umbrella() {
        let mut sim = Sim::new(42, crate::EVERYONE);
        let mut minute = 0;
        // Run to the first one that left the hand and has been closed.
        while minute < 40 * 1440 && !sim.gusts().iter().any(|g| g.loose() && g.closed.is_some()) {
            minute += 1;
            sim.advance(minute);
            for g in sim.gusts() {
                // The umbrella is somewhere all the time.
                let thing = sim.thing(g.thing).expect("the umbrella still exists");
                assert_eq!(thing.owner, Owner::Person(g.who));
                if g.closed.is_none() && g.loose() {
                    assert_eq!(thing.place, Place::Room(g.room), "out of the hand it is in the lane");
                    assert!(sim.open_umbrella(g.who).is_none());
                }
            }
        }
        let g = sim.gusts().iter().find(|g| g.loose() && g.closed.is_some()).expect("a month of weather takes an umbrella").clone();
        // The record plays again to the same end.
        let mut again = g.flight(&sim.s.data);
        let ground = Ground::new(sim.s.seed, &sim.s.data);
        again.play(&water(&ground, g.launch.origin, g.launch.sea));
        assert_eq!(again.tick, g.ticks);
        assert!((again.went - g.went).abs() < 0.01);
        // And it is told.
        let told = sim.gust_told("");
        assert!(told.iter().any(|t| t.opening == g.event), "{told:?}");
        assert!(sim.gust_shy(g.who));
        // It survives a save.
        let saved = toml::to_string(&sim.s.gusts).unwrap();
        let back: Gusts = toml::from_str(&saved).unwrap();
        assert_eq!(back.all, sim.s.gusts.all);
    }
}
