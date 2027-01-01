// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What they have on. Each garment is the body let out a little and cut off
//! where the cloth stops, so it fits whoever is in it; bibs, aprons and
//! pockets are laid on top of that. Seams and edges are picked out in the
//! wearer's own colour.

use super::shape::{Form, fold};
use crate::faces::sculpt::{Rgb, Skin, ball, carve, ease, hex, join, taper};
use bevy::prelude::*;
use tango_core::people::{Build, Cut, Extra};

/// How a garment hangs: how far it stands off the body, how far down the
/// arm (1 elbow, 2 wrist) and the body it comes, how wide it is at the hem,
/// and how far down the leg the trousers come (1 knee, 2 hock).
struct Pattern {
    loose: f32,
    sleeve: f32,
    hem: f32,
    flare: f32,
    ankle: f32,
}

fn pattern(b: &Build) -> Pattern {
    let (loose, sleeve, hem, flare, ankle) = match b.cut {
        // Trousers stop short of the heel, which would never go through them.
        Cut::Jumper => (0.1, 1.12, 5.0, 1.06, 1.5),
        Cut::Baggy => (0.17, 1.75, 4.75, 1.18, 0.74),
        Cut::Coat => (0.13, 1.84, 3.5, 1.5, 1.62),
        Cut::Smock => (0.12, 1.55, 4.0, 1.42, 1.4),
        Cut::Overalls => (0.09, 1.78, 5.2, 1.0, 1.6),
        Cut::Vest => (0.14, 0.12, 4.95, 1.1, 1.45),
    };
    Pattern { loose, sleeve, hem, flare, ankle }
}

pub fn sleeve(b: &Build) -> f32 {
    pattern(b).sleeve
}

pub fn ankle(b: &Build) -> f32 {
    pattern(b).ankle
}

/// Whether anything they have on hangs clear of their legs.
pub fn skirted(b: &Build) -> bool {
    pattern(b).hem < 4.3 || matches!(b.extra, Extra::Apron(_))
}

/// One shape cut off by another, with the edge turned under.
fn hemmed(shape: f32, by: f32) -> f32 {
    -join(-shape, -by, 0.09)
}

/// Everything above the legs, before collars and pockets.
fn cloth(form: &Form, p: Vec3, grow: f32) -> f32 {
    hang(form, p, grow, pattern(form.b).hem)
}

/// The same, coming down to `hem`, for things worn over it.
fn hang(form: &Form, p: Vec3, grow: f32, hem: f32) -> f32 {
    let (q, cut) = (fold(p), pattern(form.b));
    join(sleeveless(form, p, grow, hem), form.arm(q, cut.loose + 0.02 + grow, cut.sleeve), 0.26)
}

// Cutting the bib from a whole shirt left scraps on the elbows which
// stretched up from the waist whenever somebody raised an umbrella.
fn sleeveless(form: &Form, p: Vec3, grow: f32, hem: f32) -> f32 {
    hemmed(draped(form, p, hem) - grow, hem - p.y).max(p.y - 8.62)
}

/// Round the body, without the sleeves and before it is cut off at `hem`.
fn draped(form: &Form, p: Vec3, hem: f32) -> f32 {
    let (q, k, cut) = (fold(p), form.k, Pattern { hem, ..pattern(form.b) });
    let fall = ((6.0 - p.y) / (6.0 - cut.hem)).clamp(0.0, 1.0);
    // Below the waist it hangs in folds, deeper the further it falls.
    let folds = 0.11 * fall * (cut.flare - 1.0) * (p.x.atan2(p.z) * 9.0).cos();
    let skirt = taper(q, Vec3::new(0.0, 6.1, 0.0), Vec3::new(0.0, cut.hem - 0.4, 0.04), 0.86 * k, 1.02 * k * cut.flare, 1.0) - folds;
    let body = join(form.trunk(q) - cut.loose, skirt - 0.05, 0.3);
    // Over the tops of the legs, not through them, with room to stride under
    // anything long.
    let room = if pattern(form.b).hem < 4.3 { 0.22 } else { 0.09 };
    join(body, form.leg(q, cut.loose + room, 1.0), 0.5)
}

/// How far out from the middle of somebody their clothes come, for things to
/// lie on: at heights from `LOW` to `HIGH`, and round from the front to the back.
pub struct Girth([[f32; 9]; 9]);

impl Girth {
    const LOW: f32 = 4.4;
    const HIGH: f32 = 8.4;

    pub fn of(b: &Build) -> Girth {
        let (form, hem) = (Form::new(b, false, 1.0), pattern(b).hem);
        Girth(std::array::from_fn(|i| {
            let y = Self::LOW + (Self::HIGH - Self::LOW) * i as f32 / 8.0;
            std::array::from_fn(|j| {
                let (s, c) = (j as f32 / 8.0 * std::f32::consts::PI).sin_cos();
                // In from outside until there is cloth, or a scarf wound round the neck.
                let mut r = 3.6;
                for _ in 0..24 {
                    r -= 0.8 * draped(&form, Vec3::new(s * r, y, -c * r), hem);
                }
                r.clamp(if i == 8 { 0.85 } else { 0.3 }, 3.6)
            })
        }))
    }

    /// How far out it is on the side of them that `p` is.
    pub fn at(&self, p: Vec3) -> f32 {
        let up = ((p.y - Self::LOW) / (Self::HIGH - Self::LOW)).clamp(0.0, 1.0) * 8.0;
        let round = p.x.abs().atan2(-p.z) / std::f32::consts::PI * 8.0;
        let (i, j) = ((up as usize).min(7), (round as usize).min(7));
        let across = |row: &[f32; 9]| row[j] + (row[j + 1] - row[j]) * (round - j as f32);
        let (under, over) = (across(&self.0[i]), across(&self.0[i + 1]));
        under + (over - under) * (up - i as f32)
    }
}

/// Rolled or bound edges: at the cuffs, the hem and the neck.
fn edges(form: &Form, p: Vec3) -> f32 {
    let (q, cut) = (fold(p), pattern(form.b));
    let along = (q - form.r.shoulder).dot(form.r.arm) / 1.7;
    let cuff = hemmed(form.arm(q, cut.loose + 0.08, 9.0), ((along - cut.sleeve - 0.02) * 1.7).max((cut.sleeve - 0.13 - along) * 1.7));
    // Overalls go on over the hem.
    let hem = if form.b.cut == Cut::Overalls { f32::MAX } else { hemmed(cloth(form, p + Vec3::Y * 0.03, 0.06), p.y - cut.hem - 0.24) };
    let high = if form.b.cut == Cut::Coat { 9.0 } else { 8.84 };
    let collar = taper(q, Vec3::new(0.0, 8.35, 0.0), Vec3::new(0.0, high, -0.13), 0.66, 0.6, 1.0);
    let collar = hemmed(collar, p.y - high).max(8.3 - p.y);
    cuff.min(hem).min(collar)
}

pub fn top(form: &Form, p: Vec3) -> f32 {
    cloth(form, p, 0.0).min(edges(form, p))
}

pub fn trousers(form: &Form, p: Vec3) -> f32 {
    let (q, cut) = (fold(p), pattern(form.b));
    let seat = (form.hips(q) - 0.07).max(p.y - 5.7);
    join(seat, form.leg(q, 0.08, cut.ankle), 0.25)
}

fn turn_ups(form: &Form, p: Vec3) -> f32 {
    let (q, cut, r) = (fold(p), pattern(form.b), &form.r);
    let (a, b, t) = if cut.ankle <= 1.0 { (r.hip, r.knee, cut.ankle) } else { (r.knee, r.hock, cut.ankle - 1.0) };
    hemmed(form.leg(q, 0.14, cut.ankle + 0.02), (a.lerp(b, t) - q).dot((b - a).normalize()) - 0.22)
}

/// A box with soft corners, for cutting shapes out of cloth.
fn patch(p: Vec3, at: Vec3, half: Vec3) -> f32 {
    let d = (p - at).abs() - half;
    d.max(Vec3::ZERO).length() + d.max_element().min(0.0)
}

pub fn clothes(form: &Form) -> Skin {
    let (b, k, cut) = (form.b, form.k, pattern(form.b));
    let (main, legs, trim) = (hex(b.top), hex(b.legs), hex(b.trim));
    let wide = form.r.wrist.x + 0.4;
    let deep = 1.75 * k * cut.flare.max(1.1);
    let (lo, hi) = (Vec3::new(-wide, cut.hem - 0.3, -deep), Vec3::new(wide, 9.2, deep));
    let mut skin = Skin::default();
    let mut lay = |shape: &dyn Fn(Vec3) -> f32, colour: &dyn Fn(Vec3) -> Rgb, lo: Vec3, hi: Vec3, cell: f32| {
        skin.add(carve(shape, |p, n| colour(p) * form.shade(p, n), lo, hi, cell * form.grain));
    };

    let weave = |p: Vec3| {
        let q = fold(p);
        let along = (q - form.r.shoulder).dot(form.r.arm);
        let on_arm = q.x > form.r.shoulder.x + 0.1 && form.arm(q, cut.loose + 0.12, 9.0) < 0.0;
        match b.cut {
            // A knitted yoke: a band of points between two lines.
            Cut::Jumper | Cut::Baggy => {
                let level = if on_arm { 7.62 - along * 0.9 } else { p.y };
                let round = if on_arm { p.z * 1.1 } else { p.x.atan2(-p.z) };
                let points = ((round * 2.4).rem_euclid(1.0) - 0.5).abs() * 0.5;
                let line = |y: f32| 1.0 - ease(0.03, 0.06, (level - y).abs());
                let band = line(7.86).max(line(7.3)).max(1.0 - ease(-0.03, 0.03, (level - 7.45 - points).abs() - 0.055));
                main.lerp(trim, band * 0.9)
            }
            // Coloured yarn worked into every seam.
            Cut::Smock => {
                let ring = |y: f32| 1.0 - ease(0.04, 0.07, (p.y - y).abs());
                let seam = if on_arm { 1.0 - ease(0.04, 0.07, (along - 0.35).abs()) } else { ring(cut.hem + 0.5).max(ring(cut.hem + 0.75)).max(ring(7.9) * ease(0.0, 0.1, -p.z)) };
                main.lerp(trim, seam)
            }
            // Where it does up.
            Cut::Coat => main * (1.0 - 0.45 * (1.0 - ease(0.02, 0.05, (p.x - 0.12).abs())) * ease(0.1, 0.3, -p.z)),
            Cut::Overalls | Cut::Vest => main * (0.93 + 0.07 * (if on_arm { along } else { p.y } * 14.0).sin()),
        }
    };
    lay(&|p| cloth(form, p, 0.0), &weave, lo, hi, 0.075);
    let edging = match b.cut {
        Cut::Smock | Cut::Coat | Cut::Vest => trim,
        Cut::Jumper | Cut::Baggy | Cut::Overalls => main * 0.72,
    };
    lay(&|p| edges(form, p), &|_| edging, lo, hi, 0.06);
    let (low, high) = (Vec3::new(-2.2 * k, 0.4, -2.1), Vec3::new(2.2 * k, 6.1, 1.7));
    lay(&|p| trousers(form, p), &|_| legs, low, high, 0.08);
    lay(&|p| turn_ups(form, p), &|_| legs * 1.35 + 0.01, low, high, 0.07);

    // Laid on over the rest, following it.
    let side = 1.4 * k;
    match b.cut {
        Cut::Coat => {
            let button = |p: Vec3| {
                let q = Vec2::new((p.x - 0.12).abs() - 0.27, (p.y - 4.55).rem_euclid(0.9) - 0.45);
                cloth(form, p, 0.06).max(q.length() - 0.085).max(patch(p, Vec3::new(0.12, 6.4, -1.5), Vec3::new(0.6, 1.8, 1.4)))
            };
            lay(&button, &|_| trim, Vec3::new(-1.0, 4.4, -deep), Vec3::new(1.0, 8.4, 0.0), 0.05);
            let pocket = |p: Vec3| cloth(form, p, 0.07).max(patch(fold(p), Vec3::new(0.72 * k, 4.75, -1.5), Vec3::new(0.3 * k, 0.12, 1.4)));
            lay(&pocket, &|_| main * 0.7, Vec3::new(-side, 4.3, -deep), Vec3::new(side, 5.2, 0.0), 0.06);
        }
        Cut::Overalls => {
            let bib = |p: Vec3| {
                let chest = patch(p, Vec3::new(0.0, 6.6, -1.5), Vec3::new(0.56 * k, 1.05, 1.4));
                let strap = patch(fold(p), Vec3::new(0.46 * k, 7.4, 0.0), Vec3::new(0.12, 1.6, 2.0));
                let waist = (p.y - 5.95).max(p.x.abs() - 2.0 * k);
                hemmed(sleeveless(form, p, 0.065, cut.hem - 0.25), chest.min(strap).min(waist))
            };
            let hips = 2.1 * k;
            lay(&bib, &|_| legs, Vec3::new(-hips, 4.7, -deep), Vec3::new(hips, 9.0, deep), 0.055);
            let clasp = |p: Vec3| cloth(form, p, 0.1).max(patch(fold(p), Vec3::new(0.46 * k, 7.5, -1.5), Vec3::new(0.1, 0.1, 1.4)));
            lay(&clasp, &|_| trim, Vec3::new(-side, 7.2, -deep), Vec3::new(side, 7.8, 0.0), 0.05);
        }
        _ => {}
    }
    match b.extra {
        Extra::Apron(c) => {
            let stuff = hex(c);
            // Down over the thighs, longer than whatever is under it.
            let hem = cut.hem.min(4.2) - 0.35;
            let hips = 2.1 * k;
            // Close at the waist, and clear of the thicker hem beneath it.
            let over = |p: Vec3| 0.075 + 0.1 * (1.0 - ease(cut.hem + 0.25, cut.hem + 0.75, p.y));
            let bib = |p: Vec3| {
                let wide = (0.6 + 0.42 * (1.0 - ease(6.0, 6.6, p.y))) * k;
                let sheet = patch(p, Vec3::new(0.0, 5.45, -1.7), Vec3::new(wide, 2.0, 1.6));
                let ties = patch(p, Vec3::new(0.0, 5.95, 0.0), Vec3::new(hips, 0.07, 3.0));
                hemmed(sleeveless(form, p, over(p), hem), sheet.min(ties))
            };
            let pocket = |p: Vec3| hemmed(sleeveless(form, p, over(p) + 0.065, hem), patch(p, Vec3::new(0.0, 5.3, -1.7), Vec3::new(0.5 * k, 0.3, 1.6)));
            // Used, and not washed since.
            let stain = |p: Vec3| stuff * (1.0 - 0.3 * ease(0.45, 0.7, (p.x * 5.0 + 1.0).sin() * (p.y * 4.0).sin()));
            let from = Vec3::new(-hips, hem - 0.2, -deep);
            lay(&bib, &stain, from, Vec3::new(hips, 7.7, deep), 0.055);
            lay(&pocket, &|p| stain(p) * 0.82, from, Vec3::new(hips, 5.8, 0.0), 0.05);
        }
        Extra::Scarf(c) => {
            let wool = hex(c);
            let wrap = |p: Vec3| {
                let turn = |y: f32, r: f32, tilt: f32| {
                    let c = p - Vec3::new(0.0, y, -0.1);
                    Vec2::new(c.xz().length() - r, c.y - tilt * c.z - 0.1 * c.x).length() - 0.25
                };
                join(turn(8.55, 0.6, 0.12), turn(8.86, 0.54, 0.05), 0.06) * 0.9
            };
            let stripe = |v: f32| wool.lerp(wool * 0.55, ease(0.3, 0.5, (v * 7.0).sin()));
            lay(&wrap, &|p| stripe(p.x.atan2(p.z) * 1.6), Vec3::new(-1.0, 8.1, -1.1), Vec3::new(1.0, 9.3, 0.95), 0.06);
            // Its ends are in `loose`, and hang from here.
            let knot = Vec3::new(0.34, 8.42, -0.78);
            lay(&|p| ball(p, knot, Vec3::new(0.24, 0.22, 0.18)), &|_| wool, knot - 0.4, knot + 0.4, 0.06);
        }
        _ => {}
    }
    skin
}
