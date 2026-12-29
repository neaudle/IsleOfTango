// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A pine box of split fish, or the box alone on its way back.

use super::*;

pub struct View;

impl Drawn for View {
    fn build(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, root: Entity, thing: &Thing) {
        let h = thing.half;
        let pine = paint(materials, 0xc7a978, 0.9);
        part(commands, meshes, root, block(h.x * 2.0, 0.012, h.z * 2.0), pine.clone(), Transform::from_xyz(0.0, -h.y + 0.006, 0.0));
        for s in [-1.0, 1.0] {
            // Two boards a side with a gap to drain through.
            for y in [-0.5, 0.5] {
                part(commands, meshes, root, block(0.012, h.y * 0.9, h.z * 2.0), pine.clone(), Transform::from_xyz(s * (h.x - 0.006), y * h.y, 0.0));
            }
            part(commands, meshes, root, block(h.x * 2.0 - 0.024, h.y * 2.0, 0.014), pine.clone(), Transform::from_xyz(0.0, 0.0, s * (h.z - 0.007)));
            part(commands, meshes, root, block(0.09, 0.012, 0.012), paint(materials, 0x2f6fa8, 0.9), Transform::from_xyz(0.0, h.y * 0.35, s * (h.z + 0.004)));
        }
        let load = commands.spawn((crate::runs_view::Load(thing.index), Transform::IDENTITY, Visibility::Hidden)).id();
        commands.entity(root).add_child(load);
        let (skin, flesh) = (paint(materials, 0x7f97a3, 0.35), paint(materials, 0xe8cfa4, 0.7));
        for k in 0..5 {
            let x = (k as f32 - 2.0) * h.x * 0.38;
            let turn = Quat::from_rotation_y((k as f32 * 2.3).sin() * 0.12);
            let y = h.y * 0.55 + 0.006 * (k % 2) as f32;
            part(commands, meshes, load, Mesh::from(Sphere::new(0.03)), if k % 2 == 0 { skin.clone() } else { flesh.clone() }, Transform::from_xyz(x, y, 0.01).with_rotation(turn).with_scale(Vec3::new(0.85, 0.6, 4.2)));
            part(commands, meshes, load, block(0.045, 0.008, 0.03), skin.clone(), Transform::from_xyz(x, y, h.z * 0.84).with_rotation(turn));
        }
        // Salt under them.
        part(commands, meshes, load, block(h.x * 1.8, 0.02, h.z * 1.85), paint(materials, 0xf1f2ee, 0.9), Transform::from_xyz(0.0, h.y * 0.2, 0.0));
    }
}
