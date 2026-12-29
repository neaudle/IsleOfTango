// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A canvas sack of sheep nuts, or the sack folded flat to go back.

use super::*;

pub struct View;

impl Drawn for View {
    fn build(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, root: Entity, thing: &Thing) {
        let h = thing.half;
        let canvas = paint(materials, 0xcdb98c, 1.0);
        let stripe = paint(materials, 0xdba628, 0.95);
        part(commands, meshes, root, block(h.x * 1.8, 0.03, h.z * 1.8), canvas.clone(), Transform::from_xyz(0.0, -h.y + 0.015, 0.0));
        let load = commands.spawn((crate::runs_view::Load(thing.index), Transform::IDENTITY, Visibility::Hidden)).id();
        commands.entity(root).add_child(load);
        // Slumped in the middle and tight at the corners.
        part(commands, meshes, load, block(h.x * 1.86, h.y * 1.5, h.z * 1.7), canvas.clone(), Transform::from_xyz(0.0, -h.y * 0.12, 0.0));
        part(commands, meshes, load, Mesh::from(Sphere::new(1.0)), canvas.clone(), Transform::from_scale(Vec3::new(h.x * 0.98, h.y, h.z * 0.93)));
        part(commands, meshes, load, block(h.x * 1.89, h.y * 1.52, 0.035), stripe, Transform::from_xyz(0.0, -h.y * 0.12, 0.0));
        for s in [-1.0, 1.0] {
            part(commands, meshes, load, block(h.x * 1.7, 0.035, 0.03), canvas.clone(), Transform::from_xyz(0.0, 0.0, s * (h.z - 0.015)));
            for x in [-1.0, 1.0] {
                part(commands, meshes, load, Mesh::from(Sphere::new(0.022)), canvas.clone(), Transform::from_xyz(x * h.x * 0.85, 0.01, s * (h.z - 0.02)));
            }
        }
    }
}
