// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A board that has been part of something else: silvered by the weather, with
//! what is left of its paint, and dark nail holes at each end. One off a house
//! (`tango_core::siding`) still has that house's colour on its face, wherever it
//! has got to since.

use super::*;
use tango_core::siding::is_spare;

pub struct View;

/// The painted face of a board off a house: which thing it is, and the paint it has on.
#[derive(Component)]
struct Coat(usize, Option<u32>);

impl Drawn for View {
    fn build(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, root: Entity, thing: &Thing) {
        let h = thing.half;
        let n = thing.tag.bytes().last().unwrap_or(0) as usize;
        let wood = [0xa79a83, 0xb8a88a, 0x94897a, 0xc0ae8c][n % 4];
        part(commands, meshes, root, block(h.x * 2.0, h.y * 2.0, h.z * 2.0), paint(materials, wood, 0.95), Transform::IDENTITY);
        if thing.tag.starts_with("clap-") {
            // Only ever painted on the side that was to the weather, and worn off along the edges.
            let face = meshes.add(block(h.x * 2.0 - 0.012, 0.003, h.z * 2.0 - 0.02));
            commands.spawn((Coat(thing.index, None), Mesh3d(face), MeshMaterial3d(paint(materials, wood, 0.9)), Transform::from_xyz(0.0, h.y, 0.0), ChildOf(root)));
        } else if let Some(coat) = [Some(0x3f7f8c), None, Some(0xb5523a), Some(0xd9b04a), None][n % 5] {
            // Most of the rest were a boat or a wall once.
            let coat = paint(materials, coat, 0.85);
            let long = h.z * [1.1, 0.7, 1.35][n % 3];
            let end = if n % 2 == 0 { 1.0 } else { -1.0 };
            part(commands, meshes, root, block(h.x * 2.0 + 0.003, h.y * 2.0 + 0.003, long), coat, Transform::from_xyz(0.0, 0.0, end * (h.z - long * 0.5 - 0.09)));
        }
        let hole = paint(materials, 0x2e2822, 1.0);
        for (x, z) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
            part(commands, meshes, root, block(0.013, h.y * 2.0 + 0.005, 0.013), hole.clone(), Transform::from_xyz(x * h.x * 0.55, 0.0, z * (h.z - 0.05)));
        }
    }

    fn plugin(app: &mut App) {
        app.add_systems(Update, coats.in_set(crate::Stage::Show));
    }
}

/// The same board can come off a different house another day.
fn coats(play: Res<crate::Play>, mut faces: Query<(&mut Coat, &MeshMaterial3d<StandardMaterial>)>, mut materials: ResMut<Assets<StandardMaterial>>) {
    for (mut face, material) in &mut faces {
        let Some(item) = play.game.items.get(face.0).filter(|it| !is_spare(it)) else { continue };
        let coat = play.game.siding.coat(face.0);
        if coat == face.1 || item.fitted.is_some() {
            continue;
        }
        if let (Some(hex), Some(material)) = (coat, materials.get_mut(&material.0)) {
            material.base_color = srgb(hex);
        }
        face.1 = coat;
    }
}
