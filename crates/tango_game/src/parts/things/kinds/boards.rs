// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A bundle of sawn boards.

use super::*;

pub struct View;

impl Drawn for View {
    fn build(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, root: Entity, thing: &Thing) {
        let h = thing.half;
        // Three sawn boards, new and pale, tied twice round with twine.
        let wood = [0xdcbf8c, 0xd2b37f, 0xe1c696];
        for (k, hex) in wood.into_iter().enumerate() {
            let y = (k as f32 - 1.0) * (h.y * 2.0 / 3.0);
            let skew = (k as f32 - 1.0) * 0.012;
            part(commands, meshes, root, block(h.x * 2.0 - 0.01, h.y * 2.0 / 3.0 - 0.004, h.z * 2.0 - 0.02), paint(materials, hex, 0.9), Transform::from_xyz(skew, y, -skew));
        }
        for z in [-0.55, 0.55] {
            part(commands, meshes, root, block(h.x * 2.0 + 0.008, h.y * 2.0 + 0.008, 0.014), paint(materials, 0x8a7a55, 0.95), Transform::from_xyz(0.0, 0.0, z * h.z));
        }
    }
}
