// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The same tool with its wrist folded for transport.

use super::*;

pub struct View;

impl Drawn for View {
    fn build(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, root: Entity, thing: &Thing) {
        let shoulder = Transform::from_xyz(0.0, 0.09 - thing.half.y, thing.half.z - 0.055);
        let foot = commands.spawn((shoulder, Visibility::Inherited)).id();
        commands.entity(root).add_child(foot);
        crate::rover_view::crane::build(commands, meshes, materials, foot, None);
    }
}
