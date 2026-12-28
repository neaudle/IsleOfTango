// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The rover's crane off the rover: folded flat on its foot plate, the
//! yellow boom run in and the claw tucked under the end of it. Bolted on, it
//! is drawn working by `rover_view.rs`.

use super::*;

pub struct View;

impl Drawn for View {
    fn build(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, root: Entity, thing: &Thing) {
        let h = thing.half;
        let olive = paint(materials, 0x4b5340, 0.75);
        let yellow = paint(materials, 0xd9a520, 0.55);
        let steel = materials.add(StandardMaterial { base_color: srgb(0x3a3d41), perceptual_roughness: 0.5, metallic: 0.6, ..default() });
        let pale = paint(materials, 0xb9b8ae, 0.7);
        let rubber = paint(materials, 0x1b1b1d, 0.95);
        // The foot at one end: plate, slew ring and the two cheeks.
        let foot = h.z - 0.052;
        part(commands, meshes, root, block(0.09, 0.03, 0.09), olive, Transform::from_xyz(0.0, -h.y + 0.015, foot));
        part(commands, meshes, root, Mesh::from(Cylinder::new(0.045, 0.024)), steel.clone(), Transform::from_xyz(0.0, -h.y + 0.042, foot));
        for sx in [-1.0, 1.0] {
            part(commands, meshes, root, block(0.008, 0.052, 0.04), steel.clone(), Transform::from_xyz(sx * 0.024, -h.y + 0.074, foot));
            // Bolts through the plate.
            part(commands, meshes, root, Mesh::from(Cylinder::new(0.006, 0.008)), pale.clone(), Transform::from_xyz(sx * 0.036, -h.y + 0.032, foot + 0.036));
        }
        // The boom lies along it, the inner section just showing.
        let boom = -h.y + 0.08;
        part(commands, meshes, root, block(0.036, 0.036, 0.21), yellow.clone(), Transform::from_xyz(0.0, boom, foot - 0.09));
        part(commands, meshes, root, block(0.04, 0.04, 0.012), steel.clone(), Transform::from_xyz(0.0, boom, foot - 0.195));
        part(commands, meshes, root, block(0.022, 0.022, 0.05), pale, Transform::from_xyz(0.0, boom, foot - 0.225));
        // The claw, hanging to the ground at the far end.
        let claw = -h.z + 0.022;
        part(commands, meshes, root, block(0.1, 0.014, 0.034), yellow, Transform::from_xyz(0.0, boom - 0.02, claw));
        for sx in [-1.0, 1.0] {
            part(commands, meshes, root, block(0.012, 0.056, 0.03), steel.clone(), Transform::from_xyz(sx * 0.04, -h.y + 0.028, claw));
            part(commands, meshes, root, block(0.005, 0.026, 0.032), rubber.clone(), Transform::from_xyz(sx * 0.032, -h.y + 0.016, claw));
        }
    }
}
