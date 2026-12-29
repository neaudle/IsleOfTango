// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The winch's cord and the hook on the end of it, out in the world
//! (`tango_core::winch`). A slack cord sags and lies along the ground; a
//! working one runs straight from the roller to the hook, so the driver
//! can read what the line is doing by looking at it.

use crate::scene::{paint, part, srgb};
use bevy::prelude::*;
use tango_core::cargo::{ItemKind, RAIL_H};
use tango_core::kit::Fitting;
use tango_core::winch::Hook;

/// How many straight pieces the cord is drawn in.
const PIECES: usize = 12;

#[derive(Component)]
struct Piece(usize);

#[derive(Component)]
struct Away;

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, setup).add_systems(Update, show.in_set(crate::Stage::Show));
}

/// A shank with an eye and three flukes, its shank along +Y from the eye
/// at the origin: the same hook at home on the winch and out on its cord.
pub fn grapnel(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, root: Entity) {
    let steel = materials.add(StandardMaterial { base_color: srgb(0x4b5052), perceptual_roughness: 0.55, metallic: 0.7, ..default() });
    part(commands, meshes, root, Mesh::from(Cylinder::new(0.005, 0.07)), steel.clone(), Transform::from_xyz(0.0, 0.035, 0.0));
    part(commands, meshes, root, Mesh::from(Torus::new(0.004, 0.009)), paint(materials, 0xc9652a, 0.8), Transform::from_rotation(Quat::from_rotation_x(std::f32::consts::FRAC_PI_2)));
    for k in 0..3 {
        let round = Quat::from_rotation_y(k as f32 * std::f32::consts::TAU / 3.0);
        // Each fluke curls out from the foot of the shank and back up.
        part(commands, meshes, root, Mesh::from(Cuboid::new(0.006, 0.006, 0.034)), steel.clone(), Transform::from_translation(round * Vec3::new(0.0, 0.07, 0.015)).with_rotation(round));
        part(commands, meshes, root, Mesh::from(Cuboid::new(0.006, 0.03, 0.006)), steel.clone(), Transform::from_translation(round * Vec3::new(0.0, 0.058, 0.034)).with_rotation(round * Quat::from_rotation_x(-0.35)));
    }
}

fn setup(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>) {
    // Rescue-orange cord, thick enough to find against turf and gravel.
    let cord = paint(&mut materials, 0xe2702c, 0.9);
    let strand = meshes.add(Mesh::from(Cylinder::new(0.007, 1.0)));
    for i in 0..PIECES {
        commands.spawn((Piece(i), Mesh3d(strand.clone()), MeshMaterial3d(cord.clone()), Transform::IDENTITY, Visibility::Hidden));
    }
    let hook = commands.spawn((Away, Transform::IDENTITY, Visibility::Hidden)).id();
    grapnel(&mut commands, &mut meshes, &mut materials, hook);
}

fn show(play: Res<crate::Play>, mut pieces: Query<(&Piece, &mut Transform, &mut Visibility), Without<Away>>, mut hooks: Query<(&mut Transform, &mut Visibility), With<Away>>) {
    let game = &play.game;
    let line = game.winch.hook_at().zip(Fitting::Winch.mount(&game.rover.spec)).filter(|_| game.kit.has(Fitting::Winch));
    let Some((hook, mount)) = line else {
        for (_, _, mut seen) in &mut pieces {
            seen.set_if_neq(Visibility::Hidden);
        }
        for (_, mut seen) in &mut hooks {
            seen.set_if_neq(Visibility::Hidden);
        }
        return;
    };
    // The roller, on the rover as it is drawn this frame.
    let (at, rot) = game.shown_rover();
    let spec = &game.rover.spec;
    let out = spec.layout.winch.turn.out();
    let drum = at + rot * (mount + out * (ItemKind::Winch.build().0.z - 0.008) - Vec3::Y * 0.018);
    let eye = tango_core::winch::fairlead(spec);
    let roller = at + rot * eye;
    // Where it goes over the edge of the lid, and over the rail there.
    let (front, back) = spec.rack();
    let railed = spec.rails && (front..back).contains(&(mount.z - spec.body_offset.z));
    let lid = spec.body_offset.y + spec.body_half.y + if railed { RAIL_H + 0.008 } else { 0.012 };
    let along = out.abs();
    let edge = if spec.layout.winch.low { roller } else { at + rot * ((mount * (Vec3::ONE - along) + eye * along - out * 0.03).with_y(lid)) };
    let hook = match game.winch.hook {
        Hook::Flying { pos, vel } => pos + vel * game.lead(),
        _ => hook,
    };
    let span = hook.distance(roller).max(0.01);
    // What is out beyond the straight run hangs as a shallow curve, and
    // lies on the ground where the ground is in its way.
    let slack = (game.winch.out - span).max(0.0);
    let sag = (0.375 * span * slack).sqrt();
    // The first two pieces are the run from the drum over the edge of the
    // lid, and down to the eye.
    let point = |i: usize| {
        if i < 2 {
            return if i == 0 { drum } else { edge };
        }
        let t = (i - 2) as f32 / (PIECES - 2) as f32;
        let mut p = roller.lerp(hook, t) - Vec3::Y * sag * 4.0 * t * (1.0 - t);
        if i > 2 && i < PIECES {
            p.y = p.y.max(game.world.height(p.x, p.z) + 0.012);
        }
        p
    };
    for (piece, mut t, mut seen) in &mut pieces {
        let (a, b) = (point(piece.0), point(piece.0 + 1));
        let run = b - a;
        *t = Transform { translation: (a + b) * 0.5, rotation: Quat::from_rotation_arc(Vec3::Y, run.normalize_or(Vec3::Y)), scale: Vec3::new(1.0, run.length().max(0.001), 1.0) };
        seen.set_if_neq(Visibility::Visible);
    }
    // The hook trails its shank away from the pull.
    let pull = (point(PIECES - 1) - hook).normalize_or(Vec3::Y);
    for (mut t, mut seen) in &mut hooks {
        *t = Transform { translation: hook + Vec3::Y * 0.012, rotation: Quat::from_rotation_arc(Vec3::Y, -pull), scale: Vec3::splat(2.2) };
        seen.set_if_neq(Visibility::Visible);
    }
}
