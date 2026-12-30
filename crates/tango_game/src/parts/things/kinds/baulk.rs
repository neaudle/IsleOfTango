// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Four squared timbers with a chain round each end. The ones that have
//! been in the sea have gone grey, with rust round the old bolt holes.

use super::*;

pub struct View;

impl Drawn for View {
    fn build(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, root: Entity, thing: &Thing) {
        let h = thing.half;
        let washed = thing.tag.ends_with("wreck");
        let wood = if washed { [0x8d877b, 0x7f796d, 0x989285, 0x857d6e] } else { [0xd9b478, 0xcba566, 0xe0bf86, 0xc79f60] }.map(|hex| paint(materials, hex, 0.95));
        let ends = paint(materials, if washed { 0x5f594f } else { 0xb98a52 }, 0.95);
        let iron = paint(materials, if washed { 0x7a4a30 } else { 0x4a4d50 }, 0.6);
        for k in 0..4 {
            let (sx, sy) = ((k % 2) as f32 - 0.5, (k / 2) as f32 - 0.5);
            let slip = [0.0, 0.018, -0.016, 0.01][k];
            let at = Transform::from_xyz(sx * h.x, sy * h.y, slip);
            part(commands, meshes, root, block(h.x - 0.006, h.y - 0.005, h.z * 2.0 - 0.05), wood[k].clone(), at);
            part(commands, meshes, root, block(h.x - 0.012, h.y - 0.011, h.z * 2.0 - 0.044), ends.clone(), at);
            if washed && sy > 0.0 {
                for z in [-0.3, 0.12, 0.41] {
                    part(commands, meshes, root, Mesh::from(Cylinder::new(0.013, 0.004)), iron.clone(), Transform::from_xyz(sx * h.x, h.y - 0.002, z * h.z * 1.6 + slip));
                }
            }
        }
        for z in [-0.62, 0.62] {
            for turn in [-0.12, 0.12] {
                let at = Transform::from_xyz(0.0, 0.0, z * h.z).with_rotation(Quat::from_rotation_y(turn));
                part(commands, meshes, root, block(h.x * 2.0 + 0.012, h.y * 2.0 + 0.01, 0.012), iron.clone(), at);
            }
        }
    }
}
