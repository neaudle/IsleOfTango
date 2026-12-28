// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A pennant rolled on its clip, in the colour it flies.

use super::*;

pub struct View;

impl Drawn for View {
    fn build(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, root: Entity, thing: &Thing) {
        let h = thing.half;
        let hex = crate::rover_view::pennant_hex(tango_core::kit::pennant_colour(thing.tag));
        let roll = Transform::from_rotation(Quat::from_rotation_x(std::f32::consts::FRAC_PI_2));
        part(commands, meshes, root, Mesh::from(Cylinder::new(h.y, h.z * 2.0 - 0.02)), paint(materials, hex, 0.8), roll);
        // A loose corner of cloth, and the spring clip that takes the aerial.
        part(commands, meshes, root, block(0.05, 0.004, h.z * 1.2), paint(materials, hex, 0.8), Transform::from_xyz(0.02, -h.y + 0.004, 0.0));
        part(commands, meshes, root, block(0.016, 0.016, 0.03), paint(materials, 0x2b2d30, 0.5), Transform::from_xyz(0.0, 0.0, h.z - 0.012));
    }
}
