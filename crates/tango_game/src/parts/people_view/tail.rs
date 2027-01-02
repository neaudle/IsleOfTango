// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What a tail says. It goes by the same mood as the face, and can be read
//! from much further off. Each kind says it differently: a canine cannot
//! keep still, and a dragon has too much of it to hurry.

use crate::faces::{Mood, SORE, mood};
use std::f32::consts::TAU;
use tango_core::people::news::Deed;
use tango_core::people::{Build, Kind, Resident};

/// How a tail is held and what it is doing there.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
struct Carriage {
    /// Up from how it hangs, all of it, radians.
    up: f32,
    /// Up some more towards the tip.
    hook: f32,
    /// How far it goes from side to side, radians.
    wag: f32,
    /// How far the end is picked up to be dropped on the ground, radians.
    slap: f32,
    /// How often it does either, a second.
    rate: f32,
}

const EASY: Carriage = Carriage { up: 0.0, hook: 0.0, wag: 0.0, slap: 0.0, rate: 0.0 };

fn carriage(kind: Kind, mood: Mood) -> Carriage {
    let c = |up, hook, wag, slap, rate| Carriage { up, hook, wag, slap, rate };
    match (kind, mood) {
        (_, Mood::Rest | Mood::Straining | Mood::Yawning) => EASY,

        // It is out before they have thought about it.
        (Kind::Canine, Mood::Delighted) => c(0.6, 0.35, 0.85, 0.0, 2.6),
        (Kind::Canine, Mood::Warm) => c(0.35, 0.2, 0.55, 0.0, 1.9),
        (Kind::Canine, Mood::Telling) => c(0.25, 0.2, 0.25, 0.0, 1.4),
        // Up, and dead still.
        (Kind::Canine, Mood::Curious | Mood::Intent) => c(0.5, 0.45, 0.0, 0.0, 0.0),
        (Kind::Canine, Mood::Cross) => c(0.55, -0.2, 0.1, 0.0, 3.0),

        // All of it goes, slowly, and the end comes round last.
        (Kind::Dragon, Mood::Delighted) => c(0.35, 0.7, 0.6, 0.0, 1.0),
        (Kind::Dragon, Mood::Warm | Mood::Blissful) => c(0.1, 0.45, 0.35, 0.0, 0.5),
        (Kind::Dragon, Mood::Telling) => c(0.15, 0.6, 0.22, 0.0, 0.6),
        // The tip hooks up like a question.
        (Kind::Dragon, Mood::Curious) => c(0.05, 1.25, 0.08, 0.0, 0.4),
        (Kind::Dragon, Mood::Intent) => c(0.0, 0.4, 0.12, 0.0, 0.9),
        // Thump. Thump.
        (Kind::Dragon, Mood::Cross) => c(-0.2, -0.45, 0.0, 1.5, 1.25),
        (Kind::Dragon, Mood::Unimpressed) => c(-0.2, -0.45, 0.0, 1.0, 0.7),

        // The fan makes a sail of it.
        (Kind::Fish, Mood::Delighted) => c(0.2, 0.2, 0.55, 0.0, 1.6),
        (Kind::Fish, Mood::Warm | Mood::Telling | Mood::Blissful) => c(0.05, 0.1, 0.28, 0.0, 0.7),
        (Kind::Fish, Mood::Curious) => c(0.2, 0.35, 0.0, 0.0, 0.0),
        (Kind::Fish, Mood::Cross | Mood::Unimpressed) => c(-0.1, -0.2, 0.0, 0.7, 1.0),

        (Kind::Hare | Kind::Bear, Mood::Delighted) => c(0.6, 0.2, 0.55, 0.0, 3.4),
        (Kind::Hare | Kind::Bear, Mood::Warm) => c(0.3, 0.1, 0.25, 0.0, 2.4),
        // A white flag, for whoever is behind.
        (Kind::Hare | Kind::Bear, Mood::Curious) => c(0.7, 0.4, 0.0, 0.0, 0.0),

        // Down it goes, and tucked in.
        (_, Mood::Shocked | Mood::Winded) => c(-0.45, -0.9, 0.0, 0.0, 0.0),
        (_, Mood::Dazed | Mood::Glum) => c(-0.3, -0.7, 0.0, 0.0, 0.0),
        (_, Mood::Doubtful) => c(-0.15, -0.3, 0.05, 0.0, 0.6),
        _ => EASY,
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Says {
    now: Carriage,
    /// How far through a wag or a slap it is, in turns.
    at: f32,
    /// How much longer they have not got over it, s. The face does the same.
    sore: f32,
}

impl Says {
    pub fn follow(&mut self, p: &Resident, tempo: f32, dt: f32) {
        let mut mood = mood(p);
        self.sore = if mood == Mood::Cross { SORE } else { (self.sore - dt).max(0.0) };
        if self.sore > 0.0 && matches!(mood, Mood::Rest | Mood::Curious) {
            mood = Mood::Cross;
        }
        // Nobody wags over bad news, not even while it is their turn to talk.
        let bad = p.talk.and_then(|t| t.tale).is_some_and(|n| matches!(n.deed, Deed::Knocked | Deed::Broken));
        if bad && mood == Mood::Telling && p.build.kind != Kind::Dragon {
            mood = Mood::Doubtful;
        }
        self.towards(carriage(p.build.kind, mood), &p.build, tempo, dt);
    }

    fn towards(&mut self, to: Carriage, b: &Build, tempo: f32, dt: f32) {
        // Quick to start, and slow to get over it.
        let ease = |from: f32, to: f32| from + (to - from) * (1.0 - (-dt * if to.abs() > from.abs() { 11.0 } else { 3.5 }).exp());
        let was = self.now;
        self.now = Carriage {
            up: ease(was.up, to.up),
            hook: ease(was.hook, to.hook),
            wag: ease(was.wag, to.wag),
            slap: ease(was.slap, to.slap),
            // It dies away at the pace it was going.
            rate: if to.rate > 0.0 { ease(was.rate, to.rate) } else { was.rate },
        };
        // Little ones have less of it to move.
        let quick = (1.9 / b.height).sqrt().clamp(0.85, 1.3);
        self.at = (self.at + self.now.rate * quick * tempo * dt).rem_euclid(1.0);
    }

    /// Up at `f` of the way down it, radians.
    pub fn pitch(&self, f: f32) -> f32 {
        self.now.up + self.now.hook * f * f + self.thump(f)
    }

    /// A brush sweeps out clear of the coat before turning up. A short,
    /// thick one needs a wider bend. Stream it out behind a runner and
    /// let the curl go completely when the ears go down.
    pub fn brush_pitch(&self, b: &Build, f: f32, run: f32, lift: f32) -> f32 {
        let reach = (b.tail / b.bulk - 0.32).clamp(0.0, 0.36);
        let loose = (1.0 + 2.5 * self.now.up.min(0.0)).max(0.0);
        let curl = (1.0 - run) * loose;
        let base = -0.66 + 0.72 * f + 0.18 * run;
        let hook = 0.2 + (2.05 + 0.47 * reach) * f * f;
        // On a stretch, lift the root without folding the tip into the mane.
        base + curl * hook + lift - lift.max(0.0) * f * 0.72 * curl
    }

    /// Picked up at leisure and dropped all at once, then left lying a moment.
    pub fn thump(&self, f: f32) -> f32 {
        let up = (self.at / 0.55).min((0.64 - self.at) / 0.09).clamp(0.0, 1.0);
        self.now.slap * up * up * (3.0 - 2.0 * up) * f
    }

    /// Round to one side at `f` of the way down it, radians.
    pub fn yaw(&self, f: f32) -> f32 {
        self.now.wag * (0.5 + 0.7 * f) * (self.at * TAU - 1.6 * f).sin()
    }

    /// How far their hips go round with it. A big one takes them along.
    pub fn hips(&self, b: &Build) -> f32 {
        let much = match b.kind {
            Kind::Canine => 0.24,
            Kind::Dragon | Kind::Fish => 0.3,
            Kind::Hare | Kind::Bear => 0.12,
        };
        much * self.now.wag * (self.at * TAU + 0.7).sin()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_glad_canine_wags_faster_than_a_dragon_and_a_cross_dragon_thumps() {
        let game = crate::test_island::new_game();
        let watch = |kind, mood: Mood| {
            let b = game.people.iter().find(|p| p.build.kind == kind).unwrap().build;
            let mut says = Says::default();
            let mut seen = Vec::new();
            for _ in 0..360 {
                says.towards(carriage(kind, mood), &b, 1.0, 1.0 / 60.0);
                seen.push((says.yaw(0.0), says.pitch(1.0)));
            }
            let turns = seen.windows(2).filter(|w| w[0].0 * w[1].0 < 0.0).count();
            // Once it has settled into it.
            let step = |s: f32| seen[60..].windows(6).map(|w| s * (w[5].1 - w[0].1)).fold(0.0, f32::max);
            (turns, step(-1.0), step(1.0))
        };
        let (dog, dragon, cross) = (watch(Kind::Canine, Mood::Warm), watch(Kind::Dragon, Mood::Warm), watch(Kind::Dragon, Mood::Cross));
        assert!(dog.0 > 2 * dragon.0 && dragon.0 >= 3, "{dog:?} {dragon:?}");
        assert!(cross.0 == 0 && cross.1 > 0.8 && cross.1 > 1.6 * cross.2, "it falls faster than it is lifted: {cross:?}");
        assert_eq!(watch(Kind::Dragon, Mood::Rest).0, 0);
    }
}
