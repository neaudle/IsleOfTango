// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The helper drone, the same on the counter, on its perch and in the air.
//! `drone_view.rs` turns its rotors and hangs things from it.

use super::*;
use crate::drone_view::{Whose, quad};

pub struct View;

impl Drawn for View {
    fn build(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, root: Entity, thing: &Thing) {
        quad(commands, meshes, materials, root, Whose::Rover, 0xe9b13c, 0xefe6d0);
        tag(commands, meshes, materials, root, thing, Vec3::new(0.0, thing.half.y - 0.004, 0.012));
    }
}
