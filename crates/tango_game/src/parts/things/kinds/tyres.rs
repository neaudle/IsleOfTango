// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A set of tyres for the rover, two and two and roped across. Knobbly ones
//! are plainly knobbly, and balloons are plainly fat.

use super::*;

pub struct View;

impl Drawn for View {
    fn build(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, root: Entity, thing: &Thing) {
        let h = thing.half;
        let fat = thing.tag == "part-balloon-tyres";
        let (rubber, rope) = (paint(materials, if fat { 0x34302c } else { 0x1d1d1f }, 0.95), paint(materials, 0xd8b46a, 0.95));
        let ring = |out: f32, thick: f32| Mesh::from(Torus { major_radius: out, minor_radius: thick });
        let thick = h.y * if fat { 0.5 } else { 0.44 };
        for (k, y) in [-0.5, 0.5].into_iter().enumerate() {
            let lie = Transform::from_xyz(0.004 * k as f32, y * h.y, 0.0).with_rotation(Quat::from_rotation_y(k as f32));
            part(commands, meshes, root, ring(h.x - thick, thick), rubber.clone(), lie);
            if thing.tag == "part-knobblies" {
                for n in 0..14 {
                    let turn = Quat::from_rotation_y(n as f32 / 14.0 * std::f32::consts::TAU);
                    for up in [-0.4, 0.4] {
                        part(commands, meshes, root, block(0.018, thick * 0.6, 0.026), rubber.clone(), lie * Transform::from_rotation(turn) * Transform::from_translation(Vec3::new(h.x - 0.006, up * thick, 0.0)));
                    }
                }
            }
        }
        for turn in [0.3, 0.3 + std::f32::consts::FRAC_PI_2] {
            part(commands, meshes, root, block(h.x * 2.02, h.y * 2.02, 0.014), rope.clone(), Transform::from_rotation(Quat::from_rotation_y(turn)).with_scale(Vec3::new(1.0, 0.98, 1.0)));
        }
    }
}
