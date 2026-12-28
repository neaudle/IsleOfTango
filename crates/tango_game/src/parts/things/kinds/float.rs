// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A glass net float in its rope sling.

use super::*;

pub struct View;

impl Drawn for View {
    fn build(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, root: Entity, thing: &Thing) {
        let h = thing.half;
        // Sea-green glass, hand blown and a little cloudy, in a sling of
        // tarred rope with the broken end of its lanyard still on.
        let glass = materials.add(StandardMaterial {
            base_color: Color::srgba(0.20, 0.62, 0.50, 0.82),
            perceptual_roughness: 0.12,
            reflectance: 0.7,
            emissive: LinearRgba::rgb(0.01, 0.07, 0.05),
            alpha_mode: AlphaMode::Blend,
            ..default()
        });
        part(commands, meshes, root, Mesh::from(Sphere::new(h.x - 0.004)), glass, Transform::IDENTITY);
        let rope = paint(materials, 0x4a3b2a, 0.95);
        for turn in 0..3 {
            let hoop = Transform::from_rotation(Quat::from_rotation_y(turn as f32 * 1.047) * Quat::from_rotation_x(std::f32::consts::FRAC_PI_2));
            part(commands, meshes, root, Mesh::from(Torus::new(h.x - 0.008, h.x + 0.001)), rope.clone(), hoop);
        }
        part(commands, meshes, root, Mesh::from(Torus::new(0.016, 0.026)), rope.clone(), Transform::from_xyz(0.0, h.y - 0.004, 0.0));
        part(commands, meshes, root, block(0.012, 0.012, 0.11), rope, Transform::from_xyz(0.02, h.y - 0.012, 0.06).with_rotation(Quat::from_rotation_x(0.5)));
    }
}
