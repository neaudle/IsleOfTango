// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The rover's own battery out of its niche: a grey case with a yellow band,
//! two terminals and the strap it is lifted by. In the flank it is drawn as
//! part of the rover (`chassis_view.rs`).

use super::*;

pub struct View;

impl Drawn for View {
    fn build(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, root: Entity, thing: &Thing) {
        let h = thing.half;
        let case = paint(materials, 0x3a3f45, 0.6);
        let band = paint(materials, 0xd9a520, 0.5);
        let strap = paint(materials, 0xc9622f, 0.9);
        let dark = paint(materials, 0x1b1b1d, 0.9);
        let top = h.y - 0.014;
        part(commands, meshes, root, block(h.x * 2.0 - 0.006, h.y + top, h.z * 2.0 - 0.006), case, Transform::from_xyz(0.0, (top - h.y) * 0.5, 0.0));
        part(commands, meshes, root, block(h.x * 2.0, 0.02, h.z * 2.0), band, Transform::from_xyz(0.0, -0.01, 0.0));
        part(commands, meshes, root, block(h.x * 2.0, 0.01, h.z * 2.0), dark.clone(), Transform::from_xyz(0.0, top - 0.005, 0.0));
        for (z, cap) in [(-0.05, &strap), (0.05, &dark)] {
            part(commands, meshes, root, Mesh::from(Cylinder::new(0.009, 0.014)), cap.clone(), Transform::from_xyz(0.0, top + 0.006, z));
        }
        part(commands, meshes, root, block(h.x * 2.0 + 0.003, h.y + top + 0.003, 0.02), strap, Transform::from_xyz(0.0, (top - h.y) * 0.5 + 0.0015, 0.0));
    }
}
