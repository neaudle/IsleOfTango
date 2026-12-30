// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Four long orange springs on their dampers, strapped two and two.

use super::*;

pub struct View;

impl Drawn for View {
    fn build(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, root: Entity, thing: &Thing) {
        let h = thing.half;
        let side = Quat::from_rotation_x(std::f32::consts::FRAC_PI_2);
        let (orange, steel, strap) = (paint(materials, 0xd9682c, 0.5), paint(materials, 0x3b3e42, 0.4), paint(materials, 0x2b2d30, 0.9));
        for (sx, sy) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
            let at = |z: f32| Transform::from_xyz(sx * h.x * 0.5, sy * h.y * 0.5, z).with_rotation(side);
            part(commands, meshes, root, Cylinder::new(0.011, h.z * 2.0).into(), steel.clone(), at(0.0));
            for k in 0..8 {
                part(commands, meshes, root, Torus { major_radius: h.y * 0.42, minor_radius: 0.0048 }.into(), orange.clone(), at((k as f32 - 3.5) * 0.029));
            }
        }
        for z in [-0.06, 0.06] {
            part(commands, meshes, root, block(h.x * 2.0, h.y * 2.0, 0.016), strap.clone(), Transform::from_xyz(0.0, 0.0, z));
        }
    }
}
