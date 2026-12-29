// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The drive off the rover: the motor in its finned case, the shaft out of
//! it and the round differential on the far end, resting on a slat. Bolted
//! on, it is drawn as part of the rover (`chassis_view.rs`).

use super::*;
use std::f32::consts::FRAC_PI_2;

pub struct View;

impl Drawn for View {
    fn build(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, root: Entity, thing: &Thing) {
        let h = thing.half;
        let mut metal = |hex: u32, rough: f32, metallic: f32| materials.add(StandardMaterial { base_color: srgb(hex), perceptual_roughness: rough, metallic, ..default() });
        let (case, alloy) = (metal(0x3a3f45, 0.6, 0.1), metal(0x9a9d96, 0.5, 0.5));
        let (across, along) = (Quat::from_rotation_z(FRAC_PI_2), Quat::from_rotation_x(FRAC_PI_2));
        part(commands, meshes, root, block(0.09, 0.014, h.z * 2.0), paint(materials, 0xa98d5e, 0.95), Transform::from_xyz(0.0, 0.007 - h.y, 0.0));
        // The case and its fins.
        part(commands, meshes, root, block(0.106, 0.07, 0.1), case.clone(), Transform::from_xyz(0.0, 0.0, h.z - 0.055));
        for k in 0..6 {
            part(commands, meshes, root, block(0.114, 0.078, 0.005), alloy.clone(), Transform::from_xyz(0.0, 0.0, h.z - 0.017 - k as f32 * 0.015));
        }
        // Its lead, tied back in a loop.
        part(commands, meshes, root, Mesh::from(Torus::new(0.018, 0.027)), paint(materials, 0xc9622f, 0.9), Transform::from_xyz(0.02, 0.044, h.z - 0.06));
        part(commands, meshes, root, Mesh::from(Cylinder::new(0.008, 0.12)), alloy.clone(), Transform::from_xyz(0.0, -0.006, 0.0).with_rotation(along));
        let end = -h.z + 0.04;
        part(commands, meshes, root, Mesh::from(Cylinder::new(0.031, 0.06)), case.clone(), Transform::from_xyz(0.0, -0.006, end).with_rotation(across));
        part(commands, meshes, root, Mesh::from(Cylinder::new(0.012, h.x * 2.0)), alloy.clone(), Transform::from_xyz(0.0, -0.006, end).with_rotation(across));
        for x in [-0.024, -0.008, 0.008, 0.024] {
            part(commands, meshes, root, Mesh::from(Cylinder::new(0.035, 0.004)), alloy.clone(), Transform::from_xyz(x, -0.006, end).with_rotation(across));
        }
        part(commands, meshes, root, Mesh::from(Cylinder::new(0.016, 0.05)), case, Transform::from_xyz(0.0, -0.006, end + 0.035).with_rotation(along));
    }
}
