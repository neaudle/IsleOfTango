// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The meter box: a flat olive case with three round sockets under caps and
//! a coil of new lead. `rover_view.rs` hangs the same case on the rover's
//! flank.

use super::*;

pub struct View;

impl Drawn for View {
    fn build(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, root: Entity, thing: &Thing) {
        case(commands, meshes, materials, root);
        tag(commands, meshes, materials, root, thing, Vec3::new(-0.03, thing.half.y, 0.012));
    }
}

/// Lying on its back, its face up.
pub fn case(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, root: Entity) {
    let olive = paint(materials, 0x5d6146, 0.9);
    let dark = paint(materials, 0x1d1f20, 0.8);
    let brass = materials.add(StandardMaterial { base_color: srgb(0xb08d4a), perceptual_roughness: 0.45, metallic: 0.6, ..default() });
    part(commands, meshes, root, block(0.11, 0.019, 0.07), olive, Transform::from_xyz(0.0, -0.003, 0.0));
    for (k, x) in [-0.033, 0.0, 0.033].into_iter().enumerate() {
        part(commands, meshes, root, Mesh::from(Cylinder::new(0.0125, 0.005)), brass.clone(), Transform::from_xyz(x, 0.0085, -0.013));
        // One cap was lost and never found.
        if k != 1 {
            part(commands, meshes, root, Mesh::from(Cylinder::new(0.009, 0.004)), dark.clone(), Transform::from_xyz(x, 0.0105, -0.013));
        }
    }
    // Its label, lettered over by a later owner, and the lead out of the end.
    part(commands, meshes, root, block(0.05, 0.002, 0.014), paint(materials, 0xe4dcc0, 0.95), Transform::from_xyz(0.018, 0.007, 0.02));
    let across = Quat::from_rotation_z(std::f32::consts::FRAC_PI_2);
    part(commands, meshes, root, Mesh::from(Cylinder::new(0.005, 0.012)), dark, Transform::from_xyz(0.051, -0.002, 0.02).with_rotation(across));
}
