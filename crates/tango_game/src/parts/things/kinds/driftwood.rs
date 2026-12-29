// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A length of driftwood, no two of them the same.

use super::*;
use crate::whale_view::limb;

pub struct View;

impl Drawn for View {
    fn build(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, root: Entity, thing: &Thing) {
        let h = thing.half;
        // The last letter of its name is what makes it itself.
        let k = thing.tag.bytes().last().unwrap_or(b'a') as i32;
        let bend = 0.035 + 0.012 * (k % 3) as f32;
        let path = [Vec3::new(0.0, -bend, -h.z), Vec3::new(0.0, bend * 0.6, -h.z * 0.35), Vec3::new(0.0, bend * 0.7, h.z * 0.3), Vec3::new(0.0, -bend * 0.8, h.z)];
        let burnt = thing.tag == "drift-log-f";
        let wood = paint(materials, if burnt { 0x8a8580 } else { [0xffffff, 0xf4e6d2, 0xe4e8ea][(k % 3) as usize] }, 0.95);
        part(commands, meshes, root, limb(&path, h.x * 1.05, h.x * 0.78, k), wood.clone(), Transform::IDENTITY);
        // The stub of a bough, on some.
        if k % 2 == 0 {
            let from = Vec3::new(0.0, bend * 0.6, h.z * 0.25);
            let tip = from + Vec3::new(if k % 4 == 0 { 0.07 } else { -0.07 }, 0.06, 0.09);
            part(commands, meshes, root, limb(&[from, tip], h.x * 0.45, h.x * 0.3, k + 7), wood, Transform::IDENTITY);
        }
    }
}
