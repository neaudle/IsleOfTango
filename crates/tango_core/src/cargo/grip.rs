// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! How one thing lying on another holds on to it: a box on the bed, a board
//! over the rails, a timber on a timber. However many places they touch at, the
//! pair has one hold, at the middle of what presses them together and as strong
//! as that is heavy. It remembers where it took hold, so what is put down stays
//! there until something overcomes it.

use super::{Item, footing};
use glam::{Quat, Vec3};

/// What a thing lies on: a machine or another loose thing, by its place in the list.
#[derive(Clone, Copy, PartialEq, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub(super) enum Other {
    Machine(usize),
    Thing(usize),
}

#[derive(Clone, Copy, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub(super) struct Grip {
    with: Other,
    /// How far it has been dragged from where it took hold, as the other one
    /// sees it, m, and how far turned about the way they are pressed (`x`).
    drag: Vec3,
    turn: Vec3,
    /// What presses them together, evened out over `EVENS`, N. A load on
    /// springs chatters, and does not let go at every rattle.
    load: f32,
}

const EVENS: f32 = 0.02;
/// Less than this is no hold at all, N.
const LOOSE: f32 = 0.02;
/// How stiff a hold is, per kg of what has to be moved.
const FIRM: f32 = 5000.0;

/// Everywhere two things press on one another in one step.
#[derive(Default)]
pub(super) struct Meeting {
    load: f32,
    normal: Vec3,
    /// Weighted by the load: the places, and how far off they are.
    at: Vec3,
    spread: f32,
}

impl Meeting {
    /// They press at `p` with this much, along `n`. Places are kept from `about`.
    pub(super) fn press(&mut self, about: Vec3, p: Vec3, n: Vec3, load: f32) {
        let arm = p - about;
        self.load += load;
        self.normal += n * load;
        self.at += arm * load;
        self.spread += arm.length_squared() * load;
    }
}

impl Grip {
    /// What the hold does to the first of the two in this step: where, the
    /// force and the turn. `slip` is how fast that one moves past the other at a
    /// place, `spin` how fast it turns against it and `frame` how the other lies.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn hold(&mut self, met: &Meeting, about: Vec3, mu: f32, mass: f32, slip: impl Fn(Vec3) -> Vec3, spin: Vec3, frame: Quat, dt: f32) -> Option<(Vec3, Vec3, Vec3)> {
        self.load += (met.load - self.load) * (dt / EVENS).min(1.0);
        let n = met.normal.try_normalize()?;
        let mean = met.at / met.load;
        let p = about + mean;
        let wide = (met.spread / met.load - mean.length_squared()).max(1e-4);
        let (kt, limit) = (mass * FIRM, mu * self.load);
        let slip = slip(p).reject_from_normalized(n);
        let mut drag = (frame * self.drag + slip * dt).reject_from_normalized(n);
        let force = footing(&mut drag, slip, kt, limit);
        self.drag = frame.inverse() * drag;
        let spin = Vec3::X * spin.dot(n);
        self.turn += spin * dt;
        let turn = footing(&mut self.turn, spin, kt * wide, limit * wide.sqrt());
        Some((p, force, n * turn.x))
    }
}

impl Item {
    /// Its hold on something, to be put back with `keep`.
    pub(super) fn grip(&mut self, with: Other) -> Grip {
        match self.grips.iter().position(|g| g.with == with) {
            Some(i) => self.grips.remove(i),
            None => Grip { with, drag: Vec3::ZERO, turn: Vec3::ZERO, load: 0.0 },
        }
    }

    pub(super) fn keep(&mut self, grip: Grip) {
        self.grips.retain(|g| g.with != grip.with);
        if grip.load > LOOSE {
            self.grips.push(grip);
        }
    }
}
