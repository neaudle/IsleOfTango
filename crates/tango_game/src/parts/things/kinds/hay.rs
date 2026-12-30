// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Hay in a net: a lumpy straw-coloured ball, blue cord round it both ways,
//! and ends sticking out wherever they can.

use super::*;
use std::f32::consts::{FRAC_PI_2, PI};

pub struct View;

/// The `k`th of `n` directions spread evenly over a ball.
fn spread(k: usize, n: usize) -> Vec3 {
    let y = 1.0 - 2.0 * (k as f32 + 0.5) / n as f32;
    let turn = k as f32 * 2.399_963;
    let wide = (1.0 - y * y).sqrt();
    Vec3::new(wide * turn.cos(), y, wide * turn.sin())
}

impl Drawn for View {
    fn build(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, root: Entity, thing: &Thing) {
        let r = thing.half.x;
        let straw = [paint(materials, 0xd9b557, 0.95), paint(materials, 0xc79f45, 0.95), paint(materials, 0xe6c873, 0.95)];
        let cord = paint(materials, 0x3f6f78, 0.85);
        part(commands, meshes, root, Sphere::new(r * 0.93).mesh().ico(5).unwrap(), straw[0].clone(), Transform::IDENTITY);
        // It bulges between the cords.
        for k in 0..18 {
            let out = spread(k, 18);
            part(commands, meshes, root, Sphere::new(r * 0.46).mesh().ico(3).unwrap(), straw[k % 3].clone(), Transform::from_translation(out * r * 0.55));
        }
        for turn in 0..3 {
            let lie = Quat::from_rotation_y(turn as f32 * PI / 3.0) * Quat::from_rotation_x(FRAC_PI_2);
            part(commands, meshes, root, Mesh::from(Torus::new(r * 0.935, r * 0.975)), cord.clone(), Transform::from_rotation(lie));
        }
        for up in [-0.5f32, 0.0, 0.5] {
            let wide = (1.0 - up * up).sqrt() * r;
            part(commands, meshes, root, Mesh::from(Torus::new(wide * 0.935, wide * 0.975)), cord.clone(), Transform::from_xyz(0.0, up * r, 0.0));
        }
        for k in 0..36 {
            let out = spread(k, 36);
            let lean = (out + spread((k * 7) % 36, 36) * 0.55).normalize_or(out);
            let long = r * (0.2 + 0.05 * (k % 3) as f32);
            part(commands, meshes, root, Mesh::from(Cuboid::new(0.012, long, 0.012)), straw[k % 3].clone(), Transform::from_translation(out * r * 0.97).with_rotation(Quat::from_rotation_arc(Vec3::Y, lean)));
        }
    }
}
