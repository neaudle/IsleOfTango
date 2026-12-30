// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A longer pair of rails, drilled all along, with the orange joining plates
//! still bolted to their ends.

use super::*;

pub struct View;

impl Drawn for View {
    fn build(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, root: Entity, thing: &Thing) {
        let h = thing.half;
        let (cream, orange, dark) = (paint(materials, 0xe2d8bc, 0.7), paint(materials, 0xc9622f, 0.7), paint(materials, 0x1b1b1d, 0.95));
        for sx in [-1.0, 1.0] {
            let x = sx * (h.x - 0.022);
            part(commands, meshes, root, block(0.036, h.y * 1.8, h.z * 2.0), cream.clone(), Transform::from_xyz(x, 0.0, 0.0));
            for k in 0..9 {
                part(commands, meshes, root, Cylinder::new(0.013, 0.039).into(), dark.clone(), Transform::from_xyz(x, 0.0, (k as f32 - 4.0) * h.z * 0.2).with_rotation(Quat::from_rotation_z(std::f32::consts::FRAC_PI_2)));
            }
        }
        for sz in [-1.0, 1.0] {
            part(commands, meshes, root, block(h.x * 2.0, h.y * 2.0, 0.05), orange.clone(), Transform::from_xyz(0.0, 0.0, sz * (h.z - 0.05)));
        }
    }
}
