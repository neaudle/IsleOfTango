// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use super::*;

pub struct View;

impl Drawn for View {
    fn build(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, root: Entity, thing: &Thing) {
        survey_board(commands, meshes, materials, root);
        tag(commands, meshes, materials, root, thing, Vec3::Y * thing.half.y);
    }
}

pub fn survey_board(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, root: Entity) {
    let case = paint(materials, 0x595c4b, 0.7);
    let bakelite = paint(materials, 0x21262a, 0.6);
    let brass = paint(materials, 0xd8a548, 0.45);
    part(commands, meshes, root, block(0.09, 0.034, 0.04), case, Transform::from_xyz(0.0, 0.0, -0.005));
    part(commands, meshes, root, block(0.083, 0.027, 0.004), bakelite.clone(), Transform::from_xyz(0.0, 0.0, 0.016));
    for x in [-0.024, 0.024] {
        let socket = |z| Transform::from_xyz(x, 0.0, z).with_rotation(Quat::from_rotation_x(std::f32::consts::FRAC_PI_2));
        part(commands, meshes, root, Mesh::from(Cylinder::new(0.010, 0.007)), brass.clone(), socket(0.021));
        part(commands, meshes, root, Mesh::from(Cylinder::new(0.006, 0.008)), bakelite.clone(), socket(0.021));
    }
}
