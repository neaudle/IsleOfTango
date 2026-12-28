// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The lid rack off the rover: rails strapped round the rolled mat.

use super::*;

pub struct View;

impl Drawn for View {
    fn build(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, root: Entity, thing: &Thing) {
        let h = thing.half;
        let steel = materials.add(StandardMaterial { base_color: srgb(0x2b2d30), perceptual_roughness: 0.5, metallic: 0.6, ..default() });
        // The mat, rolled, with the rails laid along it.
        let roll = Transform::from_xyz(0.0, 0.0, 0.0).with_rotation(Quat::from_rotation_x(std::f32::consts::FRAC_PI_2));
        part(commands, meshes, root, Mesh::from(Cylinder::new(h.y, h.z * 2.0 - 0.06)), paint(materials, 0x1b1b1d, 0.95), roll);
        for (x, y) in [(-0.036, -0.02), (0.036, -0.02), (-0.03, 0.022), (0.03, 0.022)] {
            part(commands, meshes, root, block(0.012, 0.012, h.z * 2.0), steel.clone(), Transform::from_xyz(x, y, 0.0));
        }
        // The short cross rails stick out of one end.
        for x in [-0.012, 0.012] {
            part(commands, meshes, root, block(0.012, 0.012, 0.12), steel.clone(), Transform::from_xyz(x, 0.03, h.z - 0.06));
        }
        // Two straps the cream of the lid they came off.
        for z in [-0.55, 0.5] {
            part(commands, meshes, root, block(h.x * 2.0 + 0.004, h.y * 2.0 + 0.004, 0.02), paint(materials, 0xe6dcc3, 0.8), Transform::from_xyz(0.0, 0.0, z * h.z));
        }
    }
}
