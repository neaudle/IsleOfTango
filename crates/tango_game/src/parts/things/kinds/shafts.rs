// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The front differential with a half-shaft and a rubber boot either side.

use super::*;

pub struct View;

impl Drawn for View {
    fn build(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, root: Entity, thing: &Thing) {
        let h = thing.half;
        let side = Quat::from_rotation_z(std::f32::consts::FRAC_PI_2);
        let (orange, alloy, rubber) = (paint(materials, 0xc9622f, 0.7), paint(materials, 0x9a9d96, 0.45), paint(materials, 0x1b1b1d, 0.95));
        let lie = |x: f32| Transform::from_xyz(x, 0.0, 0.0).with_rotation(side);
        part(commands, meshes, root, Cylinder::new(h.y * 0.94, 0.08).into(), orange.clone(), lie(0.0));
        for k in 0..4 {
            part(commands, meshes, root, Cylinder::new(h.y, 0.006).into(), alloy.clone(), lie((k as f32 - 1.5) * 0.022));
        }
        part(commands, meshes, root, Cylinder::new(0.009, h.x * 2.0).into(), orange, lie(0.0));
        for sx in [-1.0, 1.0] {
            for k in 0..3 {
                part(commands, meshes, root, Cylinder::new(0.024 - k as f32 * 0.004, 0.012).into(), rubber.clone(), lie(sx * (h.x - 0.03 - k as f32 * 0.013)));
            }
        }
        part(commands, meshes, root, Cylinder::new(0.018, h.z * 2.0).into(), alloy, Transform::from_rotation(Quat::from_rotation_x(std::f32::consts::FRAC_PI_2)));
    }
}
