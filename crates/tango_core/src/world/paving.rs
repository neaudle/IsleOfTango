// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What years of use and weather have done to the roads. Stretches somebody
//! looks after stay whole; between them the tarmac cracks, sinks and gets
//! patched, and gravel is thrown out of the wheel lines and into holes.
//!
//! Every hole and patch is one thing in one place, so the wheels, the mesh
//! and the shader that draws the road close to all agree about it. Holes
//! keep to one side for a dozen metres at a time: there is always a line
//! past them for whoever is looking.

use super::{Surface, World};
use crate::noise::{fbm, mix, rand01, smoothstep};
use glam::{Vec2, Vec3Swizzles};

/// How far either side of the middle the wheels of other traffic run, m.
pub const LINE: f32 = 0.8;
/// How far along the road one side of it keeps its holes, m.
const RUN: f32 = 12.0;
/// How far apart along the road holes are thought about, m.
const PACE: f32 = 1.5;

/// A hole in a road, or a patch over an old one.
#[derive(Clone, Copy, Debug)]
pub struct Flaw {
    pub at: Vec2,
    /// Unit vector down its length.
    pub way: Vec2,
    pub half: Vec2,
    /// How deep it goes, m. A patch stands a little proud: less than nothing.
    pub depth: f32,
    /// What makes its outline its own, radians.
    pub turn: f32,
}

impl Flaw {
    /// How far into it a point is: 0 outside .. 1 on its floor.
    /// `soil.wgsl` has the same sum.
    pub fn inside(&self, p: Vec2) -> f32 {
        let off = p - self.at;
        let q = Vec2::new(off.dot(self.way), self.way.perp_dot(off)) / self.half;
        if self.depth < 0.0 {
            return 1.0 - smoothstep(0.93, 1.0, q.abs().max_element());
        }
        let r = q.length();
        if r > 1.25 {
            return 0.0;
        }
        let a = q.y.atan2(q.x);
        let ragged = 1.0 + 0.13 * (3.0 * a + self.turn).sin() + 0.08 * (5.0 * a - 2.0 * self.turn).sin();
        1.0 - smoothstep(0.45, 1.0, r / ragged)
    }
}

/// How stones lie across a gravel road: 1 rolled firm in the wheel lines,
/// down to -1 loose on the crown and along the edges.
pub fn packed(lateral: f32, worn: f32) -> f32 {
    let off = (lateral.abs() - LINE) / 0.34;
    let line = (-off * off).exp();
    mix(-(0.35 + 0.65 * worn), 1.0 - 0.35 * worn, line)
}

impl World {
    /// Ages every road. Done once all of them are down, so that a junction
    /// or a ford can be left alone.
    pub(super) fn wear_roads(&mut self) {
        for r in 0..self.roads.len() {
            let road = &self.roads[r];
            let (kind, hw) = (road.kind, road.half_width);
            let flat: Vec<Vec2> = road.pts.iter().map(|p| p.xz()).collect();
            // Yards and landings are kept free of holes, but a yard ages.
            let (yard, landing) = (hw > 3.0, road.name == "Jetty" || road.name.ends_with("Slip"));
            let worn: Vec<f32> = flat
                .iter()
                .enumerate()
                .map(|(i, p)| {
                    let bad = smoothstep(-0.28, 0.32, fbm(i as f32 * 4.0 / 95.0, r as f32 * 7.3, 2, self.seed ^ 81));
                    let kept = self.dry.iter().map(|(c, reach)| 1.0 - smoothstep(reach * 0.35, reach * 0.85, c.distance(*p))).fold(0.0, f32::max);
                    // The exposed last bend on the Hook gets little maintenance.
                    if road.name == "Hook Road" && p.distance(*flat.last().unwrap()) < 95.0 {
                        return 0.94;
                    }
                    if yard { 0.5 } else { (0.1 + 0.85 * bad) * (1.0 - 0.7 * kept) * if landing { 0.4 } else { 1.0 } }
                })
                .collect();
            let mut flaws: Vec<Vec<Flaw>> = vec![Vec::new(); flat.len().saturating_sub(1)];
            if !landing && !matches!(kind, Surface::Dirt | Surface::Sand) {
                for (s, found) in flaws.iter_mut().enumerate() {
                    let (a, b) = (flat[s], flat[s + 1]);
                    let long = a.distance(b);
                    let way = (b - a) / long;
                    for k in 0..(long / PACE).round() as i32 {
                        let id = s as i32 * 8 + k;
                        let roll = |salt: u32| rand01(id, r as i32, self.seed ^ (8300 + salt));
                        let t = ((k as f32 + 0.5) * PACE / long).min(1.0);
                        let w = mix(worn[s], worn[s + 1], t);
                        let spot = a.lerp(b, t);
                        let ends = spot.distance(flat[0]).min(spot.distance(flat[flat.len() - 1]));
                        if ends < 6.0 || !self.alone(r, spot) {
                            continue;
                        }
                        let run = ((s as f32 + t) * 4.0 / RUN) as i32;
                        let side = if rand01(run, r as i32, self.seed ^ 8320) < 0.5 { -1.0 } else { 1.0 };
                        let turn = roll(5) * std::f32::consts::TAU;
                        if !yard && roll(0) < smoothstep(0.35, 0.95, w) * if kind == Surface::Asphalt { 0.4 } else { 0.5 } {
                            let size = 0.15 + 0.21 * roll(1) * roll(2).sqrt();
                            let lateral = side * (0.45 + 0.95 * roll(3)).min(hw - 0.5);
                            found.push(Flaw {
                                at: spot + way.perp() * lateral,
                                way,
                                half: Vec2::new(size * (1.0 + 0.5 * roll(4)), size),
                                depth: (size * 0.2).clamp(0.028, 0.065),
                                turn,
                            });
                        } else if kind == Surface::Asphalt && k == 0 && roll(6) < 0.12 + 0.35 * w {
                            // Now and then a trench right across, mostly a square of new tar.
                            let trench = roll(7) < 0.18;
                            let half = if trench { Vec2::new(0.32, hw - 0.15) } else { Vec2::new(0.5 + 1.0 * roll(8), 0.35 + 0.55 * roll(9)) };
                            let lateral = if trench { 0.0 } else { (roll(10) * 2.0 - 1.0) * (hw - half.y - 0.2) };
                            found.push(Flaw { at: spot + way.perp() * lateral, way, half, depth: -0.006, turn });
                        }
                    }
                }
            }
            let road = &mut self.roads[r];
            (road.worn, road.flaws) = (worn, flaws);
        }
    }

    /// No other road near enough to share this bit of this one.
    fn alone(&self, road: usize, p: Vec2) -> bool {
        let mut hits = [const { None }; super::MEETING];
        self.road_hits(p.x, p.y, self.base_at(p.x, p.y), &mut hits);
        hits.iter().flatten().all(|h| h.road == road || h.d > self.roads[h.road].half_width + 2.0)
    }

    /// The holes and patches within reach of a point beside a road's `seg`.
    pub(super) fn flaws_near(&self, road: usize, seg: usize) -> impl Iterator<Item = &Flaw> {
        self.roads[road].flaws.iter().take(seg + 2).skip(seg.saturating_sub(1)).flatten()
    }
}
