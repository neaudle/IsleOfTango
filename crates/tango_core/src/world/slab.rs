// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Land made of one lava flow on top of another, all tipped the same way
//! since. The top is one long slope. Wherever the sea or ice has cut down
//! through it the layers show, as a stair of shelves and steep banks that
//! runs on round every hill at the same place in the pile.

use crate::noise::{fbm, mix, smoothstep};
use glam::Vec2;

pub struct Slab {
    /// The coast, all the way round.
    pub coast: Vec<(f32, f32)>,
    /// Which way it rises, from how far that way, over how far, and how high it gets, m.
    pub up: Vec2,
    pub from: f32,
    pub over: f32,
    pub top: f32,
    /// Where ice went down it: x, z, how high the floor is and half how wide, m.
    pub glens: Vec<Vec<(f32, f32, f32, f32)>>,
}

/// How thick one flow is, m, and how much of that is the shelf on top of it.
const LAYER: f32 = 30.0;
const SHELF: f32 = 0.58;
/// How wide the beach is all the way round, m, and how steep the sea has cut what is behind it.
const BEACH: f32 = 34.0;
const CLIFF: f32 = 1.05;
/// How high the slope starts, m.
const LOW: f32 = 4.0;
/// How far out its shallows go, m.
const SHALLOWS: f32 = 190.0;

/// The lower of two slopes, with the corner where they meet worn off.
fn lower(a: f32, b: f32, soft: f32) -> f32 {
    let t = (0.5 + 0.5 * (b - a) / soft).clamp(0.0, 1.0);
    mix(b, a, t) - soft * 0.5 * t * (1.0 - t)
}

/// How far down through the layers a cut that has got `deep` really goes.
fn stair(deep: f32) -> f32 {
    let k = deep.max(0.0) / LAYER;
    LAYER * (k.floor() + mix(0.12 * k.fract(), 1.0, smoothstep(SHELF, 1.0, k.fract())))
}

impl Slab {
    /// How far in from the sea, m, and below nothing how far out.
    fn inland(&self, p: Vec2) -> f32 {
        let (mut near, mut inside) = (f32::MAX, false);
        for (k, &a) in self.coast.iter().enumerate() {
            let (a, b) = (Vec2::from(a), Vec2::from(self.coast[(k + 1) % self.coast.len()]));
            let t = ((p - a).dot(b - a) / (b - a).length_squared()).clamp(0.0, 1.0);
            near = near.min(p.distance_squared(a + (b - a) * t));
            if (a.y > p.y) != (b.y > p.y) && p.x < a.x + (p.y - a.y) / (b.y - a.y) * (b.x - a.x) {
                inside = !inside;
            }
        }
        if inside { near.sqrt() } else { -near.sqrt() }
    }

    /// Whether it, or its shallows, could be here.
    fn near(&self, p: Vec2) -> bool {
        const ROUND: f32 = SHALLOWS + 80.0;
        let (lo, hi) = self.coast.iter().fold((Vec2::MAX, Vec2::MIN), |(lo, hi), &c| (lo.min(c.into()), hi.max(c.into())));
        p.cmpge(lo - ROUND).all() && p.cmple(hi + ROUND).all()
    }

    pub(super) fn shape(&self, p: Vec2, land: f32, seed: u32) -> f32 {
        if !self.near(p) {
            return land;
        }
        // The sea has found the soft places.
        let wander = Vec2::new(fbm(p.x / 210.0, p.y / 210.0, 3, seed ^ 31), fbm(p.x / 210.0 + 13.0, p.y / 210.0 - 7.0, 3, seed ^ 32));
        let d = self.inland(p + wander * 52.0) + 16.0 * fbm(p.x / 60.0, p.y / 60.0, 3, seed ^ 33);
        if d < 0.0 {
            return if d < -SHALLOWS { land } else { land.max(d * 0.2) };
        }
        let gone = ((p.dot(self.up) - self.from) / self.over).max(0.0);
        // The top of it is a moor that rolls, so that the wet has hollows to lie in.
        let roll = 20.0 * fbm(p.x / 190.0, p.y / 190.0, 4, seed ^ 34) * smoothstep(0.02, 0.2, gone);
        let top = LOW + self.top * gone.powf(1.25) + roll;
        let beach = 0.085 * d;
        let mut cut = lower(top, beach + CLIFF * (d - BEACH).max(0.0), 12.0);
        for glen in &self.glens {
            let nearest = glen
                .windows(2)
                .map(|w| {
                    let (a, b) = (Vec2::new(w[0].0, w[0].1), Vec2::new(w[1].0, w[1].1));
                    let t = ((p - a).dot(b - a) / (b - a).length_squared()).clamp(0.0, 1.0);
                    (p.distance(a + (b - a) * t), mix(w[0].2, w[1].2, t), mix(w[0].3, w[1].3, t))
                })
                .min_by(|a, b| (a.0 - a.2).total_cmp(&(b.0 - b.2)));
            if let Some((off, floor, half)) = nearest {
                let up = (off - half).max(0.0);
                cut = lower(cut, floor + off * 0.03 + up * 0.32 + up * up / 150.0, 10.0);
            }
        }
        let deep = (top - cut).max(0.0);
        // Down by the beach there are no steps left.
        let much = 0.85 * smoothstep(5.0, 20.0, cut) * smoothstep(0.0, 6.0, deep);
        land.max(mix(cut, top - stair(deep), much)).max(cut.min(beach))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cut_goes_down_in_shelves_and_never_back_up() {
        let mut last = 0.0;
        for k in 0..2000 {
            let deep = stair(k as f32 * 0.05);
            assert!(deep >= last - 1e-3);
            last = deep;
        }
        // Half way down a layer is still nearly on top of it.
        assert!(stair(LAYER * 0.45) < LAYER * 0.15);
        assert!((stair(LAYER * 3.0) - LAYER * 3.0).abs() < 0.01);
    }
}
