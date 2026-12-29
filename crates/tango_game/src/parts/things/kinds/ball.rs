// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A football sewn from old survival suits: cream, with orange patches, so
//! anybody can see which way it is turning.

use super::*;

pub struct View;

impl Drawn for View {
    fn build(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, root: Entity, thing: &Thing) {
        let r = thing.half.x;
        part(commands, meshes, root, Mesh::from(Sphere::new(r - 0.002)), paint(materials, 0xe9e2cf, 0.8), Transform::IDENTITY);
        let orange = paint(materials, 0xe8622a, 0.75);
        let navy = paint(materials, 0x27405e, 0.8);
        // Twelve patches, where a ball has its pentagons. Each is a slice of
        // a slightly smaller sphere pushed out until it shows.
        let g = (1.0 + 5.0f32.sqrt()) * 0.5;
        for k in 0..12 {
            let (a, b) = (if k & 1 == 0 { 1.0 } else { -1.0 }, if k & 2 == 0 { g } else { -g });
            let out = match k / 4 {
                0 => Vec3::new(0.0, a, b),
                1 => Vec3::new(a, b, 0.0),
                _ => Vec3::new(b, 0.0, a),
            }
            .normalize();
            let paint = if k % 4 == 0 { navy.clone() } else { orange.clone() };
            part(commands, meshes, root, Mesh::from(Sphere::new(r * 0.62)), paint, Transform::from_translation(out * r * 0.405));
        }
    }
}
