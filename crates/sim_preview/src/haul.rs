//! The hand that was lent, where it can be seen.
//!
//! When one resident's offer of help is taken, the kernel gives both of
//! them half an hour of `Act::Assist` in the same room. That half hour is
//! real (it tires the helper, rests the one helped and is owed back), but
//! nothing said what the two of them did with it, so they stood side by
//! side. Here it is a job with two ends: a stack of heavy crates to shift
//! from one place to another, each crate carried between them by its rope
//! handles, the way two people carry a trunk.
//!
//! A carry is: bend and take a handle each, heave, walk it across, set it
//! down, straighten up and catch a breath, walk back. The crate hangs from
//! the two hands that hold it, so it tilts toward the shorter carrier and
//! bobs with the walk. Now and then a handle gets away from someone: that
//! end drops, the other carrier is pulled down after it, the one who let
//! go shakes out their paw, and they take it up again.
//!
//! Nothing here is stored in the island. The pair, their lane across the
//! floor and how far along they are follow from who is helping whom and
//! since when, so the same moment looks the same from every view.
use crate::bridge::*;
use crate::labour::{self, Acted};
use bevy::prelude::*;
use sim_core::Act;
use std::collections::HashMap;
use std::sync::Mutex;

/// Crates in the stack.
pub const CRATES: usize = 6;
/// A crate: its length between the handles, its height and its depth.
const LONG: f32 = 0.96;
const HIGH: f32 = 0.36;
const DEEP: f32 = 0.5;
/// How far to the side of the crate's middle a carrier walks.
const ASIDE: f32 = LONG / 2. + 0.36;
/// Seconds the two stand and talk before anyone bends to anything, and
/// seconds to walk over to the stack.
const TALK: f32 = 11.;
const GATHER: f32 = 3.;
const GRIP: f32 = 1.3;
const LIFT: f32 = 0.9;
const SET: f32 = 1.2;
const REST: f32 = 1.8;
/// A dropped end: the fall, the shaken paw and taking it up again.
const SLIP: f32 = 3.4;
/// Where along a carry a handle gets away.
const SLIP_AT: f32 = 0.5;
/// Metres a second under the load, and walking back for the next.
const LOADED: f32 = 0.62;
const UNLOADED: f32 = 1.15;
/// Real seconds one island minute lasts while stories play.
const SECONDS_A_MINUTE: f64 = 6.;

/// One pair's job: who, where the stack stands, and the lane it crosses.
#[derive(Clone, Copy, Debug)]
pub struct Plan {
    /// The lower-numbered carrier walks on the lane's left, the other on
    /// its right.
    pub a: usize,
    pub b: usize,
    pub start: u64,
    origin: Vec3,
    along: Vec3,
    reach: f32,
    /// Seconds since the offer was taken.
    pub clock: f32,
    outdoor: bool,
}

#[derive(Clone, Copy)]
struct Lane {
    origin: Vec3,
    along: Vec3,
    reach: f32,
    /// What `tempo::seconds` read when the offer was taken.
    began: f64,
}

/// A moment of the job held for a still (`rehearse`), in seconds; none
/// while it is not a number.
static HELD: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(u32::MAX);

/// Hold every job at this many seconds in, for a rehearsed still.
pub(crate) fn hold(seconds: f32) {
    HELD.store(seconds.to_bits(), std::sync::atomic::Ordering::Relaxed);
}

static LANES: Mutex<Option<HashMap<(usize, usize, u64), Option<Lane>>>> = Mutex::new(None);

pub(crate) fn mix(a: usize, b: usize, salt: u64) -> u64 {
    let mut x = (a as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15)
        ^ (b as u64).wrapping_mul(0xc2b2_ae3d_27d4_eb4f)
        ^ salt.wrapping_mul(0x1656_67b1_9e37_79f9);
    x ^= x >> 29;
    x = x.wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x ^ (x >> 32)
}

pub(crate) fn ss(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0., 1.);
    t * t * (3. - 2. * t)
}

/// Whether this resident's hands and feet are free for a shared job.
fn able(feed: &Feed, i: usize) -> bool {
    let (d, a) = (&feed.data, &feed.view.poses[i]);
    let person = &d.people[i];
    a.act == Act::Assist
        && a.duty.is_none()
        && a.chore.is_none()
        && a.seat.is_none()
        && a.load.is_none()
        && a.bench.is_none()
        && a.hand_object.is_none()
        && a.order.is_none()
        && a.chisel_lesson.is_none()
        && a.road_patch.is_none()
        && person.machine.is_none()
        && person.born_at.is_none()
        && crate::figure::resident_kind(d, person) != crate::figure::FigureKind::Dragon
}

/// The other half of the pair this resident is lending a hand in.
pub(crate) fn partner(feed: &Feed, i: usize) -> Option<usize> {
    let poses = &feed.view.poses;
    let a = poses.get(i)?;
    let j = a.partner?;
    let b = poses.get(j)?;
    (b.partner == Some(i) && b.room == a.room && b.start == a.start && able(feed, i) && able(feed, j))
        .then_some(j)
}

/// A clear stretch of floor from where the pair met: wide enough for two
/// carriers abreast and with room for a stack at each end.
fn lay(feed: &Feed, a: usize, b: usize) -> Option<(Vec3, Vec3, f32)> {
    let (d, poses) = (&feed.data, &feed.view.poses);
    let room = poses[a].room;
    // Nobody shifts a stack of crates about an open boat.
    if d.rooms[room].key.starts_with("sea-") {
        return None;
    }
    let spot = |k: usize| {
        poses[k]
            .spot
            .filter(|_| poses[k].room == room)
            .map_or_else(|| crate::scene::world(d.anchor(room)), |(_, at)| at)
    };
    let from = spot(a);
    let floor = crate::screening::clear_floor(d, room);
    // The hall yard is open ground to the kernel, but it has posts and
    // long tables standing on it.
    let r = &d.rooms[room];
    let yard = (r.key == sim_core::HALL_YARD).then(|| (crate::scene::facing(d, room).inverse(), crate::scene::center(r)));
    let others: Vec<(Vec3, f32)> = (0..poses.len())
        .filter(|&k| k != a && k != b && poses[k].room == room && poses[k].act != Act::Travel)
        .map(|k| (spot(k), if d.people[k].machine.is_some() { 3.2 } else { 0.75 }))
        .collect();
    let clear = |at: Vec3| {
        floor(at)
            && others.iter().all(|(o, keep)| o.distance_squared(at) > keep * keep)
            && yard.is_none_or(|(turn, middle)| {
                let local = turn * (at - middle);
                !crate::hall_yard::blocked(f64::from(local.x), f64::from(local.z))
                    && local.x.abs() < r.width as f32 / 2. - 0.6
                    && local.z.abs() < r.depth as f32 / 2. - 0.6
            })
    };
    let turn = (mix(a, b, poses[a].start) % 16) as f32;
    for reach in [3.6_f32, 2.8, 2.1, 1.5] {
        for k in 0..16 {
            let angle = (turn + k as f32) * std::f32::consts::FRAC_PI_8;
            let along = Vec3::new(angle.cos(), 0., angle.sin());
            let across = Vec3::new(-along.z, 0., along.x);
            let steps = ((reach + 1.6) / 0.4).ceil() as usize;
            let open = (0..=steps).all(|s| {
                let on = from + along * (s as f32 * 0.4 - 0.8);
                [-ASIDE, 0., ASIDE].iter().all(|&side| clear(on + across * side))
            });
            if open {
                return Some((from, along, reach));
            }
        }
    }
    None
}

/// How much stands between a lens at `eye` and a job whose middle is `at`:
/// posts count most, then an Icon's bulk, then furniture and bystanders.
pub fn hidden(feed: &Feed, plan: &Plan, at: Vec3, eye: Vec3) -> usize {
    let (d, poses) = (&feed.data, &feed.view.poses);
    let room = poses[plan.a].room;
    let r = &d.rooms[room];
    let floor = crate::screening::clear_floor(d, room);
    let yard = (r.key == sim_core::HALL_YARD).then(|| (crate::scene::facing(d, room).inverse(), crate::scene::center(r)));
    let others: Vec<(Vec3, bool)> = (0..poses.len())
        .filter(|&k| k != plan.a && k != plan.b && poses[k].room == room)
        .map(|k| (poses[k].spot.map_or_else(|| crate::scene::world(d.anchor(room)), |s| s.1), d.people[k].machine.is_some()))
        .collect();
    let out = (eye - at).with_y(0.);
    let far = out.length();
    let out = out.normalize_or(Vec3::X);
    let mut found = 0;
    let mut reach = 1.4;
    while reach < far {
        let on = at.with_y(plan.origin.y) + out * reach;
        if let Some((turn, middle)) = yard {
            let local = turn * (on - middle);
            if crate::hall_yard::post(f64::from(local.x), f64::from(local.z), 0.55) {
                found += 6;
            }
        } else if reach < 5. && !floor(on) {
            found += 1;
        }
        for (other, machine) in &others {
            let gap = other.with_y(on.y).distance(on);
            if *machine && gap < 2.8 {
                found += 2;
            } else if gap < 0.5 {
                found += 1;
            }
        }
        reach += 0.4;
    }
    found
}

/// The job this resident is half of, if their help has become one.
pub fn plan(feed: &Feed, i: usize) -> Option<Plan> {
    let j = partner(feed, i)?;
    // Where the floor is open enough for boards, the job is boards.
    if crate::plank::plan(feed, i).is_some() {
        return None;
    }
    let (a, b) = (i.min(j), i.max(j));
    let start = feed.view.poses[a].start;
    let now = crate::tempo::seconds();
    // Before the body clock's first reading there is no telling how far in
    // they are.
    if now == 0. {
        return None;
    }
    let mut lanes = LANES.lock().ok()?;
    let lanes = lanes.get_or_insert_with(HashMap::new);
    if lanes.len() > 512 {
        lanes.clear();
    }
    let lane = (*lanes.entry((a, b, start)).or_insert_with(|| {
        let (origin, along, reach) = lay(feed, a, b)?;
        let elapsed = (feed.view.visual_time() - start as f64).max(0.) * SECONDS_A_MINUTE;
        // Nobody bends to a crate until what they had to say is said.
        let said = crate::panel::live_words(&feed.view, a).map_or(0, |(event, ..)| event.said.len());
        let talk = if said == 0 { 6. } else { said as f64 * crate::panel::LINE_SECONDS + 0.8 };
        Some(Lane { origin, along, reach, began: now - elapsed + talk - f64::from(TALK) })
    }))?;
    let r = &feed.data.rooms[feed.view.poses[a].room];
    let mut plan = Plan {
        a,
        b,
        start,
        origin: lane.origin,
        along: lane.along,
        reach: lane.reach,
        clock: (now - lane.began).max(0.) as f32,
        outdoor: r.outdoor || r.building == "outside",
    };
    let held = f32::from_bits(HELD.load(std::sync::atomic::Ordering::Relaxed));
    if !held.is_nan() {
        // Past a thousand, the moment is counted from the first dropped
        // handle instead of from the start.
        plan.clock = if held >= 1000. { plan.first_slip().unwrap_or(0.) + held - 1000. } else { held };
    }
    Some(plan)
}

/// The camera has just cut to this pair to hear what they say, which takes
/// `talk` seconds: the job begins when the words end, so the offer and the
/// first heave are one scene. Only for a cut, where nobody saw how far
/// they had got.
pub(crate) fn open(feed: &Feed, i: usize, talk: f64) {
    let Some(plan) = plan(feed, i) else { return };
    if let Ok(mut lanes) = LANES.lock()
        && let Some(Some(lane)) = lanes.as_mut().and_then(|l| l.get_mut(&(plan.a, plan.b, plan.start)))
    {
        lane.began = crate::tempo::seconds() + talk - f64::from(TALK);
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
    /// Under the load, this far across.
    Carry(usize, f32),
    /// A handle got away: seconds since.
    Slip(usize, f32),
    Set(usize, f32),
    Rest(usize, f32),
    /// Walking back for the next one.
    Back(usize, f32),
    /// The stack is shifted; seconds since.
    Done(f32),
}

impl Plan {
    fn across(&self) -> Vec3 {
        Vec3::new(-self.along.z, 0., self.along.x)
    }

    /// Whether a handle gets away on this carry: once for certain, and now
    /// and then besides.
    fn slips(&self, k: usize) -> bool {
        let sure = 1 + (mix(self.a, self.b, self.start) % 3) as usize;
        k == sure || (k > 0 && mix(self.a, self.b, self.start ^ (k as u64 + 77)) % 6 == 0)
    }

    /// Who lets go on a carry that slips.
    pub fn fumbler(&self, k: usize) -> usize {
        if mix(self.a, self.b, self.start ^ (k as u64 * 31 + 5)) % 2 == 0 { self.a } else { self.b }
    }

    /// A crate's place in a stack: three high, then a second column.
    fn slot(&self, far: bool, n: usize) -> Vec3 {
        let (column, layer) = ((n / 3) as f32, (n % 3) as f32);
        let step = DEEP + 0.14;
        let on = if far { self.reach + column * step } else { -column * step };
        self.origin + self.along * on + Vec3::Y * (layer * HIGH + HIGH / 2.)
    }

    /// Where the `k`th carry starts and ends.
    fn ends(&self, k: usize) -> (Vec3, Vec3) {
        (self.slot(false, CRATES - 1 - k), self.slot(true, k))
    }

    fn carry_time(&self, k: usize) -> f32 {
        let (from, to) = self.ends(k);
        from.xz().distance(to.xz()) / LOADED
    }

    fn back_time(&self, k: usize) -> f32 {
        if k + 1 >= CRATES {
            return 0.;
        }
        self.ends(k).1.xz().distance(self.ends(k + 1).0.xz()) / UNLOADED
    }

    pub fn stage(&self) -> Stage {
        let mut t = self.clock - TALK;
        if t < 0. {
            return Stage::Talk;
        }
        if t < GATHER {
            return Stage::Gather(t / GATHER);
        }
        t -= GATHER;
        for k in 0..CRATES {
            if t < GRIP {
                return Stage::Grip(k, t / GRIP);
            }
            t -= GRIP;
            if t < LIFT {
                return Stage::Lift(k, t / LIFT);
            }
            t -= LIFT;
            let carry = self.carry_time(k);
            if self.slips(k) {
                let first = carry * SLIP_AT;
                if t < first {
                    return Stage::Carry(k, t / carry);
                }
                t -= first;
                if t < SLIP {
                    return Stage::Slip(k, t);
                }
                t -= SLIP;
                if t < carry - first {
                    return Stage::Carry(k, (first + t) / carry);
                }
                t -= carry - first;
            } else {
                if t < carry {
                    return Stage::Carry(k, t / carry);
                }
                t -= carry;
            }
            if t < SET {
                return Stage::Set(k, t / SET);
            }
            t -= SET;
            if t < REST {
                return Stage::Rest(k, t / REST);
            }
            t -= REST;
            let back = self.back_time(k);
            if t < back {
                return Stage::Back(k, t / back);
            }
            t -= back;
        }
        Stage::Done(t)
    }

    /// Seconds into the job at which a handle first gets away.
    pub fn first_slip(&self) -> Option<f32> {
        (0..4000).map(|s| s as f32 * 0.1).find(|&t| matches!(Plan { clock: t, ..*self }.stage(), Stage::Slip(..)))
    }

    /// Which side of the lane this carrier keeps: +1 is its left.
    fn side(&self, i: usize) -> f32 {
        if i == self.a { 1. } else { -1. }
    }

    /// Where on the floor this carrier is, the way they face (as a
    /// direction on the floor) and whether they are walking.
    fn stand(&self, own: Vec3, i: usize, stage: Stage) -> Option<(Vec3, Vec3, bool)> {
        let aside = self.across() * (self.side(i) * ASIDE);
        let flat = |p: Vec3| Vec3::new(p.x, self.origin.y, p.z) + aside;
        let inward = -aside.normalize();
        Some(match stage {
            Stage::Talk => return None,
            Stage::Gather(f) => {
                let to = flat(self.ends(0).0);
                let at = own.lerp(to, ss(0., 1., f));
                let toward = (to - own).try_normalize().unwrap_or(self.along);
                if f > 0.92 { (at, self.along, false) } else { (at, toward, true) }
            }
            Stage::Grip(k, _) | Stage::Lift(k, _) => (flat(self.ends(k).0), self.along, false),
            Stage::Carry(k, f) => {
                let (from, to) = self.ends(k);
                (flat(from.lerp(to, f)), self.along, true)
            }
            Stage::Slip(k, _) => {
                let (from, to) = self.ends(k);
                (flat(from.lerp(to, SLIP_AT)), self.along, false)
            }
            Stage::Set(k, _) => (flat(self.ends(k).1), self.along, false),
            // Straightened up, they turn to each other across the crate.
            Stage::Rest(k, f) => {
                let turned = self.along.lerp(inward, ss(0.1, 0.5, f)).normalize_or(inward);
                (flat(self.ends(k).1), turned, false)
            }
            Stage::Back(k, f) => {
                let (from, to) = (flat(self.ends(k).1), flat(self.ends(k + 1).0));
                if f > 0.9 {
                    (from.lerp(to, f), self.along, false)
                } else {
                    (from.lerp(to, f), (to - from).try_normalize().unwrap_or(-self.along), true)
                }
            }
            Stage::Done(_) => (flat(self.ends(CRATES - 1).1), inward, false),
        })
    }
}

/// Where a carrier stands, the heading in the kernel's convention and
/// whether they are walking: `activity::station` asks before anything else
/// places them.
pub fn stand(feed: &Feed, i: usize) -> Option<(Vec3, f64, bool)> {
    let plan = plan(feed, i)?;
    let poses = &feed.view.poses;
    let own = poses[i].spot.filter(|_| poses[i].room == poses[plan.a].room).map_or(plan.origin, |s| s.1);
    let (mut at, toward, moving) = plan.stand(own, i, plan.stage())?;
    if plan.outdoor {
        at = crate::ground_walker(feed, at);
    }
    Some((at, f64::from(toward.z.atan2(toward.x)), moving))
}

/// What the pair is doing, in a line for under the picture.
pub fn caption(feed: &Feed, i: usize) -> Option<String> {
    let plan = plan(feed, i)?;
    let first = |who: usize| feed.data.people[who].name.split_whitespace().next().unwrap_or("").to_owned();
    let (a, b) = (first(plan.a), first(plan.b));
    Some(match plan.stage() {
        Stage::Talk => return None,
        Stage::Gather(_) => format!("{a} and {b} go to the stack."),
        Stage::Slip(k, _) => {
            let (lost, left) = if plan.fumbler(k) == plan.a { (a, b) } else { (b, a) };
            format!("{lost} lost the handle. {left} is left holding the other end.")
        }
        Stage::Rest(k, _) | Stage::Back(k, _) => {
            format!("{} across, {} to go.", count(k + 1), count(CRATES - k - 1).to_lowercase())
        }
        Stage::Done(_) => format!("{a} and {b} have the whole stack shifted."),
        _ => format!("{a} and {b} shift the crates between them."),
    })
}

fn count(n: usize) -> &'static str {
    ["None", "One", "Two", "Three", "Four", "Five", "Six"].get(n).copied().unwrap_or("Some")
}

impl Plan {
    /// The way the crates travel, and how far.
    pub fn lane(&self) -> (Vec3, f32) {
        (self.along, self.reach)
    }

    /// Halfway between the two stacks, on the floor.
    pub fn middle(&self) -> Vec3 {
        self.origin + self.along * (self.reach * 0.5)
    }

    /// Whether there is still something to carry.
    pub fn unfinished(&self) -> bool {
        !matches!(self.stage(), Stage::Done(_))
    }
}

/// The hand a handle hangs from, down at the carrier's side, and the
/// other one held out for balance. Places as `labour` has them: arm
/// lengths from between the shoulders, x to the right hand.
const HANG: Vec3 = Vec3::new(0.46, -0.93, 0.06);
const BALANCE: Vec3 = Vec3::new(-0.84, -0.8, 0.08);
/// Both let hang.
const LOOSE: Vec3 = Vec3::new(-0.4, -0.92, 0.04);
/// Nominal shoulder height and arm, for how far down a handle is.
const SHOULDERS: f32 = 2.39;
const ARM_METRES: f32 = 0.52;

/// How far the back bends to put a hand at `drop` arm lengths below the
/// shoulders.
fn bend(drop: f32) -> f32 {
    ((-drop - 0.9) * 0.62).clamp(0., 1.15)
}

/// The handle of a crate lying in a stack, as a hand place.
fn handle(height: f32) -> Vec3 {
    let drop = ((height + HIGH * 0.3) / ARM_METRES - SHOULDERS).clamp(-2.25, -0.9);
    Vec3::new(0.44, drop, 0.2)
}

/// What a carrier's back and arms are doing this frame, for `labour` to
/// hand to everything that poses a body.
pub fn body(feed: &Feed, i: usize) -> Option<Acted> {
    if crate::tumble::busy(feed, i) {
        return None;
    }
    let plan = plan(feed, i)?;
    let now = plan.clock;
    // (stoop, inside hand, outside hand), with the inside hand on the right.
    let low = |height: f32, f: f32| {
        let to = handle(height);
        (
            bend(to.y) * f,
            HANG.lerp(to, f),
            LOOSE.lerp(Vec3::new(-0.34, (to.y + 0.5).max(-1.5), 0.22), f),
        )
    };
    let (stoop, inside, outside) = match plan.stage() {
        Stage::Talk | Stage::Gather(_) | Stage::Back(..) | Stage::Done(_) => return None,
        Stage::Grip(k, f) => low(plan.ends(k).0.y - plan.origin.y, ss(0., 0.75, f)),
        Stage::Lift(k, f) => {
            let (stoop, inside, _) = low(plan.ends(k).0.y - plan.origin.y, 1. - ss(0., 1., f));
            (stoop, inside, LOOSE.lerp(BALANCE, ss(0.3, 1., f)))
        }
        Stage::Carry(_, f) => {
            // The load swings a little with each step and the free arm
            // answers it.
            let step = (now * 5.2 + i as f32).sin();
            (
                0.,
                HANG + Vec3::new(0.02 * step, 0.015 * step.abs(), 0.05 * step),
                BALANCE + Vec3::new(-0.05 * step, 0.06 * step, 0.) * ss(0., 0.1, f),
            )
        }
        Stage::Slip(k, t) => {
            let take = ss(SLIP - 1.5, SLIP - 0.75, t) * (1. - ss(SLIP - 0.6, SLIP, t));
            if plan.fumbler(k) == i {
                // The paw snatched back and shaken out, then down for the
                // handle again.
                let shake = ss(0., 0.2, t) * (1. - ss(SLIP - 1.7, SLIP - 1.3, t));
                let flap = (t * 26.).sin();
                let up = Vec3::new(0.36 + 0.07 * flap, -0.42 + 0.1 * flap, 0.42);
                let down = low(HIGH * 0.2, take);
                (down.0, down.1.lerp(up, shake), LOOSE.lerp(BALANCE, 1. - take))
            } else {
                // Left with all of it on one arm: dragged down and round.
                let pull = ss(0.05, 0.3, t) * (1. - ss(SLIP - 1.0, SLIP, t));
                (
                    0.42 * pull,
                    HANG + Vec3::new(0.06, -0.12, 0.1) * pull,
                    BALANCE.lerp(Vec3::new(-0.8, -0.3, 0.2), pull),
                )
            }
        }
        Stage::Set(k, f) => {
            let (stoop, inside, _) =
                low(plan.ends(k).1.y - plan.origin.y, ss(0., 0.7, f) * (1. - ss(0.85, 1., f)));
            (stoop, inside, BALANCE.lerp(LOOSE, ss(0., 0.5, f)))
        }
        Stage::Rest(k, f) => {
            let on = ss(0., 0.3, f) * (1. - ss(0.8, 1., f));
            // One puts a hand to the small of the back, the other wipes
            // their brow; they swap from crate to crate.
            let other = if (i + k) % 2 == 0 {
                Vec3::new(-0.26, -0.72, -0.1)
            } else {
                Vec3::new(-0.12, 0.28, 0.22)
            };
            (-0.06 * on, HANG.lerp(Vec3::new(0.4, -0.9, 0.), on), LOOSE.lerp(other, on))
        }
    };
    // The lower-numbered carrier walks on the lane's left, so the crate is
    // at their right hand; the other mirrors it.
    let flip = |p: Vec3| Vec3::new(-p.x, p.y, p.z);
    let (left, right) = if i == plan.a { (outside, inside) } else { (flip(inside), flip(outside)) };
    let lean = if matches!(plan.stage(), Stage::Slip(k, _) if plan.fumbler(k) != i) {
        0.3 * plan.side(i) * -1.
    } else {
        0.
    };
    Some(labour::posed(stoop, lean, left, right))
}

/// One crate of one pair's stack.
#[derive(Component)]
pub struct Cargo {
    key: (usize, usize, u64),
    n: usize,
}

const WOOD: u32 = 0xb48a56;
const BAND: u32 = 0x6f5234;
const ROPE: u32 = 0xd8cba6;
const MARK: u32 = 0x2f4a43;

fn crate_parts() -> Vec<(u32, Vec3, Vec3)> {
    let mut parts = vec![(WOOD, Vec3::ZERO, Vec3::new(LONG, HIGH - 0.02, DEEP))];
    for x in [-0.33, 0.33] {
        parts.push((BAND, Vec3::new(x, 0., 0.), Vec3::new(0.07, HIGH, DEEP + 0.03)));
    }
    for z in [-1., 1.] {
        parts.push((BAND, Vec3::new(0., HIGH * 0.28, z * DEEP / 2.), Vec3::new(LONG + 0.02, 0.05, 0.03)));
        parts.push((BAND, Vec3::new(0., -HIGH * 0.28, z * DEEP / 2.), Vec3::new(LONG + 0.02, 0.05, 0.03)));
    }
    // Rope handles standing off each end, and a stencilled mark on the lid.
    for x in [-1., 1.] {
        parts.push((ROPE, Vec3::new(x * (LONG / 2. + 0.05), HIGH * 0.22, 0.), Vec3::new(0.1, 0.05, 0.2)));
    }
    parts.push((MARK, Vec3::new(0., HIGH / 2., 0.), Vec3::new(0.2, 0.012, 0.2)));
    parts
}

/// Draw each working pair's stack: the crates still to go, the ones
/// across, and the one hanging between two hands.
pub fn loads(
    mut commands: Commands,
    feed: Res<Feed>,
    mut cargo: Query<(Entity, &Cargo, &mut Transform)>,
    right: Query<(&crate::activity::Grip, &GlobalTransform)>,
    left: Query<(&crate::household_goods::LeftHouseholdGrip, &GlobalTransform)>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut stock: Local<Option<(Handle<Mesh>, HashMap<u32, Handle<StandardMaterial>>)>>,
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
    let mut drawn: std::collections::HashSet<(usize, usize, u64)> = Default::default();
    for (entity, Cargo { key, n }, mut tr) in &mut cargo {
        let Some(plan) = jobs.get(key) else {
            commands.entity(entity).despawn();
            continue;
        };
        drawn.insert(*key);
        *tr = place(&feed, plan, *n, &right, &left);
    }
    for (key, plan) in &jobs {
        if drawn.contains(key) {
            continue;
        }
        let (cube, paints) = stock.get_or_insert_with(|| (meshes.add(Cuboid::new(1., 1., 1.)), HashMap::new()));
        for n in 0..CRATES {
            let at = place(&feed, plan, n, &right, &left);
            commands.spawn((Cargo { key: *key, n }, at, Visibility::Visible)).with_children(|c| {
                for (colour, at, size) in crate_parts() {
                    let paint = paints
                        .entry(colour)
                        .or_insert_with(|| {
                            materials.add(StandardMaterial {
                                base_color: Color::srgb_u8((colour >> 16) as u8, (colour >> 8) as u8, colour as u8),
                                perceptual_roughness: 0.85,
                                ..default()
                            })
                        })
                        .clone();
                    c.spawn((
                        Mesh3d(cube.clone()),
                        MeshMaterial3d(paint),
                        Transform::from_translation(at).with_scale(size),
                    ));
                }
            });
        }
    }
}

/// Where crate `n` (counted in the order it is carried) is this frame.
fn place(
    feed: &Feed,
    plan: &Plan,
    n: usize,
    right: &Query<(&crate::activity::Grip, &GlobalTransform)>,
    left: &Query<(&crate::household_goods::LeftHouseholdGrip, &GlobalTransform)>,
) -> Transform {
    let stage = plan.stage();
    let ground = |mut p: Vec3| {
        if plan.outdoor {
            let base = crate::ground_walker(feed, Vec3::new(p.x, plan.origin.y, p.z)).y;
            p.y += base - plan.origin.y;
        }
        p
    };
    // Square to the lane, long side across it.
    let square = Quat::from_mat3(&Mat3::from_cols(plan.across(), Vec3::Y, -plan.along));
    let stacked = |far: bool, k: usize| {
        let slot = if far { k } else { CRATES - 1 - k };
        // Nobody stacks dead square.
        let skew = (mix(plan.a, plan.b, plan.start ^ (k as u64 + 900 * far as u64)) % 100) as f32 / 100. - 0.5;
        Transform::from_translation(ground(plan.slot(far, slot)))
            .with_rotation(Quat::from_rotation_y(skew * 0.16) * square)
    };
    let (k, held) = match stage {
        Stage::Talk | Stage::Gather(_) => return stacked(false, n),
        Stage::Done(_) => return stacked(true, n),
        Stage::Grip(k, _) => (k, 0.),
        Stage::Lift(k, f) => (k, ss(0., 0.8, f)),
        Stage::Carry(k, _) | Stage::Slip(k, _) => (k, 1.),
        Stage::Set(k, f) => (k, 1. - ss(0.1, 0.7, f)),
        Stage::Rest(k, _) | Stage::Back(k, _) => (k + 1, -1.),
    };
    if n != k || held < 0. {
        return stacked(n < k, n);
    }
    let rest = stacked(matches!(stage, Stage::Set(..)), n);
    // The hand each carrier holds with: the lower-numbered one's right,
    // the other's left.
    let fallback = |i: usize| {
        plan.stand(plan.origin, i, stage).map_or(plan.origin, |(at, ..)| ground(at))
            - plan.across() * (plan.side(i) * 0.3)
            + Vec3::Y * 0.78
    };
    let hand_a = right.iter().find(|(g, _)| g.0 == plan.a).map_or_else(|| fallback(plan.a), |(_, t)| t.translation());
    let hand_b = left.iter().find(|(g, _)| g.0 == plan.b).map_or_else(|| fallback(plan.b), |(_, t)| t.translation());
    let mut ends = [hand_a, hand_b];
    if let Stage::Slip(k, t) = stage {
        // The end that got away falls, lands on its corner and bounces
        // once; the other end hangs from the hand still on it.
        let which = usize::from(plan.fumbler(k) == plan.b);
        let floor = ground(Vec3::new(ends[which].x, plan.origin.y, ends[which].z)).y + HIGH * 0.55;
        let from = fallback([plan.a, plan.b][which]).y;
        let fall = (from - 4.9 * t * t).max(floor);
        let landed = ((from - floor) / 4.9).sqrt();
        let bounce = if t > landed { 0.07 * ((t - landed) * 9.).sin().max(0.) * (-(t - landed) * 5.).exp() } else { 0. };
        let back = ss(SLIP - 0.75, SLIP, t);
        ends[which].y = (fall + bounce) * (1. - back) + ends[which].y * back;
    }
    let mid = (ends[0] + ends[1]) / 2. - Vec3::Y * (HIGH * 0.22 + 0.06);
    // a is on the lane's left (+across), b on its right.
    let x = (ends[0] - ends[1]).normalize_or(plan.across());
    let z = -plan.along;
    let y = z.cross(x).normalize_or(Vec3::Y);
    let hung = Transform::from_translation(mid).with_rotation(Quat::from_mat3(&Mat3::from_cols(x, y, y.cross(x) * -1.)));
    Transform {
        translation: rest.translation.lerp(hung.translation, held),
        rotation: rest.rotation.slerp(hung.rotation, held),
        scale: Vec3::ONE,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn job(clock: f32) -> Plan {
        Plan { a: 3, b: 9, start: 5060, origin: Vec3::ZERO, along: Vec3::X, reach: 3.6, clock, outdoor: false }
    }

    #[test]
    fn a_job_runs_from_talk_through_every_crate_to_done() {
        assert_eq!(job(2.).stage(), Stage::Talk);
        let mut seen = [false; CRATES];
        let (mut slipped, mut t) = (0, 0.);
        let mut last = 0;
        while t < 400. {
            match job(t).stage() {
                Stage::Carry(k, f) => {
                    assert!((0. ..=1.).contains(&f));
                    assert!(k >= last, "carries go in order");
                    last = k;
                    seen[k] = true;
                }
                Stage::Slip(..) => slipped += 1,
                _ => {}
            }
            t += 0.05;
        }
        assert!(seen.iter().all(|&s| s));
        assert!(slipped > 0, "a handle gets away at least once");
        assert!(matches!(job(400.).stage(), Stage::Done(_)));
        // The whole job fits the half hour at story pace.
        let done = (0..4000).map(|s| s as f32 * 0.1).find(|&t| matches!(job(t).stage(), Stage::Done(_))).unwrap();
        assert!(done < 175., "done after {done} s");
    }

    #[test]
    fn carriers_keep_either_side_of_the_crate_and_move_without_jumps() {
        let feed_free = |plan: &Plan, i: usize, stage: Stage| match stage {
            Stage::Talk | Stage::Gather(_) => None,
            s => plan.stand(Vec3::ZERO, i, s).map(|at| at.0),
        };
        let mut before: Option<(Vec3, Vec3)> = None;
        let mut t = TALK + GATHER + 0.01;
        while t < 200. {
            let plan = job(t);
            let stage = plan.stage();
            if let (Some(a), Some(b)) = (feed_free(&plan, 3, stage), feed_free(&plan, 9, stage)) {
                assert!((a.distance(b) - 2. * ASIDE).abs() < 0.01, "{stage:?}");
                if let Some((pa, pb)) = before {
                    assert!(a.distance(pa) < 0.2 && b.distance(pb) < 0.2, "jump at {t}: {stage:?}");
                }
                before = Some((a, b));
            }
            t += 0.05;
        }
    }

    #[test]
    fn the_stack_empties_at_one_end_and_fills_at_the_other() {
        let plan = job(0.);
        let (first, _) = plan.ends(0);
        let (_, last) = plan.ends(CRATES - 1);
        // The first crate taken is the top of the near stack; the last one
        // set down is the top of the far stack.
        assert!(first.y > plan.ends(CRATES - 1).0.y);
        assert!(last.y > plan.ends(0).1.y);
        assert!(last.x >= plan.reach);
    }

    #[test]
    fn a_low_handle_bends_the_back_and_a_high_one_barely() {
        assert!(bend(handle(HIGH / 2.).y) > 0.5);
        assert!(bend(handle(2.5 * HIGH).y) < bend(handle(HIGH / 2.).y));
    }
}
