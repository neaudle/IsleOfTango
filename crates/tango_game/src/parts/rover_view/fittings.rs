// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The rover's parts (`tango_core/src/rover/parts.rs`), lying about and fitted.
//! The same castings do for both, so what Chompy picks up is what goes on.

use super::body::{AMBER, BRASS, CREAM, DARK, IRON, OAK, RUBBER, RUST, STEEL, TEAL, TREAD};
use super::crane::Casting;
use bevy::prelude::*;
use std::f32::consts::{FRAC_PI_2, PI, TAU};
use tango_core::rover::RoverSpec;
use tango_core::cargo::ItemKind;

const YELLOW: u32 = 0xf6c21c;
const STRAW: u32 = 0xe3bd6d;
const PALE: u32 = 0xf2d797;
const CRIMSON: u32 = 0xb7322c;
const OILSKIN: u32 = 0xffb400;
const SEAM: u32 = 0xf2a000;
const DUCK: u32 = 0xffcf1a;
const BEAK: u32 = 0xf07a1c;
/// The long springs, so that they show from across a yard.
const FLAME: u32 = 0xe2502a;
/// The short ones.
const SKY: u32 = 0x3f8fd0;
/// The motor off the net hauler, and lead that has been out in the salt.
const HAULER: u32 = 0x3f8a57;
const LEAD: u32 = 0x6c7480;

/// A tyre on its rim, axle along X and its outside to `side`. Millimetres.
pub(super) fn wheel(kind: ItemKind, r: f32, half: f32, side: f32) -> Casting {
    let mut c = Casting::default();
    let bush = kind == ItemKind::BushTyres;
    // Round shoulders on a fat tyre.
    c.boss(RUBBER, [0.0; 3], Vec3::X, r - 7.0, half * 1.5);
    c.boss(RUBBER, [0.0; 3], Vec3::X, r - 22.0, half * 2.0);
    // Lugs that run in from both edges: a neat row of them for the road, and
    // great paddles with daylight between for the hill.
    let gravel = kind == ItemKind::GravelTyres;
    let (lugs, tall, thick, lean) = if bush { (8, 26.0, 9.0, 0.42) } else if gravel { (10, 18.0, 8.5, 0.12) } else { (13, 15.0, 5.0, 0.3) };
    let sink = tall * 0.5 - 2.5;
    for k in 0..lugs * 2 {
        let s = if k % 2 == 0 { 1.0 } else { -1.0 };
        let turn = Quat::from_rotation_x(TAU * k as f32 / (lugs * 2) as f32);
        let lug = |x: f32, y: f32| [[-x, -y], [x, -y], [x, y], [-x, y]];
        let at = turn * Vec3::new(s * half * 0.44, r - sink, 0.0);
        c.prism(TREAD, at.to_array(), turn * Quat::from_rotation_y(s * lean) * Quat::from_rotation_x(FRAC_PI_2), tall, &lug(half * 0.52, thick));
        let shoulder = turn * Vec3::new(s * half * 0.9, r - 17.0, 0.0);
        c.prism(TREAD, shoulder.to_array(), turn * Quat::from_rotation_z(s * -0.85) * Quat::from_rotation_x(FRAC_PI_2), 13.0, &lug(half * 0.26, thick * 0.8));
    }
    // A rim dished inside it, and a cap over the hub.
    let (rim, cap) = if bush { (RUST, AMBER) } else if gravel { (BRASS, CRIMSON) } else { (CREAM, TEAL) };
    let out = |x: f32| [side * x, 0.0, 0.0];
    c.boss(rim, out(half - 5.0), Vec3::X, r * 0.60, 14.0);
    c.boss(DARK, out(half - 1.5), Vec3::X, r * 0.48, 9.0);
    for k in 0..5 {
        let turn = Quat::from_rotation_x(TAU * k as f32 / 5.0);
        let at = turn * Vec3::new(side * (half + 1.0), r * 0.30, 0.0);
        c.prism(rim, at.to_array(), turn, 20.0, &[[-5.0, -r * 0.2], [5.0, -r * 0.2], [5.0, r * 0.2], [-5.0, r * 0.2]]);
        let nut = turn * Vec3::new(side * (half + 7.0), r * 0.24, 0.0);
        c.boss(STEEL, nut.to_array(), Vec3::X, 4.0, 4.0);
    }
    c.boss(cap, out(half + 3.0), Vec3::X, r * 0.17, 16.0);
    c.boss(IRON, out(-half + 4.0), Vec3::X, r * 0.5, 14.0);
    c
}

/// Paint on the coils of the springs that are on it.
pub(super) fn coils(kinds: &[ItemKind]) -> u32 {
    if kinds.contains(&ItemKind::LongSprings) { FLAME } else if kinds.contains(&ItemKind::RallySprings) { SKY } else { AMBER }
}

/// A motor, its shaft along Z.
fn motor(kind: ItemKind) -> Casting {
    let mut c = Casting::default();
    if kind == ItemKind::StockMotor {
        c.boss(IRON, [0.0; 3], Vec3::Z, 62.0, 150.0);
        c.boss(TEAL, [0.0, 0.0, 78.0], Vec3::Z, 58.0, 24.0);
        c.case(CREAM, [0.0, 60.0, 0.0], [54.0, 14.0, 80.0], 4.0);
        c.case(IRON, [0.0, -58.0, 0.0], [120.0, 14.0, 90.0], 3.0);
        c.boss(STEEL, [0.0, 0.0, -88.0], Vec3::Z, 13.0, 24.0);
        return c;
    }
    if kind == ItemKind::TorqueMotor {
        // Short, fat and green, on a pair of feet, with a big flat pulley.
        c.boss(HAULER, [0.0, 4.0, 0.0], Vec3::Z, 70.0, 176.0);
        for z in [-66.0, 66.0] {
            c.boss(DARK, [0.0, 4.0, z], Vec3::Z, 75.0, 18.0);
            c.case(IRON, [0.0, -70.0, z], [166.0, 18.0, 34.0], 3.0);
        }
        c.case(CREAM, [0.0, 73.0, 0.0], [70.0, 14.0, 66.0], 4.0);
        c.boss(STEEL, [0.0, 4.0, -104.0], Vec3::Z, 50.0, 28.0);
        c.boss(BRASS, [0.0, 4.0, 104.0], Vec3::Z, 24.0, 28.0);
        return c;
    }
    // Ribbed from end to end to keep it cool, with a pair of trumpets.
    c.boss(DARK, [0.0; 3], Vec3::Z, 58.0, 226.0);
    for k in 0..9 {
        c.boss(if k % 4 == 0 { CRIMSON } else { STEEL }, [0.0, 0.0, -96.0 + 24.0 * k as f32], Vec3::Z, 78.0, 10.0);
    }
    c.case(CRIMSON, [0.0, 74.0, 0.0], [70.0, 20.0, 190.0], 6.0);
    for z in [-60.0, 0.0, 60.0] {
        c.boss(BRASS, [0.0, 84.0, z], Vec3::Y, 9.0, 4.0);
    }
    c.boss(BRASS, [0.0, 0.0, 124.0], Vec3::Z, 34.0, 20.0);
    c.boss(BRASS, [0.0, 0.0, -124.0], Vec3::Z, 34.0, 20.0);
    c
}

/// One float, along Z: orange, with a white band, and blunt at both ends.
fn float(long: f32) -> Casting {
    let mut c = Casting::default();
    c.boss(FLAME, [0.0; 3], Vec3::Z, 62.0, long * 2.0 - 130.0);
    for s in [-1.0, 1.0] {
        c.boss(FLAME, [0.0, 0.0, s * (long - 52.0)], Vec3::Z, 54.0, 40.0);
        c.boss(FLAME, [0.0, 0.0, s * (long - 26.0)], Vec3::Z, 41.0, 30.0);
        c.boss(DARK, [0.0, 0.0, s * (long - 8.0)], Vec3::Z, 22.0, 14.0);
        c.boss(CREAM, [0.0, 0.0, s * 170.0], Vec3::Z, 64.0, 46.0);
        c.boss(IRON, [0.0, 0.0, s * 60.0], Vec3::Z, 65.0, 20.0);
    }
    c
}

/// What is along the flanks, between the wheels and past them.
pub(super) fn sides(kinds: &[ItemKind], spec: &RoverSpec) -> Casting {
    let mut c = Casting::default();
    let w = spec.body_half.x * 1000.0;
    for n in 0..kinds.iter().filter(|k| **k == ItemKind::Cell).count() {
        c.set(cell(), Quat::IDENTITY, beside(n, spec) * 1000.0);
    }
    for s in [-1.0, 1.0] {
        if kinds.contains(&ItemKind::Floats) {
            let out = spec.outrigger * 1000.0;
            c.set(float(340.0), Quat::IDENTITY, Vec3::new(s * out, -20.0, 0.0));
            for z in [-60.0, 60.0] {
                c.boss(STEEL, [s * (w + out) * 0.5, -8.0, z], Vec3::X, 9.0, out - w);
            }
        } else if kinds.contains(&ItemKind::LeadBoards) {
            // Slung as low as they will go.
            c.case(LEAD, [s * (w + 36.0), -84.0, 0.0], [82.0, 40.0, 210.0], 7.0);
            for z in [-66.0, 66.0] {
                c.case(IRON, [s * (w + 30.0), -76.0, z], [78.0, 60.0, 16.0], 2.0);
                c.boss(BRASS, [s * (w + 44.0), -62.0, z], Vec3::Y, 8.0, 10.0);
            }
        } else if kinds.contains(&ItemKind::StepBoards) {
            c.case(OAK, [s * (w + 40.0), -62.0, 0.0], [84.0, 14.0, 170.0], 3.0);
            for z in [-50.0, 50.0] {
                c.case(IRON, [s * (w + 30.0), -74.0, z], [70.0, 10.0, 14.0], 2.0);
            }
        }
    }
    c
}

/// A cell, standing up: a ribbed case with a carrying bar over the lid, and
/// four little windows along that to show what is in it.
fn cell() -> Casting {
    let mut c = Casting::default();
    let (w, h, l) = (65.0, 85.0, 75.0);
    c.case(YELLOW, [0.0, -8.0, 0.0], [w * 2.0 - 10.0, 126.0, l * 2.0 - 10.0], 7.0);
    c.case(DARK, [0.0, -h + 11.0, 0.0], [w * 2.0, 22.0, l * 2.0], 5.0);
    c.case(DARK, [0.0, h - 34.0, 0.0], [w * 2.0, 20.0, l * 2.0], 5.0);
    for x in [-1.0, 1.0] {
        for z in [-44.0, 0.0, 44.0] {
            c.case(OILSKIN, [x * (w - 3.0), -12.0, z], [6.0, 88.0, 20.0], 2.0);
        }
    }
    for z in [-1.0, 1.0] {
        c.case(IRON, [0.0, h - 14.0, z * (l - 14.0)], [26.0, 28.0, 12.0], 3.0);
        c.boss(BRASS, [z * 40.0, h - 22.0, 0.0], Vec3::Y, 9.0, 12.0);
    }
    c.case(IRON, [0.0, h - 6.0, 0.0], [30.0, 12.0, l * 2.0 - 16.0], 4.0);
    c
}

/// Where a cell stands on the rover: one over the step on either side.
pub(super) fn beside(n: usize, spec: &RoverSpec) -> Vec3 {
    let half = ItemKind::Cell.build().0;
    Vec3::new((spec.body_half.x + half.x + 0.004) * if n == 0 { -1.0 } else { 1.0 }, half.y - 0.053, 0.0)
}

/// And its four windows, from the back, in its own frame.
pub(super) fn window(k: usize) -> Vec3 {
    Vec3::new(0.0, 0.0862, 0.045 - 0.03 * k as f32)
}

/// The motor where it hangs on the tail, under the lamps. The little one is
/// inside, and only its cap shows.
pub(super) fn tail(kinds: &[ItemKind], half: Vec3) -> Casting {
    let mut c = Casting::default();
    let (h, l) = (half.y * 1000.0, half.z * 1000.0);
    if kinds.contains(&ItemKind::TorqueMotor) {
        // Too long to go right in: its back end sticks out in a cage.
        c.boss(HAULER, [0.0, -h * 0.35, l + 14.0], Vec3::Z, 56.0, 42.0);
        c.boss(DARK, [0.0, -h * 0.35, l + 30.0], Vec3::Z, 60.0, 12.0);
        c.boss(BRASS, [0.0, -h * 0.35, l + 42.0], Vec3::Z, 22.0, 16.0);
        return c;
    }
    if !kinds.contains(&ItemKind::RallyMotor) {
        c.boss(IRON, [0.0, -h * 0.55, l + 2.0], Vec3::Z, 34.0, 14.0);
        c.boss(TEAL, [0.0, -h * 0.55, l + 10.0], Vec3::Z, 26.0, 8.0);
        return c;
    }
    c.set(motor(ItemKind::RallyMotor), Quat::from_rotation_y(FRAC_PI_2), Vec3::new(0.0, -h * 0.72, l + 44.0));
    for s in [-1.0, 1.0] {
        // What it hangs by, and a pipe up each side with a lip on it.
        c.case(IRON, [s * 70.0, -h * 0.35, l + 14.0], [14.0, 90.0, 40.0], 3.0);
        let pipe = Quat::from_rotation_x(0.5) * Vec3::Y;
        let foot = Vec3::new(s * 172.0, -h * 0.6, l + 34.0);
        c.boss(STEEL, (foot + pipe * 60.0).to_array(), pipe, 15.0, 150.0);
        c.boss(BRASS, (foot + pipe * 138.0).to_array(), pipe, 21.0, 14.0);
        c.boss(DARK, (foot + pipe * 144.0).to_array(), pipe, 14.0, 6.0);
        c.boss(STEEL, [s * 140.0, foot.y, foot.z], Vec3::X, 12.0, 70.0);
    }
    c
}

/// The rubber duck, sitting up.
fn duck() -> Casting {
    let mut c = Casting::default();
    let ball = |paint: u32, r: f32| {
        let ring: Vec<(f32, f32)> = (0..=12).map(|k| (PI * k as f32 / 12.0).sin_cos()).map(|(s, y)| (r * s, -r * y)).collect();
        Casting::round(paint, &ring)
    };
    // Fat in front and running out to a tail that turns up.
    let hull = Casting::round(DUCK, &[(0.0, -60.0), (26.0, -55.0), (46.0, -41.0), (57.0, -18.0), (58.0, 4.0), (50.0, 28.0), (36.0, 50.0), (20.0, 68.0), (7.0, 82.0), (0.0, 86.0)]);
    c.set(hull, Quat::from_rotation_x(FRAC_PI_2 - 0.34), Vec3::new(0.0, -16.0, 2.0));
    c.set(ball(DUCK, 37.0), Quat::IDENTITY, Vec3::new(0.0, 34.0, -32.0));
    c.prism(BEAK, [0.0, 27.0, -72.0], Quat::from_rotation_x(-FRAC_PI_2 + 0.1), 9.0, &[[-17.0, -14.0], [17.0, -14.0], [13.0, 10.0], [0.0, 15.0], [-13.0, 10.0]]);
    c.prism(BEAK, [0.0, 19.0, -69.0], Quat::from_rotation_x(-FRAC_PI_2 - 0.2), 6.0, &[[-14.0, -12.0], [14.0, -12.0], [9.0, 9.0], [-9.0, 9.0]]);
    for s in [-1.0, 1.0] {
        let out = Vec3::new(s * 0.62, 0.3, -0.72).normalize();
        let head = Vec3::new(0.0, 34.0, -32.0);
        c.boss(CREAM, (head + out * 34.5).to_array(), out, 9.5, 5.0);
        c.boss(DARK, (head + out * 36.0).to_array(), out, 5.5, 5.0);
        // A wing folded along each side.
        c.set(ball(DUCK, 24.0), Quat::IDENTITY, Vec3::new(s * 36.0, -8.0, 16.0));
    }
    c
}

/// A hat the right way up on the ground, its front to -Z.
fn hat(kind: ItemKind) -> Casting {
    let mut c = Casting::default();
    if kind == ItemKind::Duck {
        return duck();
    }
    if kind == ItemKind::HardHat {
        c.set(Casting::round(YELLOW, &[(0.0, -32.0), (50.0, -32.0), (50.0, -27.0), (43.0, -24.0), (42.0, -6.0), (37.0, 10.0), (27.0, 22.0), (12.0, 28.0), (0.0, 29.0)]), Quat::IDENTITY, Vec3::ZERO);
        c.case(YELLOW, [0.0, -28.5, -46.0], [62.0, 6.0, 32.0], 2.5);
        for x in [-14.0, 0.0, 14.0] {
            c.case(PALE, [x, 25.0 - x.abs() * 0.3, 0.0], [6.0, 9.0, 52.0], 2.5);
        }
        c.case(DARK, [0.0, -10.0, -42.0], [20.0, 14.0, 5.0], 2.0);
        return c;
    }
    if kind == ItemKind::CaptainsCap {
        // A white top wider than the band under it, a peak and a badge.
        c.set(Casting::round(DARK, &[(50.0, -38.0), (50.0, -8.0), (44.0, -6.0)]), Quat::IDENTITY, Vec3::ZERO);
        c.set(Casting::round(CREAM, &[(50.0, -9.0), (62.0, 14.0), (60.0, 24.0), (44.0, 33.0), (0.0, 37.0)]), Quat::IDENTITY, Vec3::ZERO);
        c.set(Casting::round(BRASS, &[(51.5, -14.0), (52.5, -9.0), (49.0, -8.0)]), Quat::IDENTITY, Vec3::ZERO);
        c.case(DARK, [0.0, -33.0, -58.0], [72.0, 6.0, 34.0], 2.5);
        c.boss(BRASS, [0.0, 4.0, -55.0], Vec3::Z, 12.0, 10.0);
        return c;
    }
    if kind == ItemKind::SouWester {
        // A round crown, and a brim that is short in front and runs down a
        // long way behind, where the rain comes off it.
        c.set(Casting::round(OILSKIN, &[(48.0, -26.0), (47.0, -6.0), (41.0, 14.0), (28.0, 31.0), (12.0, 39.0), (0.0, 40.0)]), Quat::IDENTITY, Vec3::ZERO);
        c.set(Casting::round(DARK, &[(49.0, -26.0), (49.0, -17.0), (46.0, -17.0)]), Quat::IDENTITY, Vec3::ZERO);
        const GORES: usize = 16;
        for k in 0..GORES {
            let a = TAU * k as f32 / GORES as f32;
            // 0 in front, 1 behind.
            let back = 0.5 - 0.5 * a.cos();
            let long = 22.0 + 24.0 * back * back;
            // Down all the way round, from the foot of the crown.
            let droop: f32 = 0.42;
            let turn = Quat::from_rotation_y(a) * Quat::from_rotation_x(-droop);
            let at = turn * Vec3::NEG_Z * (46.0 + long * 0.5) + Vec3::Y * (46.0 * droop.sin() - 22.0);
            let (near, far) = (9.6, 9.6 + long * 0.21);
            let gore = [[-near, -long * 0.5], [near, -long * 0.5], [far, long * 0.5], [-far, long * 0.5]];
            c.prism(if k % 2 == 0 { OILSKIN } else { SEAM }, at.to_array(), turn * Quat::from_rotation_x(-FRAC_PI_2), 4.0, &gore);
        }
        return c;
    }
    // A brim you could serve soup in, a band, and a crown with a dent.
    c.set(Casting::round(STRAW, &[(0.0, -45.0), (70.0, -45.0), (98.0, -36.0), (115.0, -16.0), (110.0, -13.0), (94.0, -28.0), (68.0, -37.0), (46.0, -37.0), (44.0, -24.0)]), Quat::IDENTITY, Vec3::ZERO);
    c.set(Casting::round(CRIMSON, &[(46.0, -37.0), (47.0, -20.0), (43.0, -19.0)]), Quat::IDENTITY, Vec3::ZERO);
    c.set(Casting::round(PALE, &[(43.0, -20.0), (36.0, 12.0), (27.0, 36.0), (15.0, 45.0), (0.0, 40.0)]), Quat::IDENTITY, Vec3::ZERO);
    for k in 0..18 {
        let a = TAU * k as f32 / 18.0;
        c.boss(CRIMSON, [a.cos() * 112.0, -14.0, a.sin() * 112.0], Vec3::Y, 5.0, 8.0);
    }
    c
}

/// A hat on Chompy: on the brow of the upper jaw, whose outside is its +X and
/// whose teeth point down its -Y.
pub(super) fn worn(kind: ItemKind) -> Casting {
    let up = match kind {
        ItemKind::HardHat => 26.0,
        ItemKind::SouWester => 24.0,
        ItemKind::CaptainsCap => 34.0,
        ItemKind::Duck => 62.0,
        _ => 38.0,
    };
    // Tipped back a little, so that the eyes show under it.
    let turn = Quat::from_mat3(&Mat3::from_cols(Vec3::Z, Vec3::X, Vec3::Y)) * Quat::from_rotation_x(0.12);
    let mut c = Casting::default();
    c.set(hat(kind), turn, Vec3::new(44.0 + up, 62.0, 0.0));
    c
}

/// A part lying loose, this half size, if it is one.
pub fn lying(kind: ItemKind, half: Vec3) -> Option<Mesh> {
    let mut c = Casting::default();
    let half = half * 1000.0;
    match kind {
        ItemKind::RoadTyres | ItemKind::GravelTyres | ItemKind::BushTyres => {
            // Four in a row on one strap, each turned a little from the last.
            let each = half.z / 4.0;
            for k in 0..4 {
                let at = Vec3::new(0.0, 0.0, -half.z + each * (2.0 * k as f32 + 1.0));
                let side = if k < 2 { 1.0 } else { -1.0 };
                c.set(wheel(kind, half.y, each * 0.92, side), Quat::from_rotation_y(FRAC_PI_2) * Quat::from_rotation_x(k as f32 * 0.17), at);
            }
            for x in [-1.0, 1.0] {
                c.case(OAK, [x * half.x * 0.62, -half.y + 9.0, 0.0], [20.0, 18.0, half.z * 2.0], 2.0);
            }
            c.case(AMBER, [0.0, half.y + 1.0, 0.0], [30.0, 4.0, half.z * 2.0 + 10.0], 1.0);
            for z in [-1.0, 1.0] {
                c.case(AMBER, [0.0, 0.0, z * (half.z + 6.0)], [30.0, half.y * 2.0, 4.0], 1.0);
            }
        }
        ItemKind::StockMotor | ItemKind::TorqueMotor | ItemKind::RallyMotor => c = motor(kind),
        ItemKind::StockSprings | ItemKind::RallySprings | ItemKind::LongSprings => {
            let paint = coils(&[kind]);
            for z in [-1.0, 1.0] {
                c.case(OAK, [0.0, -half.y + 14.0, z * (half.z - 12.0)], [half.x * 2.0, 28.0, 24.0], 3.0);
            }
            for k in 0..4 {
                let x = (k as f32 - 1.5) * half.x * 0.5;
                c.boss(STEEL, [x, 4.0, 0.0], Vec3::Z, 6.0, half.z * 2.0 - 8.0);
                let turns = (half.z / 11.0) as i32;
                for t in 0..turns {
                    let z = (t as f32 + 0.5) / turns as f32 * 2.0 - 1.0;
                    c.boss(paint, [x, 4.0, z * (half.z - 24.0)], Vec3::new(0.0, 0.25, 1.0).normalize(), 19.0, 8.0);
                }
            }
        }
        ItemKind::Cell => c = cell(),
        ItemKind::Floats => {
            for s in [-1.0, 1.0] {
                c.set(float(half.z), Quat::IDENTITY, Vec3::X * s * 65.0);
            }
            c.case(OAK, [0.0, 0.0, 0.0], [120.0, 24.0, 90.0], 3.0);
        }
        ItemKind::LeadBoards => {
            for s in [-1.0, 1.0] {
                c.case(LEAD, [s * half.x * 0.52, 0.0, 0.0], [half.x * 0.92, half.y * 2.0, half.z * 2.0], 7.0);
                c.case(IRON, [s * half.x * 0.52, half.y * 0.9, 0.0], [half.x * 0.5, 8.0, 18.0], 2.0);
            }
        }
        ItemKind::StepBoards => {
            for s in [-1.0, 1.0] {
                c.case(OAK, [s * half.x * 0.52, 0.0, 0.0], [half.x * 0.92, half.y * 1.2, half.z * 2.0], 3.0);
            }
            c.case(IRON, [0.0, -half.y * 0.7, 0.0], [half.x * 2.0, half.y * 0.6, 24.0], 2.0);
        }
        ItemKind::HardHat | ItemKind::Sombrero | ItemKind::SouWester | ItemKind::CaptainsCap | ItemKind::Duck => c = hat(kind),
        _ => return None,
    }
    Some(c.mesh())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_part_is_drawn_the_size_it_is() {
        for kind in ItemKind::ALL.iter().filter(|k| k.slot().is_some()) {
            let half = kind.build().0;
            let mesh = lying(*kind, half).unwrap_or_else(|| panic!("{kind:?} is not drawn"));
            let points = mesh.attribute(Mesh::ATTRIBUTE_POSITION).unwrap().as_float3().unwrap();
            for axis in 0..3 {
                let far = points.iter().map(|p| p[axis].abs()).fold(0.0, f32::max);
                assert!((far - half[axis]).abs() < 0.022, "{kind:?} is {far} along {axis}, not {}", half[axis]);
            }
        }
    }
}
