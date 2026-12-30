// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A steel mooring float: orange, so that ships see it, with a thin white belt, a
//! welded seam and an eye at either end that a hawser once went through.

use super::*;
use std::f32::consts::FRAC_PI_2;

pub struct View;

impl Drawn for View {
    fn build(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, root: Entity, thing: &Thing) {
        let r = thing.half.x;
        let (orange, cream, iron) = (paint(materials, 0xff5210, 0.55), paint(materials, 0xf2ead8, 0.7), paint(materials, 0x5a3a2c, 0.9));
        part(commands, meshes, root, Sphere::new(r - 0.012).mesh().ico(24).unwrap(), orange, Transform::IDENTITY);
        // The belt is a slightly bigger ball, squashed until only its middle shows.
        part(commands, meshes, root, Sphere::new(1.0).mesh().uv(72, 36), cream, Transform::from_scale(Vec3::new(r, r * 0.7, r)));
        for up in [-1.0, 1.0] {
            // Hoops where the plates were welded, and a mooring eye.
            let high = r * 0.62;
            let wide = (r * r - high * high).sqrt();
            part(commands, meshes, root, Mesh::from(Torus::new(wide - 0.03, wide + 0.006)), iron.clone(), Transform::from_xyz(0.0, up * high, 0.0));
            part(commands, meshes, root, Mesh::from(Cylinder::new(0.3, 0.05)), iron.clone(), Transform::from_xyz(0.0, up * (r - 0.045), 0.0));
            part(commands, meshes, root, Mesh::from(Torus::new(0.1, 0.17)), iron.clone(), Transform::from_xyz(0.0, up * (r - 0.13), 0.0).with_rotation(Quat::from_rotation_x(FRAC_PI_2)));
        }
    }
}
