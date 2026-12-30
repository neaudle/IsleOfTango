// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A length of driftwood: bark long gone, silvered on the outside and pale
//! where it broke, with the stub of a branch. No two are quite as thick.

use super::*;

pub struct View;

impl Drawn for View {
    fn build(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, root: Entity, thing: &Thing) {
        let h = thing.half;
        let n = thing.tag.bytes().last().unwrap_or(0) as usize;
        let silver = paint(materials, [0xb3a996, 0xa0988a, 0xc2b69e, 0x958a78][n % 4], 0.95);
        let pale = paint(materials, 0xd9c39a, 0.95);
        let dark = paint(materials, 0x6f6455, 1.0);
        let along = Quat::from_rotation_x(std::f32::consts::FRAC_PI_2);
        // Lying in the box it takes up, a shade out of round.
        let thick = h.y * [1.0, 0.94, 1.0, 0.9][n % 4];
        let long = h.z * 2.0 - 0.012;
        let trunk = Mesh::from(ConicalFrustum { radius_top: thick * 0.84, radius_bottom: thick, height: long });
        let body = Transform::from_xyz(0.0, thick - h.y, 0.0).with_rotation(along).with_scale(Vec3::new(h.x / h.y, 1.0, 1.0));
        part(commands, meshes, root, trunk, silver.clone(), body);
        for (end, r) in [(-1.0, thick * 0.78), (1.0, thick * 0.66)] {
            // Broken, not sawn: the heart stands out a little and not square.
            let at = Transform::from_xyz(0.0, thick - h.y, -end * (h.z - 0.006)).with_rotation(along * Quat::from_rotation_z(0.12 * end));
            part(commands, meshes, root, Mesh::from(Cylinder::new(r, 0.014)), pale.clone(), at);
        }
        // Cracks the salt has opened, and where a branch was.
        for k in 0..3 {
            let round = Quat::from_rotation_z(k as f32 * 1.9 + n as f32);
            let at = round * Vec3::Y * thick * 0.9 + Vec3::new(0.0, thick - h.y, (k as f32 - 1.0) * h.z * 0.45);
            part(commands, meshes, root, block(0.007, 0.014, h.z * 0.6), dark.clone(), Transform::from_translation(at).with_rotation(round));
        }
        let lean = Quat::from_rotation_z(0.9 - 1.8 * (n % 2) as f32) * Quat::from_rotation_x(0.5);
        let stub = Transform::from_translation(lean * Vec3::Y * thick * 0.85 + Vec3::Z * h.z * 0.3).with_rotation(lean);
        part(commands, meshes, root, Mesh::from(ConicalFrustum { radius_top: 0.012, radius_bottom: 0.02, height: 0.06 }), silver, stub);
    }
}
