// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The haul motors as they are sold: four finned cans on their backs on a
//! board, two straps over them and the shaft ends capped in ochre. On the
//! rover they are drawn in the hubs (`rover_view.rs`).

use super::*;

pub struct View;

impl Drawn for View {
    fn build(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, root: Entity, thing: &Thing) {
        let h = thing.half;
        let board = paint(materials, 0xb59a6b, 0.95);
        let can = materials.add(StandardMaterial { base_color: srgb(0x4a4f52), perceptual_roughness: 0.5, metallic: 0.5, ..default() });
        let fin = materials.add(StandardMaterial { base_color: srgb(0x8c9290), perceptual_roughness: 0.4, metallic: 0.6, ..default() });
        let ochre = paint(materials, crate::rover_view::OCHRE, 0.7);
        part(commands, meshes, root, block(h.x * 2.0, 0.016, h.z * 2.0), board, Transform::from_xyz(0.0, 0.008 - h.y, 0.0));
        for (x, z) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
            let at = Vec3::new(x * 0.064, 0.0, z * 0.064);
            part(commands, meshes, root, Mesh::from(Cylinder::new(0.05, 0.056)), can.clone(), Transform::from_translation(at + Vec3::Y * -0.001));
            for y in [-0.018, 0.0, 0.018] {
                part(commands, meshes, root, Mesh::from(Cylinder::new(0.057, 0.005)), fin.clone(), Transform::from_translation(at + Vec3::Y * y));
            }
            part(commands, meshes, root, Mesh::from(Cylinder::new(0.022, 0.012)), ochre.clone(), Transform::from_translation(at + Vec3::Y * 0.033));
        }
        let strap = paint(materials, 0x2d3a4a, 0.95);
        for z in [-0.064, 0.064] {
            part(commands, meshes, root, block(h.x * 2.0, 0.003, 0.018), strap.clone(), Transform::from_xyz(0.0, 0.0405, z));
            for x in [-1.0, 1.0] {
                part(commands, meshes, root, block(0.003, h.y * 2.0 - 0.006, 0.018), strap.clone(), Transform::from_xyz(x * (h.x - 0.0015), -0.003, z));
            }
        }
        tag(commands, meshes, materials, root, thing, Vec3::new(0.0, 0.043, 0.0));
    }
}
