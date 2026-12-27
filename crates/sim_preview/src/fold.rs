//! A basket of blankets, folded between two people.
//!
//! A hand that is lent becomes a stack of crates to shift when the room
//! has a clear lane for it (`haul`). Most rooms have not: a hall at
//! dinner, a kitchen, a shop with its tables out. There the same half
//! hour is the other job that wants two: a basket of blankets off the
//! line, and nowhere needed but the floor the pair is standing on.
//!
//! A blanket is: bend to the basket and take two corners each, step back
//! until it is off the floor, snap the dust out of it, bring the long
//! edges together, walk in and give your corners to the other, stoop for
//! the fold hanging between you, step back, walk in again, and the one
//! left holding it lays it on the pile.
//!
//! Bringing the edges together is where it goes wrong. Each of the two
//! folds toward their own strong hand, and facing one another those are
//! opposite sides: the blanket comes out as a propeller, they look at it,
//! and one of them turns theirs round. Or a corner gets away at the snap
//! and that end goes to the floor.
//!
//! Nothing here is stored in the island. The pair, the line they stand on
//! and how far along they are follow from who is helping whom and since
//! when, as in `haul`.
use crate::bridge::*;
use crate::haul::{mix, ss};
use crate::labour::{self, Acted};
use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::NoFrustumCulling;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use sim_core::Act;
use std::collections::HashMap;
use std::sync::Mutex;

/// Blankets in the basket.
pub const CLOTHS: usize = 4;
/// A blanket: its length between the two folders and its width between
/// one folder's hands.
const LONG: f32 = 1.6;
const WIDE: f32 = 0.84;
/// Seconds the two stand and talk before anyone bends to anything (as
/// `haul`), and seconds to step up to the basket.
const TALK: f32 = 11.;
const GATHER: f32 = 2.6;
const TAKE: f32 = 1.3;
const OPEN: f32 = 1.6;
const SHAKE: f32 = 2.4;
const HALVE: f32 = 1.5;
const MEET: f32 = 1.5;
const PASS: f32 = 0.9;
const PICK: f32 = 1.2;
const OPEN2: f32 = 1.3;
const MEET2: f32 = 1.5;
const STACK: f32 = 1.7;
const REST: f32 = 1.2;
/// A corner that got away: the fall, the look, the stoop and up again.
const DROP: f32 = 3.4;
/// Folded opposite ways: the fold, the look, undoing it and doing it the
/// other way.
const WRONG: f32 = 1.3;
const LOOK: f32 = 1.5;
const UNDO: f32 = 0.9;
const PUZZLE: f32 = WRONG + LOOK + UNDO + HALVE;
/// Metres from the basket each stands: stooped over it, with the blanket
/// open, giving up their corners, and with half of it open.
const NEAR: f32 = 0.78;
const FAR: f32 = 1.1;
const IN: f32 = 0.52;
const HALF: f32 = 1.08;
/// Real seconds one island minute lasts while stories play.
const SECONDS_A_MINUTE: f64 = 6.;
/// An arm's length and the height of the shoulders in arm lengths, as
/// `labour` has them.
const ARM: f32 = 0.52;
const SHOULDERS: f32 = 2.39;
/// Hands as far apart as the blanket is wide, in arm lengths, and where
/// they hold it: out in front at the chest, or up to keep it off the floor.
const SPREAD: f32 = WIDE / 2. / ARM;
const CHEST: f32 = -0.3;
const HIGH: f32 = 0.25;
const FRONT: f32 = 0.72;
const LOOSE: Vec3 = Vec3::new(0.42, -0.92, 0.04);
/// The basket, and the upturned crate the folded ones go on.
const BASKET: Vec3 = Vec3::new(0.6, 0.34, 0.44);
const STAND: Vec3 = Vec3::new(0.5, 0.34, 0.4);
const SLAB: Vec3 = Vec3::new(0.42, 0.062, 0.3);

/// What goes wrong with a blanket.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gag {
    /// A corner gets away at the snap.
    Drop,
    /// The two fold it opposite ways.
    Twist,
}

/// Where a job has got to. A fraction runs 0 to 1 through its step; the
/// two mishaps count seconds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Stage {
    Talk,
    Gather(f32),
    Take(usize, f32),
    Open(usize, f32),
    Shake(usize, f32),
    Drop(usize, f32),
    Halve(usize, f32),
    Puzzle(usize, f32),
    Meet(usize, f32),
    Pass(usize, f32),
    Pick(usize, f32),
    Open2(usize, f32),
    Meet2(usize, f32),
    Stack(usize, f32),
    Rest(usize, f32),
    /// The basket is empty; seconds since.
    Done(f32),
}

/// One pair's job: who, where the basket stands, and the line across it
/// from the lower-numbered folder to the other.
#[derive(Clone, Copy, Debug)]
pub struct Plan {
    pub a: usize,
    pub b: usize,
    pub start: u64,
    centre: Vec3,
    along: Vec3,
    /// Which side of the line the pile is on: +1 is `across`.
    pile: f32,
    /// Seconds since the offer was taken.
    pub clock: f32,
    outdoor: bool,
}

#[derive(Clone, Copy)]
struct Line {
    centre: Vec3,
    along: Vec3,
    pile: f32,
    began: f64,
}

static LINES: Mutex<Option<HashMap<(usize, usize, u64), Option<Line>>>> = Mutex::new(None);
static HELD: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(f32::NAN.to_bits());

/// Hold every job at this many seconds in, for a still; not a number lets
/// them run.
#[allow(dead_code)]
pub(crate) fn hold(seconds: f32) {
    HELD.store(seconds.to_bits(), std::sync::atomic::Ordering::Relaxed);
}

/// A clear line on the floor through where the two stand: room for the
/// open blanket and a folder at each end of it.
fn lay(feed: &Feed, a: usize, b: usize) -> Option<(Vec3, Vec3, f32)> {
    let (d, poses) = (&feed.data, &feed.view.poses);
    let room = poses[a].room;
    let r = &d.rooms[room];
    // Nobody folds the washing in an open boat.
    if r.key.starts_with("sea-") {
        return None;
    }
    let spot = |k: usize| {
        poses[k]
            .spot
            .filter(|_| poses[k].room == room)
            .map_or_else(|| crate::scene::world(d.anchor(room)), |(_, at)| at)
    };
    let (from, to) = (spot(a), spot(b));
    let floor = crate::screening::clear_floor(d, room);
    let yard = (r.key == sim_core::HALL_YARD)
        .then(|| (crate::scene::facing(d, room).inverse(), crate::scene::center(r)));
    let others: Vec<(Vec3, f32)> = (0..poses.len())
        .filter(|&k| k != a && k != b && poses[k].room == room && poses[k].act != Act::Travel)
        .map(|k| (spot(k), if d.people[k].machine.is_some() { 3.2 } else { 0.6 }))
        .collect();
    let clear = |at: Vec3| {
        floor(at)
            && others.iter().all(|(o, keep)| o.distance_squared(at) > keep * keep)
            && yard.is_none_or(|(turn, middle)| {
                let local = turn * (at - middle);
                !crate::hall_yard::blocked(f64::from(local.x), f64::from(local.z))
                    && local.x.abs() < r.width as f32 / 2. - 0.5
                    && local.z.abs() < r.depth as f32 / 2. - 0.5
            })
    };
    let base = (to - from).with_y(0.).try_normalize().map_or(0., |v| v.z.atan2(v.x));
    let middle = from.lerp(to, 0.5);
    for centre in [middle, from.lerp(to, 0.25), from.lerp(to, 0.75), from, to] {
        for k in 0..8 {
            // The way they already face each other first, then a turn
            // either way from it.
            let turn = (k + 1) / 2;
            let angle = base + turn as f32 * std::f32::consts::FRAC_PI_8 * if k % 2 == 0 { 1. } else { -1. };
            let along = Vec3::new(angle.cos(), 0., angle.sin());
            let across = Vec3::new(-along.z, 0., along.x);
            let open = (-5..=5).all(|s| {
                let on = centre + along * (s as f32 * 0.29);
                [-0.3, 0., 0.3].iter().all(|&side| clear(on + across * side))
            });
            if !open {
                continue;
            }
            let pile = [1., -1.]
                .into_iter()
                .find(|side| [0.45, 0.62, 0.85].iter().all(|&out| clear(centre + across * (side * out))))
                .unwrap_or(1.);
            return Some((centre, along, pile));
        }
    }
    None
}

/// The job this resident is half of, if their help has become one and
/// there was no lane for crates.
pub fn plan(feed: &Feed, i: usize) -> Option<Plan> {
    let j = crate::haul::partner(feed, i)?;
    if crate::plank::plan(feed, i).is_some() || crate::haul::plan(feed, i).is_some() {
        return None;
    }
    let (a, b) = (i.min(j), i.max(j));
    let start = feed.view.poses[a].start;
    let now = crate::tempo::seconds();
    if now == 0. {
        return None;
    }
    let mut lines = LINES.lock().ok()?;
    let lines = lines.get_or_insert_with(HashMap::new);
    if lines.len() > 512 {
        lines.clear();
    }
    let line = (*lines.entry((a, b, start)).or_insert_with(|| {
        let (centre, along, pile) = lay(feed, a, b)?;
        let elapsed = (feed.view.visual_time() - start as f64).max(0.) * SECONDS_A_MINUTE;
        let said = crate::panel::live_words(&feed.view, a).map_or(0, |(event, ..)| event.said.len());
        let talk = if said == 0 { 6. } else { said as f64 * crate::panel::LINE_SECONDS + 0.8 };
        Some(Line { centre, along, pile, began: now - elapsed + talk - f64::from(TALK) })
    }))?;
    let r = &feed.data.rooms[feed.view.poses[a].room];
    let mut plan = Plan {
        a,
        b,
        start,
        centre: line.centre,
        along: line.along,
        pile: line.pile,
        clock: (now - line.began).max(0.) as f32,
        outdoor: r.outdoor || r.building == "outside",
    };
    let held = f32::from_bits(HELD.load(std::sync::atomic::Ordering::Relaxed));
    if !held.is_nan() {
        plan.clock = if held >= 1000. { plan.first_slip().unwrap_or(0.) + held - 1000. } else { held };
    }
    Some(plan)
}

/// The camera has just cut to this pair to hear what they say, which takes
/// `talk` seconds: the job begins when the words end (as `haul::open`).
pub(crate) fn open(feed: &Feed, i: usize, talk: f64) {
    let Some(plan) = plan(feed, i) else { return };
    if let Ok(mut lines) = LINES.lock()
        && let Some(Some(line)) = lines.as_mut().and_then(|l| l.get_mut(&(plan.a, plan.b, plan.start)))
    {
        line.began = crate::tempo::seconds() + talk - f64::from(TALK);
    }
}

impl Plan {
    /// The right hand of the lower-numbered folder; the pile and the
    /// folded half of a blanket are reckoned from it.
    fn across(&self) -> Vec3 {
        Vec3::new(-self.along.z, 0., self.along.x)
    }

    /// What goes wrong with blanket `k`: one of the first two for
    /// certain, and now and then another.
    pub fn gag(&self, k: usize) -> Option<Gag> {
        let kind = |salt: u64| if mix(self.a, self.b, self.start ^ salt) % 2 == 0 { Gag::Twist } else { Gag::Drop };
        let sure = (mix(self.a, self.b, self.start) % 2) as usize;
        if k == sure {
            Some(kind(7))
        } else if k > sure && mix(self.a, self.b, self.start ^ (k as u64 + 77)) % 4 == 0 {
            Some(kind(k as u64 + 131))
        } else {
            None
        }
    }

    /// Whose hand it was.
    pub fn fumbler(&self, k: usize) -> usize {
        if mix(self.a, self.b, self.start ^ (k as u64 * 31 + 5)) % 2 == 0 { self.a } else { self.b }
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
        for k in 0..CLOTHS {
            let gag = self.gag(k);
            let steps: [(f32, fn(usize, f32) -> Stage, bool); 12] = [
                (TAKE, Stage::Take, true),
                (OPEN, Stage::Open, true),
                (SHAKE, Stage::Shake, true),
                (if gag == Some(Gag::Drop) { DROP } else { 0. }, Stage::Drop, false),
                (if gag == Some(Gag::Twist) { 0. } else { HALVE }, Stage::Halve, true),
                (if gag == Some(Gag::Twist) { PUZZLE } else { 0. }, Stage::Puzzle, false),
                (MEET, Stage::Meet, true),
                (PASS, Stage::Pass, true),
                (PICK, Stage::Pick, true),
                (OPEN2, Stage::Open2, true),
                (MEET2, Stage::Meet2, true),
                (STACK, Stage::Stack, true),
            ];
            for (span, make, fraction) in steps {
                if t < span {
                    return make(k, if fraction { t / span } else { t });
                }
                t -= span;
            }
            if k + 1 < CLOTHS {
                if t < REST {
                    return Stage::Rest(k, t / REST);
                }
                t -= REST;
            }
        }
        Stage::Done(t)
    }

    /// Seconds into the job at which something first goes wrong.
    pub fn first_slip(&self) -> Option<f32> {
        (0..4000)
            .map(|s| s as f32 * 0.1)
            .find(|&t| matches!(Plan { clock: t, ..*self }.stage(), Stage::Drop(..) | Stage::Puzzle(..)))
    }

    /// Whether there is still something to fold.
    pub fn unfinished(&self) -> bool {
        !matches!(self.stage(), Stage::Done(_))
    }

    /// Where the camera looks: the middle of the blanket.
    pub fn middle(&self) -> Vec3 {
        self.centre
    }

    /// The way to stand off to watch them: square to the blanket, on the
    /// side the pile is not.
    pub fn broadside(&self) -> Vec3 {
        self.across() * -self.pile
    }

    /// The way this folder faces: at the other one.
    fn facing(&self, i: usize) -> Vec3 {
        if i == self.a { self.along } else { -self.along }
    }

    /// Where the pile's crate stands.
    fn stand_at(&self) -> Vec3 {
        self.centre + self.across() * (self.pile * 0.66) + self.along * 0.3
    }

    /// Metres from the basket this folder stands.
    fn out(&self, i: usize, stage: Stage) -> f32 {
        let first = i == self.a;
        match stage {
            Stage::Done(t) if !first => IN + (NEAR - IN) * ss(0., 1., t),
            Stage::Talk | Stage::Gather(_) | Stage::Take(..) | Stage::Done(_) => NEAR,
            Stage::Open(_, f) => NEAR + (FAR - NEAR) * ss(0.15, 1., f),
            Stage::Shake(..) | Stage::Drop(..) | Stage::Halve(..) | Stage::Puzzle(..) => FAR,
            Stage::Meet(_, f) => FAR + (IN - FAR) * ss(0., 0.9, f),
            Stage::Pass(..) | Stage::Pick(..) => IN,
            Stage::Open2(_, f) if first => IN + (HALF - IN) * ss(0.1, 1., f),
            Stage::Meet2(_, f) if first => HALF + (IN - HALF) * ss(0., 0.55, f),
            Stage::Open2(..) | Stage::Meet2(..) => IN,
            Stage::Stack(_, f) if first => IN + (NEAR - IN) * ss(0., 0.5, f),
            Stage::Stack(..) => IN,
            Stage::Rest(..) if first => NEAR,
            Stage::Rest(_, f) => IN + (NEAR - IN) * ss(0., 0.8, f),
        }
    }

    /// Where on the floor this folder is, the way they face and whether
    /// their feet are moving.
    fn stand(&self, own: Vec3, i: usize, stage: Stage) -> Option<(Vec3, Vec3, bool)> {
        let face = self.facing(i);
        let at = |out: f32| self.centre - face * out;
        Some(match stage {
            Stage::Talk => return None,
            Stage::Gather(f) => {
                let to = at(NEAR);
                let on = own.lerp(to, ss(0., 1., f));
                let toward = (to - own).with_y(0.).try_normalize().unwrap_or(face);
                if f > 0.85 || own.distance(to) < 0.25 { (on, face, false) } else { (on, toward, true) }
            }
            Stage::Stack(_, f) if i == self.b => {
                // Round to the pile and back.
                let pile = (self.stand_at() - at(IN)).with_y(0.).normalize_or(face);
                let turn = ss(0.05, 0.35, f) * (1. - ss(0.85, 1., f));
                (at(IN), face.lerp(pile, turn).normalize_or(face), false)
            }
            _ => {
                let out = self.out(i, stage);
                let moving = (self.out(i, self.shifted(0.12)) - out).abs() > 0.012;
                (at(out), face, moving)
            }
        })
    }

    /// The stage a moment from now, for telling whether feet are moving.
    fn shifted(&self, by: f32) -> Stage {
        Plan { clock: self.clock + by, ..*self }.stage()
    }

    /// Which side this folder folds toward, as a sign on their own right
    /// hand: the proper way lands both on `across`.
    fn proper(&self, i: usize) -> f32 {
        if i == self.a { 1. } else { -1. }
    }

    /// How far this folder has brought the long edges together, as a
    /// signed share: +1 is folded all the way onto their own right hand.
    fn fold(&self, i: usize, stage: Stage) -> f32 {
        let proper = self.proper(i);
        match stage {
            Stage::Talk | Stage::Gather(_) | Stage::Take(..) | Stage::Open(..) | Stage::Shake(..) | Stage::Drop(..) => 0.,
            Stage::Halve(_, f) => proper * ss(0., 0.7, f),
            Stage::Puzzle(k, t) => {
                if self.fumbler(k) != i {
                    proper * ss(0., 0.7 * WRONG, t)
                } else if t < WRONG + LOOK {
                    -proper * ss(0., 0.7 * WRONG, t)
                } else if t < WRONG + LOOK + UNDO {
                    -proper * (1. - ss(0., 0.85, (t - WRONG - LOOK) / UNDO))
                } else {
                    proper * ss(0., 0.7, (t - WRONG - LOOK - UNDO) / HALVE)
                }
            }
            _ => proper,
        }
    }

    /// How far the hand that carried the edge over has slid back along it
    /// to the fold.
    fn slide(&self, i: usize, stage: Stage) -> f32 {
        match stage {
            Stage::Halve(_, f) => ss(0.75, 1., f),
            Stage::Puzzle(k, t) if self.fumbler(k) == i => ss(0.75, 1., (t - WRONG - LOOK - UNDO) / HALVE),
            Stage::Puzzle(_, t) => ss(0.75 * WRONG, WRONG, t),
            _ if self.fold(i, stage).abs() > 0.99 => 1.,
            _ => 0.,
        }
    }

    /// How far down the corner that got away is: 0 held, 1 on the floor.
    fn fallen(&self, stage: Stage) -> f32 {
        match stage {
            Stage::Drop(_, t) => ss(0., 0.4, t) * (1. - ss(2.15, 2.95, t)),
            _ => 0.,
        }
    }

    /// The back's bend and the two hands of this folder, as places in arm
    /// lengths from between the shoulders, x to their right.
    fn hands(&self, i: usize, stage: Stage) -> Option<(f32, Vec3, Vec3)> {
        let first = i == self.a;
        let spread = |y: f32, z: f32| (Vec3::new(-SPREAD, y, z), Vec3::new(SPREAD, y, z));
        // Hands on a blanket with its edges brought together.
        let folded = |y: f32, z: f32| {
            let g = self.fold(i, stage);
            let (side, share) = (if g < 0. { -1. } else { 1. }, g.abs());
            let turn = std::f32::consts::PI * share;
            let over = Vec3::new(-side * SPREAD * turn.cos(), y + SPREAD * 0.85 * turn.sin(), z);
            let fixed = Vec3::new(side * SPREAD, y, z);
            let moving = over.lerp(Vec3::new(0., y, z), self.slide(i, stage));
            if side > 0. { (moving, fixed) } else { (fixed, moving) }
        };
        // The bent back carries the hands the rest of the way to the basket.
        let low = Vec3::new(0.2, 0.46 / ARM - SHOULDERS, 0.55);
        let down = (Vec3::new(-low.x, low.y, low.z), low);
        let loose = (Vec3::new(-LOOSE.x, LOOSE.y, LOOSE.z), LOOSE);
        let mix2 = |from: (Vec3, Vec3), to: (Vec3, Vec3), f: f32| (from.0.lerp(to.0, f), from.1.lerp(to.1, f));
        let bend = |drop: f32| ((-drop - 0.9) * 0.62).clamp(0., 1.15);
        let (stoop, (left, right)) = match stage {
            Stage::Talk | Stage::Gather(_) | Stage::Done(_) => return None,
            Stage::Take(_, f) => {
                let e = ss(0., 0.7, f);
                (bend(low.y) * e, mix2(loose, down, e))
            }
            Stage::Open(_, f) => {
                let e = ss(0., 0.9, f);
                (bend(low.y) * (1. - e), mix2(down, spread(CHEST, FRONT), e))
            }
            Stage::Shake(_, f) => {
                // Three snaps, the second folder a beat behind the first.
                let beat = (f * 3. - if first { 0. } else { 0.18 }).clamp(0., 3.).fract();
                let up = (beat * std::f32::consts::TAU).sin() * if beat < 0.5 { 0.42 } else { 0.2 } * (1. - ss(0.9, 1., f));
                (0., spread(CHEST + up, FRONT - 0.06 * up))
            }
            Stage::Drop(k, t) => {
                let held = spread(CHEST, FRONT);
                if self.fumbler(k) != i {
                    (0., held)
                } else {
                    // The hand that lost it goes after it and brings it up.
                    let reach = ss(0.9, 1.9, t) * (1. - ss(2.15, 2.95, t));
                    let floor = Vec3::new(0.45, -2.15, 0.7);
                    let stoop = bend(floor.y) * 0.8 * reach;
                    let start = (t.min(0.5) * 2. * std::f32::consts::PI).sin();
                    let flinch = Vec3::new(SPREAD, CHEST + 0.3 * start, FRONT);
                    let hand = flinch.lerp(floor, reach);
                    // It was the right hand's corner for one and the left
                    // for the other, so it is the same edge of the blanket.
                    if first { (stoop, (held.0, hand)) } else { (stoop, (Vec3::new(-hand.x, hand.y, hand.z), held.1)) }
                }
            }
            Stage::Halve(..) => (0., folded(CHEST, FRONT)),
            Stage::Puzzle(_, t) => {
                // They both look down at it.
                let look = ss(WRONG, WRONG + 0.4, t) * (1. - ss(WRONG + LOOK - 0.3, WRONG + LOOK, t));
                (0.16 * look, folded(CHEST - 0.1 * look, FRONT))
            }
            Stage::Meet(_, f) => {
                let e = ss(0., 0.8, f);
                (0., folded(CHEST + (HIGH - CHEST) * e, FRONT - 0.1 * e))
            }
            Stage::Pass(_, f) => {
                let held = folded(HIGH, FRONT - 0.1);
                if first {
                    let give = ss(0., 0.45, f);
                    let gone = ss(0.6, 1., f);
                    let out = (held.0 + Vec3::Z * 0.3 * give, held.1 + Vec3::Z * 0.3 * give);
                    (0., mix2(out, loose, gone))
                } else {
                    // The other's hands come out to meet them.
                    let take = 0.3 * ss(0., 0.45, f) * (1. - ss(0.6, 1., f));
                    (0., (held.0 + Vec3::Z * take, held.1 + Vec3::Z * take))
                }
            }
            Stage::Pick(_, f) => {
                if first {
                    let e = ss(0., 0.65, f);
                    let to = self.fold_line();
                    (bend(to.0.y) * 0.85 * e, mix2(loose, to, e))
                } else {
                    (0., folded(HIGH, FRONT - 0.1))
                }
            }
            Stage::Open2(_, f) => {
                if first {
                    let e = ss(0., 0.9, f);
                    let from = self.fold_line();
                    (bend(from.0.y) * 0.85 * (1. - e), mix2(from, folded(CHEST, FRONT), e))
                } else {
                    let e = ss(0., 0.9, f);
                    (0., folded(HIGH + (CHEST - HIGH) * e, FRONT - 0.1 * (1. - e)))
                }
            }
            Stage::Meet2(_, f) => {
                let e = ss(0., 0.5, f);
                let held = folded(CHEST + (HIGH - CHEST) * e, FRONT - 0.1 * e);
                if first {
                    let give = ss(0.48, 0.66, f);
                    let gone = ss(0.7, 1., f);
                    let out = (held.0 + Vec3::Z * 0.3 * give, held.1 + Vec3::Z * 0.3 * give);
                    (0., mix2(out, loose, gone))
                } else {
                    let take = 0.3 * ss(0.48, 0.66, f) * (1. - ss(0.7, 1., f));
                    (0., (held.0 + Vec3::Z * take, held.1 + Vec3::Z * take))
                }
            }
            Stage::Stack(k, f) => {
                if first {
                    return None;
                }
                // Down onto the pile, pat it, and up.
                let (e, away) = (ss(0.3, 0.7, f), ss(0.82, 1., f));
                let top = (STAND.y + SLAB.y * (k as f32 + 1.) + 0.08) / ARM - SHOULDERS;
                let on = (Vec3::new(-0.3, top, 0.9), Vec3::new(0.3, top, 0.9));
                let carried = folded(HIGH - 0.25 * ss(0., 0.25, f), FRONT - 0.1);
                (bend(top) * 0.8 * e * (1. - away), mix2(mix2(carried, on, e), loose, away))
            }
            Stage::Rest(k, f) => {
                let on = ss(0., 0.3, f) * (1. - ss(0.75, 1., f));
                // One shakes out their arms, the other wipes their brow.
                let other = if (i + k) % 2 == 0 { Vec3::new(-0.26, -0.72, -0.1) } else { Vec3::new(-0.12, 0.28, 0.22) };
                (0., (loose.0.lerp(other, on), loose.1))
            }
        };
        Some((stoop, left, right))
    }

    /// The hands of the first folder on the fold hanging from the
    /// second's: under those hands, half a blanket down.
    fn fold_line(&self) -> (Vec3, Vec3) {
        let y = HIGH - (LONG / 2. - 0.04) / ARM;
        // As far out as an arm goes: the fold swings to the hand that takes it.
        let z = 0.9;
        (Vec3::new(0., y, z), Vec3::new(SPREAD, y, z))
    }
}

/// Where a folder stands, the heading in the kernel's convention and
/// whether they are walking (`activity::station`).
pub fn stand(feed: &Feed, i: usize) -> Option<(Vec3, f64, bool)> {
    let plan = plan(feed, i)?;
    let (at, toward, moving) = place(feed, &plan, i, plan.stage())?;
    Some((at, f64::from(toward.z.atan2(toward.x)), moving))
}

fn place(feed: &Feed, plan: &Plan, i: usize, stage: Stage) -> Option<(Vec3, Vec3, bool)> {
    let poses = &feed.view.poses;
    let own = poses[i].spot.filter(|_| poses[i].room == poses[plan.a].room).map_or(plan.centre, |s| s.1);
    let (mut at, toward, moving) = plan.stand(own, i, stage)?;
    if plan.outdoor {
        at = crate::ground_walker(feed, at);
    }
    Some((at, toward, moving))
}

/// What a folder's back and arms are doing this frame (`labour`).
pub fn body(feed: &Feed, i: usize) -> Option<Acted> {
    if crate::tumble::busy(feed, i) {
        return None;
    }
    let plan = plan(feed, i)?;
    let (stoop, left, right) = plan.hands(i, plan.stage())?;
    Some(labour::posed(stoop, 0., left, right))
}

/// What the pair is doing, in a line for under the picture.
pub fn caption(feed: &Feed, i: usize) -> Option<String> {
    let plan = plan(feed, i)?;
    let first = |who: usize| feed.data.people[who].name.split_whitespace().next().unwrap_or("").to_owned();
    let (a, b) = (first(plan.a), first(plan.b));
    Some(match plan.stage() {
        Stage::Talk => return None,
        Stage::Gather(_) => format!("{a} and {b} go to the basket."),
        Stage::Drop(k, _) => format!("{} let a corner go.", first(plan.fumbler(k))),
        Stage::Puzzle(k, t) if t > WRONG + LOOK => format!("{} turns theirs round.", first(plan.fumbler(k))),
        Stage::Puzzle(..) => format!("{a} and {b} have folded it opposite ways."),
        Stage::Rest(k, _) => format!("{} folded, {} to go.", count(k + 1), count(CLOTHS - k - 1).to_lowercase()),
        Stage::Done(_) => format!("{a} and {b} have the basket folded."),
        _ => format!("{a} and {b} fold the blankets between them."),
    })
}

fn count(n: usize) -> &'static str {
    ["None", "One", "Two", "Three", "Four"].get(n).copied().unwrap_or("Some")
}

/// A thing of one pair's job.
#[derive(Component)]
pub struct Linen {
    key: (usize, usize, u64),
    what: What,
}

#[derive(Clone, Copy, PartialEq)]
enum What {
    /// The basket or the crate: put down once.
    Fixed,
    /// A blanket still in the basket.
    Lump(usize),
    /// A folded one on the pile.
    Slab(usize),
    /// The one in their hands.
    Sheet,
}

const WICKER: u32 = 0xb9945a;
const RIM: u32 = 0x8a6a3c;
const WOOD: u32 = 0xb48a56;
const BAND: u32 = 0x6f5234;
/// Indigo, madder, undyed and moss.
const DYES: [u32; CLOTHS] = [0x3d5a80, 0xb5533c, 0xe6dabd, 0x6b8f5e];
/// Squares along the sheet and across it.
const ALONG: usize = 16;
const ACROSS: usize = 6;

fn paint(colour: u32) -> Color {
    Color::srgb_u8((colour >> 16) as u8, (colour >> 8) as u8, colour as u8)
}

/// The sheet in the hands: its two ends (each the middle of a folder's
/// grip), how long it is now, and how each end is folded.
struct Sheet {
    ends: [Vec3; 2],
    length: f32,
    folds: [f32; 2],
    /// A snap running down it: where its crest is, 0 to 1, and how high.
    wave: (f32, f32),
    /// The corner that got away: which end, and how far it has fallen.
    fallen: (usize, f32),
    floor: f32,
}

impl Sheet {
    /// A point of the sheet: `u` from the first folder to the second, `x`
    /// metres toward `across` from its middle line.
    fn at(&self, across: Vec3, u: f32, x: f32) -> Vec3 {
        let chord = self.ends[0].distance(self.ends[1]);
        let sag = (self.length * self.length - chord * chord).max(0.).sqrt() / 2.;
        let mut on = self.ends[0].lerp(self.ends[1], u);
        on.y -= sag * 4. * u * (1. - u);
        let crest = (1. - ((u - self.wave.0) / 0.22).abs()).max(0.);
        on.y += self.wave.1 * crest * crest * (3. - 2. * crest) * (4. * u * (1. - u)).sqrt();
        // Slack cloth draws in toward its middle.
        let slack = (sag / (self.length * 0.5)).min(1.);
        let mut x = x * (1. - 0.16 * (std::f32::consts::PI * u).sin() * (0.4 + 0.6 * slack));
        let g = self.folds[0] + (self.folds[1] - self.folds[0]) * ss(0.12, 0.88, u);
        let mut lift = 0.;
        if g * x < 0. {
            // This half goes over onto the other.
            let turn = std::f32::consts::PI * g.abs();
            lift = x.abs() * turn.sin() + 0.014 * g.abs();
            x *= turn.cos();
        }
        let (end, fell) = self.fallen;
        if fell > 0. {
            let near = if end == 0 { 1. - u } else { u };
            let share = fell * near.powf(1.6) * (x / (WIDE / 2.)).clamp(0., 1.);
            on.y -= share * (on.y - self.floor - 0.03);
            x *= 1. - 0.45 * share;
        }
        let mut at = on + across * x + Vec3::Y * lift;
        at.y = at.y.max(self.floor + 0.025 + lift.min(0.02));
        at
    }

    fn points(&self, across: Vec3) -> Vec<[f32; 3]> {
        let mut points = Vec::with_capacity((ALONG + 1) * (ACROSS + 1));
        for row in 0..=ALONG {
            for col in 0..=ACROSS {
                let x = (col as f32 / ACROSS as f32 - 0.5) * WIDE;
                points.push(self.at(across, row as f32 / ALONG as f32, x).to_array());
            }
        }
        points
    }
}

fn sheet_mesh() -> Mesh {
    let mut indices = Vec::with_capacity(ALONG * ACROSS * 6);
    let mut colours = Vec::with_capacity((ALONG + 1) * (ACROSS + 1));
    for row in 0..=ALONG {
        // Two woven stripes toward each end.
        let stripe = matches!(row, 2 | 4) || matches!(ALONG - row, 2 | 4);
        let shade = if stripe { 0.5 } else { 1. };
        for _ in 0..=ACROSS {
            colours.push([shade, shade, shade, 1.]);
        }
    }
    for row in 0..ALONG {
        for col in 0..ACROSS {
            let i = (row * (ACROSS + 1) + col) as u32;
            let down = i + ACROSS as u32 + 1;
            indices.extend_from_slice(&[i, down, i + 1, i + 1, down, down + 1]);
        }
    }
    let flat = vec![[0., 0., 0.]; (ALONG + 1) * (ACROSS + 1)];
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, flat.clone())
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0., 1., 0.]; flat.len()])
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colours)
        .with_inserted_indices(Indices::U32(indices))
}

/// The sheet between this pair's hands this frame, and which blanket it
/// is; none while it is in the basket or on the pile.
fn sheet(feed: &Feed, plan: &Plan, grips: &dyn Fn(usize) -> Option<Vec3>) -> Option<(usize, Sheet)> {
    let stage = plan.stage();
    let (k, phase) = match stage {
        Stage::Talk | Stage::Gather(_) | Stage::Rest(..) | Stage::Done(_) => return None,
        Stage::Take(k, f) => {
            if f < 0.7 {
                return None;
            }
            (k, 0)
        }
        Stage::Open(k, _) | Stage::Shake(k, _) | Stage::Drop(k, _) | Stage::Halve(k, _) | Stage::Puzzle(k, _) | Stage::Meet(k, _) | Stage::Pass(k, _) => (k, 0),
        Stage::Pick(k, _) | Stage::Open2(k, _) | Stage::Meet2(k, _) => (k, 1),
        Stage::Stack(k, f) => {
            if f > 0.62 {
                return None;
            }
            (k, 2)
        }
    };
    let floor = if plan.outdoor { crate::ground_walker(feed, plan.centre).y } else { plan.centre.y };
    // The middle of a folder's grip: on the line between the two, at the
    // height and reach of the hands, and moved by wherever the real hands
    // are from where they were sent.
    let grip = |i: usize| -> Option<Vec3> {
        let (at, toward, _) = place(feed, plan, i, stage)?;
        let (_, left, right) = plan.hands(i, stage)?;
        let world = |p: Vec3| {
            at + Vec3::new(-toward.z, 0., toward.x) * (p.x * ARM) + Vec3::Y * ((SHOULDERS + p.y) * ARM) + toward * (p.z * ARM)
        };
        let sent = left.lerp(right, 0.5);
        let mut line = world(Vec3::new(0., sent.y, sent.z));
        if let Some(real) = grips(i) {
            let off = real - world(sent);
            line += off.clamp_length_max(0.3);
        }
        // Keep it on the line between them.
        let aside = (line - plan.centre).dot(plan.across());
        Some(line - plan.across() * aside)
    };
    let second = grip(plan.b)?;
    let first = grip(plan.a);
    let folds = [plan.fold(plan.a, stage), -plan.fold(plan.b, stage)];
    let mut sheet = Sheet { ends: [second, second], length: LONG, folds, wave: (0., 0.), fallen: (0, 0.), floor };
    match (phase, stage) {
        (0, Stage::Pass(_, f)) => {
            // The first folder's corners go into the second's hands.
            let given = ss(0.3, 0.6, f);
            sheet.ends[0] = first.unwrap_or(second).lerp(second - plan.along * 0.02, given);
        }
        (0, _) => {
            sheet.ends[0] = first?;
            if let Stage::Shake(_, f) = stage {
                let beat = (f * 3.).clamp(0., 3.).fract();
                sheet.wave = (beat * 1.25, 0.2 * (1. - beat * 0.5));
            }
            if let Stage::Drop(k, _) = stage {
                sheet.fallen = (usize::from(plan.fumbler(k) == plan.b), plan.fallen(stage));
            }
        }
        (1, _) => {
            sheet.length = LONG / 2.;
            // Hanging doubled from the second's hands until the first has
            // hold of the fold.
            let hung = second - Vec3::Y * (sheet.length - 0.02) - plan.along * 0.03;
            let held = match stage {
                Stage::Pick(_, f) => ss(0.55, 0.8, f),
                Stage::Meet2(_, f) => 1. - ss(0.56, 0.7, f),
                _ => 1.,
            };
            sheet.ends[0] = if matches!(stage, Stage::Meet2(..)) {
                (second - plan.along * 0.02).lerp(first.unwrap_or(hung), held)
            } else {
                hung.lerp(first.unwrap_or(hung), held)
            };
            sheet.folds = [1., 1.];
        }
        _ => {
            // A quarter of it, hanging from the hands on the way to the pile.
            sheet.length = LONG / 4.;
            sheet.ends[0] = second - Vec3::Y * (sheet.length - 0.01) - plan.along * 0.02;
            sheet.folds = [1., 1.];
        }
    }
    Some((k, sheet))
}

/// How many are folded and on the pile, and how many are still in the
/// basket.
fn tally(stage: Stage) -> (usize, usize) {
    match stage {
        Stage::Talk | Stage::Gather(_) => (0, CLOTHS),
        Stage::Take(k, f) => (k, CLOTHS - k - usize::from(f >= 0.7)),
        Stage::Stack(k, f) => (k + usize::from(f > 0.62), CLOTHS - k - 1),
        Stage::Rest(k, _) => (k + 1, CLOTHS - k - 1),
        Stage::Done(_) => (CLOTHS, 0),
        Stage::Open(k, _)
        | Stage::Shake(k, _)
        | Stage::Drop(k, _)
        | Stage::Halve(k, _)
        | Stage::Puzzle(k, _)
        | Stage::Meet(k, _)
        | Stage::Pass(k, _)
        | Stage::Pick(k, _)
        | Stage::Open2(k, _)
        | Stage::Meet2(k, _) => (k, CLOTHS - k - 1),
    }
}

/// Draw each folding pair's basket, pile and the blanket in their hands.
pub fn linen(
    mut commands: Commands,
    feed: Res<Feed>,
    mut things: Query<(Entity, &Linen, &mut Transform, &mut Visibility, Option<&Mesh3d>, Option<&mut MeshMaterial3d<StandardMaterial>>)>,
    right: Query<(&crate::activity::Grip, &GlobalTransform)>,
    left: Query<(&crate::household_goods::LeftHouseholdGrip, &GlobalTransform)>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut stock: Local<Option<(Handle<Mesh>, Handle<Mesh>, HashMap<u32, Handle<StandardMaterial>>, Vec<Handle<StandardMaterial>>)>>,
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
    let grips = |i: usize| {
        let r = right.iter().find(|(g, _)| g.0 == i)?.1.translation();
        let l = left.iter().find(|(g, _)| g.0 == i)?.1.translation();
        Some(r.lerp(l, 0.5))
    };
    let (cube, ball, paints, cloths) = stock.get_or_insert_with(|| {
        let cloths = DYES
            .iter()
            .map(|&dye| {
                materials.add(StandardMaterial {
                    base_color: paint(dye),
                    perceptual_roughness: 0.95,
                    double_sided: true,
                    cull_mode: None,
                    ..default()
                })
            })
            .collect();
        (meshes.add(Cuboid::new(1., 1., 1.)), meshes.add(Sphere::new(0.5).mesh().ico(2).unwrap()), HashMap::new(), cloths)
    });
    let mut drawn: std::collections::HashSet<(usize, usize, u64)> = Default::default();
    for (entity, Linen { key, what }, mut tr, mut seen, mesh, material) in &mut things {
        let Some(plan) = jobs.get(key) else {
            commands.entity(entity).despawn();
            continue;
        };
        drawn.insert(*key);
        let (folded, left_in) = tally(plan.stage());
        match *what {
            What::Fixed => {}
            // The basket empties from the top.
            What::Lump(n) => *seen = if n < left_in { Visibility::Visible } else { Visibility::Hidden },
            What::Slab(n) => *seen = if n < folded { Visibility::Visible } else { Visibility::Hidden },
            What::Sheet => {
                let Some((k, sheet)) = sheet(&feed, plan, &grips) else {
                    *seen = Visibility::Hidden;
                    continue;
                };
                *seen = Visibility::Visible;
                *tr = Transform::IDENTITY;
                if let Some(mut material) = material {
                    material.0 = cloths[k % CLOTHS].clone();
                }
                if let Some(mesh) = mesh.and_then(|m| meshes.get_mut(&m.0)) {
                    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, sheet.points(plan.across()));
                    mesh.compute_normals();
                }
            }
        }
    }
    for (key, plan) in &jobs {
        if drawn.contains(key) {
            continue;
        }
        let base = if plan.outdoor { crate::ground_walker(&feed, plan.centre) } else { plan.centre };
        let square = Quat::from_mat3(&Mat3::from_cols(plan.across(), Vec3::Y, -plan.along));
        let mut solid = |commands: &mut Commands, what: What, colour: u32, at: Vec3, size: Vec3, turn: f32, round: bool| {
            let material = paints
                .entry(colour)
                .or_insert_with(|| {
                    materials.add(StandardMaterial { base_color: paint(colour), perceptual_roughness: 0.9, ..default() })
                })
                .clone();
            commands.spawn((
                Linen { key: *key, what },
                Mesh3d(if round { ball.clone() } else { cube.clone() }),
                MeshMaterial3d(material),
                Transform::from_translation(at).with_rotation(Quat::from_rotation_y(turn) * square).with_scale(size),
                Visibility::Visible,
            ));
        };
        // The basket, long side across the line so both can reach in.
        solid(&mut commands, What::Fixed, WICKER, base + Vec3::Y * (BASKET.y / 2.), BASKET, 0., false);
        solid(
            &mut commands,
            What::Fixed,
            RIM,
            base + Vec3::Y * (BASKET.y + 0.015),
            Vec3::new(BASKET.x + 0.05, 0.035, BASKET.z + 0.05),
            0.,
            false,
        );
        for n in 0..CLOTHS {
            // The first taken is the top one.
            let dye = DYES[CLOTHS - 1 - n];
            let skew = (mix(plan.a, plan.b, plan.start ^ (n as u64 + 40)) % 100) as f32 / 100. - 0.5;
            let at = base + Vec3::Y * (0.22 + n as f32 * 0.085) + plan.across() * (skew * 0.16) + plan.along * (skew * 0.05);
            solid(&mut commands, What::Lump(n), dye, at, Vec3::new(0.52, 0.24, 0.38), skew, true);
        }
        let stand = {
            let at = plan.stand_at();
            if plan.outdoor { crate::ground_walker(&feed, at) } else { at }
        };
        solid(&mut commands, What::Fixed, WOOD, stand + Vec3::Y * (STAND.y / 2.), STAND, 0.2, false);
        for x in [-0.17, 0.17] {
            let at = stand + Vec3::Y * (STAND.y / 2.) + Quat::from_rotation_y(0.2) * square * Vec3::new(x, 0., 0.);
            solid(&mut commands, What::Fixed, BAND, at, Vec3::new(0.06, STAND.y + 0.01, STAND.z + 0.02), 0.2, false);
        }
        for n in 0..CLOTHS {
            let skew = (mix(plan.a, plan.b, plan.start ^ (n as u64 + 900)) % 100) as f32 / 100. - 0.5;
            let at = stand + Vec3::Y * (STAND.y + SLAB.y * (n as f32 + 0.5));
            solid(&mut commands, What::Slab(n), DYES[n], at, SLAB, 0.2 + skew * 0.3, false);
        }
        commands.spawn((
            Linen { key: *key, what: What::Sheet },
            Mesh3d(meshes.add(sheet_mesh())),
            MeshMaterial3d(cloths[0].clone()),
            Transform::IDENTITY,
            Visibility::Hidden,
            NoFrustumCulling,
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn job(clock: f32, start: u64) -> Plan {
        Plan { a: 3, b: 8, start, centre: Vec3::new(10., 0., 4.), along: Vec3::X, pile: 1., clock, outdoor: false }
    }

    /// Every pair meets every step of every blanket, in order, and one of
    /// the first two goes wrong.
    #[test]
    fn a_job_runs_from_talk_through_every_blanket_to_done() {
        for start in 0..40 {
            assert_eq!(job(2., start).stage(), Stage::Talk);
            let mut stacked = [false; CLOTHS];
            let mut wrong = 0;
            let mut was = false;
            let mut t = 0.;
            while job(t, start).unfinished() {
                let stage = job(t, start).stage();
                if let Stage::Stack(k, _) = stage {
                    stacked[k] = true;
                }
                let now = matches!(stage, Stage::Drop(..) | Stage::Puzzle(..));
                wrong += usize::from(now && !was);
                was = now;
                t += 0.05;
                assert!(t < 200., "{start}");
            }
            assert!(stacked.iter().all(|&s| s), "{start}");
            assert!((1..=CLOTHS).contains(&wrong), "{start} {wrong}");
            let slip = job(0., start).first_slip().unwrap();
            // Soon enough that a shot which stays for the work sees it.
            assert!(slip < TALK + 40., "{start} {slip}");
            assert!(t > 60. && t < 110., "{start} {t}");
        }
    }

    /// Nobody jumps: from one twentieth of a second to the next a folder
    /// moves no further than a step, and a hand no further than a snap.
    #[test]
    fn folders_and_their_hands_move_without_jumps() {
        for start in [1, 2, 5, 6] {
            for i in [3, 8] {
                let mut last: Option<(Vec3, Option<(Vec3, Vec3)>)> = None;
                let mut t = TALK + GATHER + 0.01;
                while job(t, start).unfinished() {
                    let plan = job(t, start);
                    let stage = plan.stage();
                    let (at, ..) = plan.stand(plan.centre, i, stage).unwrap();
                    let hands = plan.hands(i, stage).map(|(_, l, r)| (l, r));
                    if let Some((was, old)) = last {
                        assert!(was.distance(at) < 0.09, "{start} {i} {stage:?}");
                        if let (Some(old), Some(new)) = (old, hands) {
                            assert!(old.0.distance(new.0) < 0.42 && old.1.distance(new.1) < 0.42, "{start} {i} {stage:?} {old:?} {new:?}");
                        }
                    }
                    last = Some((at, hands));
                    t += 0.05;
                }
            }
        }
    }

    /// The sheet never goes through the floor, never stretches, and ends
    /// where the two grips are.
    #[test]
    fn the_sheet_hangs_between_the_hands_and_stays_off_the_floor() {
        let across = Vec3::Z;
        for (gap, length) in [(1.45, LONG), (0.3, LONG), (0.7, LONG / 2.), (0.02, LONG)] {
            let ends = [Vec3::new(0., 1.1, 0.), Vec3::new(gap, 1.1, 0.)];
            for folds in [[0., 0.], [1., 1.], [1., -1.], [0.5, 0.5]] {
                let sheet = Sheet { ends, length, folds, wave: (0.5, 0.2), fallen: (0, 1.), floor: 0. };
                for point in sheet.points(across) {
                    assert!(point[1] > 0.02, "{gap} {folds:?} {point:?}");
                    assert!(point[1] < 1.1 + WIDE, "{gap} {folds:?} {point:?}");
                }
                let calm = Sheet { wave: (0., 0.), fallen: (0, 0.), ..sheet };
                assert!(calm.at(across, 0., 0.).distance(ends[0]) < 1e-4);
                assert!(calm.at(across, 1., 0.).distance(ends[1]) < 1e-4);
            }
        }
        // Folded the proper way it lies on one side of the line; folded
        // opposite ways it is on one side at one end and the other at the
        // other: a propeller.
        let ends = [Vec3::new(0., 1.1, 0.), Vec3::new(1.45, 1.1, 0.)];
        let side = |folds: [f32; 2], u: f32| {
            let sheet = Sheet { ends, length: LONG, folds, wave: (0., 0.), fallen: (0, 0.), floor: 0. };
            [-WIDE / 2., WIDE / 2.].map(|x| sheet.at(across, u, x).z)
        };
        assert!(side([1., 1.], 0.).iter().chain(&side([1., 1.], 1.)).all(|&z| z > 0.));
        assert!(side([1., -1.], 0.).iter().all(|&z| z > 0.));
        assert!(side([1., -1.], 1.).iter().all(|&z| z < 0.));
    }

    /// The proper fold puts both folders' free hands on the same edge of
    /// the blanket; the mishap puts them on opposite edges.
    #[test]
    fn folding_opposite_ways_is_each_using_the_same_hand() {
        let start = (0..200).find(|&s| job(0., s).gag(0) == Some(Gag::Twist)).unwrap();
        let slip = job(0., start).first_slip().unwrap();
        let wrong = job(slip + WRONG + 0.5, start);
        let stage = wrong.stage();
        assert!(matches!(stage, Stage::Puzzle(0, _)), "{stage:?}");
        // As the sheet has it, both in the first folder's sense.
        assert!(wrong.fold(3, stage) * -wrong.fold(8, stage) < -0.9);
        let mended = job(slip + PUZZLE + 0.1, start);
        let stage = mended.stage();
        assert!(mended.fold(3, stage) * -mended.fold(8, stage) > 0.9, "{stage:?}");
    }
}
