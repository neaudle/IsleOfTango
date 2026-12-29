// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Stencilled pictures for the console, each about `r` either way of its
//! middle. The tortoise and the hare are the ones on any old tractor.

use super::console::Board;
use bevy_egui::egui::Color32;

type At = (f32, f32);

fn oval(b: &Board, c: At, wide: f32, high: f32, tilt: f32, colour: Color32) {
    let (sin, cos) = tilt.to_radians().sin_cos();
    let points: Vec<At> = (0..18)
        .map(|k| {
            let (s, t) = (k as f32 * std::f32::consts::TAU / 18.0).sin_cos();
            let (x, y) = (t * wide, s * high);
            (c.0 + x * cos - y * sin, c.1 + x * sin + y * cos)
        })
        .collect();
    b.fill(&points, colour);
}

pub fn battery(b: &Board, c: At, r: f32, colour: Color32) {
    let (w, h) = (r * 0.9, r * 0.55);
    let line = r * 0.2;
    b.path(&[(c.0 - w, c.1 - h), (c.0 + w, c.1 - h), (c.0 + w, c.1 + h), (c.0 - w, c.1 + h), (c.0 - w, c.1 - h - line * 0.5)], line, colour);
    for x in [-0.5, 0.5] {
        b.line((c.0 + (x - 0.18) * r, c.1 - h - line), (c.0 + (x + 0.18) * r, c.1 - h - line), line * 1.4, colour);
        b.line((c.0 + (x - 0.2) * r, c.1), (c.0 + (x + 0.2) * r, c.1), line * 0.8, colour);
    }
    b.line((c.0 + 0.5 * r, c.1 - 0.2 * r), (c.0 + 0.5 * r, c.1 + 0.2 * r), line * 0.8, colour);
}

pub fn bolt(b: &Board, c: At, r: f32, colour: Color32) {
    let at = |x: f32, y: f32| (c.0 + x * r, c.1 + y * r);
    b.fill(&[at(0.25, -1.0), at(-0.65, 0.2), at(0.1, 0.2)], colour);
    b.fill(&[at(-0.25, 1.0), at(0.65, -0.2), at(-0.1, -0.2)], colour);
}

/// A thermometer.
pub fn heat(b: &Board, c: At, r: f32, colour: Color32) {
    b.line((c.0 - r * 0.2, c.1 - r), (c.0 - r * 0.2, c.1 + r * 0.5), r * 0.36, colour);
    b.dot((c.0 - r * 0.2, c.1 + r * 0.6), r * 0.42, colour);
    for y in [-0.75, -0.3, 0.15] {
        b.line((c.0 + r * 0.2, c.1 + r * y), (c.0 + r * 0.62, c.1 + r * y), r * 0.18, colour);
    }
}

pub fn drop(b: &Board, c: At, r: f32, colour: Color32) {
    b.dot((c.0, c.1 + r * 0.32), r * 0.62, colour);
    b.fill(&[(c.0, c.1 - r), (c.0 + r * 0.56, c.1 + r * 0.05), (c.0 - r * 0.56, c.1 + r * 0.05)], colour);
}

/// The claw, open over nothing.
pub fn claw(b: &Board, c: At, r: f32, colour: Color32) {
    let at = |x: f32, y: f32| (c.0 + x * r, c.1 + y * r);
    b.line(at(0.0, -1.0), at(0.0, -0.4), r * 0.3, colour);
    for side in [-1.0, 1.0] {
        b.path(&[at(0.0, -0.4), at(side * 0.75, -0.1), at(side * 0.7, 0.5), at(side * 0.25, 1.0)], r * 0.3, colour);
    }
}

/// A tyre on the ground, `full` of air or squashed by its load.
pub fn tyre(b: &Board, c: At, r: f32, full: f32, colour: Color32) {
    let sag = r * (1.0 - full);
    let n = 28;
    let rim: Vec<At> = (0..=n)
        .map(|k| {
            let (s, t) = (k as f32 * std::f32::consts::TAU / n as f32).sin_cos();
            // The foot spreads on the ground as it goes down.
            let spread = 1.0 + sag / r * 0.7 * s.max(0.0);
            (c.0 + t * r * 0.84 * spread, (c.1 + s * r * 0.84 + sag * 0.5).min(c.1 + r * 0.84 - sag * 0.5))
        })
        .collect();
    b.path(&rim, r * 0.34, colour);
    b.dot((c.0, c.1 + sag * 0.3), r * 0.2, colour);
    b.line((c.0 - r * 1.35, c.1 + r * 1.1), (c.0 + r * 1.35, c.1 + r * 1.1), r * 0.16, colour);
}

/// A headlamp, with its beam or without.
pub fn lamp(b: &Board, c: At, r: f32, lit: bool, colour: Color32) {
    let bowl: Vec<At> = (0..=12)
        .map(|k| {
            let (s, t) = (std::f32::consts::FRAC_PI_2 + k as f32 * std::f32::consts::PI / 12.0).sin_cos();
            (c.0 + r * 0.05 + t * r * 0.95, c.1 + s * r * 0.72)
        })
        .collect();
    b.fill(&bowl, colour);
    if lit {
        for y in [-0.6, 0.0, 0.6] {
            b.line((c.0 + r * 0.35, c.1 + r * y), (c.0 + r * 1.25, c.1 + r * y * 1.35), r * 0.2, colour);
        }
    }
}

pub fn tortoise(b: &Board, c: At, r: f32, colour: Color32) {
    let at = |x: f32, y: f32| (c.0 + x * r, c.1 + y * r);
    let shell: Vec<At> = (0..=14)
        .map(|k| {
            let (s, t) = (std::f32::consts::PI + k as f32 * std::f32::consts::PI / 14.0).sin_cos();
            at(-0.12 + t * 0.78, 0.28 + s * 0.82)
        })
        .collect();
    b.fill(&shell, colour);
    oval(b, at(0.86, 0.06), r * 0.25, r * 0.19, -18.0, colour);
    b.line(at(0.5, 0.3), at(0.82, 0.12), r * 0.2, colour);
    for x in [-0.58, 0.34] {
        b.line(at(x, 0.22), at(x, 0.66), r * 0.27, colour);
    }
    b.line(at(-0.8, 0.26), at(-1.06, 0.4), r * 0.13, colour);
}

/// Flat out, ears back.
pub fn hare(b: &Board, c: At, r: f32, colour: Color32) {
    let at = |x: f32, y: f32| (c.0 + x * r, c.1 + y * r);
    oval(b, at(-0.12, 0.12), r * 0.68, r * 0.31, -8.0, colour);
    oval(b, at(-0.5, 0.12), r * 0.36, r * 0.36, 0.0, colour);
    oval(b, at(0.7, -0.2), r * 0.28, r * 0.2, 12.0, colour);
    oval(b, at(0.24, -0.5), r * 0.42, r * 0.1, 22.0, colour);
    oval(b, at(0.1, -0.32), r * 0.4, r * 0.09, 12.0, colour);
    b.dot(at(-0.9, -0.02), r * 0.15, colour);
    b.path(&[at(0.35, 0.2), at(0.7, 0.42), at(1.08, 0.4)], r * 0.17, colour);
    b.path(&[at(-0.55, 0.3), at(-0.72, 0.56), at(-1.12, 0.62)], r * 0.19, colour);
}
