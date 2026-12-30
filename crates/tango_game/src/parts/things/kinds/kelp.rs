// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A hank of bull kelp: a heap of wet blades, and the floats they hung from.

use super::*;
use crate::garden_view::{FLOAT, blades, wet};

pub struct View;

impl Drawn for View {
    fn build(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, root: Entity, thing: &Thing) {
        let h = thing.half;
        let n = thing.tag.bytes().last().unwrap_or(0) as u32;
        let paint = wet(materials, n);
        part(commands, meshes, root, blades(h, 11, n), paint, Transform::IDENTITY);
        let bulb = materials.add(StandardMaterial { base_color: srgb(FLOAT), perceptual_roughness: 0.32, ..default() });
        for k in 0..2 {
            let side = if k == 0 { 1.0 } else { -1.0 };
            let at = Vec3::new(side * h.x * 0.45, h.y * 0.35, h.z * (0.5 - 0.75 * k as f32));
            let lie = Quat::from_rotation_y(n as f32 + 2.0 * k as f32) * Quat::from_rotation_x(1.35);
            part(commands, meshes, root, Mesh::from(Sphere::new(0.03)), bulb.clone(), Transform::from_translation(at).with_rotation(lie).with_scale(Vec3::new(1.0, 1.25, 1.0)));
            let stalk = Mesh::from(ConicalFrustum { radius_top: 0.017, radius_bottom: 0.007, height: 0.12 });
            part(commands, meshes, root, stalk, bulb.clone(), Transform::from_translation(at - lie * Vec3::Y * 0.08).with_rotation(lie));
        }
    }
}
