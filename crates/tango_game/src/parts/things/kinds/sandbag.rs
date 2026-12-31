// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Sailcloth, sewn along one side and tied at the neck, and gone flat where it has lain.

use super::*;

pub struct View;

impl Drawn for View {
    fn build(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, root: Entity, thing: &Thing) {
        let h = thing.half;
        let n = thing.tag.bytes().last().unwrap_or(0) as usize;
        let cloth = paint(materials, [0xcdbb93, 0xc2ab80, 0xd6c7a4][n % 3], 1.0);
        let thread = paint(materials, 0x8a4a36, 1.0);
        let round = |x: f32, y: f32, z: f32| Transform::from_scale(Vec3::new(x, y, z));
        // Fat in the middle and square at the ends.
        part(commands, meshes, root, Mesh::from(Sphere::new(1.0)), cloth.clone(), round(h.x * 1.04, h.y * 1.02, h.z * 0.98));
        for end in [-1.0f32, 1.0] {
            part(commands, meshes, root, Mesh::from(Sphere::new(1.0)), cloth.clone(), round(h.x * 0.9, h.y * 0.88, h.z * 0.5).with_translation(Vec3::new(0.0, -h.y * 0.1, end * h.z * 0.42)));
        }
        for stitch in 0..6 {
            let z = (stitch as f32 - 2.5) * h.z * 0.24;
            let out = h.x * 1.04 * (1.0 - (z / h.z).powi(2)).sqrt();
            part(commands, meshes, root, block(0.012, 0.007, 0.022), thread.clone(), Transform::from_xyz(out, 0.0, z));
        }
        // The neck, and what it is tied with.
        part(commands, meshes, root, Mesh::from(Cylinder::new(0.028, 0.05)), thread, Transform::from_xyz(0.0, 0.0, h.z * 0.93).with_rotation(Quat::from_rotation_x(std::f32::consts::FRAC_PI_2)));
        part(commands, meshes, root, Mesh::from(Cone { radius: 0.045, height: 0.05 }), cloth, Transform::from_xyz(0.0, 0.0, h.z * 1.06).with_rotation(Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2)));
    }
}
