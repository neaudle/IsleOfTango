// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The trees. The world's own obstacle is only the trunk, as tall as the
//! tree: a rover can drive in under the boughs, and what stops it is what
//! it can see. Gathered up by the square like the rocks in `wild.rs`.

use crate::wild::{Ball, CHUNK, ball, blend, hex, lin};
use bevy::asset::RenderAssetUsages;
use bevy::mesh::PrimitiveTopology;
use bevy::prelude::*;
use std::collections::HashMap;
use std::f32::consts::TAU;
use tango_core::world::{Look, Obstacle, World};

/// How far over a tree has been blown for each metre up it.
const LEAN: f32 = 0.045;

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, setup);
}

/// One square's trees.
#[derive(Default)]
struct Batch {
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    colours: Vec<[f32; 4]>,
}

/// One corner after another, each with a colour and a light of its own.
fn corner(batch: &mut Batch, at: Vec3, normal: Vec3, colour: [f32; 3]) {
    batch.positions.push(at.to_array());
    batch.normals.push(normal.normalize_or(Vec3::Y).to_array());
    batch.colours.push(lin(colour));
}

/// A tapering five-sided stem.
fn stem(batch: &mut Batch, foot: Vec3, top: Vec3, wide: f32, bark: [f32; 3]) {
    let round = |k: i32| Vec3::new((k as f32 / 5.0 * TAU).cos(), 0.0, (k as f32 / 5.0 * TAU).sin());
    for k in 0..5 {
        let (a, b) = (round(k), round(k + 1));
        for (at, normal) in [(foot + a * wide, a), (top + a * wide * 0.25, a), (foot + b * wide, b), (foot + b * wide, b), (top + a * wide * 0.25, a), (top + b * wide * 0.25, b)] {
            corner(batch, at, normal, bark);
        }
    }
}

/// Whorls of drooping boughs, shorter to windward.
fn spruce(batch: &mut Batch, world: &World, id: i32, ob: &Obstacle) {
    let r = |k: i32, salt: u32| world.scatter(k, id, salt);
    let tall = ob.half.y * 2.0;
    let foot = ob.centre - Vec3::Y * ob.half.y;
    let along = |y: f32| foot + Vec3::new(y * LEAN, y, 0.0);
    stem(batch, foot, along(tall * 0.95), ob.half.x * 1.1, blend(hex(0x4e4138), hex(0x74685c), r(0, 270)));
    let needles = blend(hex(0x1b2a20), hex(0x2f3f26), ob.tint as f32 / 255.0);
    let whorls = 7 + (tall * 0.3) as i32;
    for w in 0..whorls {
        let u = (w as f32 + 0.5 * r(w, 271)) / whorls as f32;
        // Clear below for as high as an islander walks, on a grown tree.
        let y = tall * (0.17 + 0.8 * u);
        let reach = tall * 0.23 * (1.0 - u).powf(0.8) + 0.1;
        let boughs = if u < 0.6 { 8 } else { 6 };
        for k in 0..boughs {
            let n = w * 16 + k;
            let a = ob.yaw + w as f32 * 2.4 + (k as f32 + 0.5 * r(n, 272)) / boughs as f32 * TAU;
            let (out, side) = (Vec3::new(a.cos(), 0.0, a.sin()), Vec3::new(-a.sin(), 0.0, a.cos()));
            let far = reach * (0.78 + 0.4 * r(n, 273)) * (1.0 + 0.3 * out.x);
            let from = along(y + far * 0.18);
            let tip = along(y) + out * far - Vec3::Y * far * (0.28 + 0.2 * r(n, 274));
            let mid = along(y) + out * far * 0.58 - Vec3::Y * far * 0.02;
            let dark = needles.map(|v| v * (0.5 + 0.15 * r(n, 275)));
            // This year's growth is the lighter for being at the end.
            let new = blend(needles, hex(0x56663a), 0.15 + 0.5 * r(n, 276));
            let light = |out: Vec3| out * 0.75 + Vec3::Y * 0.8;
            for sign in [-1.0, 1.0] {
                let edge = mid + side * sign * far * 0.36 - Vec3::Y * far * 0.13;
                corner(batch, from, light(out), dark);
                corner(batch, edge, light(out + side * sign * 0.8), needles);
                corner(batch, tip, light(out), new);
            }
        }
    }
    // The leader.
    let (a, b) = (along(tall * 0.9), along(tall));
    for side in [Vec3::X, Vec3::Z] {
        for (at, c) in [(a - side * 0.09, needles), (a + side * 0.09, needles), (b, hex(0x4b5a35))] {
            corner(batch, at, Vec3::Y + side, c);
        }
    }
}

/// Several crooked stems from one root, with the leaf held up in clumps.
fn alder(batch: &mut Batch, world: &World, id: i32, ob: &Obstacle, shape: &Ball) {
    let r = |k: i32, salt: u32| world.scatter(k, id, salt);
    let tall = ob.half.y * 2.0;
    let foot = ob.centre - Vec3::Y * ob.half.y;
    let bark = blend(hex(0x77716a), hex(0xa09a8e), r(0, 280));
    let leaf = blend(hex(0x37492a), hex(0x566636), ob.tint as f32 / 255.0);
    for s in 0..3 {
        let a = ob.yaw + (s as f32 + 0.6 * r(s, 281)) / 3.0 * TAU;
        let out = Vec3::new(a.cos(), 0.0, a.sin()) * tall * (0.14 + 0.1 * r(s, 282));
        let high = tall * (0.66 + 0.2 * r(s, 283));
        let fork = foot + out * 0.45 + Vec3::Y * high * 0.5 + Vec3::X * high * LEAN;
        let top = foot + out + Vec3::Y * high + Vec3::X * high * LEAN * 2.5;
        stem(batch, foot, fork, ob.half.x * 0.9, bark);
        stem(batch, fork, top, ob.half.x * 0.5, bark);
        for (l, (middle, size)) in [(top, 0.25), (fork.lerp(top, 0.45) + out * 0.5, 0.19)].into_iter().enumerate() {
            let n = (s * 2 + l as i32) * 100;
            let size = tall * size * (0.85 + 0.3 * r(n, 284));
            let points: Vec<Vec3> = shape.points.iter().enumerate().map(|(k, v)| *v * (0.72 + 0.56 * r(n + k as i32, 285))).collect();
            for (k, face) in shape.faces.iter().enumerate() {
                let vary = 0.84 + 0.3 * r(n + k as i32, 286);
                for v in face.map(|i| points[i]) {
                    // Dark up inside, and bright where the sky gets at it.
                    let lit = 0.72 + 0.34 * v.y;
                    corner(batch, middle + v * size * Vec3::new(1.1, 0.72, 1.1), v + Vec3::Y * 0.35, leaf.map(|c| c * vary * lit));
                }
            }
        }
    }
}

fn setup(mut commands: Commands, world: Res<crate::Island>, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>) {
    let world = &world.0;
    let shape = ball(false);
    let mut squares: HashMap<(i32, i32), Batch> = HashMap::new();
    for (id, ob) in world.obstacles.iter().enumerate().filter(|(_, ob)| matches!(ob.look, Look::Spruce | Look::Alder)) {
        let batch = squares.entry(((ob.centre.x / CHUNK) as i32, (ob.centre.z / CHUNK) as i32)).or_default();
        if ob.look == Look::Spruce {
            spruce(batch, world, id as i32, ob);
        } else {
            alder(batch, world, id as i32, ob, &shape);
        }
    }
    let material = materials.add(StandardMaterial { base_color: Color::WHITE, perceptual_roughness: 0.95, reflectance: 0.08, cull_mode: None, ..default() });
    for (_, batch) in squares {
        let mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, batch.positions)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, batch.normals)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, batch.colours);
        commands.spawn((Mesh3d(meshes.add(mesh)),MeshMaterial3d(material.clone()), Transform::IDENTITY));
    }
}
