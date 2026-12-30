// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The crates with something to be swapped on them (`tango_core::swaps`), and
//! the slates behind. There is a chalk drawing for each thing that is wanted,
//! and it goes when the thing has come. A clean slate has a face on it.

use crate::scene::srgb;
use crate::village::{Bag, Kit};
use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use std::f32::consts::TAU;
use tango_core::cargo::ItemKind;
use tango_core::world::Look;

/// Fish-box boards, one paint to a household, and the timber behind.
const BOX: [u32; 4] = [0x3f7f86, 0xb5523a, 0xd1a03a, 0x5b7a4c];
const BATTEN: u32 = 0xa89878;
const DARK: u32 = 0x2b2824;
const FRAME: u32 = 0x8a7658;
const SLATE: u32 = 0x252c2e;
const CHALK: u32 = 0xf3efe2;

/// Half the size of the slate, how high the middle of it is over the top of
/// the crate, and how far back it leans.
const HALF: Vec2 = Vec2::new(0.5, 0.31);
const UP: f32 = 0.52;
const LEANS: f32 = -0.16;
/// How far it is behind the middle of the crate, m.
const BEHIND: f32 = -0.33;

/// What a slate shows: which swap, and which thing it wants, or the face.
#[derive(Component)]
struct Chalk(usize, Option<usize>);

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, setup).add_systems(Update, rub_out.in_set(crate::Stage::Show));
}

/// So many of a thing, as a driver would write it on the map.
pub(crate) fn called(kind: ItemKind, count: usize) -> String {
    let (one, more) = match kind {
        ItemKind::Driftwood => ("wood", "wood"),
        ItemKind::Cabbage => ("cabbage", "cabbages"),
        ItemKind::Plank => ("board", "boards"),
        _ => (kind.name(), kind.name()),
    };
    format!("{count} {}", if count == 1 { one } else { more })
}

type Lines = Vec<Vec<Vec2>>;

fn ring(at: Vec2, size: Vec2, from: f32, to: f32) -> Vec<Vec2> {
    (0..=18).map(|k| at + size * Vec2::from_angle((from + (to - from) * k as f32 / 18.0) * TAU)).collect()
}

/// A thing as somebody would draw it with one bit of chalk, about one across.
fn drawing(kind: ItemKind) -> Lines {
    let v = |all: &[(f32, f32)]| all.iter().map(|&p| Vec2::from(p)).collect::<Vec<_>>();
    match kind {
        // A log: the sawn end with its rings, and the bark going away from it.
        ItemKind::Driftwood => vec![
            ring(Vec2::new(-0.3, -0.12), Vec2::new(0.16, 0.2), 0.0, 1.0),
            ring(Vec2::new(-0.3, -0.12), Vec2::new(0.07, 0.09), 0.0, 1.0),
            v(&[(-0.27, 0.08), (0.36, 0.3)]),
            v(&[(-0.24, -0.31), (0.42, -0.07)]),
            ring(Vec2::new(0.38, 0.115), Vec2::new(0.13, 0.19), -0.24, 0.24),
            v(&[(-0.02, 0.0), (0.22, 0.09)]),
        ],
        // A round heart in two leaves, with the ribs on it.
        ItemKind::Cabbage => vec![
            ring(Vec2::new(0.0, 0.06), Vec2::new(0.27, 0.27), 0.0, 1.0),
            v(&[(-0.24, 0.0), (-0.42, 0.14), (-0.46, -0.1), (-0.3, -0.3), (0.0, -0.36), (0.3, -0.3), (0.46, -0.1), (0.42, 0.14), (0.24, 0.0)]),
            v(&[(0.0, -0.2), (0.01, 0.24)]),
            v(&[(0.0, -0.06), (-0.14, 0.1)]),
            v(&[(0.0, -0.06), (0.15, 0.1)]),
        ],
        // A long board lying on the slant, a nail at each end.
        ItemKind::Plank => vec![
            v(&[(-0.48, -0.26), (0.3, 0.36), (0.48, 0.24), (-0.3, -0.38), (-0.48, -0.26)]),
            ring(Vec2::new(-0.32, -0.24), Vec2::splat(0.025), 0.0, 1.0),
            ring(Vec2::new(0.32, 0.23), Vec2::splat(0.025), 0.0, 1.0),
            v(&[(-0.16, -0.14), (0.14, 0.09)]),
        ],
        _ => vec![v(&[(-0.3, -0.3), (0.3, -0.3), (0.3, 0.3), (-0.3, 0.3), (-0.3, -0.3)])],
    }
}

/// Pleased with that.
fn face() -> Lines {
    vec![
        ring(Vec2::new(-0.2, 0.16), Vec2::new(0.09, 0.08), 0.02, 0.48),
        ring(Vec2::new(0.2, 0.16), Vec2::new(0.09, 0.08), 0.02, 0.48),
        ring(Vec2::new(0.0, 0.02), Vec2::new(0.3, 0.26), 0.55, 0.95),
        // Ears, or it could be anybody.
        vec![Vec2::new(-0.42, 0.24), Vec2::new(-0.38, 0.46), Vec2::new(-0.22, 0.34)],
        vec![Vec2::new(0.42, 0.24), Vec2::new(0.38, 0.46), Vec2::new(0.22, 0.34)],
    ]
}

/// Chalk along these lines, this big, lying on the slate.
fn chalked(lines: &Lines, at: Vec2, size: f32) -> Mesh {
    const WIDE: f32 = 0.013;
    let mut all: Option<Mesh> = None;
    for line in lines {
        for (k, pair) in line.windows(2).enumerate() {
            let [a, b] = [pair[0], pair[1]].map(|p| at + p * size);
            let way = b - a;
            // Pressed harder in some places than in others.
            let wide = WIDE * (0.85 + 0.3 * (k as f32 * 2.4 + a.x * 40.0).sin().abs());
            let stroke = Mesh::from(Cuboid::new(way.length() + WIDE * 0.7, wide, 0.004))
                .transformed_by(Transform::from_translation(((a + b) * 0.5).extend(0.0)).with_rotation(Quat::from_rotation_z(way.y.atan2(way.x))));
            match &mut all {
                Some(all) => all.merge(&stroke).expect("strokes share a layout"),
                None => all = Some(stroke),
            }
        }
    }
    all.expect("something to draw")
}

fn setup(mut commands: Commands, play: Res<crate::Play>, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>) {
    let mut kit = Kit::default();
    let chalk = materials.add(StandardMaterial { base_color: srgb(CHALK), perceptual_roughness: 1.0, reflectance: 0.05, ..default() });
    let crates = play.game.world.obstacles.iter().filter(|o| o.look == Look::Swap);
    for (n, (ob, site)) in crates.zip(play.game.swaps.sites.iter()).enumerate() {
        let mut paint = |hex: u32| kit.flat(&mut materials, hex);
        let [paintwork, batten, dark, frame, slate] = [BOX[n % BOX.len()], BATTEN, DARK, FRAME, SLATE].map(&mut paint);
        let mut bag = Bag::default();
        let (h, tall) = (ob.half, ob.half.y * 2.0);
        // A dark inside, slats round it with gaps between, and a lid.
        bag.block(&dark, Vec3::new(h.x * 2.0 - 0.06, tall - 0.03, h.z * 2.0 - 0.06), Vec3::new(0.0, -tall * 0.5 - 0.02, 0.0));
        for k in 0..4 {
            let y = -0.075 - 0.105 * k as f32;
            for s in [-1.0, 1.0] {
                bag.block(&paintwork, Vec3::new(h.x * 2.0, 0.085, 0.018), Vec3::new(0.0, y, s * (h.z - 0.009)));
                bag.block(&paintwork, Vec3::new(0.018, 0.085, h.z * 2.0 - 0.04), Vec3::new(s * (h.x - 0.009), y, 0.0));
            }
        }
        for (x, z) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
            bag.block(&batten, Vec3::new(0.05, tall, 0.012), Vec3::new(x * (h.x - 0.05), -tall * 0.5 - 0.01, z * (h.z + 0.004)));
        }
        for k in 0..4 {
            bag.block(&batten, Vec3::new(h.x * 2.0 + 0.03, 0.02, h.z * 0.47), Vec3::new(0.004 * (k % 2) as f32, -0.01, h.z * (-0.76 + 0.507 * k as f32)));
        }
        // The slate on two stakes, held in a frame, and a ledge for the chalk.
        let board = Transform::from_xyz(0.0, UP, BEHIND).with_rotation(Quat::from_rotation_x(LEANS));
        let on = |x: f32, y: f32, z: f32| board * Transform::from_xyz(x, y, z);
        bag.turned(&slate, Vec3::new(HALF.x * 2.0, HALF.y * 2.0, 0.02), board);
        for s in [-1.0, 1.0] {
            bag.turned(&frame, Vec3::new(HALF.x * 2.0 + 0.09, 0.05, 0.04), on(0.0, s * (HALF.y + 0.015), 0.0));
            bag.turned(&frame, Vec3::new(0.05, HALF.y * 2.0 + 0.08, 0.04), on(s * (HALF.x + 0.02), 0.0, 0.0));
            bag.turned(&frame, Vec3::new(0.055, UP + HALF.y + tall, 0.045), on(s * (HALF.x - 0.12), -(UP + tall - HALF.y) * 0.5 - 0.02, -0.04));
        }
        bag.turned(&frame, Vec3::new(HALF.x * 1.2, 0.018, 0.06), on(0.0, -HALF.y - 0.012, 0.04));
        let root = commands.spawn((Transform::from_translation(site.top).with_rotation(site.turn), Visibility::Visible)).id();
        bag.spawn(&mut commands, &mut meshes, root);

        let wants = site.offer().wants;
        let each = (HALF.x * 2.0 / wants.len() as f32).min(HALF.y * 1.55);
        let mut draw = |mesh: Mesh, what: Option<usize>| {
            commands.spawn((Chalk(n, what), Mesh3d(meshes.add(mesh)), MeshMaterial3d(chalk.clone()), on(0.0, 0.0, 0.0125), Visibility::Hidden, NotShadowCaster, ChildOf(root)));
        };
        for (k, &kind) in wants.iter().enumerate() {
            let x = (k as f32 - (wants.len() - 1) as f32 * 0.5) * each;
            // Never quite on the line.
            let at = Vec2::new(x, 0.018 * (k as f32 * 2.3 + n as f32).sin());
            draw(chalked(&drawing(kind), at, each * 0.82), Some(k));
        }
        draw(chalked(&face(), Vec2::new(0.0, -0.02), HALF.y * 1.5), None);
    }
}

fn rub_out(play: Res<crate::Play>, mut chalk: Query<(&Chalk, &mut Visibility)>) {
    for (Chalk(n, what), mut seen) in &mut chalk {
        let Some(swap) = play.game.swaps.all.get(*n) else { continue };
        let shows = what.map_or(swap.done.is_some(), |k| swap.wants(k));
        // Not `Visible`: a slate out of sight takes its chalk with it.
        seen.set_if_neq(if shows { Visibility::Inherited } else { Visibility::Hidden });
    }
}
