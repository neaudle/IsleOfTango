// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The haul motor as it is sold: one fat finned can, capped in ochre, strapped
//! down on a board. `rover_view.rs` puts the same can on the drive's case.

use super::*;

pub struct View;

impl Drawn for View {
    fn build(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, root: Entity, thing: &Thing) {
        let h = thing.half;
        part(commands, meshes, root, block(h.x * 2.0, 0.016, h.z * 2.0), paint(materials, 0xb59a6b, 0.95), Transform::from_xyz(0.0, 0.008 - h.y, 0.0));
        // Two chocks keep it from rolling off.
        let chock = paint(materials, 0x8f7750, 0.95);
        for z in [-1.0, 1.0] {
            part(commands, meshes, root, block(0.1, 0.018, 0.02), chock.clone(), Transform::from_xyz(0.0, 0.024 - h.y, z * 0.045));
        }
        let can = commands.spawn((ChildOf(root), Transform::from_xyz(0.0, 0.01, 0.0), Visibility::Inherited)).id();
        motor(commands, meshes, materials, can);
        let strap = paint(materials, 0x2d3a4a, 0.95);
        for x in [-0.03, 0.03] {
            for z in [-1.0, 1.0] {
                part(commands, meshes, root, block(0.014, 0.004, 0.075), strap.clone(), Transform::from_xyz(x, -0.004, z * 0.062).with_rotation(Quat::from_rotation_x(z * 0.75)));
            }
        }
        tag(commands, meshes, materials, root, thing, Vec3::new(0.0, 0.058, 0.0));
    }
}

/// The can itself, lying across.
pub fn motor(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, root: Entity) {
    let can = materials.add(StandardMaterial { base_color: srgb(0x4a4f52), perceptual_roughness: 0.5, metallic: 0.5, ..default() });
    let fin = materials.add(StandardMaterial { base_color: srgb(0x8c9290), perceptual_roughness: 0.4, metallic: 0.6, ..default() });
    let ochre = paint(materials, crate::rover_view::OCHRE, 0.7);
    let across = Quat::from_rotation_z(std::f32::consts::FRAC_PI_2);
    let mut disc = |radius: f32, long: f32, x: f32, material: &Handle<StandardMaterial>| {
        part(commands, meshes, root, Mesh::from(Cylinder::new(radius, long)), material.clone(), Transform::from_xyz(x, 0.0, 0.0).with_rotation(across));
    };
    disc(0.038, 0.1, 0.0, &can);
    for k in 0..6 {
        disc(0.045, 0.004, (k as f32 - 2.5) * 0.013, &fin);
    }
    for x in [-0.049, 0.049] {
        disc(0.043, 0.016, x, &ochre);
    }
    disc(0.012, 0.124, 0.0, &fin);
}
