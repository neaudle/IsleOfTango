// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A cabbage: a pale heart in three or four dark outside leaves with white
//! ribs, and a cut stalk, so that anybody can see which way it is rolling.

use super::*;

pub struct View;

impl Drawn for View {
    fn build(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, root: Entity, thing: &Thing) {
        let r = thing.half.x;
        part(commands, meshes, root, Mesh::from(Sphere::new(r * 0.95)), paint(materials, 0xb4d07c, 0.75), Transform::IDENTITY);
        let leaf = [paint(materials, 0x5f8f4a, 0.8), paint(materials, 0x7aa758, 0.8)];
        let rib = paint(materials, 0xdfe8c0, 0.8);
        // Each leaf is a slice of a smaller ball pushed out until it shows,
        // leaving the heart bare at the top.
        for k in 0..5 {
            let round = Quat::from_rotation_y(k as f32 * std::f32::consts::TAU / 5.0);
            let out = round * Vec3::new(0.0, -0.32, 0.95).normalize();
            part(commands, meshes, root, Mesh::from(Sphere::new(r * 0.74)), leaf[k % 2].clone(), Transform::from_translation(out * r * 0.29));
            // Its rib, from the stalk most of the way up.
            for n in 0..4 {
                let up = round * (Quat::from_rotation_x(0.95 - 0.36 * n as f32) * Vec3::Z);
                part(commands, meshes, root, Mesh::from(Sphere::new(r * (0.13 - 0.018 * n as f32))), rib.clone(), Transform::from_translation(up * r * 0.955).with_rotation(Quat::from_rotation_arc(Vec3::Y, up)).with_scale(Vec3::new(0.7, 0.4, 1.9)));
            }
        }
        part(commands, meshes, root, Mesh::from(Cylinder::new(r * 0.2, r * 0.14)), paint(materials, 0xe9e6c8, 0.85), Transform::from_xyz(0.0, -r * 0.95, 0.0));
    }
}
