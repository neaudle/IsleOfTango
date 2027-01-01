// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Drawn with the rest of the flock, wherever it has got to (`flock_view.rs`).

use super::*;

pub struct View;

impl Drawn for View {
    fn build(_: &mut Commands, _: &mut Assets<Mesh>, _: &mut Assets<StandardMaterial>, _: Entity, _: &Thing) {}
}
