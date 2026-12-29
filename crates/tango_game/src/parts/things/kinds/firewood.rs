// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A bundle of split firewood.

use super::*;
use crate::hearth_view::{BARK, SPLIT, split_log};

pub struct View;

impl Drawn for View {
    fn build(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, root: Entity, thing: &Thing) {
        let h = thing.half;
        let (bark, split) = (paint(materials, BARK, 1.0), paint(materials, SPLIT, 0.9));
        // Three rows of splits, no two the same way up, and cord twice round.
        let r = h.y / 3.0;
        for row in 0..3 {
            for k in 0..4 - row % 2 {
                let x = (k as f32 - (3 - row % 2) as f32 * 0.5) * (h.x * 2.0 - r * 2.0) / 3.0;
                let at = Transform::from_xyz(x, (row as f32 - 1.0) * r * 2.0, (k as f32 - 1.0) * 0.006).with_rotation(Quat::from_rotation_z((row * 5 + k * 3) as f32));
                for (mesh, inner) in split_log(r * 1.1, h.z * 2.0 - 0.03) {
                    part(commands, meshes, root, mesh, if inner { split.clone() } else { bark.clone() }, at);
                }
            }
        }
        let cord = paint(materials, 0x8a7a55, 0.95);
        for z in [-0.5, 0.5] {
            part(commands, meshes, root, block(h.x * 2.0, h.y * 2.0, 0.014), cord.clone(), Transform::from_xyz(0.0, 0.0, z * h.z));
        }
    }
}
