// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The automatic gearbox: a fat drum for the converter, a box of valves
//! behind it with a pan of oil underneath, and a cooler strapped to its side.

use super::*;

pub struct View;

impl Drawn for View {
    fn build(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, root: Entity, thing: &Thing) {
        let h = thing.half;
        let mut metal = |hex: u32, rough: f32, metallic: f32| materials.add(StandardMaterial { base_color: srgb(hex), perceptual_roughness: rough, metallic, ..default() });
        let (cast, steel) = (metal(0x7d827f, 0.6, 0.35), metal(0x3a3f45, 0.5, 0.4));
        let copper = metal(0xb06a42, 0.4, 0.7);
        let cream = paint(materials, 0xe4dcc0, 0.85);
        let red = paint(materials, 0xb8372b, 0.7);
        let along = Quat::from_rotation_x(std::f32::consts::FRAC_PI_2);
        part(commands, meshes, root, Mesh::from(Cylinder::new(0.044, 0.05)), cast.clone(), Transform::from_xyz(-0.006, 0.0, -0.042).with_rotation(along));
        for z in [-0.062, -0.042, -0.022] {
            part(commands, meshes, root, Mesh::from(Cylinder::new(0.045, 0.004)), steel.clone(), Transform::from_xyz(-0.006, 0.0, z).with_rotation(along));
        }
        part(commands, meshes, root, block(0.076, 0.058, 0.07), cast, Transform::from_xyz(-0.006, 0.004, 0.02));
        part(commands, meshes, root, block(0.088, 0.018, 0.08), steel.clone(), Transform::from_xyz(-0.006, -0.035, 0.022));
        part(commands, meshes, root, Mesh::from(Cylinder::new(0.01, h.z * 2.0)), steel.clone(), Transform::from_xyz(-0.006, 0.0, 0.0).with_rotation(along));
        // The cooler: a stack of plates, and the two pipes to it.
        for k in 0..7 {
            part(commands, meshes, root, block(0.018, 0.003, 0.07), copper.clone(), Transform::from_xyz(0.054, -0.024 + k as f32 * 0.0085, 0.022));
        }
        part(commands, meshes, root, block(0.02, 0.062, 0.006), cream.clone(), Transform::from_xyz(0.054, 0.002, 0.022));
        for z in [-0.004, 0.048] {
            part(commands, meshes, root, Mesh::from(Cylinder::new(0.004, 0.03)), copper.clone(), Transform::from_xyz(0.04, 0.036, z).with_rotation(Quat::from_rotation_z(std::f32::consts::FRAC_PI_2)));
        }
        // The filler cap, and a maker's plate nobody can read any more.
        part(commands, meshes, root, Mesh::from(Cylinder::new(0.009, 0.01)), red, Transform::from_xyz(-0.03, 0.038, 0.04));
        part(commands, meshes, root, block(0.002, 0.018, 0.034), cream, Transform::from_xyz(-0.045, 0.006, 0.02));
        tag(commands, meshes, materials, root, thing, Vec3::new(-0.008, 0.034, 0.012));
    }
}
