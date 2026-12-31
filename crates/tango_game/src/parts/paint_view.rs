// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Paint (`tango_core::paint`) while it is in the air, and on walls and rocks. On the
//! ground `marks_view.rs` draws it, on a machine `rover_view/coat.rs`, and on people
//! `people_view/figures.rs`.

use crate::scene::srgb;
use bevy::asset::RenderAssetUsages;
use bevy::light::NotShadowCaster;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use std::f32::consts::TAU;
use tango_core::noise::{hash2, noise, rand01};
use tango_core::paint::{COLOURS, Smear};
use tango_core::rover::GRAVITY;
use tango_core::world::World as Island;

/// As many drops as there ever are at once.
const DROPS: usize = 260;
/// How far off the wall it lies, m.
const LIFT: f32 = 0.012;

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, setup).add_systems(Update, (fly, walls).in_set(crate::Stage::Show));
}

#[derive(Resource)]
struct Tints(Vec<Handle<StandardMaterial>>);

#[derive(Component)]
struct Drop;

fn setup(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>) {
    let tints: Vec<_> = COLOURS.map(|hex| materials.add(StandardMaterial { base_color: srgb(hex), perceptual_roughness: 0.4, cull_mode: None, ..default() })).into();
    let bead = meshes.add(Sphere::new(1.0).mesh().ico(1).expect("a small sphere"));
    for _ in 0..DROPS {
        commands.spawn((Drop, Mesh3d(bead.clone()), MeshMaterial3d(tints[0].clone()), Transform::default(), Visibility::Hidden, NotShadowCaster));
    }
    commands.insert_resource(Tints(tints));
}

/// Where every drop has got to follows from when and how it was thrown.
fn fly(play: Res<crate::Play>, tints: Res<Tints>, mut drops: Query<(&mut Transform, &mut Visibility, &mut MeshMaterial3d<StandardMaterial>), With<Drop>>) {
    let game = &play.game;
    let mut spare = drops.iter_mut();
    for s in &game.paint.splashes {
        let t = ((game.clock - s.when) / tango_core::game::TIME_RATE) as f32;
        let seed = hash2((s.at.x * 100.0) as i32, (s.at.z * 100.0) as i32, (s.when * 10.0) as u32);
        for k in 0..(10.0 + s.size * 40.0) as i32 {
            let r = |salt: i32| rand01(k, salt, seed);
            let round = Vec2::from_angle(r(1) * TAU) * (0.4 + 1.7 * r(2)) * (0.4 + s.size);
            let from = s.way * (0.15 + 0.4 * r(3)) + Vec3::new(round.x, 0.8 + 2.4 * r(4) * (0.3 + s.size), round.y);
            let p = s.at + from * t - Vec3::Y * (0.5 * GRAVITY * t * t);
            if !(0.0..1.5).contains(&t) || p.y < game.world.height(p.x, p.z) {
                continue;
            }
            let Some((mut at, mut seen, mut tint)) = spare.next() else { return };
            // Drawn out along the way it is going.
            let going = (from - Vec3::Y * GRAVITY * t).normalize_or(Vec3::Y);
            let size = 0.007 + 0.016 * r(5) * (0.5 + s.size);
            *at = Transform::from_translation(p).with_rotation(Quat::from_rotation_arc(Vec3::Y, going)).with_scale(Vec3::new(1.0, 1.7, 1.0) * size);
            seen.set_if_neq(Visibility::Visible);
            let with = &tints.0[(s.hue as usize - 1).min(tints.0.len() - 1)];
            if tint.0 != *with {
                tint.0 = with.clone();
            }
        }
    }
    for (_, mut seen, _) in spare {
        seen.set_if_neq(Visibility::Hidden);
    }
}

/// A splash that has run down, laid over whatever it hit.
fn run(world: &Island, s: &Smear) -> Mesh {
    let right = Vec3::Y.cross(s.out).normalize_or(Vec3::X);
    let up = s.out.cross(right);
    let seed = hash2((s.at.x * 40.0) as i32, (s.at.y * 40.0 + s.at.z * 40.0) as i32, 0x9a5);
    let lie = |x: f32, y: f32| {
        let p = s.at + right * x + up * y + s.out * 0.1;
        let hit = world.solids_near(s.at.x, s.at.z).map(|ob| tango_core::touch::outside(ob, p)).min_by(|a, b| a.0.total_cmp(&b.0));
        let (far, out) = hit.filter(|(far, _)| *far < 0.4).unwrap_or((0.1, s.out));
        ((p - out * (far - LIFT)).to_array(), out.to_array())
    };
    let (mut points, mut normals, mut faces) = (Vec::new(), Vec::new(), Vec::new());
    let mut patch = |across: usize, down: usize, at: &dyn Fn(f32, f32) -> Vec2| {
        let first = points.len() as u32;
        for j in 0..=down {
            for i in 0..=across {
                let q = at(i as f32 / across as f32, j as f32 / down as f32);
                let (p, n) = lie(q.x, q.y);
                points.push(p);
                normals.push(n);
                if i < across && j < down {
                    let w = across as u32 + 1;
                    let a = first + j as u32 * w + i as u32;
                    faces.extend([a, a + w, a + 1, a + 1, a + w, a + w + 1]);
                }
            }
        }
    };
    patch(96, 5, &|i, j| {
        let way = Vec2::from_angle(i * TAU);
        way * s.r * j * (0.78 + 0.4 * noise(way.x * 1.7 + 40.0, way.y * 1.7 + 40.0, seed))
    });
    for k in 0..5 {
        let r = |salt: i32| rand01(k, salt, seed);
        let (x, long, wide) = ((r(1) - 0.5) * 1.1 * s.r, (0.5 + 1.1 * r(2)) * s.r, 0.008 + 0.012 * r(3));
        // Fatter where it stopped.
        patch(2, 6, &|i, j| Vec2::new(x + (i - 0.5) * 2.0 * wide * (0.8 + 0.5 * j) * if j > 0.99 { 0.4 } else { 1.0 }, -0.2 * s.r - j * long));
    }
    for k in 0..9 {
        let r = |salt: i32| rand01(k, salt, seed);
        let middle = Vec2::from_angle(r(4) * TAU) * s.r * (1.0 + 0.6 * r(5));
        let size = 0.012 + 0.035 * r(6) * s.r.max(0.3);
        patch(8, 1, &|i, j| middle + Vec2::from_angle(i * TAU) * size * j);
    }
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, points)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
        .with_inserted_indices(Indices::U32(faces))
}

fn walls(mut commands: Commands, play: Res<crate::Play>, tints: Res<Tints>, mut meshes: ResMut<Assets<Mesh>>, mut drawn: Local<Vec<(Smear, Entity)>>) {
    let all = &play.game.paint.smears;
    drawn.retain(|(s, entity)| {
        let there = all.contains(s);
        if !there {
            commands.entity(*entity).despawn();
        }
        there
    });
    for s in all {
        if !drawn.iter().any(|(d, _)| d == s) {
            let tint = tints.0[(s.hue as usize - 1).min(tints.0.len() - 1)].clone();
            let entity = commands.spawn((Mesh3d(meshes.add(run(&play.game.world, s))), MeshMaterial3d(tint), Transform::IDENTITY, NotShadowCaster)).id();
            drawn.push((*s, entity));
        }
    }
}
