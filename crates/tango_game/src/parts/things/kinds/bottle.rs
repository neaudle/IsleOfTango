// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A corked bottle with a note in it.

use super::*;
use crate::whale_view::Glass;

pub struct View;

impl Drawn for View {
    fn build(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, root: Entity, thing: &Thing) {
        let h = thing.half;
        let k = thing.tag.bytes().last().unwrap_or(b'a') as usize % 3;
        let tint = srgb([0x3f9f7a, 0xb8752a, 0x4b86b8][k]);
        let glass = materials.add(StandardMaterial { base_color: tint.with_alpha(0.62), perceptual_roughness: 0.12, reflectance: 0.7, alpha_mode: AlphaMode::Blend, ..default() });
        let glows = || Glass(thing.index, tint.to_linear());
        let r = h.x - 0.002;
        let shoulder = h.y * 0.25;
        let pieces = [
            (Mesh::from(Cylinder::new(r, h.y + shoulder)), (shoulder - h.y) * 0.5),
            (Mesh::from(ConicalFrustum { radius_bottom: r, radius_top: 0.016, height: 0.045 }), shoulder + 0.022),
            (Mesh::from(Cylinder::new(0.016, h.y * 0.45)), shoulder + 0.045 + h.y * 0.18),
        ];
        for (mesh, y) in pieces {
            let piece = commands.spawn((glows(), Mesh3d(meshes.add(mesh)), MeshMaterial3d(glass.clone()), Transform::from_xyz(0.0, y, 0.0))).id();
            commands.entity(root).add_child(piece);
        }
        part(commands, meshes, root, Mesh::from(Cylinder::new(0.014, 0.03)), paint(materials, 0xb08a5c, 0.95), Transform::from_xyz(0.0, h.y - 0.012, 0.0));
        // The note, rolled up.
        part(commands, meshes, root, Mesh::from(Cylinder::new(0.017, h.y * 0.95)), paint(materials, 0xf0e8d0, 0.95), Transform::from_xyz(0.008, -h.y * 0.38, 0.0).with_rotation(Quat::from_rotation_z(0.12)));
    }
}
