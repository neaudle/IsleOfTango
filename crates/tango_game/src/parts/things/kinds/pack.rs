// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The storage pack out of a lighthouse: white, banded red, with a round of
//! yellow glass in its door and a rope to carry it by.

use super::*;

pub struct View;

impl Drawn for View {
    fn build(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, root: Entity, thing: &Thing) {
        let h = thing.half;
        let (white, red, dark) = (paint(materials, 0xece6d6, 0.55), paint(materials, 0xb8382a, 0.5), paint(materials, 0x24272b, 0.5));
        part(commands, meshes, root, block(h.x * 2.0, h.y * 2.0 - 0.014, h.z * 2.0), white, Transform::from_xyz(0.0, -0.007, 0.0));
        part(commands, meshes, root, block(h.x * 2.0 + 0.005, 0.03, h.z * 2.0 + 0.005), red, Transform::from_xyz(0.0, -h.y * 0.45, 0.0));
        part(commands, meshes, root, block(h.x * 2.0 + 0.006, 0.014, h.z * 2.0 + 0.006), dark.clone(), Transform::from_xyz(0.0, h.y - 0.007, 0.0));
        let side = Quat::from_rotation_z(std::f32::consts::FRAC_PI_2);
        for (r, out, material) in [(0.036, 0.004, dark), (0.028, 0.008, paint(materials, 0xf0c04a, 0.2))] {
            part(commands, meshes, root, Cylinder::new(r, h.x * 2.0 + out * 2.0).into(), material, Transform::from_xyz(0.0, 0.018, 0.0).with_rotation(side));
        }
        for sz in [-1.0, 1.0] {
            part(commands, meshes, root, Torus { major_radius: 0.026, minor_radius: 0.005 }.into(), paint(materials, 0xd8b46a, 0.95), Transform::from_xyz(0.0, h.y * 0.5, sz * h.z).with_rotation(Quat::from_rotation_x(1.2)));
        }
    }
}
