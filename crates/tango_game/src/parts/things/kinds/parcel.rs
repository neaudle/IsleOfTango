// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A parcel in brown paper, taped in the colour of whoever it is for.

use super::*;

pub struct View;

impl Drawn for View {
    fn build(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, root: Entity, thing: &Thing) {
        let h = thing.half;
        part(commands, meshes, root, block(h.x * 2.0, h.y * 2.0, h.z * 2.0), paint(materials, 0xb08a5a, 0.9), Transform::IDENTITY);
        // Tape in the colour of whoever it is for.
        part(commands, meshes, root, block(0.035, h.y * 2.0 + 0.002, h.z * 2.0 + 0.002), paint(materials, thing.tape.unwrap_or(0xd8cfb8), 0.6), Transform::IDENTITY);
        part(commands, meshes, root, block(0.07, 0.002, 0.05), paint(materials, 0xf3efe4, 0.8), Transform::from_xyz(0.045, h.y + 0.001, 0.05));
    }
}
