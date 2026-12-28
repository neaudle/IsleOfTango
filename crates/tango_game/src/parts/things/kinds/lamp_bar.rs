// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The pair of driving lamps on their bracket.

use super::*;

pub struct View;

impl Drawn for View {
    fn build(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, root: Entity, thing: &Thing) {
        let h = thing.half;
        let steel = materials.add(StandardMaterial { base_color: srgb(0x2b2d30), perceptual_roughness: 0.5, metallic: 0.6, ..default() });
        part(commands, meshes, root, block(h.x * 2.0, 0.012, 0.012), steel, Transform::IDENTITY);
        for sx in [-1.0, 1.0] {
            let x = sx * (h.x - 0.045);
            part(commands, meshes, root, block(0.086, 0.046, 0.03), paint(materials, 0x1b1b1d, 0.95), Transform::from_xyz(x, 0.0, 0.005));
            part(commands, meshes, root, block(0.072, 0.034, 0.012), paint(materials, 0xffefc4, 0.25), Transform::from_xyz(x, 0.0, -h.z + 0.006));
        }
    }
}
