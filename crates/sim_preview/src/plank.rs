//! A long board carried between two, and everybody it has to get past.
//!
//! A hand that is lent is a stack of crates to shift (`haul`) or a basket
//! of blankets to fold (`fold`). Where the floor allows it, it is this
//! instead: a stack of three-metre boards on a pair of trestles, wanted
//! on another pair that stands the other way round. A board is: take an
//! end each, lift, walk it down the floor, turn it a quarter round about
//! its own middle, set it down across the way it lay, straighten up, walk
//! back.
//!
//! The turn is the trouble. Each end of the board goes through a metre
//! and a half of room that is really there, and so is whoever is standing
//! in it. Someone who can see an end coming steps out of its way. Someone
//! with their back to it takes it at whatever speed it was going, as any
//! other knock (`tumble`): a sway, a step, now and then the floor. The
//! board stops where it is; the carrier whose end it was puts a paw up,
//! the other puts one to their brow, and then they get on.
//!
//! And the two do not always agree which way round it goes. Each swings
//! their own end the same way, which turns nothing: the board walks
//! sideways between them. They look at one another, both change their
//! minds at once, and it walks back the other way. Then one points.
//!
//! The pair, the floor they use and how far along they are follow from
//! who is helping whom and since when, as in `haul`. Nothing is stored in
//! the island; who was caught by an end is whoever was really stood there.
use crate::bridge::*;
use crate::haul::{mix, ss};
use crate::labour::{self, Acted};
use bevy::prelude::*;
use sim_core::Act;
use std::collections::HashMap;
use std::sync::Mutex;

/// Boards in the stack.
pub const BOARDS: usize = 4;
/// A board: its length, its width and how thick it is.
const LONG: f32 = 3.0;
const WIDE: f32 = 0.23;
const THICK: f32 = 0.055;
const HALF: f32 = LONG / 2.;
/// How far from the middle each carrier has hold of it.
const HOLD: f32 = HALF - 0.34;
/// How far to the side of the board a carrier walks.
const BESIDE: f32 = 0.4;
/// The trestles a stack lies on: how high, how far along the boards from
/// the middle each stands, and how long its beam is.
const TRESTLE: f32 = 0.5;
const APART: f32 = 0.95;
const BEAM: f32 = 0.62;
/// Seconds the two stand and talk before anyone bends to anything (as
/// `haul`).
const TALK: f32 = 11.;
const GRIP: f32 = 1.2;
const LIFT: f32 = 0.9;
const TURN: f32 = 3.6;
const SET: f32 = 1.3;
const REST: f32 = 1.7;
/// Turning it opposite ways: the shuffle one way, the look, the shuffle
/// the other way, the second look, and bringing it back to the middle.
const MUDDLE: f32 = 6.2;
const WRONG: f32 = 1.0;
const LOOK: f32 = 2.2;
const WRONG_AGAIN: f32 = 3.8;
const LOOK_AGAIN: f32 = 4.9;
/// How far the board walks sideways when both swing their end one way.
const ASTRAY: f32 = 0.42;
/// Seconds everything stops for after an end has caught somebody.
const OOPS: f64 = 3.2;
/// Metres a second under the board, and walking back for the next.
const LOADED: f32 = 0.7;
const UNLOADED: f32 = 1.15;
/// Real seconds one island minute lasts while stories play.
const SECONDS_A_MINUTE: f64 = 6.;

fn left(v: Vec3) -> Vec3 {
    Vec3::new(-v.z, 0., v.x)
}

/// One pair's job: who, where the stack lies and the way it is carried.
#[derive(Clone, Copy, Debug)]
pub struct Plan {
    pub a: usize,
    pub b: usize,
    pub start: u64,
    /// The middle of the stack as it lies to begin with.
    origin: Vec3,
    along: Vec3,
    /// How far a board is carried before it is turned.
    reach: f32,
    /// Which way the leading end swings in the turn: +1 is `left(along)`.
    swing: f32,
    /// Seconds to walk over to the stack.
    gather: f32,
    /// Seconds since the offer was taken, less any spent stopped.
    pub clock: f32,
    outdoor: bool,
    /// Whoever an end has just caught, whose end it was, and seconds since.
    pub oops: Option<(usize, usize, f32)>,
}

#[derive(Clone, Copy)]
struct Lane {
    origin: Vec3,
    along: Vec3,
    reach: f32,
    swing: f32,
    gather: f32,
    /// What `tempo::seconds` read when the offer was taken, moved on by
    /// every stop since.
    began: f64,
    /// (when, who was caught, whose end).
    stopped: Option<(f64, usize, usize)>,
}

static LANES: Mutex<Option<HashMap<(usize, usize, u64), Option<Lane>>>> = Mutex::new(None);
static HELD: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(u32::MAX);

/// Hold every job at this many seconds in, for a still; past a thousand,
/// counted from the first time the two turn it opposite ways.
#[allow(dead_code)]
pub(crate) fn hold(seconds: f32) {
    HELD.store(seconds.to_bits(), std::sync::atomic::Ordering::Relaxed);
}

/// Where the floor has room for it: a strip to lie the stack in and carry
/// a board down, and a round of clear floor at the far end to turn it in.
fn lay(feed: &Feed, a: usize, b: usize) -> Option<Lane> {
    let (d, poses) = (&feed.data, &feed.view.poses);
    let room = poses[a].room;
    let r = &d.rooms[room];
    let start = poses[a].start;
    // Nobody stacks timber in an open boat, and not every lent hand is
    // timber.
    if r.key.starts_with("sea-") || mix(a, b, start ^ 0x51ab) % 5 == 0 {
        return None;
    }
    let spot = |k: usize| {
        poses[k]
            .spot
            .filter(|_| poses[k].room == room)
            .map_or_else(|| crate::scene::world(d.anchor(room)), |(_, at)| at)
    };
    let (pa, pb) = (spot(a), spot(b));
    let from = pa.lerp(pb, 0.5);
    let floor = crate::screening::clear_floor(d, room);
    let yard = (r.key == sim_core::HALL_YARD).then(|| (crate::scene::facing(d, room).inverse(), crate::scene::center(r)));
    let open = r.outdoor || r.building == "outside";
    // An Icon is not asked to move, and nobody lays a stack on the feet
    // of someone who is stood there.
    let others: Vec<(Vec3, bool)> = (0..poses.len())
        .filter(|&k| k != a && k != b && poses[k].room == room && poses[k].act != Act::Travel)
        .map(|k| (spot(k), d.people[k].machine.is_some()))
        .collect();
    let clear = |at: Vec3| {
        floor(at)
            && others.iter().all(|(o, machine)| !machine || o.distance_squared(at) > 3.4 * 3.4)
            && yard.is_none_or(|(turn, middle)| {
                let local = turn * (at - middle);
                !crate::hall_yard::blocked(f64::from(local.x), f64::from(local.z))
                    && local.x.abs() < r.width as f32 / 2. - 0.6
                    && local.z.abs() < r.depth as f32 / 2. - 0.6
            })
    };
    let free = |at: Vec3| others.iter().all(|(o, _)| o.distance_squared(at) > 0.6 * 0.6);
    let fits = |origin: Vec3, along: Vec3, reach: f32, swing: f32| {
        let across = left(along);
        let far = origin + along * reach;
        if !clear(origin) || !clear(far) {
            return false;
        }
        // The stack and the way down the floor, with a carrier beside it.
        let steps = ((reach + LONG + 0.6) / 0.4).ceil() as usize;
        let lane = (0..=steps).all(|s| {
            let on = origin + along * (s as f32 * 0.4 - HALF - 0.3);
            [0., swing * 0.4, swing * 0.72, -swing * 0.3].iter().all(|&c| clear(on + across * c))
        });
        // All the way round the middle of the turn, out past the ends.
        let round = || {
            [0.6_f32, 1.2, HALF + 0.38].iter().all(|&out| {
                (0..12).all(|k| {
                    let angle = k as f32 * std::f32::consts::TAU / 12.;
                    clear(far + (along * angle.cos() + across * angle.sin()) * out)
                })
            })
        };
        let stacks = || {
            (-3..=3).all(|k| {
                let off = k as f32 * (HALF / 3.);
                free(origin + along * off) && free(far + across * off)
            })
        };
        lane && round() && stacks()
    };
    let turn = (mix(a, b, start) % 16) as f32;
    let first = if mix(a, b, start ^ 7) % 2 == 0 { 1. } else { -1. };
    let mut offsets: Vec<Vec3> = if open {
        vec![Vec3::ZERO]
    } else {
        (-5..=5).flat_map(|x| (-5..=5).map(move |z| Vec3::new(x as f32, 0., z as f32))).collect()
    };
    offsets.sort_by(|p, q| p.length_squared().total_cmp(&q.length_squared()));
    for off in offsets {
        let origin = from + off;
        if !clear(origin) {
            continue;
        }
        for k in 0..16 {
            let angle = (turn + k as f32) * std::f32::consts::FRAC_PI_8;
            let along = Vec3::new(angle.cos(), 0., angle.sin());
            for reach in [3.0_f32, 2.5] {
                for swing in [first, -first] {
                    if fits(origin, along, reach, swing) {
                        let mut lane = Lane { origin, along, reach, swing, gather: 0., began: 0., stopped: None };
                        let plan = lane.plan(a, b, start, 0., false);
                        let (lead, rear) = plan.posts(plan.origin, plan.along);
                        let (to_a, to_b) = if plan.lead() == a { (lead, rear) } else { (rear, lead) };
                        let walk = pa.xz().distance(to_a.xz()).max(pb.xz().distance(to_b.xz()));
                        lane.gather = (walk / UNLOADED).clamp(2.6, 7.);
                        return Some(lane);
                    }
                }
            }
        }
    }
    None
}

impl Lane {
    fn plan(&self, a: usize, b: usize, start: u64, clock: f32, outdoor: bool) -> Plan {
        Plan {
            a,
            b,
            start,
            origin: self.origin,
            along: self.along,
            reach: self.reach,
            swing: self.swing,
            gather: self.gather,
            clock,
            outdoor,
            oops: None,
        }
    }
}

/// The job this resident is half of, if their help has become a stack of
/// boards. `haul` and `fold` ask here first.
pub fn plan(feed: &Feed, i: usize) -> Option<Plan> {
    let j = crate::haul::partner(feed, i)?;
    let (a, b) = (i.min(j), i.max(j));
    let start = feed.view.poses[a].start;
    let now = crate::tempo::seconds();
    if now == 0. {
        return None;
    }
    let mut lanes = LANES.lock().ok()?;
    let lanes = lanes.get_or_insert_with(HashMap::new);
    if lanes.len() > 512 {
        lanes.clear();
    }
    let lane = lanes
        .entry((a, b, start))
        .or_insert_with(|| {
            let mut lane = lay(feed, a, b)?;
            let elapsed = (feed.view.visual_time() - start as f64).max(0.) * SECONDS_A_MINUTE;
            let said = crate::panel::live_words(&feed.view, a).map_or(0, |(event, ..)| event.said.len());
            let talk = if said == 0 { 6. } else { said as f64 * crate::panel::LINE_SECONDS + 0.8 };
            lane.began = now - elapsed + talk - f64::from(TALK);
            Some(lane)
        })
        .as_mut()?;
    // Once the stop is over, the job is that much later than it was.
    if let Some((at, ..)) = lane.stopped
        && now >= at + OOPS
    {
        lane.began += OOPS;
        lane.stopped = None;
    }
    let r = &feed.data.rooms[feed.view.poses[a].room];
    let reading = lane.stopped.map_or(now, |(at, ..)| at);
    let mut plan = lane.plan(a, b, start, (reading - lane.began).max(0.) as f32, r.outdoor || r.building == "outside");
    plan.oops = lane.stopped.map(|(at, caught, by)| (caught, by, (now - at) as f32));
    let held = f32::from_bits(HELD.load(std::sync::atomic::Ordering::Relaxed));
    if !held.is_nan() {
        plan.clock = if held >= 1000. { plan.first_slip().unwrap_or(0.) + held - 1000. } else { held };
        plan.oops = None;
    }
    Some(plan)
}

/// The camera has just cut to this pair to hear what they say, which takes
/// `talk` seconds: the job begins when the words end (as `haul::open`).
pub(crate) fn open(feed: &Feed, i: usize, talk: f64) {
    let Some(plan) = plan(feed, i) else { return };
    if let Ok(mut lanes) = LANES.lock()
        && let Some(Some(lane)) = lanes.as_mut().and_then(|l| l.get_mut(&(plan.a, plan.b, plan.start)))
    {
        lane.began = crate::tempo::seconds() + talk - f64::from(TALK);
        lane.stopped = None;
    }
}

/// An end of this pair's board has just caught somebody.
fn stop(plan: &Plan, caught: usize, by: usize) {
    if let Ok(mut lanes) = LANES.lock()
        && let Some(Some(lane)) = lanes.as_mut().and_then(|l| l.get_mut(&(plan.a, plan.b, plan.start)))
        && lane.stopped.is_none()
    {
        lane.stopped = Some((crate::tempo::seconds(), caught, by));
    }
}

/// Where a job has got to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Stage {
    /// Still talking it over; nothing is staged yet.
    Talk,
    /// Walking over to the stack.
    Gather(f32),
    Grip(usize, f32),
    Lift(usize, f32),
    /// Under the board, this far down the floor.
    Carry(usize, f32),
    /// Turning it opposite ways: seconds since.
    Muddle(usize, f32),
    Turn(usize, f32),
    Set(usize, f32),
    Rest(usize, f32),
    /// Walking back for the next one.
    Back(usize, f32),
    /// The stack is turned; seconds since.
    Done(f32),
}

impl Plan {
    fn across(&self) -> Vec3 {
        left(self.along)
    }

    /// Who has the leading end.
    pub fn lead(&self) -> usize {
        if mix(self.a, self.b, self.start ^ 0x1ead) % 2 == 0 { self.a } else { self.b }
    }

    pub fn rear(&self) -> usize {
        if self.lead() == self.a { self.b } else { self.a }
    }

    /// Which side of the board the carriers walk: +1 is `left` of the way
    /// it points. The inside of the turn, so the leading end is drawn
    /// round and the other pushed after it, and both finish on the near
    /// side of the turned stack.
    fn hand(&self) -> f32 {
        self.swing
    }

    /// Whether the two turn this board opposite ways: one of the first two
    /// for certain, and now and then another.
    fn muddles(&self, k: usize) -> bool {
        let sure = (mix(self.a, self.b, self.start) % 2) as usize;
        k == sure || (k > sure && mix(self.a, self.b, self.start ^ (k as u64 + 91)) % 5 == 0)
    }

    /// The middle of the turn, and of the stack when it is done.
    fn far(&self) -> Vec3 {
        self.origin + self.along * self.reach
    }

    /// The way a board points once it is turned.
    fn turned(&self) -> Vec3 {
        self.across() * self.swing
    }

    /// How high the middle of the `n`th board from the floor lies.
    fn layer(n: usize) -> f32 {
        TRESTLE + THICK * (n as f32 + 0.5)
    }

    fn carry_time(&self) -> f32 {
        self.reach / LOADED
    }

    /// The way back for the next board: the leading carrier has a clear
    /// line; the rear one goes through the gap between the two stacks
    /// first and then down the side of the one still to shift.
    fn way_back(&self, leading: bool) -> [Vec3; 3] {
        let (lead, rear) = self.posts(self.far(), self.turned());
        let (lead_to, rear_to) = self.posts(self.origin, self.along);
        if leading {
            return [lead, lead.lerp(lead_to, 0.5), lead_to];
        }
        // Cross the line of the stack halfway along the gap.
        let from = (rear - self.origin).dot(self.along);
        let gap = (HALF + self.reach) / 2.;
        let crossed = HOLD / (HOLD + BESIDE);
        let on = from + (gap - from) / crossed;
        [rear, self.origin + self.along * on + self.across() * (self.hand() * BESIDE), rear_to]
    }

    fn back_time(&self) -> f32 {
        let long = |leading: bool| {
            let [a, b, c] = self.way_back(leading);
            a.distance(b) + b.distance(c)
        };
        (long(true).max(long(false)) / UNLOADED).max(1.6)
    }

    /// Where a carrier is this far through the walk back, and the way
    /// they are going.
    fn back(&self, leading: bool, f: f32) -> (Vec3, Vec3) {
        let [a, b, c] = self.way_back(leading);
        let (first, second) = (a.distance(b), b.distance(c));
        let gone = f.clamp(0., 1.) * (first + second);
        if gone < first {
            (a.lerp(b, gone / first.max(1e-3)), (b - a).normalize_or(-self.along))
        } else {
            (b.lerp(c, (gone - first) / second.max(1e-3)), (c - b).normalize_or(-self.along))
        }
    }

    pub fn stage(&self) -> Stage {
        let mut t = self.clock - TALK;
        if t < 0. {
            return Stage::Talk;
        }
        if t < self.gather {
            return Stage::Gather(t / self.gather);
        }
        t -= self.gather;
        let (carry, back) = (self.carry_time(), self.back_time());
        for k in 0..BOARDS {
            if t < GRIP {
                return Stage::Grip(k, t / GRIP);
            }
            t -= GRIP;
            if t < LIFT {
                return Stage::Lift(k, t / LIFT);
            }
            t -= LIFT;
            if t < carry {
                return Stage::Carry(k, t / carry);
            }
            t -= carry;
            if self.muddles(k) {
                if t < MUDDLE {
                    return Stage::Muddle(k, t);
                }
                t -= MUDDLE;
            }
            if t < TURN {
                return Stage::Turn(k, t / TURN);
            }
            t -= TURN;
            if t < SET {
                return Stage::Set(k, t / SET);
            }
            t -= SET;
            if t < REST {
                return Stage::Rest(k, t / REST);
            }
            t -= REST;
            if k + 1 < BOARDS {
                if t < back {
                    return Stage::Back(k, t / back);
                }
                t -= back;
            }
        }
        Stage::Done(t)
    }

    /// Seconds into the job at which the two first turn it opposite ways.
    pub fn first_slip(&self) -> Option<f32> {
        (0..4000).map(|s| s as f32 * 0.1).find(|&t| matches!(Plan { clock: t, ..*self }.stage(), Stage::Muddle(..)))
    }

    /// Whether there is still something to carry.
    pub fn unfinished(&self) -> bool {
        !matches!(self.stage(), Stage::Done(_))
    }

    /// Where to look to see all of it: between the two stacks, nearer
    /// the turn.
    pub fn middle(&self) -> Vec3 {
        self.origin + self.along * (self.reach * 0.72)
    }

    /// The way the boards travel, and how much floor the job takes up.
    pub fn lane(&self) -> (Vec3, f32) {
        (self.along, self.reach + LONG)
    }

    /// How far sideways a board has walked this long into a muddle, toward
    /// the side the leading end swings to.
    fn astray(t: f32) -> f32 {
        ASTRAY
            * (ss(0., WRONG, t) - 2. * ss(LOOK, WRONG_AGAIN, t) + ss(LOOK_AGAIN, MUDDLE - 0.3, t))
    }

    /// The board in the pair's hands: its middle on the floor plan and the
    /// way it points, from the rear carrier to the leading one.
    pub fn board(&self, stage: Stage) -> Option<(Vec3, Vec3)> {
        Some(match stage {
            Stage::Grip(..) | Stage::Lift(..) => (self.origin, self.along),
            Stage::Carry(_, f) => (self.origin + self.along * (self.reach * f), self.along),
            Stage::Muddle(_, t) => (self.far() + self.turned() * Self::astray(t), self.along),
            Stage::Turn(_, f) => {
                let angle = ss(0., 1., f) * std::f32::consts::FRAC_PI_2;
                (self.far(), self.along * angle.cos() + self.turned() * angle.sin())
            }
            Stage::Set(..) => (self.far(), self.turned()),
            _ => return None,
        })
    }

    /// Where the two stand to hold a board lying at `middle` and pointing
    /// `way`: the leading carrier, then the rear one.
    fn posts(&self, middle: Vec3, way: Vec3) -> (Vec3, Vec3) {
        let beside = left(way) * (self.hand() * BESIDE);
        let flat = Vec3::new(middle.x, self.origin.y, middle.z);
        (flat + way * HOLD + beside, flat - way * HOLD + beside)
    }

    /// Where on the floor this carrier is, the way they face and whether
    /// they are walking.
    fn stand(&self, own: Vec3, i: usize, stage: Stage) -> Option<(Vec3, Vec3, bool)> {
        let leading = i == self.lead();
        let pick = |(lead, rear): (Vec3, Vec3)| if leading { lead } else { rear };
        let source = pick(self.posts(self.origin, self.along));
        let stacked = pick(self.posts(self.far(), self.turned()));
        // Across the board at the other one, once it is down.
        let inward = if leading { -self.turned() } else { self.turned() };
        Some(match stage {
            Stage::Talk => return None,
            Stage::Gather(f) => {
                let at = own.lerp(source, ss(0., 1., f));
                let toward = (source - own).with_y(0.).try_normalize().unwrap_or(self.along);
                if f > 0.92 { (at, self.along, false) } else { (at, toward, true) }
            }
            Stage::Grip(..) | Stage::Lift(..) => (source, self.along, false),
            Stage::Carry(..) => {
                let (middle, way) = self.board(stage)?;
                (pick(self.posts(middle, way)), way, true)
            }
            Stage::Muddle(_, t) => {
                let (middle, way) = self.board(stage)?;
                let still = (WRONG..LOOK).contains(&t) || (WRONG_AGAIN..LOOK_AGAIN).contains(&t) || t > MUDDLE - 0.3;
                // In the looks they turn a little toward one another.
                let look = ss(WRONG, WRONG + 0.4, t) * (1. - ss(LOOK - 0.3, LOOK, t))
                    + ss(WRONG_AGAIN, WRONG_AGAIN + 0.4, t) * (1. - ss(LOOK_AGAIN - 0.3, LOOK_AGAIN, t));
                // The one in front looks back over the board, the one
                // behind a little out from behind it.
                let over = -left(way) * self.hand();
                let round = if leading { 1.15 } else { 0.3 } * look.min(1.);
                let facing = (way * round.cos() + over * round.sin()).normalize_or(way);
                (pick(self.posts(middle, way)), facing, !still)
            }
            Stage::Turn(_, f) => {
                let (middle, way) = self.board(stage)?;
                // Each leans the way their own end is going.
                let going = left(way) * self.swing * if leading { 1. } else { -1. };
                let lean = (std::f32::consts::PI * f).sin() * 0.55;
                (pick(self.posts(middle, way)), (way + going * lean).normalize_or(way), f > 0.04 && f < 0.96)
            }
            Stage::Set(..) => (stacked, self.turned(), false),
            Stage::Rest(_, f) => {
                let facing = self.turned().lerp(inward, ss(0.1, 0.5, f)).normalize_or(inward);
                (stacked, facing, false)
            }
            Stage::Back(_, f) => {
                let (at, going) = self.back(leading, f);
                if f > 0.94 { (at, self.along, false) } else { (at, going, true) }
            }
            Stage::Done(_) => (stacked, inward, false),
        })
    }
}

/// Where a carrier stands, the heading in the kernel's convention and
/// whether they are walking (`activity::station`).
pub fn stand(feed: &Feed, i: usize) -> Option<(Vec3, f64, bool)> {
    let plan = plan(feed, i)?;
    let poses = &feed.view.poses;
    let own = poses[i].spot.filter(|_| poses[i].room == poses[plan.a].room).map_or(plan.origin, |s| s.1);
    let (mut at, toward, moving) = plan.stand(own, i, plan.stage())?;
    if plan.outdoor {
        at = crate::ground_walker(feed, at);
    }
    Some((at, f64::from(toward.z.atan2(toward.x)), moving && plan.oops.is_none()))
}

/// What the pair is doing, in a line for under the picture.
pub fn caption(feed: &Feed, i: usize) -> Option<String> {
    let plan = plan(feed, i)?;
    let first = |who: usize| feed.data.people[who].name.split_whitespace().next().unwrap_or("").to_owned();
    let (a, b) = (first(plan.a), first(plan.b));
    if let Some((caught, by, _)) = plan.oops {
        return Some(if crate::tumble::floored(feed, caught) {
            format!("{}'s end of the board put {} on the floor.", first(by), first(caught))
        } else {
            format!("{}'s end of the board caught {}.", first(by), first(caught))
        });
    }
    Some(match plan.stage() {
        Stage::Talk => return None,
        Stage::Gather(_) => format!("{a} and {b} go to the boards."),
        Stage::Muddle(_, t) if t < LOOK => format!("{a} and {b} turn it opposite ways."),
        Stage::Muddle(_, t) if t < LOOK_AGAIN => "Both of them change their minds.".to_owned(),
        Stage::Muddle(..) => format!("{} points. {} follows.", first(plan.lead()), first(plan.rear())),
        Stage::Rest(k, _) | Stage::Back(k, _) => {
            format!("{} turned, {} to go.", count(k + 1), count(BOARDS - k - 1).to_lowercase())
        }
        Stage::Done(_) => format!("{a} and {b} have the boards stacked."),
        _ => format!("{a} and {b} carry the boards round between them."),
    })
}

fn count(n: usize) -> &'static str {
    ["None", "One", "Two", "Three", "Four"].get(n).copied().unwrap_or("Some")
}

/// The hand the board hangs from, down at the carrier's side, and the
/// other held out for balance. Places as `labour` has them: arm lengths
/// from between the shoulders, x to the right hand. Written for a carrier
/// with the board at their right.
const HANG: Vec3 = Vec3::new(0.72, -0.86, 0.08);
const BALANCE: Vec3 = Vec3::new(-0.8, -0.82, 0.08);
const LOOSE: Vec3 = Vec3::new(-0.4, -0.92, 0.04);
/// A free paw turned out and up: which way, then?
const ASKING: Vec3 = Vec3::new(-0.78, -0.42, 0.36);
/// Pointing the way round.
const POINTING: Vec3 = Vec3::new(-0.62, -0.02, 0.62);
/// A paw up beside the head: sorry.
const SORRY: Vec3 = Vec3::new(-0.42, 0.22, 0.3);
/// A paw to the brow.
const BROW: Vec3 = Vec3::new(-0.1, 0.3, 0.2);
const SHOULDERS: f32 = 2.39;
const ARM_METRES: f32 = 0.52;

/// A board lying at `height`, as a place for the hand that takes it.
fn low(height: f32) -> Vec3 {
    let drop = (height / ARM_METRES - SHOULDERS).clamp(-2.25, -0.9);
    Vec3::new(0.72, drop, 0.16)
}

fn bend(drop: f32) -> f32 {
    ((-drop - 0.9) * 0.62).clamp(0., 1.15)
}

/// What a carrier's back and arms are doing this frame (`labour`).
pub fn body(feed: &Feed, i: usize) -> Option<Acted> {
    if crate::tumble::busy(feed, i) {
        return None;
    }
    let plan = plan(feed, i)?;
    let (stoop, twist, holding, free) = plan.hands(i)?;
    // Whichever side of the board they walk, the board is at the hand on
    // that side.
    let flip = |p: Vec3| Vec3::new(-p.x, p.y, p.z);
    let (l, r) = if plan.hand() * HANDED > 0. { (free, holding) } else { (flip(holding), flip(free)) };
    Some(labour::posed(stoop, twist, l, r))
}

/// Which hand a carrier walking on `left` of the board holds it with: +1
/// the right.
const HANDED: f32 = 1.;

impl Plan {
    /// (stoop, twist, the hand on the board, the free one), written for a
    /// carrier with the board at their right.
    fn hands(&self, i: usize) -> Option<(f32, f32, Vec3, Vec3)> {
        let now = self.clock;
        let leading = i == self.lead();
        let down = |height: f32, f: f32| {
            let to = low(height);
            (bend(to.y) * f, HANG.lerp(to, f), LOOSE.lerp(Vec3::new(-0.34, (to.y + 0.5).max(-1.5), 0.22), f))
        };
        let step = (now * 5.2 + i as f32).sin();
        let swaying = HANG + Vec3::new(0.02 * step, 0.015 * step.abs(), 0.05 * step);
        let (stoop, mut twist, holding, mut free) = match self.stage() {
            Stage::Talk | Stage::Gather(_) | Stage::Back(..) | Stage::Done(_) => return None,
            Stage::Grip(k, f) => {
                let (stoop, hand, free) = down(Self::layer(BOARDS - 1 - k), ss(0., 0.75, f));
                (stoop, 0., hand, free)
            }
            Stage::Lift(k, f) => {
                let (stoop, hand, _) = down(Self::layer(BOARDS - 1 - k), 1. - ss(0., 1., f));
                (stoop, 0., hand, LOOSE.lerp(BALANCE, ss(0.3, 1., f)))
            }
            Stage::Carry(_, f) => (0., 0., swaying, BALANCE + Vec3::new(-0.05 * step, 0.06 * step, 0.) * ss(0., 0.1, f)),
            Stage::Muddle(_, t) => {
                let asking = ss(WRONG, WRONG + 0.35, t) * (1. - ss(LOOK - 0.35, LOOK, t));
                let again = ss(WRONG_AGAIN, WRONG_AGAIN + 0.3, t) * (1. - ss(LOOK_AGAIN - 0.3, LOOK_AGAIN, t));
                let pointing = ss(LOOK_AGAIN - 0.2, LOOK_AGAIN + 0.3, t);
                // The first look is a question from both; at the second
                // the one in front points and the other lets the paw drop.
                let free = BALANCE.lerp(ASKING, asking.max(again * if leading { 0.3 } else { 0.8 }));
                let free = if leading { free.lerp(POINTING, pointing) } else { free };
                (0., -0.25 * (asking + again), if (WRONG..LOOK).contains(&t) { HANG } else { swaying }, free)
            }
            Stage::Turn(_, f) => {
                let on = (std::f32::consts::PI * f).sin();
                (0.06 * on, 0., swaying, BALANCE + Vec3::new(-0.06, 0.1, 0.12) * on)
            }
            Stage::Set(k, f) => {
                let (stoop, hand, _) = down(Self::layer(k), ss(0., 0.7, f) * (1. - ss(0.85, 1., f)));
                (stoop, 0., hand, BALANCE.lerp(LOOSE, ss(0., 0.5, f)))
            }
            Stage::Rest(k, f) => {
                let on = ss(0., 0.3, f) * (1. - ss(0.8, 1., f));
                let other = if (i + k) % 2 == 0 { Vec3::new(-0.26, -0.72, -0.1) } else { BROW };
                (-0.06 * on, 0., HANG.lerp(Vec3::new(0.4, -0.9, 0.), on), LOOSE.lerp(other, on))
            }
        };
        if let Some((_, by, since)) = self.oops
            && !matches!(self.stage(), Stage::Rest(..))
        {
            let on = ss(0.15, 0.6, since) * (1. - ss(OOPS as f32 - 0.6, OOPS as f32 - 0.1, since));
            if by == i {
                // Round toward whoever it was, a paw up.
                free = free.lerp(SORRY, on);
                twist -= 0.45 * on;
            } else {
                free = free.lerp(BROW, ss(0.7, 1.2, since) * (1. - ss(OOPS as f32 - 0.6, OOPS as f32 - 0.1, since)));
            }
        }
        // `twist` is written for the board at the right hand as well.
        Some((stoop, twist * self.hand() * HANDED, holding, free))
    }

    /// How far out of true the `n`th board lies in a stack: nobody
    /// squares a pile they are about to shift.
    fn askew(&self, n: usize, salt: u64) -> (f32, f32) {
        let x = mix(self.a, self.b, self.start ^ (n as u64 * 13 + salt));
        ((x % 100) as f32 / 100. - 0.5, ((x >> 8) % 100) as f32 / 100. - 0.5)
    }

    /// The `n`th board where it lies waiting, on a stack standing at
    /// `base`: the first taken is the top one.
    fn waiting(&self, base: Vec3, n: usize) -> Transform {
        let (slid, turn) = self.askew(n, 700);
        let way = (self.along + self.across() * (turn * 0.05)).normalize();
        lying(base + Vec3::Y * Self::layer(BOARDS - 1 - n) + self.along * (slid * 0.16), way)
    }

    /// And where it lies once turned: the first down is the bottom one.
    fn stacked(&self, base: Vec3, n: usize) -> Transform {
        let (slid, turn) = self.askew(n, 900);
        let way = (self.turned() + self.along * (turn * 0.06)).normalize();
        lying(base + Vec3::Y * Self::layer(n) + self.turned() * (slid * 0.14), way)
    }

    /// Which board is in hand, if one is, and how many lie turned.
    fn tally(&self) -> (Option<usize>, usize) {
        match self.stage() {
            Stage::Talk | Stage::Gather(_) => (None, 0),
            Stage::Grip(k, _) => (None, k),
            Stage::Lift(k, _) | Stage::Carry(k, _) | Stage::Muddle(k, _) | Stage::Turn(k, _) => (Some(k), k),
            Stage::Set(k, f) if f < 0.72 => (Some(k), k),
            Stage::Set(k, _) | Stage::Rest(k, _) | Stage::Back(k, _) => (None, k + 1),
            Stage::Done(_) => (None, BOARDS),
        }
    }
}

/// How fast a point of a moving board has to be going for it to matter
/// to anybody, metres a second.
const MOVING: f32 = 0.22;
/// How near the board's edge someone's middle is when it touches them.
const TOUCH: f32 = WIDE / 2. + 0.27;
/// How far off someone who sees it coming gets out of its way.
const SEEN: f32 = 0.85;

/// What a moving board does about one bystander.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Meets {
    /// They have seen it and step this way out of it.
    Steps(Vec3),
    /// It takes them unawares: the change of velocity, where it touched,
    /// and whether it was the leading end.
    Catches(Vec3, Vec3, bool),
}

/// A board lying at `now` that lay at `was` a moment `dt` ago, and
/// someone stood at `at` who faces `facing` if that is known. Only the
/// floor plan counts.
pub(crate) fn meets(
    now: (Vec3, Vec3),
    was: (Vec3, Vec3),
    dt: f32,
    at: Vec3,
    facing: Option<Vec3>,
) -> Option<Meets> {
    let flat = |v: Vec3| v.with_y(0.);
    let (middle, way) = (flat(now.0), flat(now.1).normalize_or(Vec3::X));
    let off = flat(at) - middle;
    let on = off.dot(way).clamp(-HALF, HALF);
    let touch = middle + way * on;
    let before = flat(was.0) + flat(was.1).normalize_or(Vec3::X) * on;
    let speed = (touch - before) / dt.max(1e-3);
    let gap = flat(at) - touch;
    let away = gap.normalize_or(left(way));
    // Coming their way, and going fast enough to be more than a lean.
    if speed.length() < MOVING || speed.dot(away) < speed.length() * 0.35 {
        return None;
    }
    let near = gap.length();
    let sees = facing.is_some_and(|f| flat(f).normalize_or_zero().dot(-away) > -0.2);
    if sees {
        return (near < SEEN).then(|| Meets::Steps(away * (SEEN + 0.1 - near).max(0.35) + speed.normalize() * 0.25));
    }
    // The end of the board has the carrier's weight behind it; the push
    // is what it was doing, and a little over.
    (near < TOUCH).then(|| Meets::Catches((speed * 1.25).clamp_length_max(1.7), touch, on > 0.))
}

/// A thing of one pair's job.
#[derive(Component)]
pub struct Timber {
    key: (usize, usize, u64),
    what: What,
}

#[derive(Clone, Copy)]
enum What {
    Fixed,
    Board(usize),
}

/// Fresh-sawn and pale, to show against a floor of old boards.
const WOODS: [u32; 4] = [0xead7a4, 0xdcc48c, 0xf0dfb4, 0xe2cc98];
const TRESTLES: u32 = 0x5a4a3a;

fn paint(colour: u32) -> Color {
    Color::srgb_u8((colour >> 16) as u8, (colour >> 8) as u8, colour as u8)
}

/// A board lying at `middle` pointing `way`.
fn lying(middle: Vec3, way: Vec3) -> Transform {
    let way = way.normalize_or(Vec3::X);
    let side = way.cross(Vec3::Y).normalize_or(Vec3::Z);
    let up = side.cross(way);
    Transform::from_translation(middle).with_rotation(Quat::from_mat3(&Mat3::from_cols(way, up, side)))
}

/// Draw each pair's two stacks and the board between their hands, and let
/// a moving board meet whoever is in its way.
pub fn boards(
    mut commands: Commands,
    feed: Res<Feed>,
    mut things: Query<(Entity, &Timber, &mut Transform)>,
    right: Query<(&crate::activity::Grip, &GlobalTransform)>,
    left_hands: Query<(&crate::household_goods::LeftHouseholdGrip, &GlobalTransform)>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut stock: Local<Option<(Handle<Mesh>, HashMap<u32, Handle<StandardMaterial>>)>>,
    mut before: Local<HashMap<(usize, usize, u64), (f64, Vec3, Vec3)>>,
    mut wary: Local<HashMap<usize, f64>>,
) {
    let mut jobs: HashMap<(usize, usize, u64), Plan> = HashMap::new();
    for (i, a) in feed.view.poses.iter().enumerate() {
        if a.act != Act::Assist || a.partner.is_none_or(|j| j < i) {
            continue;
        }
        if let Some(plan) = plan(&feed, i).filter(|p| p.stage() != Stage::Talk) {
            jobs.insert((plan.a, plan.b, plan.start), plan);
        }
    }
    let now = crate::tempo::seconds();
    before.retain(|key, _| jobs.contains_key(key));
    wary.retain(|_, until| *until > now);
    let speed = feed.view.speed;
    for (key, plan) in &jobs {
        let Some((middle, way)) = plan.board(plan.stage()).filter(|_| plan.tally().0.is_some()) else {
            before.remove(key);
            continue;
        };
        let was = before.insert(*key, (now, middle, way));
        let Some((then, was_middle, was_way)) = was else { continue };
        let dt = (now - then) as f32;
        // Paused, stopped for somebody, or the clock running too fast for
        // a board to be a thing anyone could step round.
        if dt <= 0. || dt > 0.25 || speed == 0 || speed > 8 || plan.oops.is_some() || crate::tumble::held() {
            continue;
        }
        let room = feed.view.poses[plan.a].room;
        for who in 0..feed.view.poses.len() {
            let pose = &feed.view.poses[who];
            if who == plan.a
                || who == plan.b
                || pose.room != room
                || pose.seat.is_some()
                || wary.contains_key(&who)
                || !crate::tumble::meetable(&feed, who)
                || crate::tumble::busy(&feed, who)
            {
                continue;
            }
            let (at, heading, _) = crate::sample_pose(&feed, who);
            if (at.y - plan.origin.y).abs() > 1.5 || at.xz().distance(middle.xz()) > HALF + 1.2 {
                continue;
            }
            let facing = heading.map(|h| Vec3::new(h.cos() as f32, 0., h.sin() as f32));
            match meets((middle, way), (was_middle, was_way), dt, at, facing) {
                Some(Meets::Steps(by)) => {
                    crate::tumble::step_aside(&feed, who, by);
                    wary.insert(who, now + 1.2);
                }
                Some(Meets::Catches(push, touch, leading)) => {
                    let touch = Vec3::new(touch.x, at.y + 0.8, touch.z);
                    crate::tumble::push(&feed, who, push, touch);
                    wary.insert(who, now + OOPS + 2.5);
                    stop(plan, who, if leading { plan.lead() } else { plan.rear() });
                }
                None => {}
            }
        }
    }
    let (cube, paints) = stock.get_or_insert_with(|| (meshes.add(Cuboid::new(1., 1., 1.)), HashMap::new()));
    let hands = |plan: &Plan| {
        let holds_right = plan.hand() * HANDED > 0.;
        let of = |i: usize| {
            if holds_right {
                right.iter().find(|(g, _)| g.0 == i).map(|(_, t)| t.translation())
            } else {
                left_hands.iter().find(|(g, _)| g.0 == i).map(|(_, t)| t.translation())
            }
        };
        Some((of(plan.lead())?, of(plan.rear())?))
    };
    let mut drawn: std::collections::HashSet<(usize, usize, u64)> = Default::default();
    for (entity, Timber { key, what }, mut tr) in &mut things {
        let Some(plan) = jobs.get(key) else {
            commands.entity(entity).despawn();
            continue;
        };
        drawn.insert(*key);
        let What::Board(n) = *what else { continue };
        let (held, turned) = plan.tally();
        let base = |at: Vec3| if plan.outdoor { crate::ground_walker(&feed, at) } else { at };
        let scale = tr.scale;
        // The first taken is the top one, and lies lowest when turned.
        let rest = if n < turned { plan.stacked(base(plan.far()), n) } else { plan.waiting(base(plan.origin), n) };
        *tr = rest;
        if held == Some(n)
            && let Some((lead, rear)) = hands(plan)
        {
            let carried = lying(lead.lerp(rear, 0.5) - Vec3::Y * 0.03, lead - rear);
            // Off the stack into the hands, and out of them onto it.
            let taken = match plan.stage() {
                Stage::Lift(_, f) => ss(0., 0.35, f),
                Stage::Set(_, f) => 1. - ss(0.45, 0.72, f),
                _ => 1.,
            };
            let lies = if matches!(plan.stage(), Stage::Set(..)) { plan.stacked(base(plan.far()), n) } else { rest };
            tr.translation = lies.translation.lerp(carried.translation, taken);
            tr.rotation = lies.rotation.slerp(carried.rotation, taken);
        }
        tr.scale = scale;
    }
    for (key, plan) in &jobs {
        if drawn.contains(key) {
            continue;
        }
        let base = |at: Vec3| if plan.outdoor { crate::ground_walker(&feed, at) } else { at };
        let mut solid = |commands: &mut Commands, what: What, colour: u32, at: Transform, size: Vec3| {
            let material = paints
                .entry(colour)
                .or_insert_with(|| {
                    materials.add(StandardMaterial { base_color: paint(colour), perceptual_roughness: 0.9, ..default() })
                })
                .clone();
            commands.spawn((
                Timber { key: *key, what },
                Mesh3d(cube.clone()),
                MeshMaterial3d(material),
                at.with_scale(size),
                Visibility::Visible,
            ));
        };
        // Two trestles under each stack, square to the boards on them: a
        // beam and four splayed legs.
        for (middle, way) in [(base(plan.origin), plan.along), (base(plan.far()), plan.turned())] {
            for end in [-1., 1.] {
                let at = middle + way * (end * APART);
                let beam = lying(at + Vec3::Y * (TRESTLE - 0.04), way);
                solid(&mut commands, What::Fixed, TRESTLES, beam, Vec3::new(0.09, 0.08, BEAM));
                for (along_beam, splay) in [(-1., -1.), (-1., 1.), (1., -1.), (1., 1.)] {
                    let side = left(way);
                    let foot = at + side * (along_beam * (BEAM / 2. - 0.07)) + way * (splay * 0.16);
                    let top = at + side * (along_beam * (BEAM / 2. - 0.1)) + Vec3::Y * (TRESTLE - 0.08);
                    let leg = lying(foot.lerp(top, 0.5), top - foot);
                    solid(&mut commands, What::Fixed, TRESTLES, leg, Vec3::new(foot.distance(top), 0.05, 0.06));
                }
            }
        }
        for n in 0..BOARDS {
            let colour = WOODS[(mix(plan.a, plan.b, plan.start ^ (n as u64 + 300)) % WOODS.len() as u64) as usize];
            let at = plan.waiting(base(plan.origin), n);
            // No two boards in a stack are quite one length.
            let long = LONG - (mix(plan.a, plan.b, plan.start ^ (n as u64 + 500)) % 5) as f32 * 0.03;
            solid(&mut commands, What::Board(n), colour, at, Vec3::new(long, THICK, WIDE));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn job(clock: f32, start: u64, swing: f32) -> Plan {
        Plan {
            a: 3,
            b: 8,
            start,
            origin: Vec3::new(10., 0., 4.),
            along: Vec3::X,
            reach: 3.,
            swing,
            gather: 3.,
            clock,
            outdoor: false,
            oops: None,
        }
    }

    /// Every pair carries every board, in order, turns each one, and gets
    /// one of the first two wrong soon enough to be seen.
    #[test]
    fn a_job_runs_from_talk_through_every_board_to_done() {
        for start in 0..40 {
            assert_eq!(job(2., start, 1.).stage(), Stage::Talk);
            let mut turned = [false; BOARDS];
            let (mut wrong, mut was, mut t) = (0, false, 0.);
            while job(t, start, 1.).unfinished() {
                let stage = job(t, start, 1.).stage();
                if let Stage::Turn(k, f) = stage {
                    assert!((0. ..=1.).contains(&f));
                    turned[k] = true;
                }
                let now = matches!(stage, Stage::Muddle(..));
                wrong += usize::from(now && !was);
                was = now;
                t += 0.05;
                assert!(t < 200., "{start}");
            }
            assert!(turned.iter().all(|&s| s), "{start}");
            assert!((1..=BOARDS).contains(&wrong), "{start} {wrong}");
            let slip = job(0., start, 1.).first_slip().unwrap();
            assert!(slip < TALK + 34., "{start} {slip}");
            assert!(t > 60. && t < 130., "{start} {t}");
        }
    }

    /// Nobody jumps and the board in hand goes nowhere in a hurry: from
    /// one twentieth of a second to the next a carrier moves no further
    /// than a step, and each end of the board no further than a swing.
    #[test]
    fn carriers_and_the_board_move_without_jumps() {
        for (start, swing) in [(0, 1.), (1, -1.), (5, 1.), (6, -1.)] {
            let own = Vec3::new(9., 0., 5.);
            let mut before: Option<[Vec3; 2]> = None;
            let mut board: Option<(Vec3, Vec3)> = None;
            let mut t = TALK;
            while job(t, start, swing).unfinished() {
                let plan = job(t, start, swing);
                let stage = plan.stage();
                let at = [plan.a, plan.b].map(|i| plan.stand(own, i, stage).unwrap().0);
                if let Some(was) = before {
                    for (p, q) in at.iter().zip(was) {
                        assert!(p.distance(q) < 0.12, "{start} {stage:?} {}", p.distance(q));
                    }
                }
                before = Some(at);
                let ends = plan.board(stage).map(|(m, w)| (m + w * HALF, m - w * HALF));
                if let (Some(now), Some(was)) = (ends, board) {
                    assert!(now.0.distance(was.0) < 0.1 && now.1.distance(was.1) < 0.1, "{start} {stage:?}");
                }
                board = ends;
                t += 0.05;
            }
        }
    }

    /// The two keep to one side of the board, each within reach of their
    /// own end, the one in front always the same one.
    #[test]
    fn each_carrier_keeps_beside_their_own_end() {
        for swing in [1., -1.] {
            let mut t = TALK;
            while job(t, 3, swing).unfinished() {
                let plan = job(t, 3, swing);
                let stage = plan.stage();
                if let Some((middle, way)) = plan.board(stage) {
                    let lead = plan.stand(Vec3::ZERO, plan.lead(), stage).unwrap().0;
                    let rear = plan.stand(Vec3::ZERO, plan.rear(), stage).unwrap().0;
                    assert!((lead - middle).dot(way) > 0. && (rear - middle).dot(way) < 0., "{stage:?}");
                    let side = |p: Vec3| (p - middle).dot(left(way));
                    assert!(side(lead) * side(rear) > 0., "{stage:?}");
                    assert!((side(lead).abs() - BESIDE).abs() < 1e-3, "{stage:?}");
                }
                t += 0.05;
            }
        }
    }

    /// Walking back for the next board, nobody walks through either stack.
    #[test]
    fn the_walk_back_goes_round_the_stacks() {
        for (swing, reach) in [(1., 3.), (-1., 3.), (1., 2.5), (-1., 2.5)] {
            let plan = Plan { reach, ..job(0., 3, swing) };
            for i in [plan.a, plan.b] {
                for step in 0..=80 {
                    let at = plan.stand(Vec3::ZERO, i, Stage::Back(0, step as f32 / 80.)).unwrap().0;
                    // A stack, its trestles and half a body's width.
                    let near = at - plan.origin;
                    let on_source = near.dot(plan.along).abs() < HALF + 0.1 && near.dot(plan.across()).abs() < BEAM / 2.;
                    let far = at - plan.far();
                    let on_turned = far.dot(plan.turned()).abs() < HALF + 0.1 && far.dot(plan.along).abs() < BEAM / 2.;
                    assert!(!on_source && !on_turned, "{swing} {reach} {i} {step}");
                }
            }
        }
    }

    /// An end swung into someone's back catches them at the speed it was
    /// going; someone facing it steps away first; a board that is still,
    /// or going away, does neither.
    #[test]
    fn a_swinging_end_catches_only_whoever_did_not_see_it() {
        let plan = job(0., 3, 1.);
        let turn = |f: f32| plan.board(Stage::Turn(0, f)).unwrap();
        let (was, now) = (turn(0.48), turn(0.5));
        let dt = TURN * 0.02;
        // Just ahead of the leading end, on the side it is swinging to.
        let (middle, way) = now;
        let tip = middle + way * (HALF - 0.1);
        let ahead = left(way) * plan.swing;
        let at = tip + ahead * 0.3;
        let Some(Meets::Catches(push, _, leading)) = meets(now, was, dt, at, Some(ahead)) else {
            panic!("someone with their back to it is caught");
        };
        assert!(leading && push.dot(ahead) > 0.3 && push.length() < 1.71, "{push:?}");
        // Facing it, from further off, they step out of its way.
        let seen = meets(now, was, dt, tip + ahead * 0.7, Some(-ahead));
        assert!(matches!(seen, Some(Meets::Steps(by)) if by.dot(ahead) > 0.3), "{seen:?}");
        // Behind the swing nobody is troubled, nor by a board held still.
        assert_eq!(meets(now, was, dt, tip - ahead * 0.3, Some(ahead)), None);
        assert_eq!(meets(now, now, dt, at, Some(ahead)), None);
        // The other end is the rear carrier's.
        let behind = middle - way * (HALF - 0.1) - ahead * 0.3;
        assert!(matches!(meets(now, was, dt, behind, Some(-ahead)), Some(Meets::Catches(_, _, false))));
    }
}
