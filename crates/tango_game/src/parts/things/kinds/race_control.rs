// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The racing controller: a board in yellow shrink-wrap no bigger than a
//! matchbox, two capacitors on the end, and leads far too fat for it.

use super::*;

pub struct View;

impl Drawn for View {
    fn build(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, root: Entity, thing: &Thing) {
        let h = thing.half;
        let wrap = paint(materials, 0xf2c21a, 0.35);
        let board = paint(materials, 0x1f4a38, 0.7);
        let (red, black) = (paint(materials, 0xc23a2c, 0.75), paint(materials, 0x1b1b1d, 0.8));
        let can = materials.add(StandardMaterial { base_color: srgb(0x34507a), perceptual_roughness: 0.4, metallic: 0.3, ..default() });
        let across = Quat::from_rotation_z(std::f32::consts::FRAC_PI_2);
        part(commands, meshes, root, block(0.05, 0.004, 0.044), board, Transform::from_xyz(0.0, 0.004 - h.y, 0.0));
        part(commands, meshes, root, block(0.036, 0.016, 0.046), wrap, Transform::from_xyz(-0.002, 0.011 - h.y, 0.0));
        // A chequered band, for speed.
        for k in 0..6 {
            let at = Transform::from_xyz(-0.012 + (k % 2) as f32 * 0.006, 0.0195 - h.y, (k as f32 - 2.5) * 0.007);
            part(commands, meshes, root, block(0.006, 0.001, 0.007), black.clone(), at);
        }
        for z in [-0.011, 0.011] {
            part(commands, meshes, root, Mesh::from(Cylinder::new(0.0085, 0.018)), can.clone(), Transform::from_xyz(0.025, 0.012 - h.y, z).with_rotation(across));
        }
        for (z, ink) in [(-0.014, &red), (0.0, &black), (0.014, &red)] {
            part(commands, meshes, root, Mesh::from(Cylinder::new(0.0048, 0.018)), ink.clone(), Transform::from_xyz(-0.026, 0.01 - h.y, z).with_rotation(across));
        }
        tag(commands, meshes, materials, root, thing, Vec3::new(0.004, 0.02 - h.y, 0.0));
    }
}
