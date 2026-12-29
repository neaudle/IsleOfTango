// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! An enamelled tub with a clamped lid, which goes back with the lid off.

use super::*;

pub struct View;

impl Drawn for View {
    fn build(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, root: Entity, thing: &Thing) {
        let h = thing.half;
        let (enamel, rim) = (paint(materials, 0xe9e6da, 0.4), paint(materials, 0x2f4f86, 0.45));
        let tall = h.y * 2.0 - 0.03;
        part(commands, meshes, root, Mesh::from(Cylinder::new(h.x * 0.94, tall)), enamel.clone(), Transform::from_xyz(0.0, -0.015, 0.0));
        for y in [-h.y + 0.012, h.y - 0.036] {
            part(commands, meshes, root, Mesh::from(Cylinder::new(h.x * 0.98, 0.018)), rim.clone(), Transform::from_xyz(0.0, y, 0.0));
        }
        part(commands, meshes, root, Mesh::from(Cylinder::new(h.x * 0.86, 0.004)), paint(materials, 0x4a4a48, 0.9), Transform::from_xyz(0.0, h.y - 0.026, 0.0));
        for s in [-1.0, 1.0] {
            part(commands, meshes, root, block(0.016, 0.05, 0.08), rim.clone(), Transform::from_xyz(s * h.x * 0.96, h.y * 0.3, 0.0));
        }
        let load = commands.spawn((crate::runs_view::Load(thing.index), Transform::IDENTITY, Visibility::Hidden)).id();
        commands.entity(root).add_child(load);
        part(commands, meshes, load, Mesh::from(Cylinder::new(h.x * 0.97, 0.022)), enamel, Transform::from_xyz(0.0, h.y - 0.014, 0.0));
        part(commands, meshes, load, block(0.07, 0.014, 0.022), rim, Transform::from_xyz(0.0, h.y - 0.005, 0.0));
    }
}
