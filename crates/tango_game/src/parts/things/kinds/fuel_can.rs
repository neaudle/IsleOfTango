// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A red can of stove fuel. Full, it is sealed with a yellow cap; empty,
//! the cap is off.

use super::*;

pub struct View;

impl Drawn for View {
    fn build(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, root: Entity, thing: &Thing) {
        let h = thing.half;
        let (red, dark) = (paint(materials, 0xc23a2b, 0.5), paint(materials, 0x7e261e, 0.6));
        let body = h.y * 2.0 - 0.055;
        part(commands, meshes, root, block(h.x * 2.0, body, h.z * 2.0), red.clone(), Transform::from_xyz(0.0, -h.y + body * 0.5, 0.0));
        // The pressed cross on either cheek, and a seam round the middle.
        for s in [-1.0, 1.0] {
            for turn in [-0.72, 0.72] {
                part(commands, meshes, root, block(0.004, 0.014, 0.2), dark.clone(), Transform::from_xyz(s * h.x, -h.y + body * 0.5, 0.0).with_rotation(Quat::from_rotation_x(turn)));
            }
            part(commands, meshes, root, block(0.014, 0.03, 0.014), dark.clone(), Transform::from_xyz(0.0, h.y - 0.04, s * 0.045 - 0.02));
        }
        part(commands, meshes, root, block(h.x * 2.0 + 0.004, 0.008, h.z * 2.0 + 0.004), dark.clone(), Transform::from_xyz(0.0, h.y - 0.075, 0.0));
        part(commands, meshes, root, block(0.02, 0.014, 0.12), red, Transform::from_xyz(0.0, h.y - 0.018, -0.02));
        part(commands, meshes, root, Mesh::from(Cylinder::new(0.02, 0.03)), dark, Transform::from_xyz(0.0, h.y - 0.042, h.z - 0.03));
        let cap = commands.spawn((crate::runs_view::Load(thing.index), Transform::IDENTITY, Visibility::Hidden)).id();
        commands.entity(root).add_child(cap);
        part(commands, meshes, cap, Mesh::from(Cylinder::new(0.026, 0.028)), paint(materials, 0xe0a81c, 0.5), Transform::from_xyz(0.0, h.y - 0.02, h.z - 0.03));
    }
}
