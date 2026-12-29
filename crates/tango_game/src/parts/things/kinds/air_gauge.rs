// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use super::*;

pub struct View;

impl Drawn for View {
    fn build(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, root: Entity, thing: &Thing) {
        sender(commands, meshes, materials, root);
        tag(commands, meshes, materials, root, thing, Vec3::Y * thing.half.y);
    }
}

pub fn sender(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, root: Entity) {
    let enamel = paint(materials, 0x437877, 0.7);
    let brass = paint(materials, 0xd7a95a, 0.5);
    part(commands, meshes, root, block(0.067, 0.036, 0.038), enamel, Transform::from_xyz(0.006, 0.0, -0.005));
    part(commands, meshes, root, Mesh::from(Cylinder::new(0.008, 0.014)), brass, Transform::from_xyz(-0.033, 0.0, 0.0).with_rotation(Quat::from_rotation_z(std::f32::consts::FRAC_PI_2)));
    part(commands, meshes, root, block(0.042, 0.015, 0.01), paint(materials, 0xece4c3, 0.9), Transform::from_xyz(0.006, 0.0, 0.019));
}
