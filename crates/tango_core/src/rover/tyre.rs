// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Where the rubber meets the ground. The tread bends as the wheel slips and
//! pulls harder the further it is bent, up to a most, and then lets go a
//! little at a time. How far that is from the first squirm to a slide is what
//! tells one surface from another: paving bites early and lets go sharply,
//! gravel gives long warning and never quite stops pushing back.

use crate::world::Surface;
use glam::Vec2;

/// Rolling distance over which the tread forgets a bend, m.
const RELAX: f32 = 0.08;
/// What a slipping tread soaks up, as a share of its hold for each m/s.
const DAMPING: f32 = 0.5;
/// However heavily it is loaded, tread is no stiffer than this, N/m.
const STIFFEST: f32 = 45_000.0;
/// The load a corner carries when nothing much is going on, N. Pressed harder,
/// rubber holds more, but not in proportion.
const EASY_LOAD: f32 = 64.0;
const TIRES: f32 = 0.08;
/// The tyre the ground's rolling resistance is given for: its radius times
/// half its width, m².
const EASY_SIZE: f32 = 0.11 * 0.05;

/// One sort of tyre.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Tyre {
    pub radius: f32,
    /// Half its width, m.
    pub half: f32,
    /// Its hold on paving, rock and boards, and on everything that gives,
    /// against the ones the rover came with.
    pub hard: f32,
    pub loose: f32,
    /// What one weighs, kg.
    pub kg: f32,
}

/// How a surface lets go: the slip it holds best at, as a share of the speed,
/// and how much of that hold is left in a full slide.
fn character(surface: Surface) -> (f32, f32) {
    match surface {
        Surface::Asphalt => (0.13, 0.84),
        Surface::Deck => (0.12, 0.8),
        Surface::Rock => (0.14, 0.84),
        Surface::Gravel => (0.24, 0.9),
        Surface::Dirt => (0.24, 0.9),
        Surface::Grass => (0.22, 0.88),
        Surface::Sand => (0.32, 0.95),
        Surface::Mud => (0.32, 0.95),
        Surface::Snow => (0.28, 0.88),
        Surface::Water => (0.24, 0.9),
    }
}

/// How far from straight ahead a tyre holds best on this, radians.
pub fn best_slip(surface: Surface) -> f32 {
    character(surface).0
}

/// The ground under one tyre, as the tyre finds it.
#[derive(Clone, Copy, Debug)]
pub struct Contact {
    /// The most it holds, N.
    pub limit: f32,
    /// The slip it holds best at.
    pub peak: f32,
    keep: f32,
    /// What it takes to roll along it, N.
    pub drag: f32,
}

impl Tyre {
    /// `worn` and `trod` are what wheels have made of this ground before:
    /// how far it is worn, and the hold and the drag of a trodden track.
    pub fn on(&self, surface: Surface, wet: f32, worn: f32, trod: (f32, f32), load: f32) -> Contact {
        let (slick, heavy) = surface.wet();
        let (firmer, heavier) = surface.worn(worn, wet);
        let (peak, keep) = character(surface);
        let rubber = if matches!(surface, Surface::Asphalt | Surface::Deck | Surface::Rock) { self.hard } else { self.loose };
        let pressed = (load / EASY_LOAD).max(0.3).powf(-TIRES);
        Contact {
            limit: load * surface.grip() * rubber * pressed * firmer * (1.0 - slick * wet) * trod.0,
            peak,
            keep,
            // A bigger wheel rolls out of its own rut more easily, and a
            // wider one does not sink so far into it.
            drag: load * surface.rolling() * heavier * (1.0 + heavy * wet) * trod.1 * EASY_SIZE / (self.radius * self.half),
        }
    }
}

impl Contact {
    /// Bend the tread by a step of slipping, and say how hard the ground
    /// pushes back along the wheel and across it, N, and whether it slides.
    /// `slide` is how fast the bottom of the tyre goes over the ground.
    pub fn pull(&self, tread: &mut Vec2, slide: Vec2, roll: f32, dt: f32) -> (Vec2, bool) {
        // Hold is best with the tread bent twice this far.
        let bend = (self.peak * RELAX * 0.5).max(self.limit / STIFFEST);
        *tread = (*tread + slide * dt) / (1.0 + roll.abs() / RELAX * dt);
        let bent = tread.length() / bend;
        let sliding = bent > 2.0;
        if sliding {
            *tread *= 2.0 / bent;
        }
        let bent = bent.min(2.0);
        let mut f = -*tread * (self.limit * (1.0 - bent * 0.25) / bend) - slide * self.limit * DAMPING * (1.0 - bent * 0.5);
        f = f.clamp_length_max(self.limit);
        if sliding {
            f *= self.keep + (1.0 - self.keep) * (-slide.length() / 1.5).exp();
        }
        (f, sliding)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Slip held steady for a while: the share of its best hold it settles at.
    fn holds(surface: Surface, slip: f32) -> f32 {
        let tyre = crate::rover::Build::default().tyre;
        let c = tyre.on(surface, 0.0, 0.0, (1.0, 1.0), 64.0);
        let mut tread = Vec2::ZERO;
        let mut f = Vec2::ZERO;
        for _ in 0..240 {
            (f, _) = c.pull(&mut tread, Vec2::new(0.0, 5.0 * slip), 5.0, 1.0 / 240.0);
        }
        f.length() / c.limit
    }

    #[test]
    fn it_warns_before_it_lets_go_and_gravel_warns_longest() {
        for surface in [Surface::Asphalt, Surface::Gravel, Surface::Grass, Surface::Snow] {
            let (peak, _) = character(surface);
            let [little, most, far] = [0.3, 0.98, 6.0].map(|share| holds(surface, peak * share));
            assert!(little < 0.75 && most > 0.95 && far < most && far > 0.75, "{surface:?}: {little} {most} {far}");
        }
        assert!(holds(Surface::Gravel, 0.1) < holds(Surface::Asphalt, 0.1));
    }
}
