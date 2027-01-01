// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use super::*;

pub struct View;

impl Drawn for View {
    fn build(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, root: Entity, thing: &Thing) {
        let brass = |hex| StandardMaterial { base_color: srgb(hex), metallic: 0.52, perceptual_roughness: 0.34, ..default() };
        let gold = materials.add(brass(0xffca55));
        let field = materials.add(brass(0xc88928));
        let h = thing.half;
        part(commands, meshes, root, Cylinder::new(h.x, 2.0 * h.y - 0.008).into(), field, Transform::IDENTITY);
        for side in [-1.0, 1.0] {
            let face = Quat::from_rotation_x(if side < 0.0 { std::f32::consts::PI } else { 0.0 });
            let y = h.y - 0.005;
            part(commands, meshes, root, Torus::new(h.x - 0.010, h.x).into(), gold.clone(), Transform::from_xyz(0.0, side * y, 0.0));
            for (x, z, len, angle) in [(-0.029, 0.0, 0.113, 0.0), (0.006, -0.026, 0.081, -0.83), (0.006, 0.026, 0.081, 0.83)] {
                let at = Transform::from_translation(face * Vec3::new(x, y + 0.002, z)).with_rotation(face * Quat::from_rotation_y(angle));
                part(commands, meshes, root, block(0.017, 0.006, len), gold.clone(), at);
            }
        }
    }
}
