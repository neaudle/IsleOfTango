// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What the Slack Tide has that nobody's own front room does: the bar and
//! what is behind it, laid out as `people::taproom` says.

use crate::village::{Bag, Kit};
use bevy::prelude::*;
use tango_core::people::rooms::{Layout, TALL};
use tango_core::people::taproom::{COUNTER, COUNTER_AT};

/// Where the lamps over the bar hang, out from the middle of the room.
pub const OVER_BAR: [Vec2; 2] = [Vec2::new(-3.5, -1.95), Vec2::new(-1.3, -1.95)];

pub fn fit(bag: &mut Bag, materials: &mut Assets<StandardMaterial>, kit: &mut Kit, shade: &Handle<StandardMaterial>, lay: &Layout, base: f32) {
    let v = Vec3::new;
    let at = |x: f32, y: f32, z: f32| Vec3::new(x, base + y, z);
    let mut flat = |hex: u32| kit.flat(materials, hex);
    let (oak, dark, green, brass, iron, pale) = (flat(0x7a4f30), flat(0x4a3526), flat(0x2f5a4a), flat(0xc9a24a), flat(0x2a2c2e), flat(0xe9e0c8));
    let glazes = [flat(0x2f6fa8), flat(0xdba628), flat(0xa63b30), flat(0x3b8a5a), flat(0xe9e4d6)];
    let bottles = [flat(0x3a5f3a), flat(0x7a4a22), flat(0x8fa9a4), flat(0x5a2f3a)];

    // The bar: a boarded front, a thick top worn pale along the edge, a rail
    // for feet and three pulls.
    let (c, half) = (COUNTER_AT, COUNTER);
    bag.block(&green, v(half.x * 2.0 - 0.06, half.y - 0.08, half.z * 2.0 - 0.14), at(c.x, (half.y - 0.08) * 0.5, c.y));
    for k in 0..9 {
        let x = c.x - half.x + 0.03 + (k as f32 + 0.5) * (half.x * 2.0 - 0.06) / 9.0;
        bag.block(&dark, v(0.05, half.y - 0.2, 0.03), at(x, (half.y - 0.08) * 0.5, c.y + half.z - 0.06));
    }
    bag.block(&oak, v(half.x * 2.0, 0.07, half.z * 2.0), at(c.x, half.y - 0.035, c.y));
    bag.block(&dark, v(half.x * 2.0 + 0.02, 0.03, half.z * 2.0 + 0.02), at(c.x, half.y - 0.085, c.y));
    let along = Quat::from_rotation_z(std::f32::consts::FRAC_PI_2);
    bag.round(&brass, 0.025, half.x * 2.0 - 0.1, Transform::from_translation(at(c.x, 0.2, c.y + half.z + 0.1)).with_rotation(along));
    for k in 0..3 {
        let x = c.x - 0.36 + k as f32 * 0.36;
        bag.round(&brass, 0.035, 0.16, Transform::from_translation(at(x, half.y + 0.08, c.y - 0.12)));
        bag.round(&dark, 0.022, 0.26, Transform::from_translation(at(x, half.y + 0.28, c.y - 0.12)));
    }
    bag.block(&pale, v(0.34, 0.015, 0.24), at(c.x + 1.45, half.y + 0.008, c.y - 0.02));
    for (k, x) in [-1.75, -0.95, 0.85, 1.9].into_iter().enumerate() {
        bag.round(&glazes[(k * 2 + 1) % 5], 0.042, 0.095, Transform::from_translation(at(c.x + x, half.y + 0.05, c.y - 0.14)));
    }

    // Behind it: barrels on a rack, and shelves up to the ceiling.
    let back = -lay.half.y;
    let (left, long) = (-lay.half.x + 0.15, half.x * 2.0 + 0.2);
    let mid = left + long * 0.5;
    let lying = Quat::from_rotation_x(std::f32::consts::FRAC_PI_2);
    bag.block(&dark, v(long, 0.1, 0.1), at(mid, 0.12, back + 0.3));
    for k in 0..6 {
        let x = left + 0.4 + k as f32 * (long - 0.8) / 5.0;
        let barrel = |z: f32| Transform::from_translation(at(x, 0.46, back + z)).with_rotation(lying);
        bag.round(&oak, 0.29, 0.44, barrel(0.24));
        for z in [0.07, 0.4] {
            bag.round(&iron, 0.297, 0.04, barrel(z));
        }
        bag.round(&brass, 0.03, 0.12, barrel(0.5));
    }
    for (row, y) in [1.12, 1.58, 2.04, 2.5].into_iter().enumerate() {
        bag.block(&dark, v(long, 0.04, 0.26), at(mid, y, back + 0.14));
        let many = 22;
        for k in 0..many {
            // A gap here and there, where one is in use.
            if (k * 7 + row * 5) % 11 == 0 {
                continue;
            }
            let x = left + 0.12 + (k as f32 + 0.3 * ((k * 5 + row) % 3) as f32 / 3.0) * (long - 0.24) / many as f32;
            if row % 2 == 0 {
                bag.round(&glazes[(k * 3 + row) % 5], 0.045, 0.1, Transform::from_translation(at(x, y + 0.07, back + 0.15)));
            } else {
                let paint = &bottles[(k * 5 + row) % 4];
                let tall = 0.2 + 0.03 * ((k * 3) % 4) as f32;
                bag.round(paint, 0.042, tall, Transform::from_translation(at(x, y + 0.02 + tall * 0.5, back + 0.14)));
                bag.round(paint, 0.016, 0.09, Transform::from_translation(at(x, y + 0.06 + tall, back + 0.14)));
            }
        }
    }
    for x in [left, left + long] {
        bag.block(&dark, v(0.05, 1.6, 0.28), at(x, 1.85, back + 0.14));
    }

    // Lamps low over the bar, and floats and a line of little flags along the beam.
    for p in OVER_BAR {
        bag.round(&iron, 0.008, 0.5, Transform::from_translation(at(p.x, TALL - 0.27, p.y)));
        bag.add(shade, Cone::new(0.17, 0.15).mesh().resolution(12).build(), Transform::from_translation(at(p.x, TALL - 0.58, p.y)));
    }
    for k in 0..26 {
        let u = k as f32 / 25.0;
        let x = -lay.half.x + 0.3 + u * (lay.half.x * 2.0 - 0.6);
        let sag = 0.16 * (u * std::f32::consts::PI * 3.0).sin().abs();
        let flag = Transform::from_translation(at(x, TALL - 0.22 - sag, 0.55)).with_rotation(Quat::from_rotation_z(std::f32::consts::FRAC_PI_4));
        bag.turned(&glazes[k % 5], v(0.11, 0.11, 0.006), flag);
    }
    // A chart of the bay on the wall by the settee, and somebody's oars over the stair.
    let (sea, land) = (flat(0x7fa6b0), flat(0xd9cba6));
    let wall = lay.half.x - 0.02;
    bag.block(&dark, v(0.03, 0.62, 0.9), at(wall, 1.72, -3.05));
    bag.block(&sea, v(0.04, 0.54, 0.82), at(wall, 1.72, -3.05));
    bag.block(&land, v(0.05, 0.24, 0.34), at(wall, 1.8, -3.22));
    for s in [-1.0, 1.0] {
        let lean = Transform::from_translation(at(1.9, 2.45, back + 0.06)).with_rotation(Quat::from_rotation_z(s * 0.32));
        bag.turned(&oak, v(1.9, 0.045, 0.045), lean);
        bag.turned(&pale, v(0.4, 0.14, 0.025), lean * Transform::from_xyz(s * 0.8, 0.0, 0.0));
    }
}
