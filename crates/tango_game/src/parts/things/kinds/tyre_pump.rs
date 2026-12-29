// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use super::*;

pub struct View;

impl Drawn for View {
    fn build(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, root: Entity, thing: &Thing) {
        let iron = paint(materials, 0x454746, 0.6);
        let steel = paint(materials, 0x909895, 0.5);
        let along = Quat::from_rotation_x(std::f32::consts::FRAC_PI_2);
        part(commands, meshes, root, block(0.05, 0.012, 0.07), steel.clone(), Transform::from_xyz(0.0, -0.036, 0.0));
        part(commands, meshes, root, Mesh::from(Cylinder::new(0.028, 0.075)), iron, Transform::from_xyz(0.0, 0.0, -0.01).with_rotation(along));
        part(commands, meshes, root, block(0.024, 0.03, 0.03), steel.clone(), Transform::from_xyz(0.0, 0.027, 0.0));
        part(commands, meshes, root, Mesh::from(Cylinder::new(0.036, 0.01)), steel, Transform::from_xyz(0.0, 0.0, 0.037).with_rotation(along));
        part(commands, meshes, root, block(0.062, 0.012, 0.006), paint(materials, 0xe6b549, 0.7), Transform::from_xyz(0.0, 0.0, 0.045));
        tag(commands, meshes, materials, root, thing, Vec3::Y * thing.half.y);
    }
}
