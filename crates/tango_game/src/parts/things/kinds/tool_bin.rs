// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The tool bin: an open box of folded steel in the depot's red, scuffed
//! along its rim, with a strap handle at each end. It is the same thing on the
//! lid as off it, and whatever is in it is drawn standing there.

use super::*;

pub struct View;

/// How thick its sides are, m.
const SHEET: f32 = 0.006;

impl Drawn for View {
    fn build(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, root: Entity, thing: &Thing) {
        let h = thing.half;
        let red = paint(materials, 0xb14a35, 0.7);
        let shade = paint(materials, 0x7c3527, 0.9);
        let worn = paint(materials, 0xc9b9a4, 0.6);
        let dark = paint(materials, 0x2a2c2e, 0.85);
        let steel = paint(materials, 0x9a9d96, 0.5);
        // The handles are what sticks out furthest at the ends.
        let end = h.x - 0.007;
        part(commands, meshes, root, block(end * 2.0, SHEET, h.z * 2.0), dark.clone(), Transform::from_xyz(0.0, SHEET * 0.5 - h.y, 0.0));
        for side in [-1.0, 1.0] {
            let tall = h.y * 2.0 - 0.006;
            part(commands, meshes, root, block(end * 2.0, tall, SHEET), red.clone(), Transform::from_xyz(0.0, -0.003, side * (h.z - SHEET * 0.5)));
            part(commands, meshes, root, block(SHEET, tall, h.z * 2.0 - SHEET * 2.0), red.clone(), Transform::from_xyz(side * (end - SHEET * 0.5), -0.003, 0.0));
            // The rim, rubbed back to the metal.
            part(commands, meshes, root, block(end * 2.0, 0.006, SHEET + 0.002), worn.clone(), Transform::from_xyz(0.0, h.y - 0.003, side * (h.z - SHEET * 0.5)));
            part(commands, meshes, root, block(SHEET + 0.002, 0.006, h.z * 2.0), worn.clone(), Transform::from_xyz(side * (end - SHEET * 0.5), h.y - 0.003, 0.0));
            // A pressed groove along each side.
            part(commands, meshes, root, block(end * 1.7, 0.01, 0.002), shade.clone(), Transform::from_xyz(0.0, -0.012, side * h.z));
            // The strap, on two lugs.
            part(commands, meshes, root, block(0.004, 0.008, 0.07), dark.clone(), Transform::from_xyz(side * (h.x - 0.002), 0.018, 0.0));
            for z in [-0.034, 0.034] {
                part(commands, meshes, root, block(0.008, 0.014, 0.008), steel.clone(), Transform::from_xyz(side * (end + 0.003), 0.018, z));
            }
        }
    }
}
