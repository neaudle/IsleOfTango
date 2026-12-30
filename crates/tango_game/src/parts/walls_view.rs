// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Holes in board walls and the patches over them, drawn from the game's
//! own list: planks broken off at different heights with the dark inside
//! showing, what came out of the wall lying in front of it, and new boards
//! nailed across one at a time, pale at first and greying with the weeks.

use crate::scene::srgb;
use bevy::prelude::*;
use tango_core::game::DAY;
use tango_core::walls::{Fix, Hole, GAP};

#[derive(Component)]
pub struct HoleView;

/// Planks across one gap.
const PLANKS: usize = 5;
/// Boards in a patch.
const BOARDS: usize = tango_core::walls::PATCH;
/// Days for new wood to go as grey as the rest.
const GREYS: f32 = 14.0;

fn rand01(a: i32, b: i32, salt: u32) -> f32 {
    let mut n = (a as u32).wrapping_mul(374_761_393) ^ (b as u32).wrapping_mul(668_265_263) ^ salt.wrapping_mul(2_246_822_519);
    n = (n ^ (n >> 13)).wrapping_mul(1_274_126_177);
    ((n ^ (n >> 16)) & 0xffff) as f32 / 65535.0
}

/// How many boards of a patch are up, with the one that is being nailed.
fn nailed(hole: &Hole) -> usize {
    match hole.fix {
        Fix::Mended { .. } => BOARDS,
        _ => (hole.progress * BOARDS as f32 - 0.001).ceil().max(0.0) as usize,
    }
}

fn blend(a: u32, b: u32, t: f32) -> Color {
    let c = |hex: u32| [(hex >> 16) as u8, (hex >> 8) as u8, hex as u8].map(|c| c as f32 / 255.0);
    let (a, b) = (c(a), c(b));
    Color::srgb(a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t)
}

pub fn plugin(app: &mut App) {
    app.add_systems(Update, sync.in_set(crate::Stage::Show));
}

fn sync(
    play: Res<crate::Play>,
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    old: Query<Entity, With<HoleView>>,
    mut last: Local<Option<Vec<(usize, u8, i32, usize, bool, u32)>>>,
    mut cube: Local<Option<Handle<Mesh>>>,
) {
    let game = &play.game;
    let day = (game.clock / DAY) as f32;
    let age = |hole: &Hole| if let Fix::Mended { t } = hole.fix { (day - (t / DAY) as f32).max(0.0) } else { 0.0 };
    let now: Vec<_> = game.holes.iter().map(|h| (h.ob, h.face, (h.along * 100.0) as i32, nailed(h), h.open(), age(h).min(GREYS) as u32)).collect();
    if last.as_ref() == Some(&now) {
        return;
    }
    *last = Some(now);
    for e in &old {
        commands.entity(e).despawn();
    }
    let cube = cube.get_or_insert_with(|| meshes.add(Cuboid::new(1.0, 1.0, 1.0))).clone();
    let dark = materials.add(StandardMaterial { base_color: srgb(0x100e0c), perceptual_roughness: 1.0, reflectance: 0.0, ..default() });
    let split = materials.add(StandardMaterial { base_color: srgb(0xc7ab7e), perceptual_roughness: 0.95, ..default() });
    let nail = materials.add(StandardMaterial { base_color: srgb(0x2a2c2e), perceptual_roughness: 0.6, ..default() });
    for (n, hole) in game.holes.iter().enumerate() {
        let Some(ob) = game.world.obstacles.get(hole.ob) else {
            continue;
        };
        let (out, _) = hole.facing(ob);
        let sill = hole.sill(ob);
        // The wall's own frame: x along it, y up, z out of it.
        let along = Vec3::Y.cross(out);
        let root = commands
            .spawn((HoleView, Transform::from_translation(sill).with_rotation(Quat::from_mat3(&Mat3::from_cols(along, Vec3::Y, out))), Visibility::Visible))
            .id();
        let mut piece = |material: &Handle<StandardMaterial>, size: Vec3, at: Transform| {
            commands.spawn((ChildOf(root), Mesh3d(cube.clone()), MeshMaterial3d(material.clone()), at.with_scale(size)));
        };
        let r = |k: usize, salt: u32| rand01(hole.ob as i32 * 31 + hole.face as i32, k as i32 + hole.times as i32 * 17, salt);
        let wide = GAP.x / PLANKS as f32;
        // The paint the village gave this building's boards, gone thin.
        let paint = crate::village::plank_paint(&game.world, ob);
        let old_board = materials.add(StandardMaterial { base_color: blend(paint, 0x8f897c, 0.35), perceptual_roughness: 0.95, ..default() });
        // Each plank snapped at its own height: the middle ones highest.
        for k in 0..PLANKS {
            let x = (k as f32 + 0.5) * wide - GAP.x * 0.5;
            let middle = 1.0 - ((k as f32 - (PLANKS - 1) as f32 * 0.5).abs() / PLANKS as f32);
            let top = GAP.y * (0.5 + 0.5 * middle) * (0.82 + 0.18 * r(k, 1));
            piece(&dark, Vec3::new(wide - 0.012, top + 0.1, 0.012), Transform::from_xyz(x, top * 0.5 - 0.05, 0.004));
            // The pale split ends of what is left above: two splinters a plank.
            for j in 0..2 {
                let s = k * 2 + j;
                let (w, tall) = (wide * (0.14 + 0.2 * r(s, 2)), 0.05 + 0.12 * r(s, 3));
                let dx = (j as f32 - 0.5) * wide * 0.5 + (r(s, 4) - 0.5) * wide * 0.2;
                piece(&split, Vec3::new(w, tall, 0.014), Transform::from_xyz(x + dx, top + tall * 0.3, 0.006).with_rotation(Quat::from_rotation_z((r(s, 5) - 0.5) * 0.3)));
            }
        }
        if hole.open() {
            // What came out of the wall, lying where it fell.
            for k in 0..3 {
                let (x, z) = ((r(k, 6) - 0.5) * 1.1, 0.25 + 0.5 * r(k, 7) + 0.25 * k as f32);
                let p = sill + along * x + out * z;
                let y = game.world.height(p.x, p.z) - sill.y + 0.02;
                let long = 0.22 + 0.24 * r(k, 8);
                let turn = Quat::from_rotation_y(r(k, 9) * 3.0);
                piece(&old_board, Vec3::new(wide - 0.03, 0.02, long), Transform::from_xyz(x, y, z).with_rotation(turn));
                piece(&split, Vec3::new(wide - 0.04, 0.021, 0.035), Transform::from_translation(Vec3::new(x, y, z) + turn * Vec3::Z * long * 0.5).with_rotation(turn));
            }
        }
        // New boards nailed across, bottom one first.
        let fresh = materials.add(StandardMaterial { base_color: blend(0xdcbf8c, 0x9a917f, (age(hole) / GREYS).min(1.0)), perceptual_roughness: 0.9, ..default() });
        for k in 0..nailed(hole) {
            let y = 0.11 + k as f32 * 0.2;
            let (x, tilt) = ((r(k, 10) - 0.5) * 0.08, (r(k, 11) - 0.5) * 0.09);
            let at = Transform::from_xyz(x, y, 0.024).with_rotation(Quat::from_rotation_z(tilt));
            piece(&fresh, Vec3::new(GAP.x + 0.2, 0.185, 0.024), at);
            for end in [-1.0, 1.0] {
                for row in [-0.045, 0.045] {
                    piece(&nail, Vec3::new(0.014, 0.014, 0.006), Transform::from_translation(at.translation + at.rotation * Vec3::new(end * (GAP.x * 0.5 + 0.05), row, 0.013)));
                }
            }
        }
        let _ = n;
    }
}
