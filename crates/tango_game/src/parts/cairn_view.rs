// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The stones people leave by a bench they have been taken to (`tango_core::outings`). Each
//! is off the beach, as big as suits whoever brought it, with a band round it the colour of what
//! they wear and a line on that the colour of its edges. The more have been, the higher they stand.

use crate::Play;
use crate::scene::{paint, part, srgb};
use crate::simmer_view::worn;
use bevy::mesh::VertexAttributeValues;
use bevy::prelude::*;
use tango_core::people::Build;

/// Half the size of one brought by somebody as tall as `USUAL`, m.
const HALF: Vec3 = Vec3::new(0.115, 0.07, 0.15);
const BARE: [u32; 4] = [0x8f8d86, 0x7d7c77, 0xa09c92, 0x74777a];
const USUAL: f32 = 1.95;
/// How many there are in each layer from the ground up, how far out those lie and how
/// much higher the next lot are, m.
const LAYERS: [(usize, f32); 5] = [(6, 0.29), (5, 0.21), (3, 0.13), (2, 0.09), (1, 0.0)];
const RISE: f32 = 0.115;

/// A stone, by which bench and which of them it is.
#[derive(Component)]
struct Stone(Vec2, usize);

pub fn plugin(app: &mut App) {
    app.add_systems(Update, lay.in_set(crate::Stage::Show));
}

/// Where the nth goes, from the middle of the heap on the ground.
fn place(mut n: usize) -> Vec3 {
    for (k, (many, out)) in LAYERS.into_iter().enumerate() {
        if n < many {
            // The first few side by side, and not in a row.
            let a = (n * 2 % many + if many % 2 == 0 && n * 2 >= many { 1 } else { 0 }) as f32 * std::f32::consts::TAU / many as f32 + k as f32 * 0.7;
            return Vec3::new(a.cos() * out, k as f32 * RISE, a.sin() * out);
        }
        n -= many;
    }
    // Round the foot of it, once it will not go any higher.
    let a = n as f32 * 1.1;
    Vec3::new(a.cos() * 0.52, 0.0, a.sin() * 0.52)
}

/// One for every stone there is, and none for any that has gone.
fn lay(mut commands: Commands, play: Res<Play>, laid: Query<(Entity, &Stone)>, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>) {
    let game = &play.game;
    let all = &game.outings.cairns;
    if laid.iter().len() == all.iter().map(|c| c.stones.len()).sum::<usize>() {
        return;
    }
    for (entity, stone) in &laid {
        if !all.iter().any(|c| c.by == stone.0 && stone.1 < c.stones.len()) {
            commands.entity(entity).despawn();
        }
    }
    for cairn in all {
        let Some(view) = game.view_at(cairn.by) else { continue };
        for (n, &who) in cairn.stones.iter().enumerate() {
            if laid.iter().any(|(_, s)| s.0 == cairn.by && s.1 == n) {
                continue;
            }
            let Some(p) = game.people.get(who) else { continue };
            let at = place(n);
            let foot = Vec2::new(view.stones.x + at.x, view.stones.y + at.z);
            let size = HALF * (p.build.height / USUAL).clamp(0.7, 1.25);
            let y = game.world.height(foot.x, foot.y) + at.y + size.y * 0.8;
            let turn = Quat::from_euler(EulerRot::YXZ, n as f32 * 2.4, 0.1 * (n as f32 * 1.7).sin(), 0.1 * (n as f32 * 2.9).cos());
            let root = commands.spawn((Stone(cairn.by, n), Transform::from_xyz(foot.x, y, foot.y).with_rotation(turn), Visibility::Visible)).id();
            part(&mut commands, &mut meshes, root, pebble(size, &p.build, n), paint(&mut materials, 0xffffff, 0.95), Transform::IDENTITY);
        }
    }
}

/// Bare stone with a broad band of paint round it and a line down the middle of that, put on by hand.
fn pebble(size: Vec3, build: &Build, n: usize) -> Mesh {
    let [bare, band, line] = [BARE[n % BARE.len()], build.top, build.trim].map(|hex| srgb(hex).to_linear().to_f32_array());
    let mesh = worn(size, 0.45, 0.82, [20, 36]);
    let Some(VertexAttributeValues::Float32x3(at)) = mesh.attribute(Mesh::ATTRIBUTE_POSITION) else { return mesh };
    let off = 0.16 * (n as f32 * 1.9).sin();
    let colours: Vec<[f32; 4]> = at
        .iter()
        .map(|p| {
            // Nobody's hand is that steady.
            let along = (p[2] / size.z - off + 0.05 * (p[0] / size.x * 3.0 + n as f32).sin()).abs();
            if along < 0.1 { line } else if along < 0.46 { band } else { bare }
        })
        .collect();
    mesh.with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colours)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_two_stones_are_in_the_same_place() {
        let all: Vec<Vec3> = (0..22).map(place).collect();
        for (i, a) in all.iter().enumerate() {
            assert!(all[..i].iter().all(|b| a.distance(*b) > 0.1), "{i}: {a}");
        }
    }
}
