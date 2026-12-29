// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The manual gearbox: a ribbed casting with a shaft out of each end, a side
//! plate held on by whatever bolts there were, and the lever its cable pulls.

use super::*;

pub struct View;

impl Drawn for View {
    fn build(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, root: Entity, thing: &Thing) {
        let h = thing.half;
        let mut metal = |hex: u32, rough: f32, metallic: f32| materials.add(StandardMaterial { base_color: srgb(hex), perceptual_roughness: rough, metallic, ..default() });
        let (cast, steel) = (metal(0x9a9d96, 0.65, 0.3), metal(0x4a4f52, 0.45, 0.6));
        let teal = paint(materials, 0x2f7a74, 0.75);
        let ochre = paint(materials, crate::rover_view::OCHRE, 0.7);
        let along = Quat::from_rotation_x(std::f32::consts::FRAC_PI_2);
        // Narrower towards the back, where there is only the one shaft.
        part(commands, meshes, root, block(0.078, 0.056, 0.06), cast.clone(), Transform::from_xyz(0.0, -0.008, -0.012));
        part(commands, meshes, root, block(0.056, 0.046, 0.036), cast.clone(), Transform::from_xyz(0.0, -0.01, 0.034));
        for z in [-0.034, -0.018, -0.002, 0.014] {
            part(commands, meshes, root, block(0.09, 0.062, 0.004), cast.clone(), Transform::from_xyz(0.0, -0.008, z));
        }
        // The bell the motor's shaft goes in at.
        part(commands, meshes, root, Mesh::from(Cylinder::new(0.036, 0.014)), cast, Transform::from_xyz(0.0, -0.004, -h.z + 0.012).with_rotation(along));
        part(commands, meshes, root, Mesh::from(Cylinder::new(0.009, h.z * 2.0)), steel.clone(), Transform::from_xyz(0.0, -0.008, 0.0).with_rotation(along));
        // The side plate came off another box.
        part(commands, meshes, root, block(0.006, 0.036, 0.044), teal, Transform::from_xyz(0.046, -0.01, -0.01));
        for (y, z) in [(0.003, -0.027), (0.003, 0.007), (-0.023, -0.027), (-0.023, 0.007)] {
            part(commands, meshes, root, block(0.006, 0.006, 0.006), steel.clone(), Transform::from_xyz(0.05, y, z));
        }
        // The lever, in second.
        part(commands, meshes, root, Mesh::from(Cylinder::new(0.012, 0.01)), steel.clone(), Transform::from_xyz(-0.012, 0.022, -0.006));
        part(commands, meshes, root, Mesh::from(Cylinder::new(0.0035, 0.024)), steel, Transform::from_xyz(-0.012, 0.03, -0.004).with_rotation(Quat::from_rotation_x(0.3)));
        part(commands, meshes, root, Mesh::from(Sphere::new(0.0075)), ochre, Transform::from_xyz(-0.012, h.y - 0.0075, 0.0));
        tag(commands, meshes, materials, root, thing, Vec3::new(0.014, 0.024, 0.012));
    }
}
