// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The animal under the clothes: slim above, heavy in the haunch, up on its
//! toes, with fur that pales underneath and darkens towards the paws.

use super::{Follows, NAPE, PELVIS, Rest, SPINE, dress, tail_radius};
use crate::faces::sculpt::{Rgb, Skin, ball, carve, ease, hex, join, lock, taper};
use crate::people_view::TAIL;
use bevy::prelude::*;
use std::f32::consts::TAU;
use tango_core::people::{Build, Kind, Marking};

/// The same point on the right-hand side.
pub fn fold(p: Vec3) -> Vec3 {
    Vec3::new(p.x.abs(), p.y, p.z)
}

/// Across a dragon's tail, one wide: a rounded ridge along the back, broad
/// low corners, and nearly flat beneath with a shallow crease up the middle.
fn slab(x: f32, y: f32) -> f32 {
    let y = y - 0.15 * (-(x / 0.3).powi(2)).exp() * ease(0.0, 0.5, -y);
    let (at, top, low) = (Vec2::new(x, y), Vec2::new(0.0, 0.58), Vec2::new(0.6, -0.4));
    let near = |a: Vec2, b: Vec2| (at - a - (b - a) * ((at - a).dot(b - a) / (b - a).length_squared()).clamp(0.0, 1.0)).length();
    let edge = near(top, low).min(near(Vec2::new(0.0, low.y), low));
    let inside = y > low.y && (low - top).perp_dot(at - top) < 0.0;
    (if inside { -edge } else { edge }) - 0.42
}

pub struct Form<'a> {
    pub b: &'a Build,
    pub young: bool,
    pub r: Rest,
    pub k: f32,
    /// How many times bigger than the finest the strokes are.
    pub grain: f32,
}

impl<'a> Form<'a> {
    pub fn new(b: &'a Build, young: bool, grain: f32) -> Form<'a> {
        Form { b, young, r: Rest::new(b), k: b.bulk, grain }
    }

    /// Hips and belly, without the chest.
    pub fn hips(&self, q: Vec3) -> f32 {
        let k = self.k;
        let mut d = ball(q, Vec3::new(0.0, 5.1, 0.02), Vec3::new(1.05 * k, 0.8, 0.86 * k));
        let m = self.haunch() * k;
        d = join(d, ball(q, Vec3::new(0.54 * k, 4.9, 0.4 * k), Vec3::new(0.64 * m, 0.76, 0.68 * m)), 0.3);
        let belly = if self.b.kind == Kind::Bear { 0.88 } else { 0.64 };
        join(d, taper(q, Vec3::new(0.0, 5.6, -0.02), Vec3::new(0.0, 6.7, -0.03), belly * k, 0.7 * k, 1.0), 0.45)
    }

    pub fn trunk(&self, q: Vec3) -> f32 {
        let k = self.k;
        let mut d = join(self.hips(q), ball(q, Vec3::new(0.0, 7.3, -0.05), Vec3::new(0.94 * k, 1.05, 0.76 * k)), 0.5);
        d = join(d, ball(q, Vec3::new(0.8 * k, 7.92, 0.0), Vec3::new(0.48, 0.4, 0.44)), 0.4);
        join(d, taper(q, Vec3::new(0.0, 8.0, 0.0), Vec3::new(0.0, 9.3, -0.2), 0.52, 0.46, 1.0), 0.35)
    }

    /// An arm as far as `upto`: 1 is the elbow and 2 the wrist.
    pub fn arm(&self, q: Vec3, grow: f32, upto: f32) -> f32 {
        let (r, k) = (&self.r, self.k);
        let d = taper(q, r.shoulder, r.elbow, 0.4 * k + grow, 0.31 * k + grow, 1.0);
        let d = join(d, taper(q, r.elbow, r.wrist, 0.31 * k + grow, 0.23 * k.max(0.95) + grow, 1.0), 0.12);
        d.max((q - r.shoulder).dot(r.arm) - upto * 1.7)
    }

    /// How heavy they are behind and in the thigh.
    fn haunch(&self) -> f32 {
        let kind = match self.b.kind {
            Kind::Dragon | Kind::Hare => 1.14,
            Kind::Fish => 1.1,
            Kind::Canine => 1.06,
            Kind::Bear => 1.0,
        };
        if self.young { 0.5 + 0.5 * kind } else { kind }
    }

    /// A leg as far as `upto`: 1 is the knee, 2 the hock and 3 the ground.
    pub fn leg(&self, q: Vec3, grow: f32, upto: f32) -> f32 {
        let (r, k) = (&self.r, self.k);
        let m = self.haunch() * k;
        let bones = [(r.hip, r.knee, 0.7 * m, 0.42 * k), (r.knee, r.hock, 0.43 * k, 0.25 * k), (r.hock, r.toe + Vec3::new(0.0, 0.36, -0.12), 0.27 * k, 0.29 * k)];
        let mut d = f32::MAX;
        for (i, (a, b, ra, rb)) in bones.into_iter().enumerate() {
            let t = (upto - i as f32).min(1.0);
            if t <= 0.0 {
                break;
            }
            let end = a.lerp(b, t);
            let mut limb = taper(q, a, end, ra + grow, ra + (rb - ra) * t + grow, 1.0);
            if i == 0 {
                // The heavy back of the thigh.
                limb = join(limb, taper(q, a + Vec3::new(0.0, -0.3, 0.34 * k), a.lerp(b, 0.56) + Vec3::Z * 0.2, 0.58 * m + grow, 0.42 * m + grow, 1.0), 0.3);
                // And the front of it, full until just over the knee.
                limb = join(limb, ball(q, a.lerp(b, 0.5) + Vec3::new(0.06, 0.0, -0.1) * k, Vec3::new(0.56 * m, 0.95, 0.52 * m) + grow), 0.25);
            } else if i == 1 {
                // High up and all behind, so that it goes in again above the heel.
                let calf = a.lerp(b, 0.3) + Vec3::Z * 0.19 * k;
                limb = join(limb, ball(q, calf, Vec3::new(0.35, 0.68, 0.33) * k + grow), 0.25);
            } else {
                // The point of the heel, up off the ground.
                limb = join(limb, ball(q, a + Vec3::new(0.0, 0.04, 0.15) * k, Vec3::new(0.21, 0.3, 0.23) * k + grow), 0.14);
            }
            if t < 1.0 {
                limb = limb.max((q - end).dot((b - a).normalize()));
            }
            d = if i == 0 { limb } else { join(d, limb, 0.16) };
        }
        d
    }

    /// How big paws are drawn.
    fn paw(&self) -> f32 {
        let kind = match self.b.kind {
            Kind::Bear => 1.08,
            Kind::Canine => 1.0,
            Kind::Dragon | Kind::Hare | Kind::Fish => 0.92,
        };
        kind * if self.young { 1.12 } else { 1.0 }
    }

    /// And the hind ones, which have all of them to carry.
    fn sole(&self) -> f32 {
        let kind = match self.b.kind {
            Kind::Bear => 1.3,
            Kind::Canine | Kind::Dragon => 1.24,
            Kind::Fish => 1.18,
            Kind::Hare => 1.12,
        };
        kind * if self.young { 1.1 } else { 1.0 } * self.k.clamp(0.9, 1.15)
    }

    fn foot(&self, q: Vec3) -> f32 {
        let (m, x) = (self.sole(), self.r.toe.x);
        let mut d = ball(q, Vec3::new(x, 0.3, -0.48), Vec3::new(0.38 * m, 0.34, 0.6));
        for (from, to) in self.toes() {
            // Up over the knuckle, down to the ground, and a gap before the next.
            let knuckle = from.lerp(to, 0.45) + Vec3::Y * 0.12 * m;
            let toe = join(taper(q, from, knuckle, 0.18 * m, 0.19 * m, 1.0), taper(q, knuckle, to, 0.19 * m, 0.175 * m, 1.0), 0.06);
            d = join(d, toe, 0.07);
        }
        d.max(-q.y)
    }

    fn toes(&self) -> [(Vec3, Vec3); 3] {
        let (m, x) = (self.sole(), self.r.toe.x);
        let long = if self.b.kind == Kind::Hare { 0.35 } else { 0.0 };
        [(-1.0, 0.0), (0.0, 0.16), (1.0, 0.0)].map(|(s, on)| (Vec3::new(x + s * 0.23 * m, 0.3, -0.62), Vec3::new(x + s * 0.4 * m, 0.17 * m, -0.9 * m - on - long)))
    }

    /// A point as the hand sees it: down the arm, out of the palm, and
    /// towards the thumb.
    fn in_hand(&self, q: Vec3) -> Vec3 {
        let d = q - self.r.wrist;
        Vec3::new(d.dot(self.r.arm), d.dot(self.r.palm), -d.z) / self.paw()
    }

    fn from_hand(&self, h: Vec3) -> Vec3 {
        self.r.wrist + (self.r.arm * h.x + self.r.palm * h.y + Vec3::NEG_Z * h.z) * self.paw()
    }

    /// Three fingers and a thumb, root to tip, as the hand sees them.
    fn fingers(&self) -> [(Vec3, Vec3); 4] {
        let stub = if self.young { 0.8 } else { 1.0 };
        let finger = |f: f32, long: f32| (Vec3::new(0.6, 0.0, f), Vec3::new(0.6 + long * stub, 0.05, f * 1.5));
        [finger(-0.25, 0.5), finger(0.0, 0.62), finger(0.25, 0.56), (Vec3::new(0.2, 0.03, 0.22), Vec3::new(0.2 + 0.42 * stub, 0.1, 0.64))]
    }

    fn hand(&self, q: Vec3) -> f32 {
        let h = self.in_hand(q);
        let mut d = ball(h, Vec3::new(0.36, 0.0, 0.0), Vec3::new(0.44, 0.19, 0.36));
        for (from, to) in self.fingers() {
            d = join(d, taper(h, from, to, 0.135, 0.115, 1.0), 0.07);
        }
        d * self.paw()
    }

    /// How far down the tail a point is, 0 to 1.
    fn down_tail(&self, p: Vec3) -> f32 {
        ((p - self.r.tail).dot(self.r.along_tail) / self.r.trail).clamp(0.0, 1.0)
    }

    /// Straight up out of the back of the tail.
    fn ridge(&self) -> Vec3 {
        Vec3::X.cross(-self.r.along_tail).normalize()
    }

    fn tail(&self, p: Vec3) -> f32 {
        let f = self.down_tail(p);
        let r = tail_radius(self.b, f);
        let off = p - self.r.tail - self.r.along_tail * self.r.trail * f;
        if self.b.kind == Kind::Fish {
            // Deeper than it is wide, the more so towards the fan.
            let thin = 1.0 + 0.6 * f;
            return ((off * Vec3::new(thin, 1.0, 1.0)).length() - r) * 0.8 / thin;
        }
        if self.b.kind == Kind::Dragon {
            // Rounded off at both ends, or it would run on out through their front.
            let across = (slab(off.x.abs() / r, off.dot(self.ridge()) / r) + 1.0) * r;
            return (across.hypot(off.dot(self.r.along_tail)) - r) * 0.7;
        }
        (off.length() - r) * 0.8
    }

    /// All the fur there is, clothes or no clothes, but for the paws.
    pub fn frame(&self, p: Vec3) -> f32 {
        let q = fold(p);
        let d = join(self.trunk(q), self.leg(q, 0.0, 3.0), 0.3);
        let d = join(d, self.arm(q, 0.0, 2.0), 0.28);
        join(d, self.tail(p), 0.4)
    }

    /// Shade where one part of them comes close to another.
    pub fn shade(&self, p: Vec3, n: Vec3) -> f32 {
        let from = p + n * 0.42;
        let open = self.frame(from).min(dress::top(self, from)).min(dress::trousers(self, from));
        0.6 + 0.4 * (open / 0.42).clamp(0.0, 1.0)
    }

    /// Ragged edges, where one colour of fur grows into another.
    fn ragged(&self, p: Vec3) -> f32 {
        ((p.x + 0.4 * p.y) * 13.0).sin() * 0.5 + ((p.z - 0.3 * p.y) * 17.0 + 1.0).sin() * 0.5
    }

    fn coat(&self, p: Vec3, n: Vec3) -> Rgb {
        let (b, r, q) = (self.b, &self.r, fold(p));
        let (fur, pale, paws, mark) = (hex(b.fur), hex(b.pale), hex(b.paws), hex(b.face.mark));
        let rough = self.ragged(p);
        let on_tail = (1.0 - ease(-0.1, 0.2, self.tail(p))) * ease(0.02, 0.1, self.down_tail(p));
        // Pale down the throat and the belly, and along under the tail.
        let front = ease(0.25, 0.6, -n.z) * (1.0 - ease(0.42, 0.62, q.x)) * ease(4.4, 4.9, p.y);
        let mut colour = fur.lerp(pale, front.max(on_tail * if b.kind == Kind::Dragon { ease(0.0, 0.3, -n.y) } else { ease(0.25, 0.55, -n.y) }));
        // Down the arm, 1 at the elbow and 2 at the wrist; and down the leg.
        let along = (q - r.shoulder).dot(r.arm) / 1.7;
        let down = if q.x > r.shoulder.x && q.y > 4.0 {
            along
        } else if q.y < 4.5 && on_tail < 0.5 {
            1.0 + (r.knee.y - q.y) / (r.knee.y - r.hock.y)
        } else {
            0.0
        };
        if b.kind == Kind::Fish {
            // Dark over the back, a flush of colour along the side, pale beneath.
            let f = self.down_tail(p);
            let high = (p - r.tail - r.along_tail * r.trail * f).dot(self.ridge()) / tail_radius(b, f) + 0.06 * rough;
            let flank = pale.lerp(mark, ease(-0.5, -0.38, high)).lerp(fur, ease(-0.05, 0.07, high));
            colour = colour.lerp(flank, on_tail);
        }
        let marked = match b.face.marking {
            Marking::Stripes | Marking::Spots if b.kind == Kind::Fish => 0.0,
            Marking::Stripes => {
                let limb = ease(0.15, 0.5, (down * 15.0 + rough).cos()) * ease(1.0, 1.25, down);
                let tail = ease(0.1, 0.45, (self.down_tail(p) * 38.0 + 1.6 * n.y).cos()) * on_tail * ease(-0.2, 0.2, n.y);
                limb.max(tail)
            }
            Marking::Spots => {
                let cell = (p.x * 4.1 + p.z * 1.3).sin() * (p.y * 3.7 + p.x).sin() * (p.z * 3.9 - p.y * 1.1).sin();
                ease(0.42, 0.55, cell.abs()) * ease(-0.2, 0.1, n.y + 0.6 * n.x.abs())
            }
            _ => 0.0,
        };
        colour = colour.lerp(mark, marked);
        colour = colour.lerp(paws, ease(1.4, 1.7, down + 0.07 * rough));
        if b.kind == Kind::Canine {
            colour = colour.lerp(pale, on_tail * ease(0.66, 0.74, self.down_tail(p) + 0.03 * rough));
        } else if b.kind == Kind::Hare {
            colour = colour.lerp(pale, on_tail * ease(0.68, 0.8, self.down_tail(p)));
        }
        colour * self.shade(p, n)
    }

    /// The bare pads inside a hand.
    fn pads(&self, q: Vec3, n: Vec3) -> f32 {
        let h = self.in_hand(q);
        if n.dot(self.r.palm) < 0.45 {
            return 0.0;
        }
        let near = |at: Vec3, r: f32| 1.0 - ease(r - 0.03, r + 0.03, Vec2::new(h.x - at.x, h.z - at.z).length());
        self.fingers().iter().map(|(_, tip)| near(*tip, 0.09)).fold(near(Vec3::new(0.4, 0.0, 0.0), 0.2), f32::max)
    }

    pub fn fur(&self) -> Skin {
        let (b, r) = (self.b, &self.r);
        let coat = |p: Vec3, n: Vec3| self.coat(p, n);
        let wide = r.wrist.x + 0.4;
        // Bury the carved seat inside the imported tail before the crop.
        let seat = |p: Vec3| {
            let inset = if b.kind == Kind::Fish { 0.42 * ease(0.85, 1.55, p.z) } else { 0.0 };
            self.frame(p) + inset
        };
        let mut skin = carve(seat, coat, Vec3::new(-wide, 1.0, -2.1), Vec3::new(wide, 9.35, 1.7), 0.085 * self.grain);
        let end = r.tail + r.along_tail * r.trail;
        if b.kind != Kind::Fish && end.z + 0.6 * self.k > 1.6 {
            skin.add(carve(|p| self.frame(p), coat, Vec3::new(-1.3, end.y - 1.1, 1.6), Vec3::new(1.3, r.tail.y + 1.0, end.z + 1.0), 0.09 * self.grain));
        }
        let pad = hex(b.paws).lerp(hex(0xd0787a), 0.62);
        // Paws are finer work, and one of each does for both sides.
        let hand = |q: Vec3| join(self.hand(q), self.arm(q, 0.0, 2.0), 0.16).max(-(q - r.wrist).dot(r.arm) - 0.12);
        let mut paws = carve(hand, |p, n| self.coat(p, n).lerp(pad, self.pads(p, n)), r.wrist - Vec3::new(0.8, 1.7, 1.0), r.wrist + Vec3::new(1.7, 0.7, 0.7), 0.042 * self.grain);
        let foot = |q: Vec3| join(self.foot(q), self.leg(q, 0.0, 3.0), 0.2).max(q.y - 1.1);
        paws.add(carve(foot, coat, Vec3::new(r.toe.x - 1.05, -0.1, -2.2), Vec3::new(r.toe.x + 1.05, 1.2, 0.9), 0.055 * self.grain));
        let claw = hex(0x2a2422);
        for (from, to) in self.fingers() {
            let along = (to - from).normalize();
            let at = |t: f32, dip: f32| self.from_hand(to + along * t + Vec3::Y * dip);
            paws.add(lock(at(0.05, -0.02), at(0.2, -0.03), at(0.32, 0.07), 0.062, 0.8, -r.palm, claw, claw * 1.6));
        }
        for (from, to) in self.toes() {
            let along = (to - from).normalize();
            paws.add(lock(to + along * 0.1 + Vec3::Y * 0.05, to + along * 0.34 + Vec3::Y * 0.07, to + along * 0.5 - Vec3::Y * 0.1, 0.1, 0.8, Vec3::Y, claw, claw * 1.6));
        }
        paws.add(self.feathers());
        skin.add(paws.copy().mirrored());
        skin.add(paws);
        skin.add(self.plume());
        if b.kind == Kind::Fish {
            skin.add(self.fish_tail());
        }
        // Whatever is well under the clothes is never seen.
        skin.without(|p| dress::top(self, p).min(dress::trousers(self, p)) < -0.05)
    }

    /// Longer fur at the wrist, the elbow and the hock, on the right side.
    fn feathers(&self) -> Skin {
        let mut skin = Skin::default();
        let (r, b) = (&self.r, self.b);
        let (fur, paws) = (hex(b.fur), hex(b.paws));
        let shaggy = match b.kind {
            Kind::Canine => 1.0,
            Kind::Bear => 0.9,
            Kind::Hare => 0.75,
            Kind::Dragon => 0.6,
            // Scales.
            Kind::Fish => return skin,
        };
        let sleeve = dress::sleeve(b);
        // Round the back of the wrist, lying along the hand.
        for a in [-1.3f32, -0.65, 0.0, 0.65, 1.3] {
            let out = -r.palm * a.cos() + Vec3::Z * a.sin();
            let root = r.wrist - r.arm * 0.42 + out * 0.17;
            skin.add(lock(root, root + r.arm * 0.2 + out * 0.17, root + r.arm * 0.52 * shaggy + out * 0.27 * shaggy, 0.14, 0.5, out, paws, paws * 1.2));
        }
        if sleeve < 1.0 {
            for (t, long) in [(0.0, 0.5), (0.25, 0.42)] {
                let root = r.elbow + r.arm * t + Vec3::Z * 0.2 * self.k;
                skin.add(lock(root, root + Vec3::Z * 0.2 + r.arm * 0.14, root + Vec3::Z * 0.24 + r.arm * long * shaggy, 0.15, 0.5, Vec3::Z, fur, fur));
            }
        }
        if dress::ankle(b) < 1.8 {
            for (t, long) in [(0.35, 0.4), (0.05, 0.5)] {
                let root = r.hock + Vec3::new(0.0, t, 0.14 * self.k);
                skin.add(lock(root, root + Vec3::Z * 0.2, root + Vec3::new(0.0, -long * shaggy, 0.26 * shaggy), 0.15, 0.5, Vec3::Z, paws, paws * 1.2));
            }
        }
        skin
    }

    /// What grows on the tail.
    fn plume(&self) -> Skin {
        let mut skin = Skin::default();
        let (r, b) = (&self.r, self.b);
        let (fur, pale, hair) = (hex(b.fur), hex(b.pale), hex(b.hair));
        let up = self.ridge();
        let on_tail = |f: f32, a: f32| {
            let out = up * a.cos() + Vec3::X * a.sin();
            (r.tail + r.along_tail * r.trail * f + out * tail_radius(b, f) * 0.86, out)
        };
        match b.kind {
            Kind::Canine => {
                // Broad overlapping sweeps. Keep the inside of the bend
                // close cropped so the pale flag at the end stays distinct.
                let along = r.along_tail;
                for (ring, f) in [0.31, 0.5, 0.68].into_iter().enumerate() {
                    for j in 0..6 {
                        let a = (j as f32 + 0.5 * (ring % 2) as f32) * TAU / 6.0;
                        let (root, out) = on_tail(f, a);
                        let skirt = 0.5 - 0.5 * a.cos();
                        let long = (0.24 + 0.055 * ((j + ring) % 3) as f32) * r.trail;
                        let bend = root + along * long * 0.58 + out * (0.25 + 0.16 * skirt);
                        let tip = root + along * long + out * (0.06 + 0.34 * skirt - 0.13 * ring as f32);
                        let shade = fur.lerp(pale, (ease(0.58, 0.95, skirt) * 0.8).max(ease(0.5, 0.73, f)));
                        skin.add(lock(root, bend, tip, 0.41 * b.bulk, 0.48, out, shade, if ring == 0 { shade } else { pale }));
                    }
                }
                // One hooked point with two shorter wisps parting from it.
                for (a, length, flare) in [(0.0, 1.21, 0.12), (2.1, 1.13, 0.49), (-2.1, 1.06, 0.59)] {
                    let (root, out) = on_tail(0.82, a);
                    let end = r.tail + along * r.trail * length;
                    let bend = root + along * r.trail * 0.19 + out * 0.12 - up * 0.29;
                    skin.add(lock(root, bend, end + out * flare + up * 0.46, 0.39 * b.bulk, 0.72, out, pale, pale));
                }
            }
            Kind::Dragon => {
                // Hair down the ridge of it, and a tuft at the end.
                for j in 0..7 {
                    let f = 0.1 + j as f32 * 0.1;
                    let (root, out) = on_tail(f, 0.0);
                    skin.add(lock(root, root + out * 0.3 + r.along_tail * 0.16, root + out * 0.3 + r.along_tail * 0.62, 0.17 * (1.1 - 0.5 * f), 0.5, Vec3::X, hair * 0.7, hair));
                }
                for (a, w) in [(0.0f32, 0.5), (1.3, 0.34), (-1.3, 0.34), (2.4, 0.24), (-2.4, 0.24)] {
                    let (root, out) = on_tail(0.9, a);
                    skin.add(lock(root, root + r.along_tail * 0.45 + out * w * 0.8, root + r.along_tail * 1.15 + out * w * 0.5, 0.2, 0.5, out, hair * 0.7, hair));
                }
            }
            Kind::Bear | Kind::Hare | Kind::Fish => {}
        }
        skin
    }

    /// The narrow part before the fan lands at the end of the bone chain.
    fn fish_tail(&self) -> Skin {
        use crate::faces::authored::{Part, load};
        use std::sync::OnceLock;
        static PADDLE: OnceLock<Part> = OnceLock::new();
        static SWIFT: OnceLock<Part> = OnceLock::new();
        let (b, r) = (self.b, &self.r);
        let (part, length) = if b.tail < 0.7 {
            (PADDLE.get_or_init(|| load(crate::models::model!("paddle-tail.glb"))), 6.0)
        } else {
            (SWIFT.get_or_init(|| load(crate::models::model!("swift-tail.glb"))), 8.0)
        };
        let (back, pale, ink) = (hex(b.fur), hex(b.pale), hex(b.paws));
        let mut skin = part.tint(|slot, p| match slot {
            "Belly" => pale,
            "Ink" => ink,
            "Ribbon" => hex(b.face.mark),
            "Ray" => back.lerp(pale, 0.16),
            "Foam" => back.lerp(pale, 0.68),
            "Back" if p.z < length => {
                let f = p.z / length;
                let dark = match b.face.marking {
                    Marking::Stripes => ease(-0.2, 0.45, (f * 39.0 + 2.4 * p.y).cos()),
                    Marking::Spots => ease(0.32, 0.78, (f * 29.0 + p.y).sin() * (p.y * 9.0 - f * 8.0).cos()),
                    _ => 0.0,
                };
                back.lerp(ink, dark)
            }
            _ => back,
        });
        let axes = Mat3::from_cols(Vec3::X, self.ridge(), r.along_tail);
        let scale = Vec3::new(b.bulk, b.bulk, r.trail / length);
        for (p, n) in skin.points.iter_mut().zip(&mut skin.normals) {
            *p = r.tail + axes * (*p * scale);
            *n = (axes * (*n / scale)).normalize_or_zero();
        }
        skin
    }

    /// Which bones a point goes with, and how much with each.
    pub fn follows(&self, p: Vec3) -> Follows {
        let (q, r) = (fold(p), &self.r);
        let near = [self.trunk(q), self.leg(q, 0.0, 3.0).min(self.foot(q)), self.arm(q, 0.0, 9.0).min(self.hand(q)), self.tail(p)];
        let least = near.iter().fold(f32::MAX, |a, b| a.min(*b));
        let mut share = near.map(|d| (1.0 - (d - least) / 0.6).max(0.0).powi(2));
        // A broad waist can come close to the inside of a sleeve in the
        // rest pose. Keep the waistband down when the elbow rises.
        let sleeve = ease(1.43 * self.k, 1.63 * self.k, q.x);
        share[2] *= sleeve.max(ease(6.0, 7.3, q.y));
        // The seat stays with the hips, and nothing in the middle with either leg.
        share[1] *= ease(0.0, 0.3, q.x) * (1.0 - ease(4.3, 5.5, q.y));
        share[3] *= ease(0.0, 0.5, (p - r.tail).dot(r.along_tail));
        if share.iter().sum::<f32>() < 1e-3 {
            share[0] = 1.0;
        }
        let mut pull = [0.0f32; 3 + 16 + TAIL];
        let chest = ease(PELVIS.y + 0.1, SPINE.y + 1.0, p.y);
        let nape = ease(NAPE.y - 0.3, NAPE.y + 0.45, p.y);
        pull[0] += share[0] * (1.0 - chest);
        pull[1] += share[0] * chest * (1.0 - nape);
        pull[2] += share[0] * nape;
        let mut chain = |from: usize, share: f32, past: [f32; 3]| {
            let mut left = share;
            for (i, t) in past.into_iter().enumerate() {
                pull[from + i] += left * (1.0 - t);
                left *= t;
            }
            pull[from + 3] += left;
        };
        let side = if p.x < 0.0 { 3 } else { 11 };
        let past = |at: Vec3, a: Vec3, b: Vec3, soft: f32| ease(-soft, soft, (q - at).dot(((at - a).normalize() + (b - at).normalize()).normalize()));
        chain(side, share[1], [past(r.knee, r.hip, r.hock, 0.36), past(r.hock, r.knee, r.toe, 0.24), 1.0 - ease(0.3, 0.75, q.y)]);
        let along = (q - r.wrist).dot(r.arm);
        // The thumb stays with the palm.
        let h = self.in_hand(q);
        let thumb = ease(0.3, 0.4, h.z - 0.12 * h.x);
        chain(side + 4, share[2], [ease(-0.26, 0.26, along + 1.7), ease(-0.2, 0.12, along), ease(0.5, 0.72, h.x) * (1.0 - thumb)]);
        let f = self.down_tail(p) * TAIL as f32;
        for i in 0..TAIL {
            let n = i as f32;
            let begun = if i == 0 { 1.0 } else { ease(n - 0.45, n + 0.45, f) };
            let over = if i + 1 == TAIL { 0.0 } else { ease(n + 0.55, n + 1.45, f) };
            pull[19 + i] += share[3] * (begun - over).max(0.0);
        }
        let mut order: Vec<usize> = (0..pull.len()).collect();
        order.sort_by(|a, b| pull[*b].total_cmp(&pull[*a]));
        let total: f32 = order[..4].iter().map(|i| pull[*i]).sum();
        (std::array::from_fn(|i| order[i] as u16), std::array::from_fn(|i| pull[order[i]] / total))
    }
}

#[test]
fn fish_fans_clear_the_floor_and_move_with_the_last_joint() {
    let game = crate::test_island::new_game();
    let mut checked = [false; 2];
    for person in game.people.iter().filter(|p| p.build.kind == Kind::Fish) {
        let b = &person.build;
        let form = Form::new(b, person.young, 1.0);
        let skin = form.fish_tail();
        let r = &form.r;
        let mut span = [0.0_f32; 2];
        for p in skin.points {
            if (p - r.tail).dot(r.along_tail) <= r.trail {
                continue;
            }
            let height = (p - r.tail).dot(form.ridge()) / b.bulk;
            let side = usize::from(height > 0.0);
            span[side] = span[side].max(height.abs());
            let (bones, weights) = form.follows(p);
            assert_eq!(bones[0] as usize, 19 + TAIL - 1);
            assert!((weights[0] - 1.0).abs() < 1e-4);
        }
        assert!(span.iter().all(|h| (1.8..=super::FAN + 0.001).contains(h)));
        checked[usize::from(b.tail < 0.7)] = true;
    }
    assert_eq!(checked, [true, true]);
}
