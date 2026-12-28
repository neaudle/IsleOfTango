// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A wooden paddle.

use super::*;

pub struct View;

impl Drawn for View {
    fn build(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, root: Entity, thing: &Thing) {
        let h = thing.half;
        // Grey weathered wood, the blade worn pale, and a streak of the
        // red the skiff used to be.
        let wood = paint(materials, 0x9a8a72, 0.95);
        part(commands, meshes, root, block(0.03, 0.028, h.z * 1.25), wood.clone(), Transform::from_xyz(0.0, 0.0, -h.z * 0.375));
        part(commands, meshes, root, block(h.x * 2.0, 0.016, h.z * 0.75), paint(materials, 0xbfb39c, 0.95), Transform::from_xyz(0.0, -0.004, h.z * 0.625));
        part(commands, meshes, root, block(0.09, 0.03, 0.035), wood, Transform::from_xyz(0.0, 0.0, -h.z + 0.018));
        part(commands, meshes, root, block(0.032, 0.03, 0.09), paint(materials, 0x8f3a30, 0.8), Transform::from_xyz(0.0, 0.0, -h.z * 0.45));
    }
}
