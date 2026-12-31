// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A cliff that has come down. Heavy rock on something soft gives way in
//! blocks, and each block turns over backwards as it goes. So every one has a
//! long easy slope towards the wall it came off and a broken face to the sea,
//! and there are hollows behind them that nobody would guess at from the shore.

use crate::noise::{fbm, mix, smoothstep};
use glam::Vec2;

pub struct Slump {
    /// The top of the wall that was left, west to east.
    pub wall: Vec<(f32, f32)>,
    /// How far out what came down has pushed the shore, west to east.
    pub shore: Vec<(f32, f32)>,
    pub blocks: Vec<Block>,
    /// A piece that hangs on the wall, and makes a way up it: x, z, half how
    /// wide and how high, m.
    pub ledge: Vec<(f32, f32, f32, f32)>,
    /// Where it starts and stops, going east, and how far each end takes to come in, m.
    pub ends: (f32, f32),
    pub fade: f32,
}

/// One block that slid.
pub struct Block {
    /// Along the crest: x, z and how high.
    pub crest: Vec<(f32, f32, f32)>,
    /// How steeply it lies back, rise over run.
    pub back: f32,
}

/// The wall: so high at the top of it, so steep, and where the scree starts.
const TOP: f32 = 192.0;
const WALL: f32 = 2.2;
const SCREE: f32 = 78.0;
const REPOSE: f32 = 0.62;
/// How steep a block's broken face is, and how it falls away at each end.
const FACE: f32 = 1.15;
const END: f32 = 0.7;
/// The ground everything has come to rest on, m.
const FLOOR: f32 = 13.0;

/// How far a spot is to the seaward side of a line going east, and how far past the end of it.
fn beyond(line: impl Iterator<Item = Vec2> + Clone, p: Vec2) -> (f32, f32, usize, f32) {
    let next = line.clone().skip(1);
    line.zip(next)
        .enumerate()
        .map(|(k, (a, b))| {
            let way = b - a;
            let t = (p - a).dot(way) / way.length_squared();
            let on = t.clamp(0.0, 1.0);
            let from = p - (a + way * on);
            let side = way.perp_dot(p - a).signum();
            let past = from.dot(way.normalize()).abs();
            (side * from.length(), past, k, on)
        })
        .min_by(|a, b| a.0.abs().total_cmp(&b.0.abs()))
        .unwrap()
}

/// The higher of two heights, with the corner between them filled in.
fn over(a: f32, b: f32, fill: f32) -> f32 {
    let t = (0.5 + 0.5 * (a - b) / fill).clamp(0.0, 1.0);
    mix(b, a, t) + fill * t * (1.0 - t) * 0.5
}

impl Block {
    fn height(&self, p: Vec2, seed: u32) -> f32 {
        let (side, past, k, t) = beyond(self.crest.iter().map(|c| Vec2::new(c.0, c.1)), p);
        let across = (side * side - past * past).max(0.0).sqrt().copysign(side);
        let top = mix(self.crest[k].2, self.crest[k + 1].2, t);
        // The broken face is in buttresses; the back of it is still a moor.
        let ragged = 9.0 * fbm(p.x / 34.0, p.y / 34.0, 3, seed ^ 65);
        let down = if across > 0.0 { ((across + ragged - 4.0) * FACE).max(0.0) } else { -across * self.back + 0.3 * ragged };
        top - down - past * END
    }
}

impl Slump {
    pub(super) fn shape(&self, p: Vec2, land: f32, seed: u32) -> f32 {
        let much = smoothstep(self.ends.0 - self.fade, self.ends.0, p.x) * (1.0 - smoothstep(self.ends.1, self.ends.1 + self.fade, p.x));
        let xz = |line: &[(f32, f32)]| line.iter().map(|&c| Vec2::from(c)).collect::<Vec<_>>();
        if much <= 0.0 || p.y < self.wall.iter().map(|w| w.1).fold(f32::MAX, f32::min) - 60.0 {
            return land;
        }
        let ragged = fbm(p.x / 48.0, p.y / 48.0, 3, seed ^ 64);
        let out = beyond(xz(&self.wall).into_iter(), p).0 + 13.0 * ragged;
        let edge = (TOP - SCREE) / WALL;
        let wall = if out < edge { SCREE + WALL * (edge - out) } else { SCREE - REPOSE * (out - edge) };
        let inland = -beyond(xz(&self.shore).into_iter(), p).0 + 20.0 * ragged;
        // A beach, and behind it hummocks of everything that broke up small.
        let lump = 5.0 * fbm(p.x / 40.0, p.y / 40.0, 3, seed ^ 66);
        let floor = if inland < 0.0 { inland * 0.2 } else { (inland * 0.085).min(2.9 + (inland - 34.0).max(0.0) * 0.45).min(FLOOR + inland * 0.03 + lump) };
        let mut h = over(land.min(wall), floor, 8.0);
        for block in &self.blocks {
            h = over(h, block.height(p, seed), 6.0);
        }
        h = mix(land, h, much);
        // It only ever stood on what was there.
        if inland < 0.0 { h.max(land) } else { self.hung(p, h) }
    }

    /// The way up is cut into the wall on one side and stands out from it on the other.
    fn hung(&self, p: Vec2, land: f32) -> f32 {
        let nearest = self
            .ledge
            .windows(2)
            .map(|w| {
                let (a, b) = (Vec2::new(w[0].0, w[0].1), Vec2::new(w[1].0, w[1].1));
                let t = ((p - a).dot(b - a) / (b - a).length_squared()).clamp(0.0, 1.0);
                (p.distance(a + (b - a) * t) - mix(w[0].2, w[1].2, t), mix(w[0].3, w[1].3, t))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0));
        let Some((out, h)) = nearest else { return land };
        let out = out.max(0.0);
        land.clamp(h - 1.3 * out, h + 1.9 * out)
    }

    /// Everything here that rain should leave alone: it has not been down for long.
    pub(super) fn young(&self) -> Vec<(f32, f32)> {
        let crests = self.blocks.iter().flat_map(|b| b.crest.iter().map(|c| (c.0, c.1)));
        crests.chain(self.wall.iter().copied()).chain(self.ledge.iter().map(|l| (l.0, l.1))).collect()
    }
}
