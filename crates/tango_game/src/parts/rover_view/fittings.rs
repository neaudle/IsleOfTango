// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The rover's parts (`tango_core/src/rover/parts.rs`), lying about and fitted.
//! The same castings do for both, so what Chompy picks up is what goes on.

use super::body::{AMBER, BRASS, CREAM, DARK, IRON, OAK, PINE, RUBBER, RUST, STEEL, TEAL, TREAD, slab};
use super::crane::Casting;
use bevy::prelude::*;
use std::f32::consts::{FRAC_PI_2, PI, TAU};
use tango_core::rover::RoverSpec;
use tango_core::rover::parts::{LINK, Slot};
use tango_core::cargo::{ItemKind, RAIL_H, RAIL_T};

const YELLOW: u32 = 0xf6c21c;
const STRAW: u32 = 0xe3bd6d;
const PALE: u32 = 0xf2d797;
const CRIMSON: u32 = 0xb7322c;
const OILSKIN: u32 = 0xffb400;
const SEAM: u32 = 0xf2a000;
const DUCK: u32 = 0xffcf1a;
const BEAK: u32 = 0xf07a1c;
const FLAME: u32 = 0xe2502a;
/// What is under the paint on everything else.
const PRIMER: u32 = 0xa4513a;
/// Boards that have been left out.
const DRIFT: u32 = 0xb9ab8f;
/// How far behind the middle of a second frame its wheels are, mm.
const AXLE: f32 = 110.0;

/// A tyre on its rim, axle along X and its outside to `side`. Millimetres.
pub(super) fn wheel(kind: ItemKind, r: f32, half: f32, side: f32) -> Casting {
    let mut c = Casting::default();
    let bush = kind == ItemKind::BushWheel;
    // Round shoulders on a fat tyre.
    c.boss(RUBBER, [0.0; 3], Vec3::X, r - 7.0, half * 1.5);
    c.boss(RUBBER, [0.0; 3], Vec3::X, r - 22.0, half * 2.0);
    // Lugs that run in from both edges: a neat row of them for the road, and
    // great paddles with daylight between for the hill.
    let (lugs, tall, thick, lean) = if bush { (8, 26.0, 9.0, 0.42) } else { (13, 15.0, 5.0, 0.3) };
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
    let swivel = kind == ItemKind::SwivelWheel;
    let (rim, cap) = if swivel { (YELLOW, CRIMSON) } else if bush { (RUST, AMBER) } else { (CREAM, TEAL) };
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
    if swivel {
        // Chipped yellow lip and a pair of red index marks opposite one
        // another, so the steering hubs stand out even under the bed.
        for k in 0..16 {
            let turn = Quat::from_rotation_x(TAU * k as f32 / 16.0);
            let at = turn * Vec3::new(side * (half + 1.5), r * 0.65, 0.0);
            let colour = match k { 0 | 8 => CRIMSON, 3 | 13 => PRIMER, _ => YELLOW };
            c.prism(colour, at.to_array(), turn, r * 0.26, &[[-3.0, -9.0], [3.0, -9.0], [3.0, 9.0], [-3.0, 9.0]]);
        }
        c.boss(BRASS, out(half + 11.0), Vec3::X, 10.0, 5.0);
    }
    c.boss(IRON, out(-half + 4.0), Vec3::X, r * 0.5, 14.0);
    c
}

/// Where a wheel goes, with none on it.
pub(super) fn hub(side: f32) -> Casting {
    let mut c = Casting::default();
    c.boss(IRON, [0.0; 3], Vec3::X, 40.0, 60.0);
    c.boss(STEEL, [side * 31.0, 0.0, 0.0], Vec3::X, 33.0, 8.0);
    c.boss(BRASS, [side * 38.0, 0.0, 0.0], Vec3::X, 11.0, 12.0);
    for k in 0..5 {
        let at = Quat::from_rotation_x(TAU * k as f32 / 5.0) * Vec3::new(side * 41.0, 24.0, 0.0);
        c.boss(STEEL, at.to_array(), Vec3::X, 4.0, 16.0);
    }
    c
}

/// The bed about its own middle: boards, a cream band round them and rails over that. Another
/// one goes on from it where it has no `end`.
pub(super) fn flatbed(end: bool) -> Casting {
    let mut c = Casting::default();
    let (w, l) = (200.0, 295.0);
    let (t, high) = (RAIL_T * 1000.0, RAIL_H * 1000.0);
    // The top of the boards.
    let h = 45.0 - high;
    let boards = 6;
    let each = (w * 2.0 - t * 2.0) / boards as f32;
    for k in 0..boards {
        let x = (k as f32 + 0.5) * each - each * boards as f32 * 0.5;
        c.case(if k % 2 == 0 { OAK } else { PINE }, [x, h - 5.0, 0.0], [each - 3.0, 10.0, l * 2.0 - 8.0], 1.5);
        for z in [34.0 - l, l - 34.0] {
            c.boss(DARK, [x, h, z], Vec3::Y, 3.0, 1.4);
        }
    }
    let top = 45.0 - t * 0.5;
    for s in [-1.0, 1.0] {
        c.case(CREAM, [s * (w - 6.0), h - 20.0, 0.0], [12.0, 26.0, l * 2.0], 1.0);
        c.case(CREAM, [0.0, h - 20.0, s * (l - 6.0)], [w * 2.0 - 20.0, 26.0, 12.0], 1.0);
        // A tube on short posts, worn bright at the corners.
        let x = s * (w - t * 0.5);
        c.case(STEEL, [x, top, 0.0], [t, t, l * 2.0], 4.0);
        c.case(TEAL, [x, h + high * 0.36, 0.0], [t * 0.5, high * 0.42, l * 2.0 - 12.0], 1.0);
        for k in 0..4 {
            c.case(IRON, [x, h + high * 0.4, t * 0.5 - l + (l * 2.0 - t) * k as f32 / 3.0], [t + 2.0, high * 0.86, t + 2.0], 3.0);
        }
    }
    for z in [t * 0.5 - l, l - t * 0.5].into_iter().take(if end { 2 } else { 1 }) {
        c.case(STEEL, [0.0, top, z], [w * 2.0, t, t], 4.0);
        c.case(TEAL, [0.0, h + high * 0.36, z], [w * 2.0 - 30.0, high * 0.42, t * 0.5], 1.0);
    }
    c
}

/// A motor, its shaft along Z.
pub(super) fn motor(kind: ItemKind) -> Casting {
    let mut c = Casting::default();
    if kind == ItemKind::StockMotor {
        c.boss(IRON, [0.0; 3], Vec3::Z, 62.0, 150.0);
        c.boss(TEAL, [0.0, 0.0, 78.0], Vec3::Z, 58.0, 24.0);
        c.case(CREAM, [0.0, 60.0, 0.0], [54.0, 14.0, 80.0], 4.0);
        c.case(IRON, [0.0, -58.0, 0.0], [120.0, 14.0, 90.0], 3.0);
        c.boss(STEEL, [0.0, 0.0, -88.0], Vec3::Z, 13.0, 24.0);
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

/// How far the drum of a wind-up motor is across, and how much of it stands
/// off the tail: little enough for a trailer to draw up to.
const DRUM: f32 = 94.0;
const PROUD: f32 = 32.0;
/// How far out its key is with nothing close behind.
const STEM: f32 = 58.0;
/// How often the key goes round between slack and tight.
const TURNS: f32 = 4.0;

/// The drum, its face at +Z and the edge of its face at 0. The end of the
/// spring shows, coiled on it.
fn drum(deep: f32) -> Casting {
    let mut c = Casting::default();
    c.boss(CREAM, [0.0, 0.0, -deep * 0.5], Vec3::Z, DRUM - 4.0, deep);
    c.boss(AMBER, [0.0, 0.0, -7.0], Vec3::Z, DRUM, 14.0);
    c.boss(DARK, [0.0, 0.0, -1.0], Vec3::Z, DRUM - 12.0, 6.0);
    const LINKS: usize = 40;
    let at = |k: usize| {
        let share = k as f32 / LINKS as f32;
        Vec2::from_angle(share * TAU * 2.5) * (26.0 + share * (DRUM - 46.0))
    };
    for k in 0..LINKS {
        let (a, b) = (at(k), at(k + 1));
        let middle = (a + b) * 0.5;
        let long = a.distance(b) * 0.5 + 1.5;
        c.prism(STEEL, [middle.x, middle.y, 3.0], Quat::from_rotation_z((b - a).to_angle()), 6.0, &[[-long, -2.6], [long, -2.6], [long, 2.6], [-long, 2.6]]);
    }
    for k in 0..4 {
        let out = Vec2::from_angle(TAU * (k as f32 + 0.5) / 4.0) * (DRUM - 7.0);
        c.boss(BRASS, [out.x, out.y, 1.0], Vec3::Z, 5.0, 5.0);
    }
    // It has been about a bit.
    c.case(RUST, [DRUM * 0.62, -DRUM * 0.66, -9.0], [26.0, 20.0, 13.0], 4.0);
    c
}

/// The key to it: a pair of loops on a stem, given a twist like a propeller so
/// that they show from above as well as from behind.
pub(super) fn key() -> Casting {
    let mut c = Casting::default();
    c.boss(STEEL, [0.0, 0.0, -34.0], Vec3::Z, 11.0, 76.0);
    c.boss(BRASS, [0.0, 0.0, 0.0], Vec3::Z, 19.0, 20.0);
    for s in [-1.0, 1.0] {
        let bow = Casting::round(BRASS, &[(20.0, -6.0), (39.0, -6.0), (42.0, 0.0), (39.0, 6.0), (20.0, 6.0), (17.0, 0.0), (20.0, -6.0)]);
        c.set(bow, Quat::from_rotation_x(FRAC_PI_2 + s * 0.45), Vec3::new(s * 54.0, 0.0, 0.0));
    }
    c
}

/// Where the key is on the back of a rover, for how tight the spring is and
/// how much room there is behind, 0..1. It goes in as a trailer draws up.
pub(super) fn turned(tail: f32, tight: f32, room: f32) -> Transform {
    let out = PROUD + 14.0 + (STEM - 14.0) * room.clamp(0.0, 1.0);
    Transform::from_xyz(0.0, HIGH * 0.001, tail + out * 0.001).with_rotation(Quat::from_rotation_z(-tight * TURNS * TAU))
}

/// How high the middle of the drum is on the tail, clear of the ball below it.
const HIGH: f32 = 2.0;

/// One float, along Z: orange, with a white band, and blunt at both ends.
pub(super) fn float(long: f32) -> Casting {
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

/// A second frame, about the middle of its own length and level with the rover's origin: two
/// rails and the rungs between them, still in primer, with a bed on top that goes on from the
/// one in front. The `last` has the end of the bed on it.
pub(super) fn frame(last: bool) -> Casting {
    let mut c = Casting::default();
    let (w, h, l) = (200.0, 110.0, LINK * 500.0);
    let (t, high) = (RAIL_T * 1000.0, RAIL_H * 1000.0);
    for s in [-1.0, 1.0] {
        // The rails: deep channels, with holes for whatever anybody might want to hang there.
        c.case(PRIMER, [s * (w - 14.0), 22.0, 0.0], [28.0, 96.0, l * 2.0], 3.0);
        for y in [-24.0, 68.0] {
            c.case(PRIMER, [s * (w - 6.0), y, 0.0], [16.0, 9.0, l * 2.0], 2.0);
        }
        for k in 0..4 {
            c.boss(DARK, [s * w, 24.0, (k as f32 - 1.1) * 88.0], Vec3::X, 14.0, 4.0);
        }
        // A plate over the join, and the pins through it.
        c.case(STEEL, [s * (w + 1.0), 22.0, 22.0 - l], [8.0, 78.0, 84.0], 2.0);
        for (y, z) in [(-2.0, 0.0), (46.0, 0.0), (-2.0, 46.0), (46.0, 46.0)] {
            c.boss(BRASS, [s * (w + 6.0), y, z - l], Vec3::X, 8.0, 7.0);
        }
        // What the arm of the wheel hangs on.
        c.case(IRON, [s * (w - 26.0), -h * 0.5, AXLE - 90.0], [30.0, 74.0, 120.0], 4.0);
        c.boss(STEEL, [s * (w - 4.0), -h * 0.45, AXLE - 118.0], Vec3::X, 17.0, 34.0);
    }
    // The rungs, and what is slung under them.
    for k in 0..4 {
        c.case(IRON, [0.0, 26.0, (k as f32 - 1.5) * l * 0.6], [w * 2.0 - 40.0, 40.0, 26.0], 3.0);
    }
    slab(&mut c, IRON, 0.0, w * 1.3, &[[-l * 0.5, -h], [l * 0.7, -h], [l * 0.95, -h * 0.35], [-l * 0.95, -h * 0.35]]);
    // A bed off some other cart.
    c.case(CREAM, [0.0, h - 20.0, 0.0], [w * 2.0, 26.0, l * 2.0], 2.0);
    let each = (w * 2.0 - t * 2.0) / 5.0;
    for k in 0..5 {
        let x = (k as f32 - 2.0) * each;
        c.case(if k % 2 == 0 { DRIFT } else { OAK }, [x, h - 5.0, 0.0], [each - 3.0, 10.0, l * 2.0 - 5.0], 1.5);
        for z in [26.0 - l, l - 26.0] {
            c.boss(DARK, [x, h, z], Vec3::Y, 3.0, 1.4);
        }
    }
    let top = h + high - t * 0.5;
    for s in [-1.0, 1.0] {
        let x = s * (w - t * 0.5);
        c.case(STEEL, [x, top, 0.0], [t, t, l * 2.0], 4.0);
        c.case(PRIMER, [x, h + high * 0.36, 0.0], [t * 0.5, high * 0.42, l * 2.0 - 8.0], 1.0);
        for z in [-l * 0.6, l * 0.1, l - t * 0.5] {
            c.case(IRON, [x, h + high * 0.4, z], [t + 2.0, high * 0.86, t + 2.0], 3.0);
        }
    }
    if last {
        c.case(STEEL, [0.0, top, l - t * 0.5], [w * 2.0, t, t], 4.0);
        c.case(PRIMER, [0.0, h + high * 0.36, l - t * 0.5], [w * 2.0 - 30.0, high * 0.42, t * 0.5], 1.0);
        c.case(PRIMER, [0.0, 16.0, l - 7.0], [w * 2.0 - 16.0, 92.0, 14.0], 3.0);
    }
    c
}

/// One by itself, on its keel, with a stub each side for a wheel.
fn unlinked() -> Casting {
    let mut c = Casting::default();
    let down = Vec3::Y * -30.0;
    c.set(frame(true), Quat::IDENTITY, down);
    for s in [-1.0, 1.0] {
        c.boss(IRON, [s * 186.0, -70.0, AXLE], Vec3::X, 22.0, 46.0);
        c.boss(STEEL, [s * 208.0, -70.0, AXLE], Vec3::X, 16.0, 8.0);
    }
    c
}

/// What is bolted on, and what holds it there. The pipes move and glow, so those
/// are drawn by themselves (`jets`). Along a flank with nothing on it is a step.
pub(super) fn bolted(spec: &RoverSpec) -> Casting {
    let mut c = stays(spec);
    for (slot, kind) in spec.bolts().filter(|(_, kind)| *kind == ItemKind::Float) {
        let (at, turn) = spec.place(slot, kind);
        c.set(float(340.0), turn, at * 1000.0);
    }
    c
}

pub(super) fn stays(spec: &RoverSpec) -> Casting {
    let mut c = Casting::default();
    let (w, h, l) = (spec.body_half.x * 1000.0, spec.body_half.y * 1000.0, spec.tail() * 1000.0);
    for (s, slot) in [(-1.0, Slot::Left), (1.0, Slot::Right)] {
        if spec.bolts().any(|(on, _)| on == slot) {
            continue;
        }
        c.case(OAK, [s * (w + 40.0), -62.0, 0.0], [84.0, 14.0, 170.0], 3.0);
        for z in [-50.0, 50.0] {
            c.case(IRON, [s * (w + 30.0), -74.0, z], [70.0, 10.0, 14.0], 2.0);
        }
    }
    for (slot, kind) in spec.bolts() {
        let (at, turn) = spec.place(slot, kind);
        let at = at * 1000.0;
        if kind == ItemKind::SpringLeg {
            // A pair of clamps round the barrel, one over the other, off whichever side it is on.
            let out = if slot == Slot::Tail { Vec3::Z } else { Vec3::X * at.x.signum() };
            let from = if slot == Slot::Tail { l } else { w } - 4.0;
            let to = at.dot(out);
            for y in [at.y - 24.0, at.y - 66.0] {
                let middle = (at - out * (to - from) * 0.5).with_y(y);
                c.boss(STEEL, middle.to_array(), out, 11.0, to - from);
                c.boss(IRON, (at - out * (to - from - 4.0)).with_y(y).to_array(), out, 19.0, 10.0);
            }
            continue;
        }
        for s in [-1.0, 1.0] {
            if slot == Slot::Tail {
                // A stay up from each side of the tail.
                let foot = Vec3::new(s * 120.0, h * 0.7, l + 6.0);
                let to = Vec3::new(s * if kind == ItemKind::Float { 120.0 } else { 34.0 }, at.y, at.z) + if kind == ItemKind::Float { Vec3::ZERO } else { turn * Vec3::NEG_Z * 170.0 };
                c.boss(STEEL, ((foot + to) * 0.5).to_array(), (to - foot).normalize(), 9.0, foot.distance(to));
                c.boss(IRON, foot.to_array(), Vec3::Z, 17.0, 10.0);
            } else {
                let side = at.x.signum();
                c.boss(STEEL, [side * (w + at.x.abs()) * 0.5, at.y + 10.0, s * 52.0], Vec3::X, 9.0, at.x.abs() - w);
            }
        }
    }
    c
}

/// The motor where it hangs on the tail, under the lamps. The little one is
/// inside, and with the bed over it only its cap shows.
pub(super) fn tail(kind: Option<ItemKind>, spec: &RoverSpec) -> Casting {
    let mut c = Casting::default();
    let (h, l) = (spec.body_half.y * 1000.0, spec.tail() * 1000.0);
    if kind == Some(ItemKind::Clockwork) {
        c.set(drum(PROUD + 16.0), Quat::IDENTITY, spec.motor_centre(ItemKind::Clockwork) * 1000.0);
        for s in [-1.0, 1.0] {
            c.case(IRON, [s * 78.0, -h * 0.72, l + 9.0], [16.0, 34.0, 18.0], 3.0);
        }
        return c;
    }
    if kind != Some(ItemKind::RallyMotor) {
        c.boss(IRON, [0.0, -h * 0.55, l + 2.0], Vec3::Z, 34.0, 14.0);
        if kind.is_none() {
            // Daylight, very nearly.
            c.boss(DARK, [0.0, -h * 0.55, l + 8.0], Vec3::Z, 27.0, 4.0);
            return c;
        }
        c.boss(TEAL, [0.0, -h * 0.55, l + 10.0], Vec3::Z, 26.0, 8.0);
        if !spec.has_bed() {
            c.set(motor(ItemKind::StockMotor), Quat::IDENTITY, spec.motor_centre(ItemKind::StockMotor) * 1000.0 + Vec3::Y * 58.0);
        }
        return c;
    }
    let (at, turn) = spec.place(Slot::Motor, ItemKind::RallyMotor);
    c.set(motor(ItemKind::RallyMotor), turn, at * 1000.0);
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
        // On its back, with its face up.
        ItemKind::RoadWheel | ItemKind::BushWheel | ItemKind::SwivelWheel => c.set(wheel(kind, half.x, half.y, 1.0), Quat::from_rotation_z(FRAC_PI_2), Vec3::ZERO),
        ItemKind::Flatbed => c = flatbed(true),
        ItemKind::StockMotor | ItemKind::RallyMotor => c = motor(kind),
        ItemKind::Clockwork => {
            c.set(drum(150.0), Quat::IDENTITY, Vec3::Z * 30.0);
            c.set(key(), Quat::from_rotation_z(0.5), Vec3::Z * 98.0);
            c.case(IRON, [0.0, -DRUM + 2.0, -60.0], [110.0, 12.0, 60.0], 3.0);
        }
        ItemKind::Float => c = float(half.z),
        ItemKind::LadderFrame => c = unlinked(),
        ItemKind::PulseJet => c = super::jets::lying(),
        ItemKind::GullWing => c = super::wings::folded(),
        ItemKind::SpringLeg => c = super::legs::lying(),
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
        for kind in ItemKind::ALL.iter().filter(|k| k.is_part()) {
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
