// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A board that has been part of something else: silvered by the weather, with
//! what is left of its paint, and dark nail holes at each end.

use super::*;

pub struct View;

impl Drawn for View {
    fn build(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, root: Entity, thing: &Thing) {
        let h = thing.half;
        let n = thing.tag.bytes().last().unwrap_or(0) as usize;
        // Out of a garden fence: whitewashed once, and the rain has had most of that.
        if let Some(k) = thing.tag.strip_prefix("rail-").and_then(|k| k.parse::<usize>().ok()) {
            let wood = [0xcfc8b6, 0xb9b09c, 0xc6bda8, 0xa99f8b, 0xd6d0c0][k * 7 % 5];
            let mut nails = Mesh::from(Cuboid::new(0.0, 0.0, 0.0));
            for (x, z) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                let nail = block(0.014, h.y * 2.0 + 0.005, 0.014).translated_by(Vec3::new(x * h.x * 0.55, 0.0, z * (h.z - 0.03)));
                nails.merge(&nail).expect("nails are all alike");
            }
            part(commands, meshes, root, block(h.x * 2.0, h.y * 2.0, h.z * 2.0), paint(materials, wood, 0.95), Transform::IDENTITY);
            part(commands, meshes, root, nails, paint(materials, 0x4a3a2e, 1.0), Transform::IDENTITY);
            return;
        }
        let wood =[0xa79a83, 0xb8a88a, 0x94897a, 0xc0ae8c][n % 4];
        part(commands, meshes, root, block(h.x * 2.0, h.y * 2.0, h.z * 2.0), paint(materials, wood, 0.95), Transform::IDENTITY);
        // Most of them were a boat or a wall once.
        let coat = [Some(0x3f7f8c), None, Some(0xb5523a), Some(0xd9b04a), None][n % 5];
        if let Some(coat) = coat {
            let coat = paint(materials, coat, 0.85);
            let long = h.z * [1.1, 0.7, 1.35][n % 3];
            let end = if n % 2 == 0 { 1.0 } else { -1.0 };
            part(commands, meshes, root, block(h.x * 2.0 + 0.003, h.y * 2.0 + 0.003, long), coat, Transform::from_xyz(0.0, 0.0, end * (h.z - long * 0.5 - 0.09)));
        }
        let hole = paint(materials, 0x2e2822, 1.0);
        for (x, z) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
            part(commands, meshes, root, block(0.013, h.y * 2.0 + 0.005, 0.013), hole.clone(), Transform::from_xyz(x * h.x * 0.55, 0.0, z * (h.z - 0.05)));
        }
    }
}
