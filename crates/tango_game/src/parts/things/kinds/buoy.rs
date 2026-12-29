// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A pot buoy that has slipped its pot.

use super::*;

pub struct View;

impl Drawn for View {
    fn build(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, root: Entity, thing: &Thing) {
        let h = thing.half;
        // Two makes of them: an orange one and a yellow one.
        let first = thing.tag.ends_with('a');
        let skin = paint(materials, if first { 0xe8642c } else { 0xe9b72f }, 0.6);
        let band = paint(materials, if first { 0xf2ead8 } else { 0x2f6fa8 }, 0.7);
        let dark = paint(materials, 0x23282b, 0.9);
        let r = h.x - 0.004;
        part(commands, meshes, root, Mesh::from(Sphere::new(1.0)), skin, Transform::from_scale(Vec3::new(r, h.y * 0.92, r)));
        part(commands, meshes, root, Mesh::from(Torus::new(r - 0.022, r + 0.004)), band, Transform::IDENTITY);
        // The eye the rope goes through, and what is left of the rope.
        part(commands, meshes, root, Mesh::from(Cylinder::new(0.034, 0.05)), dark.clone(), Transform::from_xyz(0.0, h.y - 0.02, 0.0));
        part(commands, meshes, root, Mesh::from(Torus::new(0.014, 0.028)), dark.clone(), Transform::from_xyz(0.0, h.y + 0.012, 0.0).with_rotation(Quat::from_rotation_x(std::f32::consts::FRAC_PI_2)));
        // A patch of tar on either side of it. On a whale it is a pupil.
        for side in [-1.0, 1.0] {
            part(commands, meshes, root, Mesh::from(Sphere::new(0.05)), dark.clone(), Transform::from_xyz(0.0, 0.015, side * (r - 0.012)).with_scale(Vec3::new(1.0, 1.0, 0.45)));
        }
    }
}
