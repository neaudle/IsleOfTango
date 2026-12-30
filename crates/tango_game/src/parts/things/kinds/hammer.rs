// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The hammer: a pale ash handle with red paint on its end, and a square iron
//! head bright on both faces.

use super::*;

pub struct View;

impl Drawn for View {
    fn build(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, root: Entity, thing: &Thing) {
        let h = thing.half;
        let ash = paint(materials, 0xcfa873, 0.85);
        let red = paint(materials, 0xb8432f, 0.75);
        let iron = paint(materials, 0x4a4e50, 0.55);
        let bright = paint(materials, 0xb9bdbb, 0.35);
        let head = 0.025 - h.y;
        // Swelling towards the hand, and thinner where it meets the head.
        part(commands, meshes, root, block(0.02, 0.13, 0.026), ash.clone(), Transform::from_xyz(0.0, h.y - 0.095, 0.0));
        part(commands, meshes, root, block(0.016, h.y * 2.0 - 0.15, 0.02), ash, Transform::from_xyz(0.0, -0.075 + 0.0, 0.0));
        part(commands, meshes, root, block(0.023, 0.03, 0.029), red, Transform::from_xyz(0.0, h.y - 0.015, 0.0));
        part(commands, meshes, root, block(0.036, 0.042, 0.07), iron.clone(), Transform::from_xyz(0.0, head, 0.0));
        for side in [-1.0, 1.0] {
            part(commands, meshes, root, block(0.03, 0.034, 0.012), iron.clone(), Transform::from_xyz(0.0, head, side * 0.038));
            part(commands, meshes, root, block(0.038, 0.044, 0.007), bright.clone(), Transform::from_xyz(0.0, head, side * (h.z - 0.0035)));
        }
    }
}
