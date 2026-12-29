// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A jute sack stuffed with carded wool, or the sack folded flat to go back.

use super::*;

pub struct View;

impl Drawn for View {
    fn build(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, root: Entity, thing: &Thing) {
        let h = thing.half;
        let jute = paint(materials, 0xa98a5c, 1.0);
        part(commands, meshes, root, block(h.x * 1.8, 0.035, h.z * 1.8), jute.clone(), Transform::from_xyz(0.0, -h.y + 0.0175, 0.0));
        let load = commands.spawn((crate::runs_view::Load(thing.index), Transform::IDENTITY, Visibility::Hidden)).id();
        commands.entity(root).add_child(load);
        part(commands, meshes, load, block(h.x * 1.8, h.y * 1.6, h.z * 1.7), jute.clone(), Transform::from_xyz(0.0, -h.y * 0.18, 0.0));
        part(commands, meshes, load, Mesh::from(Sphere::new(1.0)), jute, Transform::from_xyz(0.0, -h.y * 0.08, 0.0).with_scale(Vec3::new(h.x, h.y * 0.9, h.z)));
        // Laced along the top, with the wool bursting between the stitches.
        let wool = paint(materials, 0xf1ead9, 1.0);
        for k in 0..5 {
            let z = (k as f32 - 2.0) * h.z * 0.34;
            part(commands, meshes, load, Mesh::from(Sphere::new(0.034)), wool.clone(), Transform::from_xyz(0.006 * ((k * 3) % 4) as f32, h.y - 0.034, z));
        }
        for z in [-0.5, 0.5] {
            part(commands, meshes, load, block(h.x * 1.84, h.y * 1.64, 0.012), paint(materials, 0x2f7f5c, 0.9), Transform::from_xyz(0.0, -h.y * 0.18, z * h.z));
        }
    }
}
