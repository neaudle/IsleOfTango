// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The cabbage patch (`tango_core::garden`): the beds and the dry-stone wall,
//! the open leaves round whatever is in the ground, and the kelp laid by it.
//! The cabbages are loose things and draw themselves (`things/kinds/cabbage.rs`).

use crate::rest::Settle;
use crate::scene::{paint, srgb};
use crate::village::Bag;
use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use std::f32::consts::TAU;
use tango_core::garden::{LASTS, PLANTS, SHARE};
use tango_core::world::Look;

/// The board off one wreck and another, soil, and stone with lichen on it.
const BOARDS: [u32; 3] = [0x8f8471, 0x7c715f, 0x9d917b];
const SOIL: [u32; 2] = [0x3f3024, 0x513f2f];
const STONES: [u32; 4] = [0x64645e, 0x74726a, 0x54554f, 0x7b7b66];
/// The dark between them.
const HEARTING: u32 = 0x2b2a26;
const LEAVES: [u32; 2] = [0x5c8d54, 0x74a25c];
/// Bull kelp: the blades by how long they have been out of the water, and the float.
const BLADES: [u32; 3] = [0x56501c, 0x454518, 0x5f4e1a];
pub(crate) const FLOAT: u32 = 0x8a6a24;

/// The leaves round one plant.
#[derive(Component)]
struct Ruff(usize);

/// The kelp laid at one share of a bed.
#[derive(Component)]
struct Mulch(usize);

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, setup).add_systems(Update, follow.in_set(crate::Stage::Show));
}

/// Wet, and lit from either side.
pub(crate) fn wet(materials: &mut Assets<StandardMaterial>, n: u32) -> Handle<StandardMaterial> {
    materials.add(StandardMaterial { base_color: srgb(BLADES[n as usize % 3]), perceptual_roughness: 0.55, reflectance: 0.3, double_sided: true, cull_mode: None, ..default() })
}

/// Blades of kelp in a heap that fills this box: ribbons with a wave down
/// each edge, one over another and none of them straight.
pub(crate) fn blades(half: Vec3, count: u32, seed: u32) -> Mesh {
    const STEPS: u32 = 14;
    let (mut at, mut up, mut uv, mut shade, mut tri) = (Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for n in 0..count {
        let r = |salt: f32| ((n as f32 * 12.9898 + seed as f32 * 7.23 + salt * 78.233).sin() * 43758.547).rem_euclid(1.0);
        let (turn, bend) = ((r(1.0) - 0.5) * 1.1 + if n % 3 == 0 { 0.9 } else { 0.0 }, (r(2.0) - 0.5) * 2.2);
        let wide = half.x.min(half.z) * (0.15 + 0.12 * r(3.0));
        // Some have dried paler than others.
        let tone = 0.45 + 0.75 * r(6.0);
        let layer = (n as f32 + 0.5) / count as f32;
        let from = Vec2::new((r(4.0) - 0.5) * half.x * 1.1, (r(5.0) - 0.5) * half.z * 0.5);
        let start = at.len() as u32;
        for k in 0..=STEPS {
            let t = k as f32 / STEPS as f32 * 2.0 - 1.0;
            let way = turn + bend * t * 0.5;
            let along = Vec2::new(way.sin(), way.cos());
            let mid = from + along * t * half.z * 0.95;
            let across = Vec2::new(along.y, -along.x);
            // Thick in the middle of the heap and down at the edges of it.
            let heap = (1.0 - (mid.x / half.x).powi(2) * 0.7 - (mid.y / half.z).powi(2) * 0.7).max(0.06);
            let y = -half.y + 2.0 * half.y * layer * heap;
            let taper = wide * (1.0 - t.abs().powi(3) * 0.75);
            // Down either edge and along the rib between them.
            for (side, u) in [(-1.0f32, 0.0f32), (0.0, 0.5), (1.0, 1.0)] {
                let frill = if side == 0.0 { 0.0 } else { 0.009 * (t * 12.0 + side * 1.3 + n as f32).sin() - 0.004 };
                let p = mid + across * side * taper;
                at.push([p.x.clamp(-half.x, half.x), (y + frill).clamp(-half.y, half.y), p.y.clamp(-half.z, half.z)]);
                let roll = side * 0.55 + frill * 40.0 * side;
                up.push(Vec3::new(across.x * roll, 1.0, across.y * roll).normalize().to_array());
                let c = tone * if side == 0.0 { 0.62 } else { 1.0 };
                shade.push([c, c, c, 1.0]);
                uv.push([u, t]);
            }
            if k > 0 {
                let i = start + k * 3;
                for j in [i, i + 1] {
                    tri.extend([j - 3, j, j - 2, j - 2, j, j + 1]);
                }
            }
        }
    }
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, at)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, up)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, shade)
        .with_inserted_indices(Indices::U32(tri))
}

/// A stone off the hill, two across: blunt, no two the same, and flat enough
/// to be built with.
fn fieldstone(seed: usize) -> Mesh {
    let mut stone = Sphere::new(1.0).mesh().ico(2).expect("a small ball");
    let k = seed as f32;
    if let Some(bevy::mesh::VertexAttributeValues::Float32x3(points)) = stone.attribute_mut(Mesh::ATTRIBUTE_POSITION) {
        for p in points {
            let v = Vec3::from_array(*p);
            // Half way from a ball to a block.
            let blunt = (v.x.powi(4) + v.y.powi(4) + v.z.powi(4)).powf(-0.25);
            let lump = 1.0 + 0.09 * (v.x * 3.1 + k * 1.7).sin() + 0.08 * (v.y * 2.7 + v.z * 2.3 + k * 2.9).sin();
            *p = (v * blunt * lump).to_array();
        }
    }
    stone.with_duplicated_vertices().with_computed_flat_normals()
}

/// The open leaves of a cabbage with a heart one across: broad, cupped and
/// lying back on the soil.
fn ruff(inner: bool) -> Mesh {
    let mut all: Option<Mesh> = None;
    let count = if inner { 5 } else { 7 };
    for k in 0..count {
        let round = Quat::from_rotation_y((k as f32 + if inner { 0.5 } else { 0.1 * (k % 2) as f32 }) * TAU / count as f32);
        let (lean, out, long) = if inner { (0.75, 0.62, 0.62) } else { (0.3 + 0.12 * (k % 3) as f32, 1.05, 0.8) };
        let lie = round * Quat::from_rotation_x(-lean);
        let at = round * Vec3::Z * out + Vec3::Y * (0.12 + lean * 0.45);
        let mut leaf = Sphere::new(1.0).mesh().ico(3).expect("a small ball");
        // A shallow dish with a wavy rim.
        if let Some(bevy::mesh::VertexAttributeValues::Float32x3(points)) = leaf.attribute_mut(Mesh::ATTRIBUTE_POSITION) {
            for p in points {
                let far = Vec2::new(p[0], p[2]).length();
                let wave = (p[2].atan2(p[0]) * 7.0).sin() * 0.09 * far * far;
                *p = [p[0] * 0.62, p[1] * 0.045 + 0.24 * far * far + wave, p[2] * long];
            }
        }
        let leaf = leaf.with_duplicated_vertices().with_computed_flat_normals().transformed_by(Transform::from_translation(at).with_rotation(lie));
        match &mut all {
            Some(mesh) => mesh.merge(&leaf).expect("leaves are all alike"),
            None => all = Some(leaf),
        }
    }
    all.expect("some leaves")
}

fn setup(mut commands: Commands, play: Res<crate::Play>, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>) {
    let world = &play.game.world;
    let Some(site) = play.game.garden.site.clone() else { return };
    let boards = BOARDS.map(|hex| paint(&mut materials, hex, 0.95));
    let soil = SOIL.map(|hex| paint(&mut materials, hex, 1.0));
    let stones = STONES.map(|hex| paint(&mut materials, hex, 0.95));
    let hearting = paint(&mut materials, HEARTING, 1.0);
    for (b, ob) in world.obstacles.iter().filter(|o| matches!(o.look, Look::Bed | Look::Drystone)).enumerate() {
        let h = ob.half;
        let r = |k: usize, salt: u32| world.scatter(b as i32 * 97 + k as i32, 11, 1400 + salt);
        let mut bag = Bag::default();
        if ob.look == Look::Bed {
            // Boards on edge, pegged at the corners, a finger above the soil.
            for (n, side) in [-1.0, 1.0].into_iter().enumerate() {
                bag.block(&boards[n], Vec3::new(h.x * 2.0 + 0.05, h.y * 2.0 + 0.025, 0.035), Vec3::new(0.0, 0.0125, side * h.z));
                bag.block(&boards[2 - n], Vec3::new(0.035, h.y * 2.0 + 0.02, h.z * 2.0), Vec3::new(side * h.x, 0.01, 0.0));
                for z in [-1.0, 1.0] {
                    bag.block(&boards[1], Vec3::new(0.055, h.y * 2.0 + 0.09, 0.055), Vec3::new(side * (h.x + 0.03), 0.04, z * (h.z + 0.03)));
                }
            }
            bag.block(&soil[0], Vec3::new(h.x * 2.0 - 0.02, h.y * 2.0, h.z * 2.0 - 0.02), Vec3::new(0.0, -0.008, 0.0));
            for k in 0..70 {
                let at = Transform::from_xyz((r(k, 0) * 2.0 - 1.0) * (h.x - 0.05), h.y - 0.008, (r(k, 1) * 2.0 - 1.0) * (h.z - 0.05));
                let size = 0.018 + 0.035 * r(k, 2) * r(k, 2);
                bag.add(&soil[1 - k % 2], Sphere::new(size).mesh().ico(1).expect("a small ball"), at.with_scale(Vec3::new(1.3, 0.55, 1.0)));
            }
        } else {
            // Whichever way it runs, laid out along x.
            let along = h.x > h.z;
            let (long, thick) = if along { (h.x, h.z) } else { (h.z, h.x) };
            let turn = if along { Quat::IDENTITY } else { Quat::from_rotation_y(std::f32::consts::FRAC_PI_2) };
            let course = 0.17;
            let rows = (h.y * 2.0 / course) as usize;
            bag.turned(&hearting, Vec3::new(long * 2.0 - 0.06, h.y * 2.0 - 0.12, thick * 1.5), Transform::from_xyz(0.0, -0.06, 0.0).with_rotation(turn));
            let mut k = 0;
            for row in 0..rows {
                // The top course is the big ones, set on edge.
                let cope = row == 0;
                let mut x = -long + 0.02 * r(row, 3);
                while x < long - 0.05 {
                    k += 1;
                    let wide = if cope { 0.09 + 0.07 * r(k, 4) } else { 0.12 + 0.2 * r(k, 4) };
                    let tall = course * if cope { 0.62 } else { 0.54 + 0.12 * r(k, 5) };
                    let batter = thick * (0.93 + 0.12 * row as f32 / rows as f32);
                    let y = h.y - course * (row as f32 + 0.5);
                    let shape = Vec3::new(wide * 0.56, tall, batter * (0.9 + 0.22 * r(k, 6)));
                    let lie = turn * Quat::from_euler(EulerRot::YXZ, 0.25 * (r(k, 7) - 0.5), 0.12 * (r(k, 8) - 0.5), if cope { 0.3 } else { 0.16 } * (r(k, 9) - 0.5));
                    bag.add(&stones[(r(k, 10) * 3.99) as usize], fieldstone(k + b * 31), Transform::from_translation(turn * Vec3::new((x + wide * 0.5).min(long - 0.03), y, 0.0)).with_rotation(lie).with_scale(shape));
                    x += wide;
                }
            }
        }
        let root = commands.spawn((Transform::from_translation(ob.centre).with_rotation(Quat::from_rotation_y(ob.yaw)), Visibility::Visible)).id();
        bag.spawn(&mut commands, &mut meshes, root);
    }
    let leaf = LEAVES.map(|hex| materials.add(StandardMaterial { base_color: srgb(hex), perceptual_roughness: 0.7, double_sided: true, cull_mode: None, ..default() }));
    let ruffs = [ruff(false), ruff(true)].map(|m| meshes.add(m));
    for (k, &place) in site.places.iter().enumerate().take(PLANTS) {
        let turned = Transform::from_translation(place).with_rotation(Quat::from_rotation_y(k as f32 * 1.7));
        let root = commands.spawn((Ruff(k), turned, Visibility::Hidden)).id();
        for (mesh, green) in ruffs.iter().zip(&leaf) {
            commands.spawn((Mesh3d(mesh.clone()), MeshMaterial3d(green.clone()), Transform::IDENTITY, ChildOf(root)));
        }
    }
    let half = Vec3::new(0.56, 0.035, 0.27);
    for (k, put) in site.feeds.iter().enumerate() {
        let at = Transform::from_translation(put.at.with_y(site.places[k * SHARE].y)).with_rotation(put.lie);
        let paint = wet(&mut materials, k as u32);
        let root = commands.spawn((Mulch(k), at, Visibility::Hidden)).id();
        commands.spawn((Mesh3d(meshes.add(blades(half, 26, k as u32 + 40))), MeshMaterial3d(paint), Transform::from_xyz(0.0, half.y * 0.8, 0.0), ChildOf(root)));
    }
}

/// As big as what they are round, and as thick as there is good left in it.
fn follow(play: Res<crate::Play>, mut ruffs: Query<(&Ruff, &mut Transform, &mut Visibility), Without<Mulch>>, mut mulches: Query<(&Mulch, &mut Transform, &mut Visibility), Without<Ruff>>) {
    let plants = &play.game.garden.plants;
    for (Ruff(k), mut at, mut seen) in &mut ruffs {
        let Some(plant) = plants.get(*k) else { continue };
        seen.set_if_neq(if plant.item.is_some() { Visibility::Visible } else { Visibility::Hidden });
        // It is all leaves to begin with, and the heart fills it.
        let scale = Vec3::splat(0.03 + plant.size * 0.95);
        let to = Transform { scale, ..*at };
        at.settle(to);
    }
    for (Mulch(k), mut at, mut seen) in &mut mulches {
        let feed = plants.iter().skip(k * SHARE).take(SHARE).map(|p| p.feed).fold(0.0, f32::max);
        seen.set_if_neq(if feed > 0.0 { Visibility::Visible } else { Visibility::Hidden });
        let scale = Vec3::new(1.0, (feed / LASTS).clamp(0.12, 1.5), 1.0);
        let to = Transform { scale, ..*at };
        at.settle(to);
    }
}
