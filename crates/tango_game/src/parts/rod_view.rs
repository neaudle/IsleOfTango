// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Fishing rods (`tango_core::fishing`): the rod as far over as it is pulled,
//! the line, and the float or the swirl where something has it. There are a
//! few of them made, for whoever is nearest to the camera.

use crate::rest::Settle;
use crate::scene::{paint, srgb};
use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use tango_core::fishing::{BENDS, Stage};

/// How many there are to go round, and how far off one is worth drawing, m.
const RODS: usize = 14;
const FAR: f32 = 260.0;
const THREAD: usize = 10;
/// At the hand and at the tip, m.
const THICK: (f32, f32) = (0.016, 0.004);

/// Which rod this is a piece of.
#[derive(Component, Clone, Copy)]
struct Piece(usize, Of);

#[derive(Clone, Copy, PartialEq)]
enum Of {
    Joint(usize),
    Grip,
    Reel,
    Line(usize),
    Float,
    /// Rings going out over the water, one after another.
    Ring(usize),
}

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, setup).add_systems(Update, draw.in_set(crate::Stage::Surroundings));
}

/// Red above the water and white below, on a stalk.
fn bob() -> [(Mesh, u32); 3] {
    [
        (Mesh::from(Sphere::new(0.05)).transformed_by(Transform::from_xyz(0.0, 0.035, 0.0)), 0xd8432e),
        (Mesh::from(Sphere::new(0.0505)).transformed_by(Transform::from_xyz(0.0, 0.012, 0.0).with_scale(Vec3::new(0.98, 0.8, 0.98))), 0xf3ead6),
        (Mesh::from(Cylinder::new(0.007, 0.12)).transformed_by(Transform::from_xyz(0.0, 0.12, 0.0)), 0xf0b63c),
    ]
}

fn setup(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>) {
    let stick = meshes.add(Cylinder::new(1.0, 1.0).mesh().resolution(8));
    let ring = meshes.add(Annulus::new(0.93, 1.0).mesh().resolution(40));
    let cane = [0x7a4a26, 0x3c4b46, 0x8c6a34].map(|hex| paint(&mut materials, hex, 0.45));
    let (cork, steel) = (paint(&mut materials, 0xc59a68, 0.9), paint(&mut materials, 0x9aa0a2, 0.35));
    let line = materials.add(StandardMaterial { base_color: srgb(0xf1f0e6), perceptual_roughness: 1.0, reflectance: 0.0, ..default() });
    // Drawn after the sea, which can be seen through as well.
    let foam = materials.add(StandardMaterial { base_color: srgb(0xeef6f4).with_alpha(0.5), alpha_mode: AlphaMode::Blend, depth_bias: 40.0, perceptual_roughness: 1.0, reflectance: 0.0, double_sided: true, cull_mode: None, ..default() });
    let float = bob().map(|(mesh, hex)| (meshes.add(mesh), paint(&mut materials, hex, 0.4)));
    for n in 0..RODS {
        let mut spawn = |of: Of, mesh: &Handle<Mesh>, material: &Handle<StandardMaterial>, shadow: bool| {
            let mut e = commands.spawn((Piece(n, of), Mesh3d(mesh.clone()), MeshMaterial3d(material.clone()), Transform::IDENTITY, Visibility::Hidden));
            if !shadow {
                e.insert(NotShadowCaster);
            }
        };
        for k in 0..BENDS {
            spawn(Of::Joint(k), &stick, &cane[n % cane.len()], true);
        }
        spawn(Of::Grip, &stick, &cork, true);
        spawn(Of::Reel, &stick, &steel, true);
        for k in 0..THREAD {
            spawn(Of::Line(k), &stick, &line, false);
        }
        for k in 0..2 {
            spawn(Of::Ring(k), &ring, &foam, false);
        }
        let root = commands.spawn((Piece(n, Of::Float), Transform::IDENTITY, Visibility::Hidden)).id();
        for (mesh, material) in &float {
            commands.spawn((Mesh3d(mesh.clone()), MeshMaterial3d(material.clone()), Transform::IDENTITY, ChildOf(root)));
        }
    }
}

/// A stick from one point to another.
fn between(a: Vec3, b: Vec3, thick: f32) -> Transform {
    let d = b - a;
    Transform { translation: (a + b) * 0.5, rotation: Quat::from_rotation_arc(Vec3::Y, d.normalize_or(Vec3::Y)), scale: Vec3::new(thick, d.length().max(1e-4), thick) }
}

/// Down the line, this far from the tip to the end of it. Slack, it hangs, but not into the water.
fn thread(tip: Vec3, end: Vec3, slack: f32, k: usize) -> Vec3 {
    let s = k as f32 / THREAD as f32;
    let mut p = tip.lerp(end, s);
    p.y -= slack * 4.0 * s * (1.0 - s) * tip.distance(end) * 0.12;
    p.y = p.y.max(end.y.min(tip.y));
    p
}

fn draw(play: Res<crate::Play>, time: Res<Time>, mut clock: Local<f32>, eye: Single<(&Transform, &Projection), (With<crate::MainCam>, Without<Piece>)>, mut pieces: Query<(&Piece, &mut Transform, &mut Visibility)>) {
    if !play.paused && !play.waiting {
        *clock += play.fixed_dt.unwrap_or(time.delta_secs()).min(0.1);
    }
    let (game, (eye, lens)) = (&play.game, *eye);
    let mut near: Vec<(f32, usize)> = game.people.iter().enumerate().filter(|(_, p)| p.rod.is_some() && p.outdoors()).map(|(i, p)| (p.pos.distance(eye.translation), i)).filter(|n| n.0 < FAR).collect();
    near.sort_by(|a, b| a.0.total_cmp(&b.0));
    // Whoever has one keeps the same one from frame to frame, near enough: they are all alike.
    let held: Vec<_> = near.iter().take(RODS).filter_map(|&(_, i)| {
        let p = &game.people[i];
        Some((i, p.rod?, p.holds_rod(&game.shown_person(p))?))
    }).collect();
    let fov = if let Projection::Perspective(lens) = lens { lens.fov } else { 1.0 };
    for (&Piece(n, of), mut at, mut seen) in &mut pieces {
        let Some((who, rod, hold)) = held.get(n) else {
            seen.set_if_neq(Visibility::Hidden);
            continue;
        };
        let t = *clock + *who as f32 * 1.3;
        let tip = hold.along[BENDS];
        // The hook is in its lip.
        let fish = rod.item.and_then(|i| game.items.get(i)).map(|it| it.pos - it.rot * Vec3::Z * it.half.z);
        let bobs = rod.stage == Stage::Waiting;
        let mut end = fish.unwrap_or(rod.end);
        if bobs {
            end.y += 0.022 * (t * 1.9).sin() + 0.012 * (t * 3.1).sin();
        }
        if rod.fights() {
            end.y -= 0.08;
        }
        let out = !hold.slung;
        // Never thinner than can be made out from here.
        let fine = |p: Vec3| (p.distance(eye.translation) * fov * 0.00055).clamp(0.0016, 0.02);
        let to = match of {
            Of::Joint(k) => {
                let (a, b) = (hold.along[k], hold.along[k + 1]);
                let thick = THICK.0 + (THICK.1 - THICK.0) * k as f32 / (BENDS - 1) as f32;
                let thick = thick.max(fine(a) * 1.3);
                Some(between(a, b + (b - a) * 0.02, thick))
            }
            Of::Grip => {
                let way = (hold.along[1] - hold.along[0]).normalize_or(Vec3::Y);
                Some(between(hold.along[0] - way * 0.03, hold.along[0] + way * 0.3, 0.022))
            }
            Of::Reel => {
                let way = (hold.along[1] - hold.along[0]).normalize_or(Vec3::Y);
                let across = way.cross(Vec3::Y).normalize_or(Vec3::X);
                let under = across.cross(way) * if way.y.abs() < 0.99 { 1.0 } else { 0.0 };
                let mid = hold.along[0] + way * 0.34 - under * 0.055;
                Some(between(mid - across * 0.026, mid + across * 0.026, 0.045))
            }
            Of::Line(k) => out.then(|| {
                let slack = match rod.stage {
                    Stage::Playing | Stage::Landing => 0.0,
                    Stage::Casting => 0.25,
                    Stage::Lost => 1.2,
                    _ => 0.7,
                };
                let (a, b) = (thread(tip, end, slack, k), thread(tip, end, slack, k + 1));
                between(a, b, fine(a))
            }),
            Of::Float => (out && !rod.fights() && fish.is_none()).then(|| {
                let lean = if bobs { Quat::from_rotation_x(0.2 * (t * 1.3).sin()) * Quat::from_rotation_z(0.2 * (t * 1.7).cos()) } else { Quat::IDENTITY };
                // Far off it is all there is to look at.
                let big = (end.distance(eye.translation) * fov / 22.0).clamp(1.0, 2.2);
                Transform::from_translation(end).with_rotation(lean).with_scale(Vec3::splat(big))
            }),
            Of::Ring(k) => {
                // One spreads as it goes in, and they keep coming while it is fought over.
                let since = match rod.stage {
                    Stage::Waiting => rod.t - 0.35 * k as f32,
                    Stage::Playing => (rod.t + 0.45 * k as f32).rem_euclid(0.9),
                    Stage::Landing | Stage::Lost => rod.t - 0.2 * k as f32,
                    _ => -1.0,
                };
                let from = game.world.water_level(rod.end.x, rod.end.z) + 0.03;
                (0.0..1.8).contains(&since).then(|| {
                    let size = 0.12 + since * if rod.fights() { 1.1 } else { 0.7 };
                    // Thin as it goes: flat on the water, and no thicker than it was.
                    Transform::from_xyz(rod.end.x, from, rod.end.z).with_rotation(Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2)).with_scale(Vec3::splat(size))
                })
            }
        };
        seen.set_if_neq(if to.is_some() { Visibility::Visible } else { Visibility::Hidden });
        if let Some(to) = to {
            at.settle(to);
        }
    }
}
