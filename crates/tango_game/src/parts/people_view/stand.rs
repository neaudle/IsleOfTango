// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What somebody does with their arms when there is nothing to do with them,
//! so that you know them by it from across the yard. Everybody has two ways
//! of standing, from the body and the face they have, one for each leg they
//! lean on. `pose` asks for it when nothing else wants the hand.
//!
//! Lengths are in tenths of a figure's height, as in `bodies`.

use super::Grip;
use super::bodies::Girth;
use bevy::prelude::*;
use tango_core::people::{Act, Build, Doing, Kind, Resident};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Stand {
    /// Arms at their sides.
    #[default]
    Loose,
    /// One paw on the hip that has the weight on it.
    Hip,
    Akimbo,
    Folded,
    /// One paw over the other, low down in front.
    Clasped,
    /// Held up against the chest, wrists hanging.
    Tucked,
    Behind,
}

/// How long they stand before they settle into it, and how long that and
/// getting out of it again take, s.
const WAIT: f32 = 0.55;
const INTO: f32 = 0.42;
const OUT: f32 = 0.2;

impl Stand {
    /// Leaning on the left leg, and on the right.
    pub fn usual(p: &Resident) -> [Stand; 2] {
        use Stand::*;
        let (b, face) = (&p.build, &p.build.face);
        let odd = p.name.bytes().map(u32::from).sum::<u32>() % 2 == 1;
        match () {
            _ if p.young && b.kind == Kind::Hare => [Tucked, Behind],
            _ if p.young => if odd { [Behind, Akimbo] } else { [Hip, Behind] },
            // Not convinced.
            _ if face.rest < 0.0 || face.wry > 0.45 => if odd { [Folded, Hip] } else { [Folded, Folded] },
            _ if b.kind == Kind::Hare => if odd { [Tucked, Clasped] } else { [Clasped, Hip] },
            _ if b.bulk > 1.25 => if odd { [Akimbo, Behind] } else { [Akimbo, Folded] },
            _ if b.lids > 0.45 => if odd { [Loose, Hip] } else { [Folded, Loose] },
            _ if face.rest > 0.3 => if odd { [Hip, Akimbo] } else { [Clasped, Hip] },
            _ if odd => [Behind, Hip],
            _ => [Hip, Folded],
        }
    }

    /// How much further forwards their back is bent, radians.
    fn lean(self) -> f32 {
        match self {
            Stand::Folded => -0.07,
            Stand::Akimbo => -0.06,
            Stand::Behind => 0.07,
            Stand::Tucked => 0.05,
            _ => 0.0,
        }
    }
}

/// Where a hand goes for it.
pub(super) struct Held {
    /// The middle of the palm, on a body as it was sculpted.
    pub at: Vec3,
    pub pole: Vec3,
    pub grip: Grip,
    /// Out of the way of the body on the way there.
    pub round: Vec3,
    /// How far it has got, a little over 1 before it comes to rest.
    pub on: f32,
}

#[derive(Default)]
pub struct Poise {
    known: bool,
    how: Stand,
    /// Which leg has the weight: -1 left, 1 right.
    side: f32,
    stood: f32,
    on: f32,
    girth: Option<Girth>,
}

impl Poise {
    /// Standing with their weight on `side`, or not standing about at all.
    /// Somebody just come into view has been at it for a while.
    pub fn step(&mut self, p: &Resident, side: Option<f32>, dt: f32) {
        let idle = matches!(p.doing, Doing::Walking | Doing::Pause(_) | Doing::Answering(_) | Doing::At(Act::Stand | Act::Watch | Act::Swing | Act::Ask | Act::Football));
        let side = side.filter(|_| idle).map(|s| if s < 0.0 { -1.0 } else { 1.0 });
        let to = side.map_or((Stand::Loose, 0.0), |s| (Stand::usual(p)[(s > 0.0) as usize], s));
        if !std::mem::replace(&mut self.known, true) {
            (self.how, self.side, self.stood, self.on) = (to.0, to.1, WAIT, 1.0);
        } else if to.0 == self.how && (to.0 != Stand::Hip || to.1 == self.side) {
            // Only a hand on a hip has to change with the leg.
            self.stood += dt;
            if self.stood > WAIT {
                self.on = (self.on + dt / INTO).min(1.0);
            }
        } else {
            self.on -= dt / OUT;
            if self.on <= 0.0 {
                (self.how, self.side, self.stood, self.on) = (to.0, to.1, 0.0, 0.0);
            }
        }
    }

    pub fn lean(&self) -> f32 {
        self.how.lean() * self.on
    }

    /// How far their hips are pushed out over the leg they are on.
    pub fn hip(&self) -> f32 {
        if self.how == Stand::Hip { self.on } else { 0.0 }
    }

    /// For the hand on the side `sf`. `alone` if the other one is busy.
    pub(super) fn hand(&mut self, b: &Build, sf: f32, alone: bool) -> Option<Held> {
        let both = matches!(self.how, Stand::Folded | Stand::Clasped | Stand::Behind | Stand::Tucked);
        if self.on <= 0.0 || (alone && both) || (self.how == Stand::Hip && sf != self.side) {
            return None;
        }
        let girth = self.girth.get_or_insert_with(|| Girth::of(b));
        // `off` the clothes at this height, straight out from the middle.
        let on = |x: f32, y: f32, z: f32, off: f32| {
            let way = Vec3::new(x, 0.0, z).normalize_or(Vec3::NEG_Z);
            way * (girth.at(way.with_y(y)) + off) + Vec3::Y * y
        };
        let side = Vec3::new(sf, 1.0, 1.0);
        // The right one is on top.
        let over = sf > 0.0;
        let (at, pole, grip, round) = match self.how {
            Stand::Loose => return None,
            Stand::Hip | Stand::Akimbo => (
                on(1.0, 5.85, -0.3, 0.12),
                Vec3::new(1.0, 0.15, 0.6),
                Grip { curl: 0.35, ..Grip::flat(Vec3::new(-1.0, -0.1, 0.1) * side, Vec3::new(-0.25, -0.45, -1.0) * side) },
                Vec3::new(0.9, 0.2, 0.0),
            ),
            Stand::Folded => (
                // One paw round the other arm, and one tucked in under it.
                if over { on(-0.95, 6.75, -1.0, 0.6) } else { on(-0.55, 6.5, -1.0, 0.2) },
                Vec3::new(0.8, -1.0, 0.1),
                Grip { curl: 0.75, ..Grip::flat(Vec3::new(0.4, 0.0, 0.9) * side, Vec3::new(-0.9, -0.1, 0.4) * side) },
                Vec3::new(0.3, 0.0, -0.9),
            ),
            Stand::Clasped => (
                on(0.07, 5.0, -1.0, if over { 0.36 } else { 0.16 }),
                Vec3::new(1.0, -0.2, 0.5),
                Grip::new(Vec3::new(-0.35, 0.0, 1.0) * side, 0.5),
                Vec3::new(0.6, 0.1, -0.6),
            ),
            Stand::Tucked => (
                on(0.36, 7.05, -1.0, 0.42),
                Vec3::new(0.7, -1.0, 0.25),
                Grip { curl: 0.7, ..Grip::flat(Vec3::new(-0.1, -0.35, 1.0) * side, Vec3::new(-0.15, -1.0, -0.45) * side) },
                Vec3::new(0.3, 0.0, -0.5),
            ),
            Stand::Behind => (
                on(0.1, 6.05, 1.0, if over { 0.4 } else { 0.18 }),
                Vec3::new(1.0, -0.1, 0.5),
                Grip::new(Vec3::new(-0.2, 0.0, -1.0) * side, 0.6),
                Vec3::new(0.9, 0.0, 0.5),
            ),
        };
        // The left a moment after the right. Up quickly, a shade past it and there.
        let t = if over { self.on * 1.18 } else { self.on * 1.18 - 0.18 }.clamp(0.0, 1.0) - 1.0;
        Some(Held { at: at * side, pole: pole * side, grip, round: round * side, on: 1.0 + 2.1 * t * t * t + 1.1 * t * t })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn they_settle_into_a_stand_of_their_own_and_are_out_of_it_before_they_go() {
        let game = tango_core::game::Game::new(42);
        let ways: std::collections::HashSet<_> = game.people.iter().map(|p| format!("{:?}", Stand::usual(p))).collect();
        assert!(ways.len() >= 8, "only {} ways of standing on the island", ways.len());
        for p in &game.people {
            let mut p = p.clone();
            p.doing = Doing::Pause(9.0);
            for side in [-1.0f32, 1.0] {
                let step = |poise: &mut Poise, side, long: f32| (0..(long * 60.0) as u32).for_each(|_| poise.step(&p, side, 1.0 / 60.0));
                let still = |poise: &mut Poise| [-1.0, 1.0].iter().all(|s| poise.hand(&p.build, *s, false).is_none());
                let mut poise = Poise { known: true, ..default() };
                step(&mut poise, Some(side), 0.3);
                assert!(still(&mut poise), "{} is in a hurry", p.name);
                step(&mut poise, Some(side), 2.0);
                for sf in [-1.0, 1.0] {
                    let Some(held) = poise.hand(&p.build, sf, false) else { continue };
                    assert!((held.on - 1.0).abs() < 1e-4);
                    // Outside their clothes, and no further than an arm goes.
                    let shoulder = Vec3::new(sf * 1.1 * p.build.bulk, 7.95, 0.0);
                    assert!(held.at.xz().length() > Girth::of(&p.build).at(held.at), "{}", p.name);
                    let far = held.at.distance(shoulder);
                    assert!(far < 3.85, "{} cannot reach {:?}: {far}", p.name, poise.how);
                }
                step(&mut poise, None, 0.25);
                assert!(still(&mut poise), "{}", p.name);
            }
        }
    }
}
