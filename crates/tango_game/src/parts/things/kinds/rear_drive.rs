// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The second drive as it is sold: a finned differential with its two half-shafts
//! and their boots, wired to a slat. Under the rover it is drawn with the rest
//! of the running gear (`chassis_view.rs`).

use super::*;

pub struct View;

impl Drawn for View {
    fn build(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, root: Entity, thing: &Thing) {
        let h = thing.half;
        let mut metal = |hex: u32, rough: f32, metallic: f32| materials.add(StandardMaterial { base_color: srgb(hex), perceptual_roughness: rough, metallic, ..default() });
        let (case, alloy) = (metal(0x3a3f45, 0.6, 0.1), metal(0x9a9d96, 0.5, 0.5));
        let rubber = paint(materials, 0x1b1b1d, 0.95);
        let wire = paint(materials, 0x8d5b34, 0.8);
        let across = Quat::from_rotation_z(std::f32::consts::FRAC_PI_2);
        part(commands, meshes, root, block(h.x * 2.0, 0.014, 0.075), paint(materials, 0xa98d5e, 0.95), Transform::from_xyz(0.0, 0.007 - h.y, 0.0));
        let y = 0.003;
        let mut round = |radius: f32, long: f32, at: Vec3, turn: Quat, material: &Handle<StandardMaterial>| {
            part(commands, meshes, root, Mesh::from(Cylinder::new(radius, long)), material.clone(), Transform::from_translation(at).with_rotation(turn));
        };
        round(0.032, 0.06, Vec3::new(0.0, y, 0.0), across, &case);
        for x in [-0.024, -0.008, 0.008, 0.024] {
            round(0.036, 0.004, Vec3::new(x, y, 0.0), across, &alloy);
        }
        round(0.016, 0.075, Vec3::new(0.0, y, 0.037), Quat::from_rotation_x(std::f32::consts::FRAC_PI_2), &case);
        round(0.007, h.x * 2.0, Vec3::new(0.0, y, 0.0), across, &alloy);
        for sx in [-1.0, 1.0] {
            for (k, wide) in [0.014, 0.018, 0.022].into_iter().enumerate() {
                round(wide, 0.012, Vec3::new(sx * (0.112 + k as f32 * 0.013), y, 0.0), across, &rubber);
            }
            round(0.012, 0.004, Vec3::new(sx * 0.075, y, 0.0), across, &wire);
        }
        for sx in [-1.0, 1.0] {
            part(commands, meshes, root, block(0.004, 0.04, 0.026), wire.clone(), Transform::from_xyz(sx * 0.075, -0.018, 0.0));
        }
        tag(commands, meshes, materials, root, thing, Vec3::new(0.0, 0.041, 0.0));
    }
}
