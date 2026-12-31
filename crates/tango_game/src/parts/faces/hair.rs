// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Hair. Every lock grows from a parting, lies along the skull as far as it
//! reaches and falls free from there, and the ones above lie over the ones
//! below, so that a head of it has a shape from behind as well. The fringe
//! stops short of the eyes: whatever else hair is for, faces have to be read.
//!
//! Directions round the head are in degrees: 0 is over the nose, 90 the right
//! ear (+x) and 180 the nape; and up from level with the middle of the skull.

use super::sculpt::{LOCK, Rgb, Skin, ease};
use bevy::prelude::*;
use tango_core::noise::rand01;
use tango_core::people::Hair;

/// The middle of the skull and half its size.
const MID: Vec3 = Vec3::new(0.0, 0.15, 0.14);
const HALF: Vec3 = Vec3::new(1.0, 0.92, 1.0);

/// A point this far off the skull.
fn on((round, up): (f32, f32), off: f32) -> Vec3 {
    let ((s, c), (rise, level)) = (round.to_radians().sin_cos(), up.to_radians().sin_cos());
    MID + Vec3::new(s * level, rise, -c * level) * (HALF + off)
}

/// The colours a lock is painted in.
#[derive(Clone, Copy)]
pub struct Dye {
    pub deep: Rgb,
    pub hair: Rgb,
    pub bright: Rgb,
}

/// One lock, drawn through `path` to a point: thick in the middle, with dark
/// edges, a ridge down it and a streak of light `shine` of the way along.
/// It has the points of a `sculpt::lock`, in the same order.
fn wisp(path: &[Vec3], wide: f32, flat: f32, dye: Dye, shine: f32) -> Skin {
    // Finely first, then in even steps.
    let last = path.len() - 1;
    let along = |u: f32| {
        let i = (u as usize).min(last - 1);
        let t = u - i as f32;
        let p = |k: isize| path[(i as isize + k).clamp(0, last as isize) as usize];
        let (a, b, c, d) = (p(-1), p(0), p(1), p(2));
        0.5 * (2.0 * b + (c - a) * t + (2.0 * a - 5.0 * b + 4.0 * c - d) * t * t + (3.0 * b - a - 3.0 * c + d) * t * t * t)
    };
    const FINE: usize = 48;
    let line: Vec<Vec3> = (0..=FINE).map(|n| along(n as f32 / FINE as f32 * last as f32)).collect();
    let mut gone = vec![0.0; FINE + 1];
    for n in 1..=FINE {
        gone[n] = gone[n - 1] + line[n].distance(line[n - 1]);
    }
    let at = |t: f32| {
        let to = t * gone[FINE];
        let n = gone.partition_point(|g| *g < to).clamp(1, FINE);
        line[n - 1].lerp(line[n], ((to - gone[n - 1]) / (gone[n] - gone[n - 1]).max(1e-5)).clamp(0.0, 1.0))
    };
    let (rings, round) = LOCK;
    let mut skin = Skin::default();
    let mut face = Vec3::ZERO;
    for i in 0..=rings {
        let t = i as f32 / rings as f32;
        let p = at(t);
        let way = (at((t + 0.03).min(1.0)) - at((t - 0.03).max(0.0))).normalize_or(Vec3::NEG_Y);
        // Flat to the head, and to the neck under it.
        let from = MID.with_y(p.y.clamp(-0.1, 0.5));
        let off = (p - from).normalize_or(Vec3::Y).reject_from(way);
        face = if off.length() > 0.3 || face == Vec3::ZERO { off.try_normalize().unwrap_or(way.any_orthonormal_vector()) } else { face.reject_from(way).normalize_or(off) };
        let across = way.cross(face).normalize_or(Vec3::X);
        let w = wide * (0.5 + 0.5 * ease(0.0, 0.4, t)) * (1.0 - t.powf(2.8)).max(0.004);
        for k in 0..round {
            let (s, c) = (k as f32 / round as f32 * std::f32::consts::TAU).sin_cos();
            skin.points.push(p + across * c * w + face * (s + 0.25 * s.max(0.0).powi(3)) * w * flat);
            let body = dye.deep.lerp(dye.hair, ease(0.0, 0.4, t)).lerp(dye.bright, 0.7 * ease(0.55, 1.0, t));
            let edge = body.lerp(dye.deep, 0.75 * ease(0.6, 1.0, c.abs()) * (1.0 - 0.6 * t));
            let lit = ease(0.6, 1.0, s) * (1.0 - ease(0.05, 0.17, (t - shine).abs()));
            skin.colours.push(edge.lerp((dye.bright * 1.25 + 0.035).min(Vec3::ONE), 0.75 * lit));
        }
    }
    for i in 0..rings as u32 {
        for k in 0..round as u32 {
            let r = round as u32;
            let (a, b, c, d) = (i * r + k, i * r + (k + 1) % r, (i + 1) * r + (k + 1) % r, (i + 1) * r + k);
            skin.faces.extend([a, b, c, a, c, d]);
        }
    }
    skin.smooth();
    skin.facing_out();
    skin
}

/// A lock that lies on the head and then falls.
struct Fall {
    /// Where it grows, what it passes over and where it leaves the head.
    root: (f32, f32),
    over: (f32, f32),
    leaves: (f32, f32),
    /// How far it goes from there: down, away from the head, and round to the right.
    drop: f32,
    kick: f32,
    sweep: f32,
    wide: f32,
    /// How far off the skull it lies.
    puff: f32,
}

/// Locks all the way round the back, from one ear to the other.
struct Row {
    /// Where the first of them is, and how many there are.
    from: f32,
    many: i32,
    leaves: f32,
    drop: f32,
    kick: f32,
    wide: f32,
    puff: f32,
}

const fn row(from: f32, many: i32, leaves: f32, drop: f32, kick: f32, wide: f32, puff: f32) -> Row {
    Row { from, many, leaves, drop, kick, wide, puff }
}

/// Close under the rest, for when a head is bent and the others part.
const NAPE: Row = row(108.0, 7, -36.0, 0.34, 0.08, 0.36, 0.05);
/// The back of each style, the lowest row first.
const SWEEP: [Row; 4] = [NAPE, row(96.0, 7, -14.0, 0.72, 0.16, 0.36, 0.08), row(104.0, 6, 14.0, 0.62, 0.3, 0.36, 0.17), row(112.0, 5, 40.0, 0.4, 0.36, 0.34, 0.24)];
/// Kicked out at every end.
const SHAG: [Row; 4] = [NAPE, row(100.0, 7, -18.0, 0.34, 0.36, 0.32, 0.07), row(92.0, 7, 10.0, 0.2, 0.46, 0.33, 0.15), row(100.0, 5, 38.0, 0.02, 0.5, 0.31, 0.22)];
const LONG: [Row; 3] = [row(92.0, 7, -12.0, 1.42, 0.08, 0.36, 0.08), row(100.0, 6, 16.0, 1.2, 0.16, 0.36, 0.17), row(112.0, 4, 42.0, 0.9, 0.22, 0.34, 0.24)];

/// Grow a head of hair of this `style`, handing each lock and its tip to `put`.
/// `own` is a number that belongs to whoever it is on.
pub fn grow(style: Hair, young: bool, own: i32, dye: Dye, mut put: impl FnMut(Skin, Vec3)) {
    let v = Vec3::new;
    let mut count = 0;
    let mut odd = |salt: u32| {
        count += 1;
        rand01(own, count, salt) * 2.0 - 1.0
    };
    let short = if young { 0.78 } else { 1.0 };
    let mut falls: Vec<Fall> = Vec::new();
    let back: &[Row] = match style {
        Hair::Sweep => &SWEEP,
        Hair::Shag => &SHAG,
        Hair::Long => &LONG,
        Hair::Bare | Hair::Crest => &[],
    };
    for r in back {
        for n in 0..r.many {
            let round = r.from + (360.0 - 2.0 * r.from) * (n as f32 + 0.5) / r.many as f32 + 5.0 * odd(91);
            falls.push(Fall {
                root: (round, 76.0),
                over: (round, 0.5 * (76.0 + r.leaves)),
                leaves: (round, r.leaves),
                drop: r.drop * (1.0 + 0.24 * odd(92)),
                kick: r.kick * (1.0 + 0.35 * odd(93)),
                sweep: 0.14 * odd(94),
                wide: r.wide * (1.0 + 0.14 * odd(95)),
                puff: r.puff,
            });
        }
    }
    match style {
        Hair::Sweep => {
            // Parted low on one side and thrown across the brow to the other.
            for (over, leaves, drop, sweep, wide) in [
                ((-62.0, 46.0), (-88.0, 8.0), 0.86, -0.05, 0.23),
                ((-52.0, 48.0), (-66.0, 24.0), 0.72, -0.1, 0.2),
                ((64.0, 60.0), (92.0, 10.0), 0.86, 0.05, 0.25),
                ((40.0, 66.0), (72.0, 22.0), 0.7, 0.12, 0.26),
                ((20.0, 66.0), (52.0, 32.0), 0.46, 0.24, 0.27),
                ((4.0, 62.0), (30.0, 36.0), 0.3, 0.26, 0.26),
                ((-12.0, 56.0), (3.0, 37.0), 0.46, 0.16, 0.22),
            ] {
                falls.push(Fall { root: (-36.0, 64.0), over, leaves, drop, kick: 0.1, sweep, wide, puff: 0.19 });
            }
        }
        Hair::Shag => {
            for s in [-1.0, 1.0] {
                falls.push(Fall { root: (40.0 * s, 74.0), over: (66.0 * s, 46.0), leaves: (80.0 * s, 10.0), drop: 0.5, kick: 0.16, sweep: -0.08 * s, wide: 0.24, puff: 0.12 });
            }
            for (round, long) in [(-64.0, 0.42), (-44.0, 0.26), (60.0, 0.42), (40.0, 0.26), (-24.0, 0.36), (20.0, 0.3), (-3.0, 0.52)] {
                falls.push(Fall { root: (0.4 * round, 78.0), over: (0.8 * round, 60.0), leaves: (round, 35.0), drop: long * (1.0 + 0.2 * odd(96)), kick: 0.13, sweep: 0.14 * odd(97), wide: 0.24, puff: 0.18 });
            }
        }
        Hair::Long => {
            // Parted in the middle, a curtain at each side of the face and one lock in front of the shoulder.
            for s in [-1.0, 1.0] {
                for (over, leaves, drop, sweep, wide) in [((62.0, 48.0), (90.0, 4.0), 1.15, 0.04, 0.24), ((50.0, 56.0), (72.0, 18.0), 1.35, 0.0, 0.23), ((34.0, 64.0), (56.0, 34.0), 0.66, 0.12, 0.24), ((20.0, 66.0), (34.0, 38.0), 0.32, 0.22, 0.23)] {
                    falls.push(Fall { root: (4.0 * s, 72.0), over: (over.0 * s, over.1), leaves: (leaves.0 * s, leaves.1), drop: drop * (1.0 + 0.1 * odd(96)), kick: 0.06, sweep: sweep * s, wide, puff: 0.17 });
                }
            }
            falls.push(Fall { root: (-4.0, 72.0), over: (-2.0, 60.0), leaves: (3.0, 40.0), drop: 0.5, kick: 0.12, sweep: 0.08, wide: 0.16, puff: 0.2 });
        }
        Hair::Crest => {
            // Down the back of the neck it lies one row over another.
            for (n, up) in [-30.0, -8.0, 14.0, 36.0, 56.0].into_iter().enumerate() {
                let n = n as f32;
                for s in [-1.0, 0.0, 1.0f32] {
                    let round = 180.0 + s * (19.0 - 2.0 * n) + 4.0 * odd(96);
                    falls.push(Fall { root: (round, up + 48.0), over: (round, up + 26.0), leaves: (round, up), drop: 0.3 - 0.05 * n - 0.06 * s.abs(), kick: 0.34 * (1.0 + 0.3 * odd(97)), sweep: -0.12 * s, wide: 0.24, puff: 0.1 + 0.025 * n });
                }
            }
        }
        Hair::Bare => {}
    }
    for f in &falls {
        let end = on(f.leaves, f.puff);
        let (s, c) = f.leaves.0.to_radians().sin_cos();
        let (out, side) = (v(s, 0.0, -c), v(c, 0.0, s));
        let mid = end - Vec3::Y * f.drop * short * 0.48 + out * f.kick * 0.22 + side * f.sweep * 0.35;
        let tip = end - Vec3::Y * f.drop * short + out * f.kick + side * f.sweep;
        let path = [on(f.root, 0.02), on(f.over, f.puff * 0.9), end, mid, tip];
        put(wisp(&path, f.wide, 0.36, dye, 0.3 + 0.07 * odd(98)), tip);
    }
    // What stands up of its own accord.
    let mut spring = |root: Vec3, bend: Vec3, tip: Vec3, wide: f32| {
        let mid = root * 0.25 + bend * 0.5 + tip * 0.25;
        put(wisp(&[root, mid, tip], wide, 0.42, dye, 0.4), tip);
    };
    match style {
        Hair::Shag => {
            spring(v(-0.06, 1.0, -0.1), v(-0.2, 1.62, -0.2), v(-0.52, 1.5, -0.5), 0.13);
            spring(v(0.08, 1.02, 0.02), v(0.2, 1.52, 0.1), v(0.5, 1.5, 0.22), 0.15);
        }
        Hair::Sweep => spring(v(-0.3, 0.98, -0.1), v(-0.3, 1.42, -0.12), v(0.1, 1.44, -0.35), 0.1),
        Hair::Bare => {
            // A forelock of the coat's own.
            for (x, z, long, lean) in [(-0.26, 0.02, 0.3, -0.24), (0.26, 0.04, 0.28, 0.26), (-0.12, -0.12, 0.42, -0.2), (0.13, -0.14, 0.38, 0.14), (0.0, -0.24, 0.5, 0.06)] {
                spring(v(x, 0.98, z), v(x * 1.3, 1.08 + long * 0.75, z - 0.12), v(x * 1.3 + lean, 1.0 + long, z - 0.42), 0.15);
            }
        }
        Hair::Crest => {
            // It stands up over the crown, each blade leaning back over the next.
            for n in (0..5).rev() {
                let t = n as f32 / 4.0;
                let root = on((if t < 0.5 { 0.0 } else { 180.0 }, 90.0 - 64.0 * (t - 0.5).abs()), -0.06);
                let out = (root - MID).normalize_or(Vec3::Y);
                let long = (0.66 + 0.2 * (t * 3.0).sin()) * short;
                for s in [-1.0, 1.0] {
                    let lean = v(0.13 * s + 0.07 * odd(99), 0.0, 0.0);
                    let tip = root + out * long * 0.85 + v(0.0, -0.1 - 0.2 * t, 0.62) * long + lean * 2.1;
                    spring(root + lean, root + out * long * 0.8 + lean * 1.5 - Vec3::Z * 0.1 * (1.0 - t), tip, 0.27);
                }
            }
            for (from, to, drop) in [(20.0, 34.0, 0.34), (4.0, 14.0, 0.46)] {
                let end = on((to, 42.0), 0.2);
                let tip = end + v(0.2, -drop, -0.1);
                put(wisp(&[on((from, 74.0), 0.0), on((0.7 * to, 60.0), 0.24), end, tip], 0.17, 0.36, dye, 0.35), tip);
            }
        }
        Hair::Long => {}
    }
}
