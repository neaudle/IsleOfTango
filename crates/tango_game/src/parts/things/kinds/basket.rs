// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A picking basket of split willow: a round woven tub, a hoop to carry it by
//! and a strip of somebody's old coat wound round the grip. The berries stand
//! as high in it as there are any.

use super::*;
use tango_core::berries::{HEAPED, inside};

pub struct View;

impl Drawn for View {
    fn build(commands: &mut Commands, _: &mut Assets<Mesh>, _: &mut Assets<StandardMaterial>, root: Entity, thing: &Thing) {
        const COATS: [u32; 6] = [0xc8432f, 0x2f7a78, 0xd9a13b, 0x5a6fa8, 0x8a4b6a, 0x6f8f4a];
        let coat = COATS[thing.tag.bytes().last().map_or(0, usize::from) % COATS.len()];
        container::spawn(commands, root, crate::models::model!("basket.glb"), thing.index, coat, |it| {
            let full = (inside(it) / HEAPED).clamp(0.0, 1.0);
            if full <= 0.004 {
                return None;
            }
            // Narrower at the bottom, and only heaped once up to the brim.
            let wide = 0.78 + 0.22 * full;
            let height = 0.02 + (it.half.y * 2.0 - 0.02) * full;
            Some(Transform::from_xyz(0.0, -it.half.y + height, 0.0).with_scale(Vec3::new(wide, 0.35 + 0.65 * full, wide)))
        });
    }
}
