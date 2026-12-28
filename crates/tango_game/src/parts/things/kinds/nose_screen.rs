// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The rover's round screen, off the nose and lying glass up.

use super::*;

pub struct View;

impl Drawn for View {
    fn build(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, root: Entity, thing: &Thing) {
        let h = thing.half;
        let steel = materials.add(StandardMaterial { base_color: srgb(0x2b2d30), perceptual_roughness: 0.5, metallic: 0.6, ..default() });
        part(commands, meshes, root, Mesh::from(Cylinder::new(h.x - 0.002, h.y * 2.0 - 0.01)), steel, Transform::from_xyz(0.0, -0.005, 0.0));
        part(commands, meshes, root, Mesh::from(Cylinder::new(0.066, 0.006)), paint(materials, 0x0d1412, 0.2), Transform::from_xyz(0.0, h.y - 0.004, 0.0));
        // The plug on its short lead.
        part(commands, meshes, root, block(0.02, 0.016, 0.03), paint(materials, 0x1b1b1d, 0.95), Transform::from_xyz(0.05, -h.y + 0.008, 0.06));
    }
}
