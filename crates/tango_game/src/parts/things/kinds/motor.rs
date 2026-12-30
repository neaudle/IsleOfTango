// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A motor for the rover: a red one finned all round, or the fat green drum
//! of a winch with its wire still on it.

use super::*;

pub struct View;

impl Drawn for View {
    fn build(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, root: Entity, thing: &Thing) {
        let h = thing.half;
        let side = Quat::from_rotation_x(std::f32::consts::FRAC_PI_2);
        let alloy = paint(materials, 0x9a9d96, 0.45);
        let lie = |z: f32| Transform::from_xyz(0.0, 0.0, z).with_rotation(side);
        if thing.tag == "part-winch-motor" {
            let green = paint(materials, 0x5d6b3a, 0.6);
            part(commands, meshes, root, Cylinder::new(h.x * 0.78, h.z * 1.9).into(), green.clone(), lie(0.0));
            for z in [-1.0, 1.0] {
                part(commands, meshes, root, Cylinder::new(h.x, 0.014).into(), green.clone(), lie(z * (h.z - 0.007)));
            }
            for k in 0..9 {
                part(commands, meshes, root, Torus { major_radius: h.x * 0.8, minor_radius: 0.0065 }.into(), alloy.clone(), lie((k as f32 - 4.0) * 0.0135));
            }
        } else {
            part(commands, meshes, root, Cylinder::new(h.x * 0.84, h.z * 1.9).into(), paint(materials, 0xb8382a, 0.45), lie(0.0));
            for k in 0..8 {
                part(commands, meshes, root, Cylinder::new(h.x, 0.007).into(), alloy.clone(), lie((k as f32 - 3.5) * 0.025));
            }
            for x in [-0.02, 0.02] {
                part(commands, meshes, root, block(0.012, 0.012, 0.05), paint(materials, if x > 0.0 { 0x1c1d20 } else { 0xb0362c }, 0.8), Transform::from_xyz(x, 0.02, h.z));
            }
        }
        part(commands, meshes, root, Cylinder::new(0.012, h.z * 2.0 + 0.02).into(), alloy, lie(0.01));
    }
}
