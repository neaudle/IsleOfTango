// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Salmonberries wherever they are (`tango_core::berries`): on the bushes, as
//! many as are ripe, heaped in a basket (`things/kinds/basket.rs`), going over
//! its edge and lying where they fell. The bushes themselves are in `groves.rs`.

use crate::Play;
use crate::rest::Settle;
use crate::wild::{Ball, Batch, ball, blend, hex};
use bevy::prelude::*;
use std::f32::consts::TAU;
use tango_core::berries::{MOUTHFUL, inside};

/// How big one is across, m. Near twice what they grow to, to be seen from a rover.
const BERRY: f32 = 0.046;
/// The fruit of a thicket goes in this many lots, picked one after another.
pub(crate) const LOTS: usize = 8;
/// On one bush with all of it ripe.
pub(crate) const EACH: usize = 90;
/// From further off than this nobody can tell, m.
const SEEN: f32 = 90.0;
/// How many can be in the air, and how many there are in a heap on the ground, by its kg.
const FALLING: usize = 40;
const LYING: [(f32, usize); 4] = [(0.0, 3), (0.04, 9), (0.15, 20), (0.45, 42)];

/// One lot of the fruit on one thicket.
#[derive(Component)]
struct Fruit {
    thicket: usize,
    lot: usize,
}

/// The place in the list of what is spilt.
#[derive(Component)]
struct Heap(usize);

/// One on its way down.
#[derive(Component, Default)]
struct Drop {
    vel: Vec3,
    left: f32,
}

#[derive(Resource)]
struct Kit {
    heaps: [Handle<Mesh>; 4],
    material: Handle<StandardMaterial>,
}

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, setup).add_systems(Update, (ripen, lie, fall, carry).in_set(crate::Stage::Show));
}

/// Yellow, orange and red, all on the one bush. `luck` from 0 to 1.
fn colour(luck: f32) -> [f32; 3] {
    let (gold, orange, red) = (hex(0xee9412), hex(0xe24e12), hex(0xb81a22));
    if luck < 0.5 { blend(gold, orange, luck * 2.0) } else { blend(orange, red, luck * 2.0 - 1.0) }
}

/// Lumpy, like a raspberry, and lit from above.
fn berry(batch: &mut Batch, shape: &Ball, at: Vec3, size: f32, luck: f32) {
    let c = colour(luck);
    for (f, face) in shape.faces.iter().enumerate() {
        let bead = if f % 3 == 0 { 1.22 } else { 0.9 };
        for &i in face {
            let way = shape.points[i];
            batch.put(at + way * size * 0.5 * Vec3::new(1.0, 1.15, 1.0), way, c.map(|v| v * bead * (0.86 + 0.14 * way.y)));
        }
    }
}

/// Even over a round of this many, the `k`th.
fn sown(k: usize, n: usize) -> Vec2 {
    Vec2::from_angle(k as f32 * 2.399_963) * ((k as f32 + 0.5) / n as f32).sqrt()
}

fn luck(k: usize) -> f32 {
    (k as f32 * 0.754_877_7 + 0.31).fract()
}

/// A heap that fills a round a metre across and stands as high as `high` in the middle.
pub fn heap(count: usize, wide: f32, high: f32) -> Mesh {
    let (shape, mut batch) = (ball(false), Batch::default());
    for k in 0..count {
        let p = sown(k, count);
        berry(&mut batch, &shape, Vec3::new(p.x * wide, high * (1.0 - p.length_squared()) + 0.004 * luck(k), p.y * wide), BERRY, luck(k * 3 + 1));
    }
    batch.mesh()
}

#[derive(Component)]
struct Mouthful;

fn setup(mut commands: Commands, play: Res<Play>, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>) {
    let world = &play.game.world;
    // Wet with juice.
    let material = materials.add(StandardMaterial { base_color: Color::WHITE, perceptual_roughness: 0.32, reflectance: 0.5, ..default() });
    let shape = ball(false);
    for (thicket, t) in play.game.berries.thickets.iter().enumerate() {
        let middle = Vec3::new(t.at.x, world.height(t.at.x, t.at.y), t.at.y);
        let mut lots: [Batch; LOTS] = std::array::from_fn(|_| Batch::default());
        for &id in &t.bushes {
            for (k, (at, big)) in crate::groves::fruiting(world, id, EACH).into_iter().enumerate() {
                berry(&mut lots[k % LOTS], &shape, at - middle, BERRY * (0.8 + 0.4 * big), luck(id + k * 5));
            }
        }
        for (lot, batch) in lots.into_iter().enumerate() {
            commands.spawn((Fruit { thicket, lot }, Mesh3d(meshes.add(batch.mesh())), MeshMaterial3d(material.clone()), Transform::from_translation(middle), Visibility::Hidden));
        }
    }
    commands.spawn((Mouthful, Mesh3d(meshes.add(heap(14, 0.075, 0.04))), MeshMaterial3d(material.clone()), Transform::default(), Visibility::Hidden));
    for _ in 0..FALLING {
        commands.spawn((Drop::default(), Mesh3d(meshes.add(heap(1, 0.0, 0.0))), MeshMaterial3d(material.clone()), Transform::default(), Visibility::Hidden));
    }
    let heaps = LYING.map(|(_, n)| meshes.add(heap(n, 0.05 + 0.034 * (n as f32).sqrt(), 0.004 * (n as f32).sqrt())));
    commands.insert_resource(Kit { heaps, material });
}

pub fn ripe_lot(share: f32, lot: usize) -> bool {
    share * LOTS as f32 > lot as f32 + 0.3
}

/// As much on the bush as there is.
fn ripen(play: Res<Play>, mut fruit: Query<(&Fruit, &Transform, &mut Visibility)>) {
    let berries = &play.game.berries;
    for (f, t, mut seen) in &mut fruit {
        let (Some(there), Some(ripe)) = (berries.thickets.get(f.thicket), berries.ripe.get(f.thicket)) else { continue };
        let on = ripe_lot(ripe / there.holds(), f.lot);
        let near = t.translation.distance(play.view.0) < SEEN;
        seen.set_if_neq(if on && near { Visibility::Visible } else { Visibility::Hidden });
    }
}

/// What has been spilt lies there until the gulls find it.
fn lie(mut commands: Commands, play: Res<Play>, kit: Res<Kit>, mut heaps: Query<(&Heap, &mut Transform, &mut Mesh3d, &mut Visibility)>) {
    let game = &play.game;
    let mut have = 0;
    for (h, mut t, mut mesh, mut seen) in &mut heaps {
        have = have.max(h.0 + 1);
        let Some(s) = game.berries.spilt.get(h.0) else {
            seen.set_if_neq(Visibility::Hidden);
            continue;
        };
        let size = LYING.iter().rposition(|l| s.kg >= l.0).unwrap_or(0);
        mesh.set_if_neq(Mesh3d(kit.heaps[size].clone()));
        let lie = Quat::from_rotation_arc(Vec3::Y, game.world.normal(s.at.x, s.at.z)) * Quat::from_rotation_y(s.at.x * 7.0);
        t.settle(Transform::from_translation(s.at + Vec3::Y * BERRY * 0.4).with_rotation(lie));
        seen.set_if_neq(Visibility::Visible);
    }
    for n in have..game.berries.spilt.len() {
        commands.spawn((Heap(n), Mesh3d(kit.heaps[0].clone()), MeshMaterial3d(kit.material.clone()), Transform::default(), Visibility::Hidden));
    }
}

/// Over the side they go, one for every few grams a basket has lost.
fn fall(play: Res<Play>, mut had: Local<Vec<(f32, f32)>>, mut drops: Query<(&mut Drop, &mut Transform, &mut Visibility)>, mut turn: Local<usize>) {
    let dt = play.fixed_dt.unwrap_or(play.frame_dt).min(0.1);
    let game = &play.game;
    for (mut d, mut t, mut seen) in &mut drops {
        if d.left <= 0.0 {
            continue;
        }
        d.left -= dt;
        d.vel.y -= 9.81 * dt;
        t.translation += d.vel * dt;
        if d.left <= 0.0 || t.translation.y < game.world.height(t.translation.x, t.translation.z) {
            d.left = 0.0;
            seen.set_if_neq(Visibility::Hidden);
        }
    }
    had.resize(game.berries.baskets.len(), (0.0, 0.0));
    for (b, (was, owing)) in game.berries.baskets.iter().zip(had.iter_mut()) {
        let it = &game.items[b.item];
        let lost = std::mem::replace(was, inside(it)) - inside(it);
        if it.carried || lost <= 0.0 {
            *owing = 0.0;
            continue;
        }
        *owing += lost / 0.012;
        while *owing >= 1.0 {
            *owing -= 1.0;
            let Some((mut d, mut t, mut seen)) = drops.iter_mut().find(|(d, ..)| d.left <= 0.0) else { break };
            *turn += 1;
            let out = Vec2::from_angle(luck(*turn) * TAU);
            let (pos, rot) = game.shown_pose(it.pos, it.rot, it.vel, it.ang);
            let from = pos + rot * Vec3::new(out.x * it.half.x * 0.9, it.half.y + 0.03, out.y * it.half.z * 0.9);
            *d = Drop { vel: it.vel + Vec3::new(out.x * 0.7, 0.8 + 0.6 * luck(*turn * 7), out.y * 0.7), left: 1.5 };
            *t = Transform::from_translation(from);
            seen.set_if_neq(Visibility::Visible);
        }
    }
}

fn carry(play: Res<Play>, mut mouth: Single<(&mut Transform, &mut Visibility), With<Mouthful>>) {
    let game = &play.game;
    let (t, visible) = &mut *mouth;
    if let tango_core::chompy::Task::Pour { kg, .. } = game.arm.chompy.task {
        let (pos, rot) = game.shown_rover();
        t.translation = pos + rot * game.arm.grip_local() - Vec3::Y * 0.02;
        t.scale = Vec3::splat((kg / MOUTHFUL).cbrt());
        visible.set_if_neq(Visibility::Visible);
    } else {
        visible.set_if_neq(Visibility::Hidden);
    }
}
