// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The jetty charger's storage pack.

use super::*;

pub struct View;

impl Drawn for View {
    fn build(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, root: Entity, thing: &Thing) {
        let h = thing.half;
        // A scuffed grey case with a hazard band, two terminals and a
        // carry strap: plainly heavy.
        part(commands, meshes, root, block(h.x * 2.0, h.y * 2.0 - 0.02, h.z * 2.0), paint(materials, 0x3a3f45, 0.6), Transform::from_xyz(0.0, -0.01, 0.0));
        part(commands, meshes, root, block(h.x * 2.0 + 0.004, 0.02, h.z * 2.0 + 0.004), paint(materials, 0x24272b, 0.5), Transform::from_xyz(0.0, h.y - 0.01, 0.0));
        part(commands, meshes, root, block(h.x * 2.0 + 0.003, 0.035, h.z * 2.0 + 0.003), paint(materials, 0xe0a81c, 0.6), Transform::from_xyz(0.0, -0.01, 0.0));
        for (sz, hex) in [(-1.0, 0xb0362c), (1.0, 0x1c1d20)] {
            part(commands, meshes, root, Mesh::from(Cylinder::new(0.012, 0.016)), paint(materials, hex, 0.4), Transform::from_xyz(0.035, h.y + 0.006, sz * h.z * 0.6));
        }
        part(commands, meshes, root, block(0.02, 0.006, h.z * 1.1), paint(materials, 0xeb792a, 0.85), Transform::from_xyz(-0.03, h.y + 0.004, 0.0));
    }
}
