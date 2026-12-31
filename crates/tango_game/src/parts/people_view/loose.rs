// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What hangs loose on somebody: the ends of a scarf, a long hem and their
//! hair. None of it is posed. It has weight, it is fixed at one end, and the
//! air goes past it, whether that is the wind blowing or them running.
//!
//! The scarf and the hem are sculpted here and bent by bones of their own.
//! Hair is sculpted in `faces`, which reads `Loose::hair`.
//!
//! Lengths on the body are in tenths of a figure's height, as in `bodies`.

use super::bodies::{Girth, PELVIS, Rest, SPINE, skirted};
use super::{Bone, UPPER};
use crate::faces::sculpt::{Skin, ease, hex, lock};
use bevy::prelude::*;
use std::f32::consts::TAU;
use tango_core::people::{Build, Extra};

/// How many parts the end of a scarf bends in.
const LINKS: usize = 5;
/// Where each end of a scarf leaves the knot, and how long it is.
const ENDS: [(Vec3, f32); 2] = [(Vec3::new(0.26, 8.4, -0.82), 3.3), (Vec3::new(0.52, 8.44, -0.68), 2.4)];

/// Where a skirt hangs from, and the ways it can be blown out: front, back and sides.
const WAIST: Vec3 = Vec3::new(0.0, 5.6, 0.0);
pub const PANELS: [Vec3; 4] = [Vec3::NEG_Z, Vec3::Z, Vec3::NEG_X, Vec3::X];

/// Longest step any of it is worked out in, s.
pub const STEP: f32 = 1.0 / 120.0;

/// How quickly the ends of somebody's hair catch up with the rest of it, rad/s.
const WHIP: f32 = 12.0;

/// The bones and the share of each that a point goes with.
type Follows = ([u16; 4], [f32; 4]);

/// The bones this adds to a body, for whoever has something loose on.
pub fn bones(b: &Build) -> Vec<Bone> {
    let mut all = Vec::new();
    if matches!(b.extra, Extra::Scarf(_)) {
        all.extend((0..ENDS.len()).flat_map(|e| (0..LINKS).map(move |i| Bone::Scarf(e, i))));
    }
    if skirted(b) {
        all.extend((0..PANELS.len()).map(Bone::Hem));
    }
    all
}

/// Where one of them turns.
pub fn pivot(bone: Bone) -> Vec3 {
    match bone {
        Bone::Scarf(e, i) => ENDS[e].0 - Vec3::Y * ENDS[e].1 * i as f32 / LINKS as f32,
        _ => WAIST,
    }
}

/// The two ends of a scarf hanging straight down, for bones counted from `first`.
pub fn scarf_ends(b: &Build, grain: f32, first: usize) -> (Skin, Vec<Follows>) {
    const ROUND: usize = 12;
    let (mut skin, mut follows) = (Skin::default(), Vec::new());
    let Extra::Scarf(c) = b.extra else { return (skin, follows) };
    let wool = hex(c);
    for (e, (root, long)) in ENDS.into_iter().enumerate() {
        let rings = (long / (0.11 * grain)).ceil() as usize;
        let mut end = Skin::default();
        for r in 0..=rings {
            let t = r as f32 / rings as f32;
            // Gathered at the knot and let out below it, and closed off at both ends.
            let shut = if r == 0 || r == rings { 0.02 } else { 1.0 };
            let open = ease(0.0, 0.3, t);
            let (wide, thick) = (0.19 + 0.17 * open, 0.12 - 0.03 * open);
            let stripe = ease(0.3, 0.5, (t * long * 14.0).sin());
            for k in 0..ROUND {
                let (s, c) = (k as f32 / ROUND as f32 * TAU).sin_cos();
                // Flat, with round edges.
                let across = c.signum() * c.abs().powf(0.6) * wide;
                end.points.push(root + Vec3::new(across * shut, -t * long, s * thick * shut));
                end.colours.push(wool.lerp(wool * 0.55, stripe));
            }
        }
        let n = ROUND as u32;
        for r in 0..rings as u32 {
            for k in 0..n {
                let (a, b, c, d) = (r * n + k, r * n + (k + 1) % n, (r + 1) * n + (k + 1) % n, (r + 1) * n + k);
                end.faces.extend([a, b, c, a, c, d]);
            }
        }
        end.smooth();
        end.facing_out();
        for k in 0..5 {
            let x = (k as f32 / 4.0 - 0.5) * 0.6;
            let from = root + Vec3::new(x, 0.03 - long, 0.0);
            end.add(lock(from, from - Vec3::Y * 0.17, from + Vec3::new(x * 0.25, -0.36, 0.0), 0.06, 0.7, Vec3::NEG_Z, wool * 0.8, wool));
        }
        for p in &end.points {
            let down = ((root.y - p.y) / long).clamp(0.0, 1.0) * LINKS as f32;
            let joint = (down.round() as usize).clamp(1, LINKS - 1);
            let past = ease(joint as f32 - 0.5, joint as f32 + 0.5, down);
            let at = (first + e * LINKS + joint) as u16;
            follows.push(([at - 1, at, 0, 0], [1.0 - past, past, 0.0, 0.0]));
        }
        skin.add(end);
    }
    (skin, follows)
}

/// Let go of a point on the skirt of a coat or an apron, `free` of the way
/// from the legs under it, for bones counted from `first`.
pub fn let_go(p: Vec3, free: f32, first: usize, follows: &mut Follows) {
    let share = 0.75 * free * ease(5.5, 3.9, p.y);
    let out = Vec3::new(p.x, 0.0, p.z).normalize_or_zero();
    if share <= 0.0 || out == Vec3::ZERO {
        return;
    }
    // It is on one corner or another, so with two of them at most.
    let deep = first + if out.z > 0.0 { 1 } else { 0 };
    let side = first + if out.x > 0.0 { 3 } else { 2 };
    let (index, weight) = *follows;
    let kept = (1.0 - share) / (weight[0] + weight[1]).max(1e-4);
    *follows = ([index[0], index[1], deep as u16, side as u16], [weight[0] * kept, weight[1] * kept, share * out.z * out.z, share * out.x * out.x]);
}

/// How hard air going past at `rel` m/s pulls. Something light hangs at half
/// a right angle in a fresh breeze.
fn drag(rel: Vec3) -> Vec3 {
    rel * rel.length() * 0.3
}

/// Up to nearly `most` and never past it.
pub fn within(x: f32, most: f32) -> f32 {
    most * (x / most).tanh()
}

/// A weight on the end of something: where it is and is meant to be, from
/// the feet and unturned, and how it is going over the ground.
#[derive(Clone, Copy, Default)]
pub struct Bob {
    at: Vec3,
    going: Vec3,
    meant: Vec3,
}

impl Bob {
    /// Whoever it is on has gone `by`, and it has not yet.
    pub fn left_behind(&mut self, by: Vec3) {
        self.at -= by;
        self.meant -= by;
    }

    /// How far it is from where it ought to be.
    pub fn off(&self, to: Vec3) -> Vec3 {
        self.at - to
    }

    pub fn still(at: Vec3) -> Bob {
        Bob { at, going: Vec3::ZERO, meant: at }
    }

    /// Sprung to somewhere that has moved to `to`.
    pub fn step(&mut self, to: Vec3, quick: f32, light: f32, air: Vec3, dt: f32) {
        let steps = (dt / STEP).ceil();
        let h = dt / steps;
        let keeps = (to - self.meant) / dt;
        for n in 1..=steps as u32 {
            let to = self.meant.lerp(to, n as f32 / steps);
            let pull = (to - self.at) * quick * quick - (self.going - keeps) * 0.8 * quick;
            self.going += (pull + drag(air - self.going) * light) * h;
            self.at += self.going * h;
        }
        self.meant = to;
    }
}

#[derive(Default)]
pub struct Loose {
    known: bool,
    /// What a scarf has to lie on.
    girth: Option<Girth>,
    ends: [[Bob; LINKS + 1]; 2],
    hem: Bob,
    locks: [Bob; 3],
    /// How far through a flap everything is.
    beat: f32,
    /// How far the hair over the face, on the left and on the right has
    /// swung: away from the head, and over to the right. Radians.
    pub hair: [Vec2; 3],
    /// How much further, or less far, the ends of it have. They are the last
    /// to hear of anything, and go on past where the rest stops.
    pub tips: [Vec2; 3],
    /// Which way the ends lie, and how fast that is changing.
    trail: [(Vec2, Vec2); 3],
}

/// Push a point of a scarf out of the clothes under it, and out of the upper
/// `arms`, given from shoulder to elbow and `thick` through.
fn off_the_clothes(p: Vec3, girth: &Girth, arms: [(Vec3, Vec3); 2], thick: f32) -> Vec3 {
    /// How far the middle of it lies from what it lies on.
    const LIES: f32 = 0.17;
    let (out, r) = (Vec3::new(p.x, 0.0, p.z), girth.at(p) + LIES);
    let mut p = p;
    if p.y < 9.1 && out.length() < r {
        p = out.normalize_or(Vec3::NEG_Z) * r + Vec3::Y * p.y;
    }
    for (from, to) in arms {
        let along = to - from;
        let near = from + along * ((p - from).dot(along) / along.length_squared()).clamp(0.0, 1.0);
        if p.distance(near) < thick + LIES {
            p = near + (p - near).normalize_or(Vec3::NEG_Z) * (thick + LIES);
        }
    }
    p
}

impl Loose {
    /// They have gone `by` since the last picture. It has not, yet.
    pub fn left_behind(&mut self, by: Vec3) {
        for bob in self.ends.iter_mut().flatten().chain([&mut self.hem]).chain(&mut self.locks) {
            bob.left_behind(by);
        }
    }

    /// Hang all of it on a finished pose. `turn` is the way they face, `wind`
    /// where the air is going, m/s, and `floor` how high the ground is near them.
    pub fn hang(&mut self, b: &Build, turn: Quat, wind: Vec3, floor: impl Fn(Vec3) -> f32, dt: f32, out: &mut Vec<(Bone, Transform)>) {
        let find = |bone: Bone| out.iter().find(|(b, _)| *b == bone).map_or(Transform::IDENTITY, |(_, t)| *t);
        let (torso, pelvis, head) = (find(Bone::Torso), find(Bone::Pelvis), find(Bone::Head));
        let thighs = [-1, 1].map(|s| find(Bone::Thigh(s)));
        let (u, fresh) = (0.1 * b.height, !self.known);
        // The middle of the head, and half the width of it.
        let (brow, big) = (turn * head.translation, head.scale.x * 0.8 * u);
        self.known = true;
        self.beat = (self.beat + (4.0 + 1.6 * wind.length()).min(20.0) * dt).rem_euclid(TAU * 100.0);
        // Nothing flaps in still air, and in a wind nothing hangs still.
        let beat = self.beat;
        let air = |late: f32| {
            let sway = 0.34 * (beat - late).sin() + 0.16 * (beat * 1.7 - late * 1.4 + 1.0).sin();
            wind + Vec3::new(-wind.z, 0.15 * wind.length(), wind.x) * sway
        };

        if matches!(b.extra, Extra::Scarf(_)) {
            let back = turn * torso.rotation;
            let spine = turn * torso.translation;
            let from = |p: Vec3| spine + back * ((p - SPINE) * u);
            let onto = |at: Vec3| back.inverse() * (at - spine) / u + SPINE;
            let girth = self.girth.get_or_insert_with(|| Girth::of(b));
            let rest = Rest::new(b);
            let arms = [-1i8, 1].map(|s| {
                let arm = find(Bone::Upper(s));
                let down = arm.rotation * (rest.arm * Vec3::new(s as f32, 1.0, 1.0)) * UPPER * 10.0 * u;
                (onto(turn * arm.translation), onto(turn * (arm.translation + down)))
            });
            let sleeve = 0.36 * b.bulk + 0.14;
            for (e, (root, long)) in ENDS.into_iter().enumerate() {
                let seg = long * u / LINKS as f32;
                let end = &mut self.ends[e];
                let to = from(root);
                if fresh {
                    *end = std::array::from_fn(|i| Bob::still(to - back * Vec3::Y * seg * i as f32));
                }
                let steps = (dt / STEP).ceil();
                let h = dt / steps.max(1.0);
                for n in 1..=steps as u32 {
                    end[0].at = end[0].meant.lerp(to, n as f32 / steps);
                    for i in 1..=LINKS {
                        let (before, going) = (end[i].at, end[i].going);
                        // Lighter towards the end of it.
                        let light = 0.5 + 0.08 * i as f32;
                        // It streams from the neck, and never for long over their face.
                        let high = ((before.y - to.y) / u).clamp(0.0, 2.0);
                        let pull = drag(air(i as f32 * 1.1 + e as f32 * 2.0) - going) * light - Vec3::Y * (9.8 + 30.0 * high) - going * 1.2;
                        let above = end[i - 1].at;
                        let held = |at: Vec3| above + (at - above).normalize_or(Vec3::NEG_Y) * seg;
                        let mut at = held(before + (going + pull * h) * h);
                        let mut going = (at - before) / h;
                        let on = onto(at);
                        let off = off_the_clothes(on, girth, arms, sleeve);
                        if off != on {
                            // Laid against wool it drags, and it does not bounce.
                            let away = (back * (off - on)).normalize_or_zero();
                            going -= away * going.dot(away).min(0.0);
                            going *= 1.0 - (8.0 * h).min(1.0);
                            at = held(from(off));
                        }
                        // Nor does it go through the back of their head, or the jaw.
                        let clear = 0.95 * big;
                        if at.distance(brow) < clear {
                            at = held(brow + (at - brow).normalize_or(Vec3::NEG_Y) * clear);
                        }
                        // Ducking down is quicker than wool falls. It goes with them, not up over their eyes.
                        let over = to.y + 0.1 * u;
                        if at.y > over && onto(at).z < 0.0 {
                            at = held(at.with_y(over));
                            going.y = going.y.min(0.0);
                        }
                        at.y = at.y.max(floor(at) + 0.02);
                        end[i].at = at;
                        end[i].going = going.clamp_length_max(14.0);
                    }
                }
                end[0].meant = to;
                let home = turn.inverse();
                for i in 0..LINKS {
                    let way = home * (end[i + 1].at - end[i].at).normalize_or(Vec3::NEG_Y);
                    let hung = Quat::from_rotation_arc(torso.rotation * Vec3::NEG_Y, way) * torso.rotation;
                    // Flat against whatever side of them it is on.
                    let mid = onto(end[i].at.midpoint(end[i + 1].at));
                    let side = Vec3::new(mid.x, 0.0, mid.z);
                    let near = 1.0 - ease(0.3, 1.2, side.length() - girth.at(mid));
                    let face = (torso.rotation * side.normalize_or(Vec3::NEG_Z)).reject_from(way) * near;
                    let is = hung * Vec3::NEG_Z;
                    let face = (face + 0.3 * is).normalize_or(is);
                    let lies = Quat::from_axis_angle(way, is.cross(face).dot(way).atan2(is.dot(face))) * hung;
                    out.push((Bone::Scarf(e, i), Transform::from_translation(home * end[i].at).with_rotation(lies)));
                }
            }
        }

        if skirted(b) {
            let deep = 2.0 * u;
            let at = pelvis.translation + pelvis.rotation * ((WAIST - PELVIS) * u);
            let to = turn * (at - Vec3::Y * deep);
            if fresh {
                self.hem = Bob::still(to);
            } else if dt > 0.0 {
                self.hem.step(to, 10.0, 0.8, air(0.0), dt);
            }
            let off = (turn * pelvis.rotation).inverse() * (self.hem.at - to) / deep;
            // A knee coming up brings the cloth with it.
            let rest = Rest::new(b);
            let ahead = |d: Vec3| (-d.z).atan2(-d.y);
            let swung = [0, 1].map(|n| {
                let lies = (rest.knee - rest.hip) * Vec3::new([-1.0, 1.0][n], 1.0, 1.0);
                ahead(pelvis.rotation.inverse() * (thighs[n].rotation * lies)) - ahead(lies)
            });
            let (fore, aft) = (swung[0].max(swung[1]).max(0.0), (-swung[0]).max(-swung[1]).max(0.0));
            // In front and behind it is pushed out by the leg that is
            // further that way, and at each side it goes with the leg there.
            let legs = [(0.8 * fore, 0.0), (aft, 0.0), (0.0, swung[0]), (0.0, swung[1])];
            for (i, (way, (pushed, beside))) in PANELS.into_iter().zip(legs).enumerate() {
                let blown = within(off.dot(way).max(0.0).atan(), 0.85);
                let flap = 0.12 * blown * (beat - i as f32 * 1.3).sin();
                let lift = (blown + flap).max(pushed.min(1.4));
                let turned = Quat::from_rotation_x((0.9 * beside).clamp(-1.0, 1.4)) * Quat::from_axis_angle(Vec3::NEG_Y.cross(way), lift);
                out.push((Bone::Hem(i), Transform::from_translation(at).with_rotation(pelvis.rotation * turned)));
            }
        }

        // Hair hangs partly from the head it is on and partly straight down.
        let skull = turn * head.rotation;
        let levers = [(Vec3::new(0.1, -0.7, -0.8), 15.0), (Vec3::new(-0.6, -1.5, 0.3), 11.0), (Vec3::new(0.6, -1.5, 0.3), 11.0)];
        for (n, (lever, quick)) in levers.into_iter().enumerate() {
            let long = lever.length();
            let fixed = skull * lever;
            let hangs = if n == 0 { fixed } else { (fixed * 0.55 + Vec3::NEG_Y * long * 0.45).normalize_or(Vec3::NEG_Y) * long };
            let to = brow + hangs * big;
            let bob = &mut self.locks[n];
            if fresh {
                *bob = Bob::still(to);
            } else if dt > 0.0 {
                bob.step(to, quick, 0.9, air(n as f32 * 1.9), dt);
            }
            // From where it was sculpted.
            let off = skull.inverse() * (bob.at - brow - fixed * big) / (long * big);
            let (back, side) = (off.z.atan(), off.x.atan());
            self.hair[n] = if n == 0 {
                // Whichever way it is blown, it cannot go into the forehead.
                Vec2::new(within((-back).max(0.45 * back), 0.42), within(side, 0.24))
            } else {
                // Nor can the rest go through the neck.
                let s = lever.x.signum();
                let back = within(back, if back > 0.0 { 0.95 } else { 0.1 });
                Vec2::new(back, within(side, if s * side > 0.0 { 0.7 } else { 0.16 }))
            };
            let root = self.hair[n];
            let (lies, going) = &mut self.trail[n];
            if fresh {
                *lies = root;
            }
            let steps = (dt / STEP).ceil();
            let h = dt / steps.max(1.0);
            for _ in 0..steps as u32 {
                *going += ((root - *lies) * WHIP * WHIP - *going * 0.6 * WHIP) * h;
                *lies += *going * h;
            }
            let past = 1.5 * (*lies - root);
            // The forehead and the neck are in the way of these as well.
            self.tips[n] = Vec2::new(within(past.x, if past.x > 0.0 { 0.7 } else { 0.22 }), within(past.y, 0.5));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1.0 / 60.0;

    /// Somebody with a scarf on, four seconds into this wind and going over
    /// the ground at this pace: them, and where the end of it is from their feet.
    fn stood(wind: Vec3, pace: Vec3, turn: Quat) -> (Build, Vec3, Loose) {
        let game = tango_core::game::Game::new(42);
        let b = game.people.iter().map(|p| p.build).find(|b| matches!(b.extra, Extra::Scarf(_))).expect("a scarf");
        let u = 0.1 * b.height;
        let (mut loose, mut out) = (Loose::default(), Vec::new());
        for _ in 0..240 {
            out.clear();
            out.push((Bone::Torso, Transform::from_translation(SPINE * u)));
            out.push((Bone::Pelvis, Transform::from_translation(PELVIS * u)));
            out.push((Bone::Head, Transform::from_xyz(0.0, 9.6 * u, 0.0)));
            for s in [-1i8, 1] {
                out.push((Bone::Upper(s), Transform::from_translation(Rest::new(&b).shoulder * Vec3::new(s as f32, 1.0, 1.0) * u)));
            }
            loose.left_behind(pace * DT);
            loose.hang(&b, turn, wind, |_| 0.0, DT, &mut out);
        }
        assert!(out.iter().all(|(_, t)| t.is_finite()));
        let tip = loose.ends[0][LINKS].at / u;
        (b, tip, loose)
    }

    #[test]
    fn a_scarf_hangs_down_the_chest_in_still_air_and_streams_when_air_goes_past_it() {
        let (b, hung, still) = stood(Vec3::ZERO, Vec3::ZERO, Quat::IDENTITY);
        assert!(hung.y < 5.6 && hung.z < -0.8 * b.bulk, "it hangs to {hung}");
        assert!(still.hair[1].length() < 0.15, "{}", still.hair[1]);
        // A gale in the face and running flat out into still air are the same air.
        for (wind, pace) in [(Vec3::Z * 9.0, Vec3::ZERO), (Vec3::ZERO, Vec3::NEG_Z * 9.0)] {
            let (_, blown, loose) = stood(wind, pace, Quat::IDENTITY);
            assert!(blown.z > hung.z + 1.2 && blown.y > hung.y + 0.8, "{wind} {pace}: {blown} from {hung}");
            assert!(loose.hair[1].x > still.hair[1].x + 0.3, "hair {}", loose.hair[1]);
        }
    }

    #[test]
    fn the_ends_of_hair_come_after_the_rest_and_go_on_past_it() {
        let (b, _, mut loose) = stood(Vec3::ZERO, Vec3::ZERO, Quat::IDENTITY);
        assert!(loose.tips[1].length() < 0.05, "{}", loose.tips[1]);
        // Off at a run, and then pulled up short.
        let (mut least, mut most) = (0.0f32, 0.0f32);
        for n in 0..180 {
            let mut out = vec![(Bone::Head, Transform::from_xyz(0.0, 0.96 * b.height, 0.0))];
            loose.left_behind(if n < 60 { Vec3::NEG_Z * 6.0 * DT } else { Vec3::ZERO });
            loose.hang(&b, Quat::IDENTITY, Vec3::ZERO, |_| 0.0, DT, &mut out);
            least = least.min(loose.tips[1].x);
            most = most.max(loose.tips[1].x);
        }
        assert!(least < -0.05 && most > 0.05, "{least} to {most}");
        assert!(loose.tips[1].length() < 0.05, "still going: {}", loose.tips[1]);
    }

    #[test]
    fn the_wind_blows_the_same_way_whichever_way_they_face() {
        for turn in [0.0, 1.5, 3.0, 4.5] {
            let turn = Quat::from_rotation_y(turn);
            let went = stood(Vec3::X * 9.0, Vec3::ZERO, turn).1 - stood(Vec3::ZERO, Vec3::ZERO, turn).1;
            assert!(went.x > 0.8, "facing {turn}: {went}");
        }
    }
}
