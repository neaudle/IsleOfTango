// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Having a bowl of something out of the pot on the table (`feast.rs` says who gets one): over to
//! the pot for it, a spoon at a time, the last of it straight out of the bowl, and back it goes.

use super::*;

/// Seconds to fill one, a mouthful, to drink off the last, and to put it back in the pot.
const FILLS: f32 = 2.0;
const MOUTHFUL: f32 = 2.6;
const MOUTHFULS: f32 = 9.0;
const DRINKS: f32 = 2.2;
const RETURNS: f32 = 1.5;
const EMPTY: f32 = FILLS + MOUTHFUL * MOUTHFULS;
const DRUNK: f32 = EMPTY + DRINKS;
/// How much of a mouthful the spoon spends in the bowl.
const DIPS: f32 = 0.4;

#[derive(Clone, Copy, PartialEq, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Bowl {
    t: f32,
    pot: Vec3,
}

/// Where they have got to with it.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Supping {
    /// Reaching over to the pot, 0 to 1.
    pub over: f32,
    /// The spoon, from in the bowl to in their mouth.
    pub spoon: f32,
    /// Loaded on the way up, empty on the way back.
    pub loaded: bool,
    /// The bowl, up to their mouth and tipped.
    pub tip: f32,
    /// How full it is.
    pub full: f32,
    /// It is in their hands, and not still in the pot.
    pub out: bool,
    pub pot: Vec3,
}

fn ease(k: f32) -> f32 {
    let k = k.clamp(0.0, 1.0);
    k * k * (3.0 - 2.0 * k)
}

/// Up, held, and down again.
fn hump(k: f32) -> f32 {
    ease(k / 0.35) * ease((1.0 - k) / 0.3)
}

impl Bowl {
    /// They have an arm out over the pot.
    pub fn at_pot(&self) -> bool {
        self.t < FILLS || self.t > DRUNK
    }

    /// How far through a mouthful they are, if they are on one.
    fn mouthful(&self) -> Option<f32> {
        (FILLS..EMPTY).contains(&self.t).then(|| ((self.t - FILLS) / MOUTHFUL).fract())
    }

    fn supping(&self) -> Supping {
        let over = if self.t < FILLS { hump(self.t / FILLS) } else { hump((self.t - DRUNK) / RETURNS) };
        let spoon = self.mouthful().map_or(0.0, |u| hump((u - DIPS) / (1.0 - DIPS)));
        let tip = if self.t > EMPTY { hump((self.t - EMPTY) / DRINKS) } else { 0.0 };
        let eaten = ((self.t - FILLS) / (EMPTY - FILLS)).clamp(0.0, 1.0);
        Supping {
            over,
            spoon,
            loaded: self.mouthful().is_some_and(|u| (DIPS..DIPS + 0.4 * (1.0 - DIPS)).contains(&u)),
            tip,
            full: 1.0 - 0.85 * eaten - 0.15 * ease((self.t - EMPTY) / (DRINKS * 0.6)),
            out: self.t > FILLS * 0.5 && self.t < DRUNK + RETURNS * 0.5,
            pot: self.pot,
        }
    }
}

/// One step of it.
pub(super) fn step(p: &mut Resident, stays: bool, dt: f32) {
    // Not with their mouth full: they finish what is on the spoon before they say anything.
    let telling = p.talk.is_some_and(|t| t.speaking());
    let Some(bowl) = &mut p.bowl else { return };
    if !(telling && bowl.mouthful().is_some_and(|u| u < DIPS)) {
        bowl.t += dt;
    }
    if !stays || bowl.t >= DRUNK + RETURNS {
        p.bowl = None;
    }
}

impl Resident {
    /// Some of what is in this.
    pub(crate) fn help_to(&mut self, pot: Vec3) {
        self.bowl = Some(Bowl { t: 0.0, pot });
    }

    pub fn supping(&self) -> Option<Supping> {
        self.bowl.filter(|_| self.perched()).map(|b| b.supping())
    }
}

#[test]
fn a_bowl_comes_full_out_of_the_pot_and_goes_back_into_it_empty() {
    let pot = Vec3::ZERO;
    let all: Vec<Supping> = (0..).map(|n| n as f32 * 0.05).take_while(|&t| t < DRUNK + RETURNS).map(|t| Bowl { t, pot }.supping()).collect();
    assert!(all.windows(2).all(|w| w[1].full <= w[0].full + 1e-5), "nobody fills it up again");
    for w in all.windows(2).filter(|w| w[0].out != w[1].out) {
        assert!(w[0].over > 0.95, "it changes hands {} of the way to the pot", w[0].over);
    }
    let bites = all.windows(2).filter(|w| w[0].loaded && !w[1].loaded);
    assert_eq!(bites.clone().count(), MOUTHFULS as usize);
    assert!(bites.into_iter().all(|w| w[0].spoon > 0.99), "each bite reaches the mouth");
    assert!(all.windows(2).all(|w| w[1].spoon >= w[0].spoon || !w[1].loaded), "the spoon comes back empty");
    let last = all.iter().rposition(|s| s.out).unwrap();
    assert!(all[last].full < 0.01);
    // Never two things at once.
    assert!(all.iter().all(|s| [s.over, s.spoon, s.tip].iter().filter(|k| **k > 0.01).count() <= 1));
}
