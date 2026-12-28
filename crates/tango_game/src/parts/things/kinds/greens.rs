// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A slatted crate of salad greens.

use super::*;

pub struct View;

impl Drawn for View {
    fn build(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, root: Entity, thing: &Thing) {
        let h = thing.half;
        // A slatted crate, damp moss showing between the slats and
        // leaves standing out of the top. DEPOT in chalk, more or less.
        let slat = paint(materials, 0xb39a6c, 0.9);
        part(commands, meshes, root, block(h.x * 2.0, 0.012, h.z * 2.0), slat.clone(), Transform::from_xyz(0.0, -h.y + 0.006, 0.0));
        part(commands, meshes, root, block(h.x * 2.0 - 0.02, h.y * 1.5, h.z * 2.0 - 0.02), paint(materials, 0x4f6a3a, 0.95), Transform::from_xyz(0.0, -h.y * 0.2, 0.0));
        for sy in [-0.55, 0.05, 0.65] {
            for sx in [-1.0, 1.0] {
                part(commands, meshes, root, block(0.01, 0.03, h.z * 2.0), slat.clone(), Transform::from_xyz(sx * (h.x - 0.005), sy * h.y, 0.0));
            }
            for sz in [-1.0, 1.0] {
                part(commands, meshes, root, block(h.x * 2.0, 0.03, 0.01), slat.clone(), Transform::from_xyz(0.0, sy * h.y, sz * (h.z - 0.005)));
            }
        }
        part(commands, meshes, root, block(0.09, 0.004, 0.012), paint(materials, 0xf3efe4, 0.9), Transform::from_xyz(0.0, 0.05 * h.y + 0.017, h.z + 0.001));
        let leaf = [paint(materials, 0x7fb04a, 0.8), paint(materials, 0xa6c95a, 0.8), paint(materials, 0x5f9a4e, 0.8)];
        for k in 0..9 {
            let (i, j) = ((k % 3) as f32 - 1.0, (k / 3) as f32 - 1.0);
            part(
                commands,
                meshes,
                root,
                Mesh::from(Sphere::new(0.034)),
                leaf[k % 3].clone(),
                Transform::from_xyz(i * h.x * 0.6, h.y * 0.62 + 0.008 * ((k * 7) % 3) as f32, j * h.z * 0.62).with_scale(Vec3::new(1.0, 0.75, 1.15)),
            );
        }
    }
}
