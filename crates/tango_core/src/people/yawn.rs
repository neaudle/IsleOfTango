// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Yawning. The sleepy do it by themselves, most of all early and late.
//! Anybody who sees one is likely to look, hold out for a second and then
//! do it too, so one yawn can go all the way along a row of people. Chompy
//! is no better at holding out than anybody else.

use super::*;
use crate::chompy::Task;
use crate::game::{DAY, TIME_RATE};

/// Seconds a yawn takes, and how far in the mouth is wide open and there to be seen.
pub const LONG: f32 = 3.0;
const SHOWS: std::ops::Range<f32> = 0.6..1.9;
/// Somebody walking stands still for this much of it, s.
const STILL: f32 = 2.2;
/// How near it has to be to catch, m, and what part of those who see it do.
const SIGHT: f32 = 9.0;
const CATCH: f32 = 0.7;
/// After one, nobody has another for this long, and whoever held out against
/// one is safe for this long, island seconds.
const DONE: f64 = 45.0 * TIME_RATE;
const HELD_OUT: f64 = 5.0 * TIME_RATE;
/// How often it may come over somebody by itself, island seconds.
const SPELL: f64 = 10.0 * TIME_RATE;
/// How long a storyteller stops to look at whoever yawned at them, s.
const MIFFED: f32 = 1.7;

#[derive(Clone, Copy, Debug, Default)]
#[derive(serde::Serialize, serde::Deserialize)]
pub(super) struct Sleepy {
    /// Seconds into one.
    t: Option<f32>,
    /// Seconds until the one they have caught gets out, and where they saw it.
    catching: Option<(f32, Vec3)>,
    /// On the island clock, when they could next have one.
    safe_until: f64,
    spell: i64,
    /// Seconds left of looking at whoever yawned at their story.
    miffed: f32,
}

/// The same odds every time for the same person at the same moment, 0 to 1.
fn odds(who: usize, n: i64) -> f32 {
    let mut x = (who as u64 + 1).wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ (n as u64).wrapping_mul(0xd1b5_4a32_d192_ed03);
    x = (x ^ (x >> 31)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    ((x ^ (x >> 29)) >> 40) as f32 / (1u64 << 24) as f32
}

/// How sleepy an hour it is, 0 to 1: early, late, and a little after lunch.
fn drowsy(clock: f64) -> f32 {
    let hour = (clock.rem_euclid(DAY) / 3600.0) as f32;
    let much = match hour {
        h if !(6.0..21.0).contains(&h) => 1.0,
        h if h < 9.0 => (9.0 - h) / 3.0,
        h if h > 18.0 => (h - 18.0) / 3.0,
        h if (13.0..15.0).contains(&h) => 0.4,
        _ => 0.0,
    };
    much.max(0.15)
}

/// Nothing better to do with their face, or their hands.
fn able(p: &Resident) -> bool {
    let idle = match p.doing {
        Doing::Walking => p.job.is_none() && !p.called_out,
        Doing::At(act) => matches!(act, Act::Stand | Act::Football | Act::Pick | Act::Watch | Act::Soak | Act::Swing | Act::Call | Act::View | Act::Table | Act::Bench),
        _ => false,
    };
    let quiet = p.talk.is_none_or(|t| !t.speaking() && !t.laughing());
    idle && quiet && p.body.is_none() && p.wave <= 0.0 && p.shrug <= 0.0 && p.laugh <= 0.0 && p.sleepy.miffed <= 0.0
}

impl Resident {
    /// Seconds into a yawn, if they are having one.
    pub fn yawning(&self) -> Option<f32> {
        self.sleepy.t
    }

    /// In the middle of a story, and somebody has just yawned at it.
    pub fn miffed(&self) -> bool {
        self.sleepy.miffed > 0.0
    }

    /// Have one now, if there is nothing to stop them.
    pub fn yawn(&mut self) -> bool {
        let can = able(self);
        if can {
            (self.sleepy.t, self.sleepy.catching) = (Some(0.0), None);
        }
        can
    }
}

/// Everybody's yawns, for as long as each of them has to live this step.
pub(super) fn step(people: &mut [Resident], a: &mut Around, dt: f32) {
    let shows = |t: Option<f32>| t.is_some_and(|t| SHOWS.contains(&t));
    // Whoever has their mouth open: which of them, and where.
    let mut open: Vec<(Option<usize>, Vec3)> = Vec::new();
    for (i, p) in people.iter().enumerate().filter(|(_, p)| shows(p.sleepy.t)) {
        open.push((Some(i), company::face(p)));
    }
    let head = a.rover.pos + Vec3::Y * 0.5;
    chompy(a, open.iter().any(|(_, at)| at.distance(head) < SIGHT), dt);
    if shows(a.arm.chompy.yawn) {
        open.push((None, head));
    }
    for i in 0..people.len() {
        let dt = people[i].turn.lives;
        if dt == 0.0 {
            continue;
        }
        let p = &mut people[i];
        p.sleepy.miffed = (p.sleepy.miffed - dt).max(0.0);
        if !able(p) {
            (p.sleepy.t, p.sleepy.catching) = (None, None);
            continue;
        }
        if let Some(t) = p.sleepy.t {
            let next = t + dt;
            p.sleepy.t = (next < LONG).then_some(next);
            p.sleepy.safe_until = a.clock + DONE;
            // In the face of somebody telling them something.
            let teller = p.talk.filter(|t| t.tale.is_some() && !t.mine).map(|t| t.with);
            if t < SHOWS.start
                && next >= SHOWS.start
                && let Some(q) = teller.and_then(|k| people.get_mut(k))
            {
                q.sleepy.miffed = MIFFED;
            }
            continue;
        }
        if let Some((left, at)) = p.sleepy.catching {
            p.sleepy.catching = Some((left - dt, at));
            if left < dt {
                p.yawn();
            }
            continue;
        }
        let spell = (a.clock / SPELL + odds(i, 0) as f64) as i64;
        let fresh = std::mem::replace(&mut p.sleepy.spell, spell) != spell;
        if p.sleepy.safe_until > a.clock {
            continue;
        }
        let (me, ahead) = (company::face(p), p.forward());
        let sees = |at: Vec3| {
            let to = at - me;
            to.length() < SIGHT && (to.length() < 1.5 || ahead.dot(to) > 0.0)
        };
        if let Some(&(who, at)) = open.iter().find(|(who, at)| *who != Some(i) && sees(*at)) {
            let lot = odds(i, (a.clock / TIME_RATE) as i64 + who.map_or(0, |w| w as i64 * 977));
            if lot < CATCH {
                p.sleepy.catching = Some((0.6 + 1.3 * lot / CATCH, at));
            } else {
                p.sleepy.safe_until = a.clock + HELD_OUT;
            }
            continue;
        }
        // A long story does nothing to keep anybody awake.
        let told = if p.talk.is_some_and(|t| !t.passing()) { 3.0 } else { 1.0 };
        let young = if p.young { 0.5 } else { 1.0 };
        if fresh && odds(i, spell) < 0.11 * drowsy(a.clock) * (0.5 + p.build.lids) * told * young {
            p.yawn();
        }
    }
}

/// Chompy sees one too, stood still with nothing on.
fn chompy(a: &mut Around, seen: bool, dt: f32) {
    let still = a.rover.vel.length_squared() < 0.04 && !a.rover.tipped() && !a.rover.swimming();
    let c = &mut a.arm.chompy;
    if !still || c.task != Task::Rest || c.nap {
        (c.yawn, c.sleepy) = (None, 0.0);
    } else if let Some(t) = c.yawn {
        c.yawn = (t + dt < LONG).then_some(t + dt);
        c.sleepy = -(DONE / TIME_RATE) as f32;
    } else if c.sleepy < 0.0 {
        c.sleepy = (c.sleepy + dt).min(0.0);
    } else if c.sleepy > 0.0 {
        // Caught it. It holds out a moment as well.
        c.sleepy += dt;
        if c.sleepy > 1.1 {
            c.yawn = Some(0.0);
        }
    } else if seen {
        c.sleepy = dt;
    }
}

/// Look at whoever they are about to catch it from.
pub(super) fn attend(p: &mut Resident) {
    if let Some((_, at)) = p.sleepy.catching.filter(|_| p.talk.is_none()) {
        p.gaze = Some(at);
    }
}

/// Nobody walks along with both arms in the air.
pub(super) fn hold(p: &mut Resident, dt: f32) -> bool {
    let held = p.sleepy.t.is_some_and(|t| t < STILL) && p.talk.is_none_or(|t| t.passing());
    if held {
        p.speed = (p.speed - 5.0 * dt).max(0.0);
    }
    held
}
