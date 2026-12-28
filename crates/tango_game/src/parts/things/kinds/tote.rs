// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! An open fish tote.

use super::*;

pub struct View;

impl Drawn for View {
    fn build(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, root: Entity, thing: &Thing) {
        let h = thing.half;
        let shell = paint(materials, 0x2f6f8f, 0.7);
        part(commands, meshes, root, block(h.x * 2.0, 0.012, h.z * 2.0), shell.clone(), Transform::from_xyz(0.0, -h.y + 0.006, 0.0));
        for sx in [-1.0, 1.0] {
            part(commands, meshes, root, block(0.012, h.y * 2.0, h.z * 2.0), shell.clone(), Transform::from_xyz(sx * (h.x - 0.006), 0.0, 0.0));
        }
        for sz in [-1.0, 1.0] {
            part(commands, meshes, root, block(h.x * 2.0, h.y * 2.0, 0.012), shell.clone(), Transform::from_xyz(0.0, 0.0, sz * (h.z - 0.006)));
        }
        // A coil of line left in the bottom.
        part(commands, meshes, root, Mesh::from(Cylinder::new(0.06, 0.03)), paint(materials, 0xd9c9a0, 0.95), Transform::from_xyz(0.01, -h.y + 0.027, 0.03));
    }
}
