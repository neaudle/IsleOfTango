// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A tin of paint with the lid long gone: bright inside, rolled at the rim, a wire
//! handle folded down and runs all round where a brush has been wiped.

use super::*;
use tango_core::paint::{COLOURS, hue_of, inside};

pub struct View;

impl Drawn for View {
    fn build(commands: &mut Commands, _: &mut Assets<Mesh>, _: &mut Assets<StandardMaterial>, root: Entity, thing: &Thing) {
        let colour = COLOURS[hue_of(thing.tag) as usize - 1];
        container::spawn(commands, root, crate::models::model!("paint-tin.glb"), thing.index, colour, |it| {
            // The last of it always sticks to the bottom.
            let tall = 0.012 + (it.half.y * 2.0 - 0.03) * inside(it);
            Some(Transform::from_xyz(0.0, -it.half.y + tall, 0.0))
        });
    }
}
