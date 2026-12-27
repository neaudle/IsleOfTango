//! Being pushed. A resident on their feet is a weight on a pole over a
//! small patch of ground, and nothing here is a clip.
//!
//! The model is the linear inverted pendulum and its capture point (Pratt
//! and others, 2006): the weight at `com` moving at `vel` will come to rest
//! over the point `com + vel / ω`, with ω = √(g / height). While that point
//! is inside the feet the ankles can hold it, and the body only sways. Once
//! it leaves, the only way to stay up is to put a foot where it is going to
//! be, so the body takes a step there, as long and as quick as this person
//! can manage. If the point runs away faster than they can step after it
//! they go over, lie where they land, and get up again.
//!
//! So a nudge rocks someone, a bump makes them step back, a hard hit takes
//! two or three scrambling steps, and a bot at full speed puts them on the
//! ground: one rule, and the difference between a child, a grown adult and
//! someone of seventy is only their weight, reach and quickness.
//!
//! The island's own account of where anyone is never changes. This is where
//! they are drawn, met and bumped into until they have walked back.
use crate::bridge::Feed;
use crate::scene::Footprint;
use bevy::math::Vec3Swizzles;
use bevy::prelude::*;
use std::collections::HashMap;
use std::f32::consts::FRAC_PI_2;

mod fallen;
pub mod rag;
pub use fallen::apply;

const G: f32 = 9.81;
/// How hard the ankles work to bring the weight back over the feet.
const ANKLE: f32 = 2.2;
/// A foot lands this far past where the weight is heading.
const PAST: f32 = 0.05;
/// Leaning further than this from the feet, nothing brings them back.
const TOPPLE: f32 = 0.62;
/// Seconds on the ground before trying to get up, and getting up.
const STUNNED: f32 = 1.1;
const RISE: f32 = 2.5;
/// Steady this long, they have their feet again.
const STEADY: f32 = 0.5;
/// How long they look at whatever hit them before going back.
const GLARE: f32 = 1.6;
/// Walking back to where the island has them, metres a second.
const STROLL: f32 = 1.3;
const HURRY: f32 = 3.2;
/// Further than this from where the island has them, they are simply there.
const FAR: f32 = 45.;
/// Going after something they dropped: the pace, how near is near enough
/// to stoop for it, and how long the stoop takes.
const AFTER: f32 = 1.9;
// A bend at the waist brings the feet most of a metre forward under the
// chest (`balance::Hinge`), so they stop that much short of it.
const REACH: f32 = 1.5;
pub const STOOP: f32 = 1.1;
/// Half the thickness of someone lying down.
const THICK: f32 = 0.13;

/// What one person has to balance with.
#[derive(Clone, Copy, Debug)]
pub struct Build {
    /// Kilograms.
    pub mass: f32,
    /// Height of the centre of mass and of the whole figure, metres.
    pub height: f32,
    pub tall: f32,
    /// How far from the middle of the feet the ankles can hold the weight.
    pub foot: f32,
    /// The longest recovering step, and how long one takes.
    pub stride: f32,
    pub quick: f32,
}

impl Build {
    pub fn adult() -> Self {
        Self { mass: 70., height: 1., tall: 1.7, foot: 0.1, stride: 0.8, quick: 0.3 }
    }

    /// From age alone: children are light and short in the leg, and the
    /// old step shorter and later.
    pub fn aged(age: u32) -> Self {
        let a = Self::adult();
        match age {
            0..=12 => {
                let grown = 0.55 + 0.035 * age as f32;
                Self {
                    mass: 70. * grown * grown * grown * 1.15,
                    height: grown,
                    tall: 1.7 * grown,
                    foot: 0.1 * grown,
                    stride: 0.8 * grown,
                    quick: 0.28,
                }
            }
            13..=54 => a,
            _ => {
                let worn = ((age - 55) as f32 / 30.).min(1.);
                Self { stride: 0.8 - 0.22 * worn, quick: 0.3 + 0.1 * worn, ..a }
            }
        }
    }

    fn omega(&self) -> f32 {
        (G / self.height).sqrt()
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum State {
    /// On their feet, balancing.
    Up,
    /// Going over: the way, how far and how fast, and where it will stop.
    Falling { dir: Vec2, angle: f32, rate: f32, rest: f32 },
    Down { dir: Vec2, rest: f32, left: f32 },
    Rising { dir: Vec2, rest: f32, t: f32 },
    /// Walking back to where the island has them.
    Back,
}

#[derive(Clone, Copy, Debug)]
struct Swing {
    from: Vec2,
    to: Vec2,
    t: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct Body {
    build: Build,
    /// The middle of the feet, and the weight above them, on the map.
    feet: Vec2,
    com: Vec2,
    vel: Vec2,
    y: f32,
    swing: Option<Swing>,
    state: State,
    /// What pushed them, to look at afterwards. None for a step they chose.
    from: Option<Vec3>,
    calm: f32,
    /// How far the look at the bot has come round, 0 to 1.
    turned: f32,
    way: Vec2,
    /// Which way they faced when last drawn on their feet.
    yaw: f32,
    pub steps: u32,
    pub falls: u32,
    /// Something of theirs lying on the ground (`dropped`), to be fetched
    /// before they go back to their day: where, and how long they have
    /// been bent over it.
    errand: Option<(Vec2, f32)>,
}

fn smooth(x: f32) -> f32 {
    let x = x.clamp(0., 1.);
    x * x * (3. - 2. * x)
}

impl Body {
    pub fn new(build: Build, at: Vec3) -> Self {
        Self {
            build,
            feet: at.xz(),
            com: at.xz(),
            vel: Vec2::ZERO,
            y: at.y,
            swing: None,
            state: State::Up,
            from: None,
            calm: 0.,
            turned: 0.,
            way: Vec2::X,
            yaw: 0.,
            steps: 0,
            falls: 0,
            errand: None,
        }
    }

    /// Where the feet are drawn: mid-step, between where they were and
    /// where they are going.
    pub fn root(&self) -> Vec2 {
        self.swing.map_or(self.feet, |s| s.from.lerp(s.to, smooth(s.t / self.build.quick)))
    }

    fn capture(&self) -> Vec2 {
        self.com + self.vel / self.build.omega()
    }

    pub fn floored(&self) -> bool {
        matches!(self.state, State::Falling { .. } | State::Down { .. } | State::Rising { .. })
    }

    /// A change of velocity at the centre of mass.
    pub fn shove(&mut self, dv: Vec2, from: Option<Vec3>) {
        if from.is_some() {
            self.from = from;
        }
        self.calm = 0.;
        match &mut self.state {
            State::Up => self.vel += dv,
            State::Back => {
                self.state = State::Up;
                self.com = self.feet;
                self.vel = dv;
            }
            // Already going over: it only goes faster.
            State::Falling { dir, rate, .. } => *rate += dv.dot(*dir).max(0.) / self.build.height,
            // On the ground they are slid a little and stay down longer.
            State::Down { left, .. } => {
                self.feet += dv * 0.05;
                self.com = self.feet;
                *left = left.max(STUNNED * 0.6);
            }
            State::Rising { dir, rest, .. } => {
                if dv.length() > 0.8 {
                    self.state = State::Down { dir: *dir, rest: *rest, left: STUNNED };
                }
            }
        }
    }

    /// A step they choose to take, out of something's way.
    pub fn step_aside(&mut self, by: Vec2) {
        if self.state != State::Up && self.state != State::Back || self.swing.is_some() {
            return;
        }
        self.state = State::Up;
        self.com = self.feet;
        // Lean just far enough that the foot sent after the weight comes
        // down where they meant to stand.
        let b = self.build;
        let lead = b.foot + (by.length() - b.foot - PAST).max(0.) * (-b.omega() * b.quick).exp();
        self.vel = by.normalize_or_zero() * lead * b.omega();
        self.calm = 0.;
    }

    fn advance(&mut self, h: f32, clear: &dyn Fn(Vec2) -> bool) {
        let b = self.build;
        let w = b.omega();
        match self.state {
            State::Up => {
                let xi = self.capture();
                let lead = xi - self.feet;
                let cop = self.feet + (lead * ANKLE).clamp_length_max(b.foot);
                self.vel += (self.com - cop) * w * w * h;
                let next = self.com + self.vel * h;
                if clear(next) {
                    self.com = next;
                } else {
                    // Fetched up against a wall: it holds them.
                    self.vel = Vec2::ZERO;
                }
                if let Some(s) = &mut self.swing {
                    s.t += h;
                    if s.t >= b.quick {
                        self.feet = s.to;
                        self.swing = None;
                        self.steps += 1;
                    }
                } else if lead.length() > b.foot {
                    // Put a foot where the weight will be by the time it lands.
                    let dir = lead.normalize();
                    let edge = self.feet + dir * b.foot;
                    let land = edge + (xi - edge) * (w * b.quick).exp() + dir * PAST;
                    let reach = (land - self.feet).clamp_length_max(b.stride);
                    let to = [1., 0.6, 0.3].into_iter().map(|k| self.feet + reach * k).find(|p| clear(*p));
                    if let Some(to) = to {
                        self.swing = Some(Swing { from: self.feet, to, t: 0. });
                    }
                }
                let off = self.com - self.root();
                if off.length() > TOPPLE * b.height {
                    let dir = off.normalize();
                    let angle = (off.length() / b.height).atan();
                    // A wall in the way of the fall holds them half up.
                    let rest = if !clear(self.root() + dir * b.tall * 0.85) { 1.05 } else { FRAC_PI_2 };
                    self.feet = self.root();
                    self.swing = None;
                    self.falls += 1;
                    self.state =
                        State::Falling { dir, angle: angle.min(rest), rate: self.vel.dot(dir) / b.height * angle.cos(), rest };
                    self.vel = Vec2::ZERO;
                }
                self.calm = if lead.length() < 0.03 && self.swing.is_none() && self.vel.length() < 0.1 {
                    self.calm + h
                } else {
                    0.
                };
                if self.calm > STEADY {
                    self.com = self.feet;
                    self.vel = Vec2::ZERO;
                    self.turned = (self.turned + h / 0.5).min(1.);
                }
            }
            State::Falling { dir, angle, rate, rest } => {
                let rate = rate + w * w * angle.sin() * h;
                let angle = angle + rate * h;
                self.state = if angle >= rest {
                    State::Down { dir, rest, left: STUNNED + (rate * 0.25).min(1.5) }
                } else {
                    State::Falling { dir, angle, rate, rest }
                };
            }
            State::Down { dir, rest, left } => {
                self.state = if left <= h {
                    State::Rising { dir, rest, t: 0. }
                } else {
                    State::Down { dir, rest, left: left - h }
                };
            }
            State::Rising { dir, rest, t } => {
                // The old take their time over it, the young are up at once.
                let t = t + h / (RISE * (b.quick / 0.3).powf(1.5));
                self.state = if t >= 1. {
                    self.com = self.feet;
                    self.calm = STEADY;
                    State::Up
                } else {
                    State::Rising { dir, rest, t }
                };
            }
            State::Back => {}
        }
    }

    /// How far over they are, and which way.
    fn tilt(&self) -> (Vec2, f32) {
        match self.state {
            State::Up => {
                let off = self.com - self.root();
                (off.normalize_or_zero(), (off.length() / self.build.height).atan())
            }
            State::Falling { dir, angle, .. } => (dir, angle),
            State::Down { dir, rest, .. } => (dir, rest),
            // Up on an elbow, sitting, then onto the feet.
            State::Rising { dir, rest, t } => (dir, rest * (1. - smooth(t * 1.15 - 0.1))),
            State::Back => (Vec2::X, 0.),
        }
    }

    /// Whether they would end up on the ground from this, on open ground.
    pub fn would_fall(mut self, dv: Vec2) -> bool {
        self.shove(dv, None);
        for _ in 0..600 {
            self.advance(1. / 200., &|_| true);
            if self.floored() {
                return true;
            }
        }
        false
    }
}

/// How a pushed figure is drawn this frame.
pub struct Shown {
    /// Turns the upright figure about its feet.
    pub lean: Quat,
    /// Added to where the feet are.
    pub shift: Vec3,
    /// Who to look at, and how far round the look has come.
    pub face: Option<(Vec3, f32)>,
    /// How far each arm is thrown out, 0 to 1, and which way (-1 back).
    pub flail: f32,
}

#[derive(Default)]
pub struct Store {
    bodies: HashMap<usize, Body>,
    /// The jointed body of whoever is on the ground.
    rags: HashMap<usize, rag::Rag>,
    walls: Option<std::sync::Arc<Vec<Footprint>>>,
}

pub type Tumbles = std::sync::Mutex<Store>;

/// The walls a body or a dropped thing fetches up against.
pub(crate) fn barriers(feed: &Feed) -> std::sync::Arc<Vec<Footprint>> {
    match feed.tumbles.lock() {
        Ok(mut store) => walls(feed, &mut store),
        Err(_) => Default::default(),
    }
}

fn walls(feed: &Feed, store: &mut Store) -> std::sync::Arc<Vec<Footprint>> {
    store.walls.get_or_insert_with(|| std::sync::Arc::new(crate::scene::ground_footprints(&feed.data))).clone()
}

pub(crate) fn open(feed: &Feed, walls: &[Footprint], y: f32, p: Vec2) -> bool {
    open_from(feed, walls, y, p, p)
}

/// Whether someone whose feet are at `from` can be at `p`. A building is
/// solid from outside. Someone standing in one has its floor to move
/// about on, and its walls hold them in.
fn open_from(feed: &Feed, walls: &[Footprint], y: f32, from: Vec2, p: Vec2) -> bool {
    let ground = crate::terrain::surface(&feed.ground, p.x as f64, p.y as f64) as f32;
    // Where people walk is not always the bare ground: a yard or a road
    // bed is built up over it, and they stand on that.
    let walked = crate::ground_walker(feed, Vec3::new(p.x, y, p.y)).y;
    let within = |f: &Footprint, at: Vec2, grow: f32| {
        let q = Quat::from_rotation_y(-f.yaw) * (Vec3::new(at.x, 0., at.y) - f.centre);
        q.x.abs() < f.half.x + grow && q.z.abs() < f.half.y + grow
    };
    (ground > crate::water::LEVEL + 0.1 || walked > crate::water::LEVEL + 0.3)
        && (walked - y).abs() < 0.7
        && !walls.iter().any(|f| if within(f, from, -0.05) { !within(f, p, -0.2) } else { within(f, p, 0.3) })
}

fn build(feed: &Feed, who: usize) -> Build {
    Build::aged(feed.data.people[who].age)
}

/// Whether a push of `dv` would put this person on the ground.
pub fn would_fall(feed: &Feed, who: usize, dv: Vec3) -> bool {
    let known = feed.tumbles.lock().ok().and_then(|s| s.bodies.get(&who).copied());
    known
        .filter(|b| b.state == State::Up)
        .unwrap_or_else(|| Body::new(build(feed, who), Vec3::ZERO))
        .would_fall(dv.xz())
}

/// How heavy someone is, for whatever runs into them.
pub fn mass(feed: &Feed, who: usize) -> f32 {
    build(feed, who).mass
}

/// Something gave this person's weight a change of velocity.
pub fn push(feed: &Feed, who: usize, dv: Vec3, from: Vec3) {
    let at = crate::sample_pose(feed, who).0;
    let Ok(mut store) = feed.tumbles.lock() else { return };
    let build = build(feed, who);
    store.bodies.entry(who).or_insert_with(|| Body::new(build, at)).shove(dv.xz(), Some(from));
    if let Some(rag) = store.rags.get_mut(&who) {
        rag.kick(dv.with_y(0.) * 0.5);
    }
}

/// Something took this person's feet `by` from under them: the feet go
/// and the weight stays where it was.
pub fn trip(feed: &Feed, who: usize, by: Vec3) {
    let Ok(mut store) = feed.tumbles.lock() else { return };
    let walls = walls(feed, &mut store);
    if let Some(b) = store.bodies.get_mut(&who).filter(|b| b.state == State::Up && b.swing.is_none())
        && open_from(feed, &walls, b.y, b.feet, b.feet + by.xz())
    {
        b.feet += by.xz();
    }
}

/// Which way this person is drawn facing, while they are on their feet.
pub fn faced(feed: &Feed, who: usize, yaw: f32) {
    if let Ok(mut store) = feed.tumbles.lock()
        && let Some(b) = store.bodies.get_mut(&who).filter(|b| !b.floored())
    {
        b.yaw = yaw;
    }
}

/// This person steps out of something's way, if they are free to.
pub fn step_aside(feed: &Feed, who: usize, by: Vec3) {
    let at = crate::sample_pose(feed, who).0;
    let Ok(mut store) = feed.tumbles.lock() else { return };
    let walls = walls(feed, &mut store);
    if !open_from(feed, &walls, at.y, at.xz(), at.xz() + by.xz()) {
        return;
    }
    let build = build(feed, who);
    store.bodies.entry(who).or_insert_with(|| Body::new(build, at)).step_aside(by.xz());
}

/// Something of this person's lies at `spot`: once they are steady on
/// their feet they go over to it and stoop for it before anything else.
/// Asked again with the thing somewhere else, they follow it; once they
/// are bent over it they finish.
pub fn send(feed: &Feed, who: usize, spot: Vec3) {
    if let Ok(mut store) = feed.tumbles.lock()
        && let Some(b) = store.bodies.get_mut(&who)
    {
        match &mut b.errand {
            Some((_, bent)) if *bent > 0. => {}
            Some((at, _)) => *at = spot.xz(),
            None => b.errand = Some((spot.xz(), 0.)),
        }
    }
}

/// There is nothing of theirs left to go after.
pub fn recall(feed: &Feed, who: usize) {
    if let Ok(mut store) = feed.tumbles.lock()
        && let Some(b) = store.bodies.get_mut(&who)
    {
        b.errand = None;
    }
}

/// Everyone with something still to pick up.
pub fn errands(feed: &Feed) -> Vec<usize> {
    feed.tumbles.lock().map(|s| s.bodies.iter().filter(|(_, b)| b.errand.is_some()).map(|(&who, _)| who).collect()).unwrap_or_default()
}

/// Everyone fighting for their balance or on the ground.
pub fn unsteady(feed: &Feed) -> Vec<usize> {
    feed.tumbles.lock().map(|s| s.bodies.iter().filter(|(_, b)| b.state != State::Back).map(|(&who, _)| who).collect()).unwrap_or_default()
}

/// How far through stooping for what they dropped someone is, 0 to 1.
pub fn stooping(feed: &Feed, who: usize) -> Option<f32> {
    let store = feed.tumbles.lock().ok()?;
    let b = store.bodies.get(&who)?;
    b.errand.filter(|&(_, bent)| bent > 0. && b.state == State::Back).map(|(_, bent)| (bent / STOOP).min(1.))
}

/// The way someone is going over and how fast, radians a second, from the
/// moment they lose their feet until they are down.
pub fn toppling(feed: &Feed, who: usize) -> Option<(Vec2, f32)> {
    let store = feed.tumbles.lock().ok()?;
    match store.bodies.get(&who)?.state {
        State::Falling { dir, rate, .. } => Some((dir, rate)),
        _ => None,
    }
}

/// Whether anything has this person off their own errand.
pub fn busy(feed: &Feed, who: usize) -> bool {
    feed.tumbles.lock().is_ok_and(|s| s.bodies.contains_key(&who))
}

pub fn floored(feed: &Feed, who: usize) -> bool {
    feed.tumbles.lock().is_ok_and(|s| s.bodies.get(&who).is_some_and(Body::floored))
}

/// Where a body on the ground lies, as points along it.
pub fn lying(feed: &Feed, who: usize) -> Option<[Vec3; 3]> {
    let store = feed.tumbles.lock().ok()?;
    let b = store.bodies.get(&who).filter(|b| b.floored())?;
    if let Some(rag) = store.rags.get(&who) {
        return Some(rag.lying());
    }
    let (dir, angle) = b.tilt();
    let along = dir * b.build.tall * angle.sin();
    let at = |k: f32| {
        let p = b.feet + along * k;
        Vec3::new(p.x, b.y, p.y)
    };
    Some([at(0.1), at(0.5), at(0.9)])
}

/// Everyone still moving after a push, with how they stand, for tests.
pub fn body(feed: &Feed, who: usize) -> Option<Body> {
    feed.tumbles.lock().ok()?.bodies.get(&who).copied()
}

pub fn clear(feed: &Feed) {
    if let Ok(mut store) = feed.tumbles.lock() {
        store.bodies.clear();
        store.rags.clear();
    }
    crate::dropped::clear(feed);
}

/// Where someone is drawn and met, given where they would otherwise be.
pub fn pose(feed: &Feed, who: usize, base: (Vec3, Option<f64>, bool)) -> (Vec3, Option<f64>, bool) {
    let Ok(store) = feed.tumbles.lock() else { return base };
    let Some(b) = store.bodies.get(&who) else { return base };
    if let Some(rag) = store.rags.get(&who).filter(|_| b.floored()) {
        // On the ground they are where they lie, turned as they will get up.
        return (rag.at(), Some(f64::from(FRAC_PI_2 - rag.heading())), false);
    }
    let root = b.root();
    let at = Vec3::new(root.x, b.y, root.y);
    match b.state {
        // Walking, unless they have reached what they dropped and are
        // turning to it or bending for it.
        State::Back => (at, Some(f64::from(b.way.y.atan2(b.way.x))), !b.errand.is_some_and(|(spot, bent)| bent > 0. || (spot - b.feet).length() <= REACH)),
        // Stepping to keep their feet: the legs go, the body keeps its facing.
        _ => (at, base.1.filter(|_| !base.2), b.swing.is_some() && b.state == State::Up),
    }
}

/// What being knocked about does to a face.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Jolt {
    /// Fighting for balance or going over, by how much.
    Reeling(f32),
    /// On the ground.
    Down,
    /// Steady again, and looking at whoever did it; whether they went over.
    Glaring(bool),
}

/// Everyone the bot has off their errand, and what their face makes of it.
pub fn jolts(feed: &Feed) -> Vec<(usize, Jolt)> {
    let Ok(store) = feed.tumbles.lock() else { return Vec::new() };
    store
        .bodies
        .iter()
        .filter_map(|(who, b)| {
            let jolt = match b.state {
                State::Up if b.turned > 0. => Jolt::Glaring(b.falls > 0),
                State::Up => Jolt::Reeling((b.tilt().1 / 0.35).min(1.)),
                State::Falling { .. } => Jolt::Reeling(1.),
                State::Down { .. } => Jolt::Down,
                State::Rising { .. } => Jolt::Glaring(true),
                State::Back => return None,
            };
            Some((*who, jolt))
        })
        .collect()
}

/// How the figure is thrown about its feet.
pub fn shown(feed: &Feed, who: usize) -> Option<Shown> {
    let store = feed.tumbles.lock().ok()?;
    let b = store.bodies.get(&who)?;
    let (dir, angle) = b.tilt();
    let dir3 = Vec3::new(dir.x, 0., dir.y);
    let axis = Vec3::Y.cross(dir3).normalize_or(Vec3::X);
    let lean = Quat::from_axis_angle(axis, angle);
    // On the ground the figure is drawn from its jointed body (`fallen`);
    // this only leans someone still on their feet.
    let shift = Vec3::Y * (THICK * angle.sin());
    let flail = match b.state {
        State::Up => (angle / 0.35).min(1.),
        _ => 0.,
    };
    Some(Shown {
        lean,
        shift,
        face: b.from.filter(|_| b.state == State::Up && b.turned > 0.).map(|p| (p, smooth(b.turned))),
        flail,
    })
}

/// How an arm is thrown while someone fights for balance or lies fallen.
/// Negative raises it ahead, as for every other arm in the game.
pub fn arm(feed: &Feed, who: usize, side: f32, now: f32) -> Option<f32> {
    if !busy(feed, who) {
        return None;
    }
    let s = shown(feed, who)?;
    if s.flail < 0.02 {
        return None;
    }
    let b = body(feed, who)?;
    // Arms go up and out against the lean, wheeling.
    (b.state == State::Up).then(|| -s.flail * (1.25 + 0.5 * (now * 14. + side * 1.9).sin()))
}

mod contact;

/// One frame for everyone who has been pushed.
pub fn step(feed: &Feed, dt: f32) {
    let Ok((mut bodies, walls)) = feed.tumbles.lock().map(|mut s| {
        let walls = (!s.bodies.is_empty()).then(|| walls(feed, &mut s));
        (std::mem::take(&mut s.bodies), walls)
    }) else {
        return;
    };
    let Some(walls) = walls else { return };
    let dt = dt.min(0.1);
    let n = (dt * 240.).ceil().max(1.) as usize;
    let h = dt / n as f32;
    contact::advance(feed, &walls, &mut bodies, n, h);
    // On their feet and steady: a look at what did it, then back to the day.
    bodies.retain(|&who, b| {
        let base = crate::base_pose(feed, who);
        let gap = base.0.xz() - b.feet;
        if gap.length() > FAR {
            return false;
        }
        match b.state {
            State::Up if b.calm > STEADY + if b.from.is_some() { GLARE } else { 0.15 } => {
                if gap.length() < 0.12 && b.errand.is_none() {
                    return false;
                }
                b.calm = 0.;
                b.state = State::Back;
                true
            }
            State::Back if b.errand.is_some() => {
                // What they dropped comes first: over to it, and down for it.
                let (spot, bent) = b.errand.unwrap();
                let to = spot - b.feet;
                if bent == 0. && to.length() > REACH {
                    b.way = to.normalize();
                    b.feet += b.way * (AFTER * dt).min(to.length() - REACH * 0.8);
                    b.com = b.feet;
                    let stand = Vec3::new(b.feet.x, b.y, b.feet.y);
                    b.y = crate::roadbed::stand(feed, crate::ground_walker(feed, stand)).y;
                } else {
                    // Nobody bends for a thing behind them: they come round
                    // to it first, as long as that takes (and no longer
                    // than a couple of seconds, if nothing is drawing them).
                    b.way = to.normalize_or(b.way);
                    let facing = Vec2::new(b.yaw.sin(), b.yaw.cos());
                    if bent > 0. || facing.dot(b.way) > 0.85 || b.calm > 2. {
                        b.errand = (bent + dt < STOOP).then_some((spot, bent + dt));
                    } else {
                        b.calm += dt;
                    }
                }
                true
            }
            State::Back => {
                let pace = if gap.length() > 6. { HURRY } else { STROLL };
                let walk = pace * dt;
                if gap.length() <= walk {
                    return false;
                }
                b.way = gap.normalize();
                b.feet += b.way * walk;
                b.com = b.feet;
                true
            }
            _ => true,
        }
    });
    if let Ok(mut store) = feed.tumbles.lock() {
        // Anything pushed while this ran is kept.
        for (who, b) in store.bodies.drain() {
            bodies.insert(who, b);
        }
        store.bodies = bodies;
    }
}

/// A rehearsed moment: bodies move on by this much though the island is
/// held.
pub(crate) fn advance(feed: &Feed, dt: f32) {
    step(feed, dt);
    fallen::step(feed, dt);
    crate::dropped::step(feed, dt);
}

/// Someone out on their feet where a body could run into them.
pub fn meetable(feed: &Feed, who: usize) -> bool {
    let person = &feed.data.people[who];
    let pose = &feed.view.poses[who];
    person.is_active()
        && person.machine.is_none()
        && person.born_at.is_none()
        && pose.voyage.is_none()
        && pose.act != sim_core::Act::Sleep
        && !crate::freight::riding(feed, who)
        && !crate::services::riding(feed, who)
}

/// A rehearsed moment has come: everyone holds as they are for the shot.
static HELD: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub(crate) fn hold() {
    HELD.store(true, std::sync::atomic::Ordering::Relaxed);
}

pub(crate) fn held() -> bool {
    HELD.load(std::sync::atomic::Ordering::Relaxed)
}

pub fn run(feed: Res<Feed>, time: Res<Time<Real>>) {
    // Time let run fast or stopped: nobody is left lying in the road.
    if feed.view.speed == u32::MAX || held() {
        // Paused: everyone holds where they are, mid-fall included.
        return;
    }
    if feed.view.speed > 20 {
        return clear(&feed);
    }
    step(&feed, time.delta_secs());
    fallen::step(&feed, time.delta_secs());
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(b: &mut Body, seconds: f32) {
        for _ in 0..(seconds * 240.) as usize {
            b.advance(1. / 240., &|_| true);
        }
    }

    #[test]
    fn a_nudge_sways_a_bump_steps_and_a_hit_floors() {
        // A touch the ankles can hold: no step, and back over the feet.
        let mut b = Body::new(Build::adult(), Vec3::ZERO);
        b.shove(Vec2::X * 0.25, None);
        let mut furthest = 0_f32;
        for _ in 0..720 {
            b.advance(1. / 240., &|_| true);
            furthest = furthest.max(b.tilt().1);
        }
        assert_eq!((b.steps, b.falls), (0, 0));
        assert!((0.02..0.12).contains(&furthest), "{furthest}");
        assert!(b.tilt().1 < 0.01 && b.calm > STEADY, "{b:?}");

        // A bump: one step the way they were pushed, and steady again.
        let mut b = Body::new(Build::adult(), Vec3::ZERO);
        b.shove(Vec2::X * 1., None);
        run(&mut b, 4.);
        assert_eq!((b.steps, b.falls), (1, 0), "{b:?}");
        assert!((0.25..0.8).contains(&b.feet.x) && b.feet.y.abs() < 1e-3, "{:?}", b.feet);
        assert!(b.tilt().1 < 0.01 && b.calm > STEADY);

        // Harder: more than one scrambling step, still up.
        let mut b = Body::new(Build::adult(), Vec3::ZERO);
        b.shove(Vec2::new(0., -1.7), None);
        run(&mut b, 5.);
        assert!(b.steps >= 2 && b.falls == 0, "{b:?}");
        assert!(b.feet.y < -0.9);

        // Too hard to step after: over, down, and up again where they fell.
        let mut b = Body::new(Build::adult(), Vec3::ZERO);
        assert!(!b.would_fall(Vec2::X * 1.7) && b.would_fall(Vec2::X * 3.));
        b.shove(Vec2::X * 3., None);
        run(&mut b, 1.5);
        assert!(matches!(b.state, State::Down { .. }), "{b:?}");
        assert!((b.tilt().1 - FRAC_PI_2).abs() < 1e-3);
        run(&mut b, 8.);
        assert_eq!((b.state, b.falls), (State::Up, 1));
        assert!(b.tilt().1 < 0.01);
    }

    #[test]
    fn the_old_and_the_small_go_over_sooner() {
        let floors = |build: Build| {
            (1..60).map(|i| i as f32 * 0.1).find(|&v| Body::new(build, Vec3::ZERO).would_fall(Vec2::X * v)).unwrap()
        };
        let (adult, old) = (floors(Build::aged(30)), floors(Build::aged(80)));
        assert!((1.8..3.).contains(&adult), "{adult}");
        assert!(old < adult - 0.2, "{old} {adult}");
        // The same blow moves a child faster.
        assert!(Build::aged(6).mass < 40.);
    }

    #[test]
    fn a_wall_holds_someone_pushed_into_it() {
        let mut b = Body::new(Build::adult(), Vec3::ZERO);
        b.shove(Vec2::X * 3., None);
        for _ in 0..(3. * 240.) as usize {
            b.advance(1. / 240., &|p| p.x < 0.35);
        }
        assert!(b.com.x <= 0.35 && b.feet.x <= 0.35, "{b:?}");
        assert_eq!(b.falls, 0, "braced, not thrown through it");
    }

    #[test]
    fn a_chosen_step_lands_where_it_was_meant() {
        let mut b = Body::new(Build::adult(), Vec3::ZERO);
        b.step_aside(Vec2::new(0., 0.6));
        run(&mut b, 3.);
        assert_eq!(b.falls, 0);
        assert!((0.35..0.9).contains(&b.feet.y), "{:?}", b.feet);
        assert!(b.from.is_none());
    }
}
