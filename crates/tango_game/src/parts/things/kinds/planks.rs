// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Long planks on two bearers, or the bearers and straps going back for more.

use super::*;

pub struct View;

impl Drawn for View {
    fn build(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, root: Entity, thing: &Thing) {
        let h = thing.half;
        let (bearer, strap) = (paint(materials, 0x7d6a50, 0.95), paint(materials, 0x2f6fa8, 0.8));
        for z in [-0.55, 0.55] {
            part(commands, meshes, root, block(h.x * 2.0, 0.02, 0.05), bearer.clone(), Transform::from_xyz(0.0, -h.y + 0.01, z * h.z));
        }
        // What holds the bearers together when there is nothing on them.
        part(commands, meshes, root, block(0.03, 0.012, h.z * 1.1), bearer, Transform::from_xyz(0.0, -h.y + 0.008, 0.0));
        let load = commands.spawn((crate::runs_view::Load(thing.index), Transform::IDENTITY, Visibility::Hidden)).id();
        commands.entity(root).add_child(load);
        let wood = [0xe0bd80, 0xd4ae6e, 0xe6c78e, 0xcfa566].map(|hex| paint(materials, hex, 0.9));
        let tall = (h.y * 2.0 - 0.022) / 3.0;
        for row in 0..3 {
            for side in [-1.0, 1.0] {
                let k = row * 2 + (side > 0.0) as usize;
                let slip = ((k * 5) % 7) as f32 * 0.006 - 0.018;
                part(commands, meshes, load, block(h.x - 0.006, tall - 0.003, h.z * 2.0 - 0.05), wood[k % 4].clone(), Transform::from_xyz(side * h.x * 0.5, -h.y + 0.022 + tall * (row as f32 + 0.5), slip));
            }
        }
        for z in [-0.55, 0.55] {
            part(commands, meshes, load, block(h.x * 2.0 + 0.006, h.y * 2.0 + 0.004, 0.022), strap.clone(), Transform::from_xyz(0.0, 0.0, z * h.z));
        }
    }
}
