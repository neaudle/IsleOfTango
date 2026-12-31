// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A load of peats: bricks cut with a spade, no two quite square, with a rope
//! round them. Black and shining when they are fresh out of the moss, and
//! brown when the wind has been at them.

use super::*;
use tango_core::peat::wet;

pub struct View;

/// Whose bricks, which of their two shades, and how wet they are painted, in tenths.
#[derive(Component)]
struct Bricks(usize, usize, i32);

const DRY: [[f32; 3]; 2] = [[0.40, 0.31, 0.21], [0.32, 0.24, 0.165]];
const SODDEN: [[f32; 3]; 2] = [[0.115, 0.085, 0.07], [0.085, 0.063, 0.053]];

fn finish(shade: usize, wet: f32) -> StandardMaterial {
    let c = crate::scene::blend(DRY[shade], SODDEN[shade], wet.sqrt());
    StandardMaterial { base_color: Color::srgb(c[0], c[1], c[2]), perceptual_roughness: 1.0 - 0.3 * wet, reflectance: 0.3, ..default() }
}

impl Drawn for View {
    fn build(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, root: Entity, thing: &Thing) {
        let h = thing.half;
        let n = thing.tag.bytes().last().unwrap_or(0) as usize;
        let shades = [0, 1].map(|s| materials.add(finish(s, 0.0)));
        // Three courses, two abreast and two long.
        let size = Vec3::new(h.x, h.y * 2.0 / 3.0, h.z);
        for k in 0..12 {
            let (course, across, along) = (k / 4, k % 2, k / 2 % 2);
            let r = |salt: usize| ((n * 31 + k * 17 + salt * 7) % 11) as f32 / 10.0 - 0.5;
            let at = Vec3::new((across as f32 - 0.5) * size.x, (course as f32 - 1.0) * size.y, (along as f32 - 0.5) * size.z);
            let brick = size - Vec3::new(0.012 + 0.012 * r(1).abs(), 0.007, 0.012 + 0.03 * r(2).abs());
            let shade = (k + n) % 2;
            let bit = commands.spawn((Bricks(thing.index, shade, 0), Mesh3d(meshes.add(block(brick.x, brick.y, brick.z))), MeshMaterial3d(shades[shade].clone()), Transform::from_translation(at).with_rotation(Quat::from_rotation_y(0.09 * r(3))))).id();
            commands.entity(root).add_child(bit);
        }
        let rope = paint(materials, 0xc2ab7a, 0.95);
        for z in [-0.5, 0.5] {
            for s in [-1.0, 1.0] {
                part(commands, meshes, root, block(0.016, h.y * 2.0 + 0.016, 0.018), rope.clone(), Transform::from_xyz(s * h.x, 0.0, z * h.z));
                part(commands, meshes, root, block(h.x * 2.0 + 0.016, 0.016, 0.018), rope.clone(), Transform::from_xyz(0.0, s * h.y, z * h.z));
            }
        }
    }

    fn plugin(app: &mut App) {
        app.add_systems(Update, dry.in_set(crate::Stage::Show));
    }
}

fn dry(play: Res<crate::Play>, mut materials: ResMut<Assets<StandardMaterial>>, mut bricks: Query<(&mut Bricks, &MeshMaterial3d<StandardMaterial>)>) {
    for (mut b, paint) in &mut bricks {
        let Some(it) = play.game.items.get(b.0) else { continue };
        let now = (wet(it) * 10.0).round() as i32;
        if now != b.2
            && let Some(m) = materials.get_mut(&paint.0)
        {
            *m = finish(b.1, now as f32 / 10.0);
            b.2 = now;
        }
    }
}
