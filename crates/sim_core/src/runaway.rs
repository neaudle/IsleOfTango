//! A load on a hill, and the moment it stops being anybody's.
//!
//! Some hauls are walked: a drum of cable from the yard, stone on the hand
//! cart from the cut. Most of the island's made ways are level, and there
//! a load is only heavy. On a brae it is also pulling. What holds it is
//! two paws on the handles and four feet on the road, and how much those
//! are worth is the hauler's weight and what the road is like that hour:
//! a dry track holds a full cart on anything short of a cliff, a wet one
//! holds it on half that, and on ice a drum under one arm is enough to
//! take somebody's feet from under them. Now and then a stone finds the
//! wheel, or a mind is elsewhere for one step.
//!
//! When the pull is more than the hold, the load goes. `Roll` plays what
//! follows a tick at a time on the ground that is really there. A cart
//! runs on its wheels, so it keeps to the track for as long as the track
//! bends no harder than its wheels can grip, and leaves it at the corner
//! where it does; off the track the heather slows it, a tussock at speed
//! puts it on its side, and the slope decides where it ends up. A drum
//! goes straight down the fall of the ground whatever the road does. Its
//! owner runs after it at the pace of their own legs, grabs when it is
//! slow enough to grab and is pulled over when it is not theirs to stop
//! yet. Anyone walking that way sees it coming or hears it late: they
//! step off the track, or stand in it if they are the kind and it is
//! light enough, or are found by it.
//!
//! What must stay true:
//! - The island's account is whole when the roll is written; the picture
//!   (`sim_preview::runaway`) steps the same `Roll` and decides nothing.
//! - Nobody's day is rewritten and nothing is lost: the load is put back
//!   and goes on to where it was going. A cart is the worse for it.
//! - Nobody is hurt beyond a sit-down and their dignity.
use super::*;
use crate::dialogue::Line;
pub use crate::gust::{Build, Other, V, Wall};
use crate::stories::Told;
use std::fmt::Write;

pub const SYSTEM: &str = "street";
const KEPT: usize = 40;
/// Steps of the roll in a second.
pub const HZ: f32 = 30.;
const DT: f32 = 1. / HZ;
const G: f32 = 9.81;
/// No roll is followed longer than this.
const LONGEST: f32 = 110.;
/// How far round the start the road, the walls and the people are taken.
pub const REACH: f32 = 420.;
/// The quiet between two on the whole island.
const APART: Minute = 3 * 60;
/// How long a hauler who has lost one takes that kind of hill a step at a
/// time.
const WARY: Minute = 14 * 1440;
/// A hill gentler than this pulls at nothing.
const BRAE: f32 = 0.05;
/// Half the width of a made way, as a wheel knows it.
const TRACK: f32 = 1.7;
/// Seconds the hauler still has it after the hold is gone.
const LEAD: f32 = 0.8;
/// Going over, lying there and getting up again.
const DOWN: f32 = 4.2;
/// How long an owner goes on after one that is still going away.
const PATIENCE: f32 = 50.;
/// What a hand cart weighs with nothing in it.
const CART_KG: f32 = 28.;

/// What is rolling.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Kind {
    /// Two wheels and a pair of handles.
    Cart,
    /// A drum on its rim.
    Drum,
}

/// A stretch of made way, as a walk names it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stretch {
    pub from: Id,
    pub to: Id,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub crossing: Option<Id>,
}

/// Everything the roll starts from.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Launch {
    /// Where the hauler was (east, south, up).
    pub origin: [f64; 3],
    /// The way they were walking.
    pub going: V,
    /// The stretch they were on.
    pub leg: Stretch,
    pub kind: Kind,
    /// Everything that rolls, kilograms.
    pub kg: f32,
    /// How much of a body's weight the road gives back as grip.
    pub grip: f32,
    pub seed: u64,
    pub owner: Build,
    /// Where the sea stands, metres.
    pub sea: f32,
    #[serde(default)]
    pub others: Vec<Other>,
}

/// Where the load is in all this.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Load {
    /// Still in its hauler's paws.
    Held,
    Loose,
    /// Stopped of its own accord.
    Rest,
    /// On its side.
    Tipped,
    /// Against a wall of this room.
    Wall(Id),
    Sea,
    /// In somebody's hands (a slot).
    Caught(usize),
}

impl Load {
    fn settled(self) -> bool {
        !matches!(self, Load::Held | Load::Loose)
    }
}

/// Something that happened in it, for whoever tells it.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Happening {
    Away,
    /// Left the made way at a bend.
    OffRoad,
    /// Found it again.
    OnRoad,
    Tipped,
    Wall(Id),
    Sea,
    Rest,
    /// A grab that closed on air (a slot).
    Lunge(usize),
    /// Had it, and was taken off their feet by it (a slot).
    Dragged(usize),
    /// Stepped out of its way (a slot).
    Dodged(usize),
    /// Caught by it and kept their feet (a slot).
    Clipped(usize),
    /// Put on the ground by it (a slot).
    Bowled(usize),
    /// Stood in its way and stopped it (a slot).
    Stopped(usize),
    /// Run down by its owner.
    Caught,
    /// Its owner got to where it lay.
    Reached,
    GaveUp,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// Walking on, none the wiser.
    Walking,
    /// Standing, looking at it.
    Watching,
    Chasing,
    /// Getting off the track.
    Dodging,
    /// Standing in the track for it.
    Bracing,
    /// Holding it.
    Holding,
}

/// A body in it: slot 0 is the hauler, the rest are `Launch::others`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Runner {
    pub at: V,
    pub vel: V,
    pub facing: V,
    pub mode: Mode,
    /// Seconds still on the ground.
    pub down: f32,
    /// Seconds still off balance.
    pub stumble: f32,
    cool: f32,
    aware: f32,
    passed: bool,
    pub ran: f32,
    pub lunges: u8,
}

/// One load getting away and everything after it, a tick at a time.
#[derive(Clone, Debug)]
pub struct Roll {
    pub launch: Launch,
    pub walls: Vec<Wall>,
    /// The made way near the start, metres from it.
    pub line: Vec<V>,
    pub tick: u32,
    pub state: Load,
    pub at: V,
    pub vel: V,
    /// The way its wheels point.
    pub heading: V,
    /// How far it has rolled, for whoever draws its wheels.
    pub rolled: f32,
    pub went: f32,
    /// The fastest it got, metres a second.
    pub top: f32,
    pub on_road: bool,
    pub runners: Vec<Runner>,
    pub seen: Vec<(u32, Happening)>,
    pub over: Option<u32>,
    settle: f32,
    /// Seconds since it stopped for good.
    stopped: f32,
}

/// The made way of a stretch within reach of a place, metres from it.
pub fn line_near(d: &Content, origin: [f64; 3], leg: Stretch) -> Vec<V> {
    let points = d.travel_leg(leg.from, leg.to, leg.crossing).points();
    let near: Vec<V> = points
        .iter()
        .map(|p| V::new((p[0] - origin[0]) as f32, (p[1] - origin[1]) as f32))
        .collect();
    // Keep whole runs of it, with one point beyond each end.
    let inside: Vec<bool> = near.iter().map(|p| p.len() < REACH).collect();
    (0..near.len())
        .filter(|&k| inside[k] || (k > 0 && inside[k - 1]) || (k + 1 < near.len() && inside[k + 1]))
        .map(|k| near[k])
        .collect()
}

/// The ground's own height, in metres from `origin`.
pub fn heights<'a>(ground: &'a crate::geography::ground::Ground, origin: [f64; 3]) -> impl Fn(V) -> f32 + 'a {
    move |p: V| ground.height(origin[0] + p.x as f64, origin[1] + p.y as f64) as f32
}

/// The nearest point of a line to `p`: how far off it is, and the way the
/// line runs there.
fn nearest(line: &[V], p: V) -> Option<(V, V)> {
    line.windows(2)
        .filter_map(|w| {
            let ab = w[1] - w[0];
            let len = ab.len();
            (len > 1e-3).then(|| {
                let u = ((p - w[0]).dot(ab) / (len * len)).clamp(0., 1.);
                (w[0] + ab * u, ab * (1. / len))
            })
        })
        .min_by(|a, b| (a.0 - p).len().total_cmp(&(b.0 - p).len()))
}

/// Turn `from` toward `to` by no more than `most` radians.
fn turned(from: V, to: V, most: f32) -> V {
    let cross = from.x * to.y - from.y * to.x;
    let angle = cross.atan2(from.dot(to));
    let (s, c) = angle.clamp(-most, most).sin_cos();
    V::new(from.x * c - from.y * s, from.x * s + from.y * c).unit()
}

impl Roll {
    pub fn new(launch: Launch, walls: Vec<Wall>, line: Vec<V>) -> Self {
        let runner = |at: V, going: V| Runner {
            at,
            vel: going * 1.2,
            facing: going,
            mode: Mode::Walking,
            down: 0.,
            stumble: 0.,
            cool: 0.,
            aware: 0.,
            passed: false,
            ran: 0.,
            lunges: 0,
        };
        let mut runners = vec![runner(V::ZERO, launch.going)];
        runners.extend(launch.others.iter().map(|o| runner(o.at, o.going)));
        Roll {
            walls,
            line,
            tick: 0,
            state: Load::Held,
            at: launch.going * 1.5,
            vel: launch.going * 1.2,
            heading: launch.going,
            rolled: 0.,
            went: 0.,
            top: 0.,
            on_road: true,
            runners,
            seen: vec![],
            over: None,
            settle: 0.,
            stopped: 0.,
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

    fn note(&mut self, h: Happening) {
        self.seen.push((self.tick, h));
    }

    pub fn has(&self, want: impl Fn(&Happening) -> bool) -> bool {
        self.seen.iter().any(|(_, h)| want(h))
    }

    /// The fall of the ground at a place: the way down, times how steep.
    fn fall(height: &dyn Fn(V) -> f32, p: V) -> V {
        let e = 0.8;
        let gx = (height(p + V::new(e, 0.)) - height(p - V::new(e, 0.))) / (2. * e);
        let gy = (height(p + V::new(0., e)) - height(p - V::new(0., e))) / (2. * e);
        V::new(-gx, -gy) * (1. / (1. + gx * gx + gy * gy))
    }

    /// Whether the ground is broken enough here to stop a wheel dead.
    fn tussock(&self, p: V) -> bool {
        let cell = |x: f32| (x / 2.2).floor() as i64 as u64;
        draw(self.launch.seed ^ cell(p.x).wrapping_mul(0x9e37), cell(p.y) as Id & 0xffff, 91) % 100 < 9
    }

    /// One tick. `height` is the ground's own, in metres from the start.
    pub fn step(&mut self, height: &dyn Fn(V) -> f32) {
        if self.over.is_some() {
            return;
        }
        self.tick += 1;
        let t = self.seconds();
        match self.state {
            Load::Held => {
                // A step or two more with it, and then it is going.
                let o = &mut self.runners[0];
                o.at = o.at + self.launch.going * (1.2 * DT);
                self.at = o.at + self.launch.going * 1.5;
                if t >= LEAD {
                    let down = Self::fall(height, self.at).unit();
                    self.state = Load::Loose;
                    self.heading = if self.launch.kind == Kind::Cart && down.dot(self.launch.going) < 0. { self.launch.going * -1. } else { self.launch.going };
                    self.vel = self.heading * if down.dot(self.heading) > 0. { 1.4 } else { -0.4 } + down * 0.5;
                    self.note(Happening::Away);
                    let o = &mut self.runners[0];
                    o.stumble = 0.9;
                    o.mode = Mode::Chasing;
                    o.vel = V::ZERO;
                }
            }
            Load::Loose => self.roll(height),
            _ => self.stopped += DT,
        }
        self.people(height);
        if t >= LONGEST && self.over.is_none() {
            if self.state == Load::Loose {
                self.note(Happening::GaveUp);
            }
            self.over = Some(self.tick);
        }
    }

    fn roll(&mut self, height: &dyn Fn(V) -> f32) {
        let pull = Self::fall(height, self.at) * G;
        let speed = self.vel.len();
        let road = nearest(&self.line, self.at).filter(|(c, _)| (*c - self.at).len() < TRACK);
        if road.is_some() != self.on_road {
            self.on_road = road.is_some();
            if speed > 1.5 {
                self.note(if self.on_road { Happening::OnRoad } else { Happening::OffRoad });
            }
        }
        match self.launch.kind {
            Kind::Cart => {
                // It goes where its wheels point. On the track the ruts
                // turn them, as hard as the wheels can grip and no harder.
                let way = if self.vel.dot(self.heading) < 0. { -1. } else { 1. };
                let want = match road {
                    Some((centre, along)) => {
                        let along = if along.dot(self.heading * way) < 0. { along * -1. } else { along };
                        (along + (centre - self.at) * 0.35).unit() * way
                    }
                    // Off it they come round to the fall of the ground.
                    None => {
                        let down = pull.unit();
                        if down == V::ZERO { self.heading } else if down.dot(self.heading) < 0. { down * -1. } else { down }
                    }
                };
                let most = if road.is_some() { self.launch.grip * 0.6 * G / speed.max(1.) } else { 0.45 };
                self.heading = turned(self.heading, want, most * DT);
                let drag = if road.is_some() { 0.045 } else { 0.13 };
                let mut s = self.vel.dot(self.heading);
                let along = pull.dot(self.heading);
                let resist = drag * G + 0.012 * s * s;
                if s.abs() < 0.25 && along.abs() < drag * G {
                    s = 0.;
                } else {
                    s += along * DT;
                    s -= s.signum() * resist.min(s.abs() / DT) * DT;
                }
                self.vel = self.heading * s;
                self.rolled += s * DT;
                // Across a slope, or into a tussock at speed, it goes over.
                let across = (pull.x * self.heading.y - pull.y * self.heading.x).abs();
                if road.is_none() && ((s.abs() > 4. && self.tussock(self.at)) || (across > 0.3 * G && s.abs() > 1.)) {
                    self.state = Load::Tipped;
                    self.vel = V::ZERO;
                    self.note(Happening::Tipped);
                    return;
                }
            }
            Kind::Drum => {
                let drag = if road.is_some() { 0.03 } else { 0.075 };
                if speed < 0.25 && pull.len() < drag * G {
                    self.vel = V::ZERO;
                } else {
                    let resist = (drag * G + 0.01 * speed * speed).min(speed / DT);
                    self.vel = self.vel + pull * DT - self.vel.unit() * (resist * DT);
                    if self.vel.len() > 0.3 {
                        self.heading = self.vel.unit();
                    }
                }
                self.rolled += self.vel.len() * DT;
            }
        }
        let step = self.vel * DT;
        self.at = self.at + step;
        self.went += step.len();
        self.top = self.top.max(self.vel.len());
        if let Some(wall) = self.walls.iter().find(|w| w.holds(self.at, 0.85)).copied() {
            let (out, _) = wall.out(self.at, 0.9);
            self.at = out;
            self.vel = V::ZERO;
            self.state = Load::Wall(wall.room);
            self.note(Happening::Wall(wall.room));
            return;
        }
        if height(self.at) < self.launch.sea - 0.15 {
            self.vel = V::ZERO;
            self.state = Load::Sea;
            self.note(Happening::Sea);
            return;
        }
        if self.vel.len() < 0.05 {
            self.settle += DT;
            if self.settle > 0.6 {
                self.state = Load::Rest;
                self.note(Happening::Rest);
            }
        } else {
            self.settle = 0.;
        }
    }

    /// Move a body toward a place at up to `pace`, round the buildings.
    fn run(&mut self, k: usize, to: V, pace: f32) {
        let r = self.runners[k];
        let gap = to - r.at;
        let want = gap.unit() * pace.min(gap.len() / DT);
        let dv = want - r.vel;
        let vel = r.vel + dv.unit() * (6. * DT).min(dv.len());
        let mut at = r.at + vel * DT;
        if let Some(wall) = self.walls.iter().find(|w| w.holds(at, 0.4)) {
            at = wall.out(at, 0.45).0;
        }
        let r = &mut self.runners[k];
        r.ran += (at - r.at).len();
        r.at = at;
        r.vel = vel;
        if vel.len() > 0.3 {
            r.facing = vel.unit();
        }
    }

    fn people(&mut self, height: &dyn Fn(V) -> f32) {
        let t = self.seconds();
        let speed = self.vel.len();
        let kg = self.launch.kg;
        for k in 0..self.runners.len() {
            let mut r = self.runners[k];
            r.cool = (r.cool - DT).max(0.);
            if r.down > 0. {
                r.down -= DT;
                r.vel = V::ZERO;
                self.runners[k] = r;
                continue;
            }
            if r.stumble > 0. {
                r.stumble -= DT;
                r.at = r.at + r.vel * DT;
                r.vel = r.vel * 0.9;
                self.runners[k] = r;
                continue;
            }
            self.runners[k] = r;
            let build = self.build(k);
            let gap = self.at - r.at;
            if k == 0 {
                match self.state {
                    Load::Held => {}
                    Load::Loose => {
                        // Downhill legs go a little faster than they should.
                        let lead = self.at + self.vel * 0.35;
                        self.run(0, lead, build.pace * 1.08);
                        let rel = (self.vel - self.runners[0].vel).len();
                        if gap.len() < 1.25 && self.runners[0].cool <= 0. {
                            if rel < 2.3 {
                                let pull = kg * G * Self::fall(height, self.at).len();
                                if pull < build.mass * G * self.launch.grip * 0.9 {
                                    self.state = Load::Caught(0);
                                    self.vel = V::ZERO;
                                    self.runners[0].mode = Mode::Holding;
                                    self.runners[0].vel = V::ZERO;
                                    self.note(Happening::Caught);
                                } else {
                                    // Theirs again for a moment, and then
                                    // they are on the road and it is not.
                                    let o = &mut self.runners[0];
                                    o.down = DOWN;
                                    o.cool = DOWN + 1.;
                                    o.vel = V::ZERO;
                                    self.vel = self.vel * 0.7;
                                    self.note(Happening::Dragged(0));
                                }
                            } else if gap.len() < 1.1 {
                                let o = &mut self.runners[0];
                                o.lunges = o.lunges.saturating_add(1);
                                o.stumble = 0.7;
                                o.cool = 1.8;
                                self.note(Happening::Lunge(0));
                            }
                        }
                        let since = self.seen.iter().find(|(_, h)| *h == Happening::Away).map_or(0., |&(tick, _)| (self.tick - tick) as f32 * DT);
                        if since > PATIENCE && gap.len() > 60. {
                            self.note(Happening::GaveUp);
                            self.over = Some(self.tick);
                        }
                    }
                    _ => {
                        // To where it lies; the sea is gone to the edge of.
                        let wet = self.state == Load::Sea && height(r.at) < self.launch.sea + 0.25;
                        if gap.len() > 1.3 && !wet && self.runners[0].mode != Mode::Holding {
                            let pace = if gap.len() > 12. { build.pace } else { 1.6 };
                            self.run(0, self.at, pace);
                        } else {
                            self.runners[0].vel = V::ZERO;
                            if self.runners[0].mode != Mode::Holding {
                                self.runners[0].mode = Mode::Holding;
                                if !matches!(self.state, Load::Caught(0)) {
                                    self.note(Happening::Reached);
                                }
                            }
                            if self.stopped > 1.6 {
                                self.over = Some(self.tick);
                            }
                        }
                    }
                }
                continue;
            }
            // Somebody else on the road.
            if self.state != Load::Loose || speed < 1.2 {
                match r.mode {
                    Mode::Walking if self.state == Load::Held || t < 1.5 => {
                        self.runners[k].at = r.at + r.vel * DT;
                    }
                    Mode::Walking if !self.state.settled() => self.runners[k].at = r.at + r.vel * DT,
                    Mode::Holding => {}
                    _ => {
                        let r = &mut self.runners[k];
                        r.vel = V::ZERO;
                        if r.mode != Mode::Walking {
                            r.mode = Mode::Watching;
                            r.facing = gap.unit();
                        }
                    }
                }
                continue;
            }
            let way = self.vel.unit();
            let rel = r.at - self.at;
            let (along, side) = (rel.dot(way), rel.x * way.y - rel.y * way.x);
            let hears = along > 0. && along < 4. + 1.1 * speed;
            let sees = along > 0. && along < 55. && r.facing.dot(way) < -0.1;
            if (hears || sees) && rel.len() < 60. {
                r.aware += DT;
            }
            let slow = if build.pace < 3.5 { 0.85 } else { 0.5 };
            if r.mode == Mode::Walking && r.aware > slow && side.abs() < 5. && along > 0. {
                let stands = self.launch.others[k - 1].keen && kg * speed < build.mass * 2.2;
                r.mode = if stands { Mode::Bracing } else { Mode::Dodging };
            }
            match r.mode {
                Mode::Walking => r.at = r.at + r.vel * DT,
                Mode::Dodging if along > -1. && side.abs() < 2.1 => {
                    let away = if side >= 0. { V::new(way.y, -way.x) } else { V::new(-way.y, way.x) };
                    r.vel = away * 2.8;
                    r.at = r.at + r.vel * DT;
                    r.facing = (self.at - r.at).unit();
                }
                Mode::Bracing if along > 0. => {
                    let across = if side >= 0. { V::new(-way.y, way.x) } else { V::new(way.y, -way.x) };
                    r.vel = across * (side.abs() / DT).min(2.2);
                    r.at = r.at + r.vel * DT;
                    r.facing = way * -1.;
                }
                _ => {
                    r.vel = V::ZERO;
                    r.facing = (self.at - r.at).unit();
                }
            }
            if along < -0.6 && !r.passed {
                r.passed = true;
                if r.mode == Mode::Dodging {
                    self.note(Happening::Dodged(k));
                }
                if r.mode != Mode::Walking {
                    r.mode = Mode::Watching;
                }
            }
            if rel.len() < 0.85 && r.cool <= 0. && !r.passed {
                r.cool = 3.;
                r.passed = true;
                if r.mode == Mode::Bracing && kg * speed < build.mass * 2.2 {
                    self.state = Load::Caught(k);
                    self.vel = V::ZERO;
                    r.mode = Mode::Holding;
                    r.vel = way * 0.8;
                    r.stumble = 0.5;
                    self.note(Happening::Stopped(k));
                } else {
                    let jolt = kg * speed / build.mass;
                    r.vel = way * (0.6 * speed).min(3.5);
                    if jolt > 1.5 {
                        r.down = DOWN;
                        self.vel = self.vel * (kg / (kg + 0.5 * build.mass));
                        self.note(Happening::Bowled(k));
                    } else {
                        r.stumble = 0.9;
                        self.vel = self.vel * 0.88;
                        self.note(Happening::Clipped(k));
                    }
                    r.mode = Mode::Watching;
                }
            }
            self.runners[k] = r;
        }
    }

    pub fn play(&mut self, height: &dyn Fn(V) -> f32) {
        while self.over.is_none() {
            self.step(height);
        }
    }
}

/// How it came out.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum End {
    /// Run down by its hauler.
    Caught,
    /// Stopped by this resident.
    Stopped(Id),
    /// Ran out of hill.
    Rest,
    /// On its side off the track.
    Tipped,
    /// Against a wall of this room.
    Wall(Id),
    /// In the water.
    Sea,
    /// Still going when its hauler gave it up.
    Left,
}

/// What somebody in its way got of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Took {
    Dodged,
    Clipped,
    Bowled,
}

/// One load that got away.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Runaway {
    pub serial: u32,
    pub who: Id,
    /// The cart, if it was one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thing: Option<u32>,
    /// What it is called, and what was on it.
    pub word: String,
    pub cargo: String,
    /// The place they were walking into.
    pub room: Id,
    pub at: Minute,
    /// When it was over on the hill.
    pub until: Minute,
    pub launch: Launch,
    pub end: End,
    pub ticks: u32,
    pub went: f32,
    pub top: f32,
    /// How far its hauler ran, and what that cost.
    pub ran: f32,
    pub lunges: u8,
    pub dragged: bool,
    pub off_road: bool,
    #[serde(default)]
    pub met: Vec<(Id, Took)>,
    /// Where it stopped, metres from where it started (east, south).
    pub rest: [f32; 2],
    pub event: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub closed: Option<u64>,
}

impl Runaway {
    /// The roll as it began: step it to see it again.
    pub fn roll(&self, d: &Content) -> Roll {
        Roll::new(self.launch.clone(), crate::gust::walls_within(d, self.launch.origin, REACH), line_near(d, self.launch.origin, self.launch.leg))
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Runaways {
    #[serde(default)]
    pub all: Vec<Runaway>,
    #[serde(default)]
    next: u32,
    #[serde(default)]
    last: Minute,
    /// Who takes a hill a step at a time, and until when.
    #[serde(default)]
    wary: BTreeMap<Id, Minute>,
}

impl Runaways {
    pub fn is_empty(&self) -> bool {
        self.all.is_empty() && self.next == 0
    }
}

fn first(name: &str) -> &str {
    name.split(' ').next().unwrap_or(name)
}

fn metres(x: f32) -> String {
    let m = (x / 5.).round() as i32 * 5;
    if m < 10 { "a few metres".into() } else { format!("{m} metres") }
}

/// What a hauler has that could get away from them.
#[derive(Clone, Debug, PartialEq)]
pub struct Rolling {
    pub kind: Kind,
    pub thing: Option<u32>,
    pub kg: f32,
    pub word: String,
    pub cargo: String,
}

impl Sim {
    /// Every load that got away that the island remembers.
    pub fn runaways(&self) -> &[Runaway] {
        &self.s.runaways.all
    }

    /// Whether this hauler has lost one lately and is minding the hills.
    pub fn hill_wary(&self, i: Id) -> bool {
        self.s.runaways.wary.get(&i).is_some_and(|&until| self.s.clock.now < until)
    }

    /// What this resident is walking with that rolls: a loaded cart, or a
    /// drum of cable.
    pub fn rolling_load(&self, i: Id) -> Option<Rolling> {
        let a = self.get(i);
        let load = a.carried.filter(|c| c.lifted != Minute::MAX && c.kg > 0)?;
        if a.act != Travel || !self.on_foot(i) {
            return None;
        }
        let d = &self.s.data;
        let cargo = d.resources[load.resource].name.to_lowercase();
        let job = d.people[i].job;
        let cart = [load.from, job]
            .into_iter()
            .filter_map(|room| self.best_tool(i, room, ItemAbilityKind::Carry))
            .find(|&t| self.tool_ability(t, ItemAbilityKind::Carry) > crate::production::HAND_KG);
        if let Some(t) = cart {
            let word = self.item_of(t).map_or("cart".to_string(), |item| item.name.clone());
            return Some(Rolling { kind: Kind::Cart, thing: Some(t), kg: load.kg as f32 + CART_KG, word, cargo });
        }
        (d.resources[load.resource].key == crate::production::CABLE).then(|| Rolling {
            kind: Kind::Drum,
            thing: None,
            kg: load.kg as f32,
            word: "drum".into(),
            cargo,
        })
    }

    /// How much of a body's weight the made ways give back this hour.
    fn road_grip(&self) -> f32 {
        match self.bike_going() {
            crate::cycling::Going::Dry => 0.72,
            crate::cycling::Going::Wet => 0.42,
            crate::cycling::Going::Snow => 0.3,
            crate::cycling::Going::Ice => 0.14,
        }
    }

    /// Each minute: whoever is walking a load on a hill is weighed against
    /// it, and what is over on the hill is closed.
    pub(crate) fn update_runaways(&mut self) {
        let now = self.s.clock.now;
        for k in 0..self.s.runaways.all.len() {
            let r = &self.s.runaways.all[k];
            if r.closed.is_none() && now >= r.until {
                self.close_runaway(k);
            }
        }
        if self.s.runaways.last > 0 && now < self.s.runaways.last + APART {
            return;
        }
        for i in 0..self.agents.len() {
            let a = self.get(i);
            if a.act != Travel || a.carried.is_none() || a.start >= now || a.end <= now || a.room == a.target {
                continue;
            }
            if let Some(load) = self.rolling_load(i)
                && self.runaway_hits(i, load)
            {
                break;
            }
        }
    }

    /// The hill against this hauler, this minute. `true` if it won.
    fn runaway_hits(&mut self, i: Id, load: Rolling) -> bool {
        let now = self.s.clock.now;
        let seed = self.s.seed;
        let a = self.get(i);
        let leg_key = Stretch { from: a.room, to: a.target, crossing: a.crossing };
        let (origin, going) = {
            let d = &self.s.data;
            let leg = d.travel_leg(a.room, a.target, a.crossing);
            let span = (a.end - a.start) as f64;
            let t = (now - a.start) as f64 / span;
            let (origin, _) = leg.sample(t);
            let (ahead, _) = leg.sample((t + 0.5 / span).min(1.));
            (origin, V::new((ahead[0] - origin[0]) as f32, (ahead[1] - origin[1]) as f32).unit())
        };
        if going == V::ZERO {
            return false;
        }
        let sea = (crate::geography::ground::SEA_LEVEL + crate::tides::tide_height(now)) as f32;
        let ground = self.bike_ground();
        let height = heights(ground, origin);
        if height(V::ZERO) < sea + 0.4 {
            return false;
        }
        // The hill along the road, over a cart's length or two.
        let grade = (height(going * 3.) - height(going * -3.)) / 6.;
        if grade.abs() < BRAE {
            return false;
        }
        let grip = self.road_grip();
        let roll = |salt: u64| draw(seed, i, now ^ salt.wrapping_mul(0x7a3f));
        let p = &self.s.data.people[i];
        let build = Build::of(p);
        let wary = self.hill_wary(i);
        let lost = match load.kind {
            Kind::Cart => {
                let pull = load.kg * G * grade.abs();
                // Braced, it is their whole weight on the road.
                let braced = build.mass * G * grip;
                // Whether they read the hill before starting down it is
                // settled once a trip: someone who has lost one does, and
                // most steady people do. They let it down on its legs a
                // step at a time, and only a stone can take it from them.
                let trip = draw(seed, i, self.get(i).start ^ 0x41c3);
                let careful = wary || (!build.rash && trip % 100 < 85);
                if careful && pull > braced * 0.8 {
                    pull > braced && roll(2) % 100 < 2
                } else {
                    // A mind elsewhere for a step and it is two paws.
                    let tired = self.get(i).fatigue.clamp(0, 400) as u64 / 40;
                    let elsewhere = roll(1) % 100 < 5 + tired;
                    let hold = if elsewhere { 2. * build.grip } else { braced };
                    // A stone under one wheel.
                    let stone = load.kg * (roll(2) % 100) as f32 / 100. * 1.1;
                    pull + stone > hold
                }
            }
            // Arms full on a hill: it is the feet that go.
            Kind::Drum => grade.abs() * 1.5 + (roll(1) % 100) as f32 / 100. * if wary { 0.08 } else { 0.2 } > grip,
        };
        if !lost {
            return false;
        }
        let d = &self.s.data;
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
                if at.len() > REACH * 0.8 || at.len() < 2. {
                    return None;
                }
                let (next, _) = leg.sample((t + 0.5 / span).min(1.));
                let going = V::new((next[0] - here[0]) as f32, (next[1] - here[1]) as f32).unit();
                let q = &d.people[j];
                let free = self.armful(j) == 0 && b.carrying.is_none() && b.carried.is_none();
                Some(Other { who: j, at, going, keen: free && q.age >= 14 && q.community + 2 * bond(j, i) >= 50, build: Build::of(q) })
            })
            .take(8)
            .collect();
        let launch = Launch { origin, going, leg: leg_key, kind: load.kind, kg: load.kg, grip, seed: roll(3), owner: build, sea, others };
        let mut run = Roll::new(launch.clone(), crate::gust::walls_within(d, origin, REACH), line_near(d, origin, leg_key));
        run.play(&height);
        drop(height);
        let end = match run.state {
            Load::Held => return false,
            Load::Loose => End::Left,
            Load::Rest => End::Rest,
            Load::Tipped => End::Tipped,
            Load::Wall(room) => End::Wall(room),
            Load::Sea => End::Sea,
            Load::Caught(0) => End::Caught,
            Load::Caught(k) => End::Stopped(launch.others[k - 1].who),
        };
        // One that went nowhere is a stumble, not a story.
        if run.went < 6. {
            return false;
        }
        let met: Vec<(Id, Took)> = run
            .seen
            .iter()
            .filter_map(|&(_, h)| match h {
                Happening::Dodged(k) => Some((launch.others[k - 1].who, Took::Dodged)),
                Happening::Clipped(k) => Some((launch.others[k - 1].who, Took::Clipped)),
                Happening::Bowled(k) => Some((launch.others[k - 1].who, Took::Bowled)),
                _ => None,
            })
            .collect();
        let room = a.target;
        let name = first(&p.name).to_string();
        let place = d.rooms[room].spoken();
        let surface = match self.bike_going() {
            crate::cycling::Going::Dry => "",
            crate::cycling::Going::Wet => " in the wet",
            crate::cycling::Going::Snow => " in the snow",
            crate::cycling::Going::Ice => " on the ice",
        };
        let the = match load.kind {
            Kind::Cart => format!("the {} with {} kg of {} on it", load.word, load.kg as usize - CART_KG as usize, load.cargo),
            Kind::Drum => format!("a drum of {}", load.cargo),
        };
        let detail = match load.kind {
            Kind::Cart => format!("On the hill on the way to {place}{surface}, {the} got away from {name}."),
            Kind::Drum => format!("On the hill on the way to {place}{surface}, {name}'s feet went and {the} went on without them."),
        };
        let serial = self.s.runaways.next;
        let peer = match end {
            End::Stopped(j) => Some(j),
            _ => met.iter().find(|(_, took)| *took != Took::Dodged).map(|&(j, _)| j),
        };
        let event = self.log(i, SYSTEM, "the load got away", peer, detail, Payload::Runaway { serial }, vec![]);
        let owner = run.runners[0];
        self.s.runaways.next += 1;
        self.s.runaways.last = now;
        self.s.runaways.wary.insert(i, now + WARY);
        self.s.runaways.all.push(Runaway {
            serial,
            who: i,
            thing: load.thing,
            word: load.word,
            cargo: load.cargo,
            room,
            at: now,
            // Stories run ten island minutes to the real one, and the
            // picture plays this at the pace of people.
            until: now + 1 + (run.seconds() / 6.).ceil() as Minute,
            launch,
            end,
            ticks: run.tick,
            went: run.went,
            top: run.top,
            ran: owner.ran,
            lunges: owner.lunges,
            dragged: run.has(|h| matches!(h, Happening::Dragged(_))),
            off_road: run.has(|h| matches!(h, Happening::OffRoad)),
            met,
            rest: [run.at.x, run.at.y],
            event,
            closed: None,
        });
        if self.s.runaways.all.len() > KEPT {
            self.s.runaways.all.remove(0);
        }
        true
    }

    /// It is over on the hill: what it cost, and what was said.
    fn close_runaway(&mut self, k: usize) {
        let r = self.s.runaways.all[k].clone();
        let d = &self.s.data;
        let name = |i: Id| first(&d.people[i].name).to_string();
        let who = name(r.who);
        let pick = (draw(self.s.seed, r.who, r.at ^ 0x5b7) % 3) as usize;
        let it = if r.launch.kind == Kind::Cart { format!("the {}", r.word) } else { "the drum".to_string() };
        let mut said: Vec<Line> = vec![];
        let mut say = |who: Id, text: &str| said.push(Line { who, text: text.to_string() });
        let mut detail = String::new();
        if r.dragged {
            write!(detail, "{who} got a paw to it once and was sat down in the road for it. ").unwrap();
        } else if r.lunges > 0 {
            write!(detail, "{who} grabbed for it {} and got air. ", if r.lunges == 1 { "once" } else { "more than once" }).unwrap();
        }
        for &(j, took) in &r.met {
            match took {
                Took::Dodged => write!(detail, "{} stepped off the track and watched it go by. ", name(j)).unwrap(),
                Took::Clipped => {
                    say(j, ["Mind!", "That had my heel.", "Whose is that?"][pick]);
                    write!(detail, "It caught {} on the way past. ", name(j)).unwrap();
                }
                Took::Bowled => {
                    say(j, ["I never heard it. I never heard a thing.", "Is it stone? It felt like stone.", "No, I'll sit here a minute."][pick]);
                    write!(detail, "It took {}'s legs from under them. ", name(j)).unwrap();
                }
            }
        }
        let back = r.rest[0].hypot(r.rest[1]) < 12. && r.went > 40.;
        let off = if r.off_road { ", off the track" } else { "" };
        match r.end {
            End::Caught => {
                say(r.who, ["No you don't.", "Got it. Got it. Nobody saw that.", "And where did you think you were going?"][pick]);
                write!(detail, "{who} ran {it} down after {}.", metres(r.went)).unwrap();
            }
            End::Stopped(j) => {
                say(j, ["Lose something?", "It's heavier than it looks coming at you.", "I've got it. Take your time."][pick]);
                say(r.who, ["Don't let go. Don't let go.", "Thank you. It just went.", "I owe you for that."][pick]);
                write!(detail, "{} stood in the track and stopped it, {} down the hill, and held it there until {who} came.", name(j), metres(r.went)).unwrap();
            }
            End::Rest if back => {
                say(r.who, ["Well. That's where we started.", "All that, and here we are.", "I am not telling anyone about this."][pick]);
                write!(detail, "It went {} round the hill{off} and stopped within a few steps of where it had set off.", metres(r.went)).unwrap();
            }
            End::Rest => {
                say(r.who, ["Stay.", "All the way down. Of course.", "It could have stopped anywhere. Anywhere."][pick]);
                write!(detail, "It ran out of hill {} on{off}, and stood there until {who} walked down to it.", metres(r.went)).unwrap();
            }
            End::Tipped => {
                say(r.who, ["Every stone. Every one.", "Right. Pick it all up, then.", "It had to be the heather."][pick]);
                write!(detail, "It left the track, went {} through the heather and lay down on its side. {who} righted it and loaded it again from the ground up.", metres(r.went)).unwrap();
            }
            End::Wall(room) => {
                say(r.who, ["Sorry! Sorry. Is anyone in?", "It knocked. I'll say it knocked.", "That wall was always there, I suppose."][pick]);
                write!(detail, "It went {} and fetched up against the wall of {} with a bang.", metres(r.went), d.rooms[room].spoken()).unwrap();
                // Whoever is in there and awake heard it.
                if let Some(j) = (0..self.agents.len()).find(|&j| j != r.who && self.get(j).room == room && !matches!(self.get(j).act, Sleep | Travel)) {
                    say(j, ["Come in!", "It's open! ...Hello?", "Who knocks like that?"][pick]);
                    write!(detail, " {} was in, and came out to look.", name(j)).unwrap();
                }
            }
            End::Sea => {
                say(r.who, ["Tide's doing the washing, then.", "In. All the way in.", "I'm going to need dry boots."][pick]);
                write!(detail, "It went {} and into the water. {who} waded in and hauled it out again.", metres(r.went)).unwrap();
            }
            End::Left => {
                write!(detail, "{who} ran {} after it and stopped to breathe. It was found further down, and brought on.", metres(r.ran)).unwrap();
            }
        }
        let peer = match r.end {
            End::Stopped(j) => Some(j),
            _ => r.met.iter().find(|(_, took)| *took != Took::Dodged).map(|&(j, _)| j),
        };
        let event = self.log(r.who, SYSTEM, "after the load", peer, detail, Payload::Runaway { serial: r.serial }, vec![r.event]);
        if let Some(e) = self.s.event_mut(event) {
            e.said = said;
        }
        self.s.runaways.all[k].closed = Some(event);
        let place = self.s.data.rooms[r.room].spoken();
        // A cart that has been down a hill alone is the worse for it.
        if let Some(t) = r.thing {
            let hard = match r.end {
                End::Tipped | End::Wall(_) => 6,
                End::Sea => 4,
                _ => 1 + (r.top / 4.) as i32,
            };
            self.wear_tool(r.who, t, hard);
        }
        {
            let a = self.edit(r.who);
            a.fatigue += (r.ran / 8.) as i32;
            a.mood -= if matches!(r.end, End::Caught | End::Stopped(_)) { 1 } else { 3 };
        }
        self.remember(r.who, event, format!("{} got away from me on the hill going to {place} and went {}.", if r.launch.kind == Kind::Cart { "The cart" } else { "The drum" }, metres(r.went)));
        let mine = who;
        if let End::Stopped(j) = r.end {
            for (x, y, by) in [(r.who, j, 3), (j, r.who, 1)] {
                let b = self.edit(x).bonds.entry(y).or_default();
                b.trust = (b.trust + by).min(40);
                b.familiar += 1;
            }
            self.remember(j, event, format!("I stood in the track and stopped {mine}'s runaway {}.", r.word));
        }
        for &(j, took) in &r.met {
            match took {
                Took::Dodged => self.remember(j, event, format!("{mine}'s {} came down the hill past me with nobody on it.", r.word)),
                Took::Clipped | Took::Bowled => {
                    let b = self.edit(j).bonds.entry(r.who).or_default();
                    b.trust = (b.trust - if took == Took::Bowled { 2 } else { 1 }).max(-40);
                    b.familiar += 1;
                    self.edit(j).mood -= if took == Took::Bowled { 4 } else { 1 };
                    self.remember(j, event, format!("{mine}'s runaway {} {} on the hill.", r.word, if took == Took::Bowled { "put me on the ground" } else { "clipped me" }));
                }
            }
        }
    }

    /// The Chronicle's account of each.
    pub fn runaway_told(&self, needle: &str) -> Vec<Told> {
        let d = &self.s.data;
        self.s
            .runaways
            .all
            .iter()
            .filter_map(|r| {
                let closed = r.closed?;
                let name = |i: Id| first(&d.people[i].name).to_string();
                let who = name(r.who);
                let place = d.rooms[r.room].spoken();
                let cited = vec![r.event, closed];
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
                let it = &r.word;
                let bowled = r.met.iter().find(|(_, took)| *took == Took::Bowled).map(|&(j, _)| j);
                let back = r.rest[0].hypot(r.rest[1]) < 12. && r.went > 40.;
                let headline = match (r.end, bowled) {
                    (_, Some(j)) => format!("{who}'s runaway {it} found {}", name(j)),
                    (End::Stopped(j), _) => format!("{} stopped {who}'s runaway {it}", name(j)),
                    (End::Caught, _) => format!("{who} ran down a runaway {it}"),
                    (End::Rest, _) if back => format!("{who}'s {it} went round the hill and came back"),
                    (End::Rest, _) => format!("{who}'s {it} went down the hill alone"),
                    (End::Tipped, _) => format!("{who}'s {it} lay down in the heather"),
                    (End::Wall(room), _) => format!("{who}'s {it} knocked at {}", d.rooms[room].spoken()),
                    (End::Sea, _) => format!("{who}'s {it} went for a swim"),
                    (End::Left, _) => format!("{who}'s {it} got away"),
                };
                if !story.to_lowercase().contains(needle) && !headline.to_lowercase().contains(needle) && !place.to_lowercase().contains(needle) {
                    return None;
                }
                let mut people = vec![r.who];
                if let End::Stopped(j) = r.end {
                    people.push(j);
                }
                people.extend(r.met.iter().map(|&(j, _)| j).filter(|j| *j != r.who));
                people.dedup();
                let names: Vec<&str> = people.iter().map(|&i| d.people[i].name.as_str()).collect();
                let day = self.s.event(closed).map_or(r.at, |e| e.time) / 1440;
                Some(Told {
                    opening: r.event,
                    last: closed,
                    day,
                    category: "Got away",
                    headline,
                    story: crate::stories::brief(&story, &names),
                    cited,
                    people,
                    rooms: vec![r.room],
                })
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn body(mass: f32, pace: f32) -> Build {
        Build { mass, grip: 104., pace, rash: false }
    }

    fn launch(kind: Kind, kg: f32, grip: f32, others: Vec<Other>) -> Launch {
        Launch { origin: [0.; 3], going: V::new(1., 0.), leg: Stretch { from: 0, to: 0, crossing: None }, kind, kg, grip, seed: 7, owner: body(70., 4.6), sea: -50., others }
    }

    /// A brae falling east at `grade` for `run` metres, then level.
    fn brae(grade: f32, run: f32) -> impl Fn(V) -> f32 {
        move |p: V| -grade * p.x.clamp(-10., run)
    }

    fn straight() -> Vec<V> {
        vec![V::new(-50., 0.), V::new(400., 0.)]
    }

    #[test]
    fn a_cart_on_a_hill_goes_down_it_and_stops_on_the_level() {
        let mut r = Roll::new(launch(Kind::Cart, 150., 0.72, vec![]), vec![], straight());
        r.play(&brae(0.2, 40.));
        assert!(r.has(|h| *h == Happening::Away));
        assert!(r.went > 40., "{}", r.went);
        assert!(r.top > 5., "{}", r.top);
        // Its hauler got to it in the end, one way or another.
        assert!(r.state.settled(), "{:?} {:?}", r.state, r.seen);
        assert!((r.runners[0].at - r.at).len() < 2., "{:?}", r.seen);
        // The same start plays the same way.
        let mut again = Roll::new(r.launch.clone(), vec![], straight());
        again.play(&brae(0.2, 40.));
        assert_eq!((again.tick, again.state), (r.tick, r.state));
    }

    #[test]
    fn a_gentle_hill_lets_the_hauler_have_it_back() {
        let mut r = Roll::new(launch(Kind::Cart, 60., 0.72, vec![]), vec![], straight());
        r.play(&brae(0.07, 300.));
        assert_eq!(r.state, Load::Caught(0), "{:?}", r.seen);
    }

    #[test]
    fn a_cart_leaves_the_track_at_the_bend_it_is_too_fast_for() {
        // The track turns square across the hill thirty metres down.
        let bend = vec![V::new(-50., 0.), V::new(30., 0.), V::new(30., 200.)];
        let mut r = Roll::new(launch(Kind::Cart, 150., 0.42, vec![]), vec![], bend);
        r.play(&brae(0.25, 300.));
        assert!(r.has(|h| *h == Happening::OffRoad), "{:?}", r.seen);
        // And a drum never minded the track in the first place.
        let mut drum = Roll::new(launch(Kind::Drum, 12., 0.42, vec![]), vec![], straight());
        drum.play(&|p: V| -0.2 * (p.x + p.y).clamp(-10., 80.) * 0.7);
        assert!(drum.at.y > 10., "{:?}", drum.at);
    }

    #[test]
    fn people_in_its_way_step_off_stand_or_go_over() {
        let walker = |at: V, going: V, keen: bool, mass: f32| Other { who: 1, at, going, keen, build: body(mass, 4.6) };
        // Coming up the hill toward it: seen in good time.
        let mut r = Roll::new(launch(Kind::Cart, 150., 0.72, vec![walker(V::new(45., 0.2), V::new(-1., 0.), false, 70.)]), vec![], straight());
        r.play(&brae(0.2, 60.));
        assert!(r.has(|h| *h == Happening::Dodged(1)), "{:?}", r.seen);
        // The same walker, keen, with a light cart on a gentle hill.
        let mut r = Roll::new(launch(Kind::Cart, 40., 0.72, vec![walker(V::new(30., 0.2), V::new(-1., 0.), true, 80.)]), vec![], straight());
        r.play(&brae(0.09, 300.));
        assert!(r.has(|h| *h == Happening::Stopped(1)) || r.state == Load::Caught(0), "{:?}", r.seen);
        // Walking away from it with their back turned, close below.
        let mut r = Roll::new(launch(Kind::Cart, 150., 0.72, vec![walker(V::new(9., 0.), V::new(1., 0.), false, 60.)]), vec![], straight());
        r.play(&brae(0.3, 80.));
        assert!(r.has(|h| matches!(h, Happening::Bowled(1) | Happening::Clipped(1) | Happening::Dodged(1))), "{:?}", r.seen);
    }

    /// Where the island's hauls meet its hills:
    /// cargo test -p sim_core --release --lib a_season_of_hills -- --ignored --nocapture
    #[test]
    #[ignore]
    fn a_season_of_hills() {
        let mut sim = Sim::new(42, crate::EVERYONE);
        let (mut seen, mut hauls) = (0, 0u32);
        let mut steep: BTreeMap<(String, String), (u32, f32, f32, f32)> = BTreeMap::new();
        for minute in 1..=40 * 1440 {
            sim.advance(minute);
            hauls += (0..sim.agents.len()).filter(|&i| sim.get(i).start == minute && sim.rolling_load(i).is_some()).count() as u32;
            for i in 0..sim.agents.len() {
                let a = sim.get(i);
                if a.act == Travel && a.start < minute && a.end > minute && a.room != a.target && let Some(load) = sim.rolling_load(i) {
                    let d = &sim.s.data;
                    let leg = d.travel_leg(a.room, a.target, a.crossing);
                    let span = (a.end - a.start) as f64;
                    let t = (minute - a.start) as f64 / span;
                    let (o, _) = leg.sample(t);
                    let (n, _) = leg.sample((t + 0.5 / span).min(1.));
                    let going = V::new((n[0] - o[0]) as f32, (n[1] - o[1]) as f32).unit();
                    let h = heights(sim.bike_ground(), o);
                    let grade = (h(going * 3.) - h(going * -3.)) / 6.;
                    let e = steep.entry((d.rooms[a.room].key.clone(), d.rooms[a.target].key.clone())).or_insert((0u32, 0f32, load.kg, 1f32));
                    e.0 += 1;
                    e.1 = e.1.max(grade.abs());
                    e.3 = e.3.min(sim.road_grip());
                }
            }
            let fresh: Vec<_> = sim
                .s
                .events
                .iter()
                .filter(|e| e.id >= seen && matches!(e.payload, Payload::Runaway { .. }))
                .map(|e| (e.id, e.time, e.kind.clone(), e.detail.clone(), e.said.iter().map(|l| l.text.clone()).collect::<Vec<_>>()))
                .collect();
            for (id, t, kind, detail, said) in fresh {
                seen = id + 1;
                println!("day {} {:02}:{:02} minute {t} {kind}: {detail} {said:?}", t / 1440, t % 1440 / 60, t % 60);
            }
        }
        for r in sim.runaways() {
            let mut roll = r.roll(&sim.s.data);
            roll.play(&heights(sim.bike_ground(), r.launch.origin));
            println!(
                "#{} minute {} x {:.0} y {:.0} {:?} {:.0} kg grip {:.2} others {} went {:.0} top {:.1} ran {:.0} secs {:.0} {:?} {:?}",
                r.serial,
                r.at,
                r.launch.origin[0],
                r.launch.origin[1],
                r.launch.kind,
                r.launch.kg,
                r.launch.grip,
                r.launch.others.len(),
                r.went,
                r.top,
                r.ran,
                roll.seconds(),
                r.end,
                roll.seen
            );
        }
        for (leg, (minutes, grade, kg, grip)) in &steep {
            println!("{leg:?}: {minutes} minutes on it, steepest {grade:.3}, {kg:.0} kg, worst grip {grip:.2}");
        }
        println!("{hauls} walked hauls, {} got away", sim.s.runaways.next);
    }

    /// Where the made ways are steep enough to lose a load on, to aim a
    /// capture at (`runaway=7` in `rehearse.txt` stages one there):
    /// cargo test -p sim_core --release --lib where_the_hills_are -- --ignored --nocapture
    #[test]
    #[ignore]
    fn where_the_hills_are() {
        let sim = Sim::new(42, crate::EVERYONE);
        let d = &sim.s.data;
        let ground = sim.bike_ground();
        for (j, room) in d.rooms.iter().enumerate() {
            if room.parent == j {
                continue;
            }
            let leg = d.leg(j, room.parent);
            let mut steep: Vec<(f64, f64, f64)> = vec![];
            let n = (leg.length() / 5.).ceil().max(1.) as usize;
            for k in 1..n {
                let (a, _) = leg.sample((k as f64 - 0.6) / n as f64);
                let (b, _) = leg.sample((k as f64 + 0.6) / n as f64);
                let run = (b[0] - a[0]).hypot(b[1] - a[1]);
                let (ha, hb) = (ground.height(a[0], a[1]), ground.height(b[0], b[1]));
                if run > 1. && ha > 1. && hb > 1. {
                    steep.push((((hb - ha) / run).abs(), (a[0] + b[0]) / 2., (a[1] + b[1]) / 2.));
                }
            }
            steep.sort_by(|a, b| b.0.total_cmp(&a.0));
            if steep.first().is_some_and(|s| s.0 > 0.1) {
                let top: Vec<String> = steep.iter().take(3).map(|s| format!("{:.2} at x {:.0} z {:.0}", s.0, s.1, s.2)).collect();
                println!("{} -> {} ({:.0} m): {}", room.key, d.rooms[room.parent].key, leg.length(), top.join("; "));
            }
        }
    }

    /// A hauler brought down the quarry road with a full cart, as a walked
    /// haul from the cut would be: the steep pitch above the town is more
    /// than anybody holds, and what the cart does next is the hill's.
    #[test]
    fn a_full_cart_on_the_quarry_road_gets_away_above_the_town() {
        let mut sim = Sim::new(42, crate::EVERYONE);
        for minute in 1..=600 {
            sim.advance(minute);
        }
        let now = sim.s.clock.now;
        let (cut, basalt) = {
            let d = &sim.s.data;
            (d.rooms.iter().position(|r| r.key == "outpost-basalt-cut").unwrap(), d.resources.iter().position(|r| r.key == "basalt").unwrap())
        };
        let town = sim.s.data.rooms[cut].parent;
        // Somebody whose workplace keeps a cart.
        let who = (0..sim.agents.len())
            .find(|&i| {
                let job = sim.s.data.people[i].job;
                sim.on_foot(i)
                    && sim.s.data.people[i].age >= 18
                    && sim.best_tool(i, job, ItemAbilityKind::Carry).is_some_and(|t| sim.tool_ability(t, ItemAbilityKind::Carry) > crate::production::HAND_KG)
            })
            .expect("a workplace with a cart");
        let work = sim.s.data.people[who].job;
        let vehicle = sim.best_tool(who, work, ItemAbilityKind::Carry);
        let span = (sim.s.data.leg(cut, town).length() / 70.).ceil() as Minute;
        let mut lost = false;
        for gone in 1..span {
            {
                let a = sim.edit(who);
                a.act = Travel;
                a.room = cut;
                a.target = town;
                a.crossing = None;
                a.start = now - gone;
                a.end = now - gone + span;
                a.carried = Some(Carried { vehicle, resource: basalt, kg: 140, from: work, to: work, request: 0, recipe: None, lifted: now - gone });
            }
            let load = sim.rolling_load(who).expect("a loaded cart");
            assert_eq!(load.kind, Kind::Cart);
            if sim.runaway_hits(who, load) {
                lost = true;
                break;
            }
        }
        assert!(lost, "nobody holds 168 kg on that pitch");
        let r = sim.runaways()[0].clone();
        assert!(r.went > 20., "{r:?}");
        assert!(r.top > 4., "{r:?}");
        // The same start plays the same way for whoever draws it.
        let mut again = r.roll(&sim.s.data);
        again.play(&heights(sim.bike_ground(), r.launch.origin));
        assert_eq!(again.tick, r.ticks);
        assert!((again.went - r.went).abs() < 0.01);
        sim.close_runaway(0);
        let told = sim.runaway_told("");
        assert_eq!(told.len(), 1);
        println!("{} | {}", told[0].headline, told[0].story);
        assert!(sim.hill_wary(who));
        let event = sim.s.runaways.all[0].closed.unwrap();
        assert!(sim.s.event(event).is_some());
        // It survives a save.
        let saved = toml::to_string(&sim.s.runaways).unwrap();
        let back: Runaways = toml::from_str(&saved).unwrap();
        assert_eq!(back.all, sim.s.runaways.all);
    }
}
