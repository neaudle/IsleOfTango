// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The field controller: more fins than anything else, on an olive plate,
//! with three fat terminals along one edge. On the rover it is this same
//! thing on its edge against the left flank, fins out.

use super::*;

pub struct View;

impl Drawn for View {
    fn build(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, root: Entity, thing: &Thing) {
        let h = thing.half;
        let olive = paint(materials, 0x5d6146, 0.85);
        let fin = materials.add(StandardMaterial { base_color: srgb(0x8c9290), perceptual_roughness: 0.4, metallic: 0.6, ..default() });
        let brass = materials.add(StandardMaterial { base_color: srgb(0xb08d4a), perceptual_roughness: 0.45, metallic: 0.6, ..default() });
        let dark = paint(materials, 0x1d1f20, 0.8);
        part(commands, meshes, root, block(h.x * 2.0, 0.008, h.z * 2.0), olive.clone(), Transform::from_xyz(0.0, 0.004 - h.y, 0.0));
        part(commands, meshes, root, block(0.092, 0.016, 0.08), olive, Transform::from_xyz(-0.01, 0.016 - h.y, 0.0));
        for k in 0..9 {
            let z = (k as f32 - 4.0) * 0.0092;
            part(commands, meshes, root, block(0.09, 0.026, 0.0028), fin.clone(), Transform::from_xyz(-0.01, h.y - 0.013, z));
        }
        // Out of the end, a lead to each terminal: orange, red and one that ran out.
        for (z, hex) in [(-0.026, 0xd8642a), (0.0, 0xb8372b), (0.026, 0x3a6ea5)] {
            part(commands, meshes, root, block(0.02, 0.012, 0.016), dark.clone(), Transform::from_xyz(0.047, 0.014 - h.y, z));
            part(commands, meshes, root, Mesh::from(Cylinder::new(0.005, 0.01)), brass.clone(), Transform::from_xyz(0.047, 0.024 - h.y, z));
            part(commands, meshes, root, Mesh::from(Cylinder::new(0.0038, 0.022)), paint(materials, hex, 0.8), Transform::from_xyz(0.049, 0.032 - h.y, z).with_rotation(Quat::from_rotation_z(-0.5)));
        }
        tag(commands, meshes, materials, root, thing, Vec3::new(-0.01, h.y - 0.001, 0.0));
    }
}
