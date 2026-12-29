// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The diff locks: two ochre dog clutches side by side on a scrap of plate, each
//! with its solenoid, and the loose lead that throws them. On the rover they
//! are on the differentials (`chassis_view.rs`).

use super::*;

pub struct View;

impl Drawn for View {
    fn build(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, root: Entity, thing: &Thing) {
        let h = thing.half;
        let steel = materials.add(StandardMaterial { base_color: srgb(0x2b2d30), perceptual_roughness: 0.5, metallic: 0.6, ..default() });
        let alloy = materials.add(StandardMaterial { base_color: srgb(0x9a9d96), perceptual_roughness: 0.5, metallic: 0.5, ..default() });
        let ochre = paint(materials, crate::rover_view::OCHRE, 0.75);
        let lead = paint(materials, 0xc9622f, 0.9);
        part(commands, meshes, root, block(h.x * 2.0, 0.006, h.z * 2.0), alloy.clone(), Transform::from_xyz(0.0, 0.003 - h.y, 0.0));
        for sx in [-1.0, 1.0] {
            let x = sx * 0.042;
            part(commands, meshes, root, Mesh::from(Cylinder::new(0.033, 0.02)), ochre.clone(), Transform::from_xyz(x, 0.016 - h.y, 0.02));
            // The dogs stand up round the middle.
            for k in 0..6 {
                let turn = Quat::from_rotation_y(k as f32 / 6.0 * std::f32::consts::TAU);
                part(commands, meshes, root, block(0.01, 0.012, 0.009), steel.clone(), Transform::from_translation(Vec3::new(x, 0.031 - h.y, 0.02) + turn * Vec3::X * 0.022).with_rotation(turn));
            }
            let along = Quat::from_rotation_z(std::f32::consts::FRAC_PI_2);
            part(commands, meshes, root, Mesh::from(Cylinder::new(0.014, 0.055)), steel.clone(), Transform::from_xyz(x, 0.02 - h.y, -0.035).with_rotation(along));
            part(commands, meshes, root, block(0.008, 0.02, 0.05), ochre.clone(), Transform::from_xyz(x + 0.02, 0.022 - h.y, -0.012));
        }
        // Its lead in a coil, taped.
        part(commands, meshes, root, Mesh::from(Torus { minor_radius: 0.004, major_radius: 0.018 }), lead.clone(), Transform::from_xyz(0.0, 0.011 - h.y, -0.03));
        part(commands, meshes, root, Mesh::from(Torus { minor_radius: 0.004, major_radius: 0.016 }), lead, Transform::from_xyz(0.002, 0.018 - h.y, -0.031));
    }
}
