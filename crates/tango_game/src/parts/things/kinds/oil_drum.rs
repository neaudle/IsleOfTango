// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A drum of lamp oil: blue tin with two rolled hoops, a hoop handle and a
//! brass tap. Full, there is a cream paper seal over the bung.

use super::*;

pub struct View;

impl Drawn for View {
    fn build(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, root: Entity, thing: &Thing) {
        let h = thing.half;
        let (blue, dark) = (paint(materials, 0x2f6fa8, 0.45), paint(materials, 0x1c4468, 0.5));
        let brass = materials.add(StandardMaterial { base_color: srgb(0xb08a3c), perceptual_roughness: 0.35, metallic: 0.7, ..default() });
        let body = h.y * 2.0 - 0.04;
        let middle = -h.y + body * 0.5;
        part(commands, meshes, root, Mesh::from(Cylinder::new(h.x - 0.005, body)), blue.clone(), Transform::from_xyz(0.0, middle, 0.0));
        for y in [-h.y + 0.008, middle - 0.03, middle + 0.03, -h.y + body - 0.006] {
            part(commands, meshes, root, Mesh::from(Cylinder::new(h.x, 0.01)), dark.clone(), Transform::from_xyz(0.0, y, 0.0));
        }
        // A band of cream round it with a flame on, so nobody drinks it.
        part(commands, meshes, root, block(0.075, 0.05, 0.006), paint(materials, 0xeee8d5, 0.8), Transform::from_xyz(0.0, middle, h.z - 0.004));
        part(commands, meshes, root, block(0.022, 0.034, 0.008), paint(materials, 0xc8402f, 0.7), Transform::from_xyz(0.0, middle, h.z - 0.003));
        // The handle over the top, and the tap at the foot.
        for s in [-1.0, 1.0] {
            part(commands, meshes, root, block(0.01, 0.035, 0.014), dark.clone(), Transform::from_xyz(s * 0.05, h.y - 0.022, 0.0));
        }
        part(commands, meshes, root, block(0.11, 0.01, 0.018), dark, Transform::from_xyz(0.0, h.y - 0.005, 0.0));
        part(commands, meshes, root, block(0.02, 0.02, 0.03), brass.clone(), Transform::from_xyz(0.0, -h.y + 0.03, -h.z + 0.012));
        part(commands, meshes, root, block(0.034, 0.008, 0.008), brass, Transform::from_xyz(0.0, -h.y + 0.044, -h.z + 0.006));
        let seal = commands.spawn((crate::runs_view::Load(thing.index), Transform::IDENTITY, Visibility::Hidden)).id();
        commands.entity(root).add_child(seal);
        part(commands, meshes, seal, Mesh::from(Cylinder::new(0.026, 0.016)), paint(materials, 0xeee8d5, 0.8), Transform::from_xyz(0.0, h.y - 0.034, 0.055));
    }
}
