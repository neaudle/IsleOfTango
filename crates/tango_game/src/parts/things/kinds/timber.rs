// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A thick slab off a big log, sawn long ago and left to go silver: worn along the edges, split
//! at the ends, and with a dab of red on one of them where somebody once counted it.

use super::*;

pub struct View;

impl Drawn for View {
    fn build(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, root: Entity, thing: &Thing) {
        let h = thing.half;
        let n = thing.tag.bytes().last().unwrap_or(0) as usize;
        let k = |salt: usize| ((n * 37 + salt * 53) % 17) as f32 / 16.0;
        let wood = paint(materials, [0xb59a72, 0xa58e6c, 0xbfa47c, 0xad946f][n % 4], 0.92);
        let edge = paint(materials, 0x8a7557, 1.0);
        let split = paint(materials, 0x4d3f30, 1.0);
        let end = paint(materials, 0xd2b88c, 0.95);
        // The edges are lower than the face, so that it does not look like something out of a box.
        part(commands, meshes, root, block(h.x * 2.0 - 0.024, h.y * 2.0, h.z * 2.0 - 0.02), wood, Transform::IDENTITY);
        part(commands, meshes, root, block(h.x * 2.0, h.y * 2.0 - 0.02, h.z * 2.0 - 0.012), edge, Transform::IDENTITY);
        for side in [-1.0f32, 1.0] {
            part(commands, meshes, root, block(h.x * 2.0 - 0.03, h.y * 2.0 - 0.022, 0.012), end.clone(), Transform::from_xyz(0.0, 0.0, side * (h.z - 0.005)));
            // It has dried from the ends in.
            let long = 0.12 + 0.24 * k(side as usize + 2);
            part(commands, meshes, root, block(0.007, h.y * 2.0 + 0.002, long), split.clone(), Transform::from_xyz((k(4) - 0.5) * h.x * side, 0.0, side * (h.z - long * 0.5)));
        }
        // The grain, and a knot or two.
        for line in 0..4 {
            let long = h.z * (0.7 + 0.9 * k(10 + line));
            let at = Vec3::new((line as f32 - 1.5) * h.x * 0.45 + 0.02 * (k(20 + line) - 0.5), 0.0, (k(30 + line) - 0.5) * (h.z * 2.0 - long - 0.06));
            part(commands, meshes, root, block(0.004, h.y * 2.0 + 0.0015, long), split.clone(), Transform::from_translation(at));
        }
        for knot in 0..2 {
            let at = Vec3::new((k(40 + knot) - 0.5) * h.x * 1.3, 0.0, (k(50 + knot) - 0.5) * h.z * 1.5);
            part(commands, meshes, root, Mesh::from(Cylinder::new(0.014 + 0.008 * k(60 + knot), h.y * 2.0 + 0.002)), split.clone(), Transform::from_translation(at));
        }
        if n.is_multiple_of(3) {
            let dab = Mesh::from(Sphere::new(0.02));
            part(commands, meshes, root, dab, paint(materials, 0xa8483a, 1.0), Transform::from_xyz(h.x * 0.4, 0.004, h.z).with_scale(Vec3::new(1.5, 0.7, 0.12)));
        }
    }
}
