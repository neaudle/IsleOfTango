// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Chompy's grapnel (`tango_core/src/line.rs`): four tines that fold along the
//! shank in his throat and spring open on the way out, the cable from between
//! his jaws round every corner to it, and a spot of light on what it would catch in.
use super::crane::{ALLOY, BARE, Casting, IRON, RED, lips, throat};
use super::*;
use bevy::light::NotShadowCaster;
use std::f32::consts::FRAC_PI_2;
use tango_core::line::Stage;

/// Half the thickness of the cable, m.
const THICK: f32 = 0.0065;
/// How far round a tine opens, caught in something and in the air, radians.
const CAUGHT: f32 = 1.0;
const SPREAD: f32 = 1.35;
/// How quickly they open and fold, per second.
const SPRINGS: f32 = 30.0;
/// How fast it spins on its way out, rad/s.
const SPINS: f32 = 14.0;
/// How big the spot looks, whatever it is on: its radius at a metre, m.
const SPOT: f32 = 0.0065;
/// Quicker than this the spot is only shown to somebody looking about, m/s.
const PASSING: f32 = 3.0;

#[derive(Component)]
pub(super) struct Length(usize);

#[derive(Component)]
pub(super) struct Shank;

/// Which way round it is.
#[derive(Component)]
pub(super) struct Tine(f32);

#[derive(Component)]
pub(super) struct Spot;

#[derive(Resource)]
pub(super) struct Cord(Handle<Mesh>, Handle<StandardMaterial>);

pub(super) fn build(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>) {
    let paint = materials.add(StandardMaterial { base_color: srgb(0xeb5428), perceptual_roughness: 0.8, ..default() });
    commands.insert_resource(Cord(meshes.add(Cylinder::new(THICK, 1.0).mesh().resolution(6)), paint));
    let glow = materials.add(StandardMaterial { base_color: srgb(0xffb347), unlit: true, ..default() });
    commands.spawn((Spot, Mesh3d(meshes.add(Sphere::new(1.0).mesh().ico(2).unwrap())), MeshMaterial3d(glow), NotShadowCaster, Transform::default(), Visibility::Hidden));

    // Its nose is at the origin and points down -Y, as his mouth does.
    let finish = materials.add(StandardMaterial { perceptual_roughness: 0.5, metallic: 0.35, ..default() });
    let mut shank = Casting::default();
    shank.set(Casting::round(IRON, &[(0.0, 0.0), (8.0, 2.0), (12.0, 8.0), (12.0, 18.0), (6.0, 22.0), (0.0, 22.0)]), Quat::IDENTITY, Vec3::ZERO);
    shank.boss(ALLOY, [0.0, 46.0, 0.0], Vec3::Y, 5.0, 56.0);
    shank.boss(BARE, [0.0, 62.0, 0.0], Vec3::Y, 8.0, 7.0);
    shank.boss(RED, [0.0, 74.0, 0.0], Vec3::Y, 9.0, 12.0);
    let shank = commands.spawn((Shank, Mesh3d(meshes.add(shank.mesh())), MeshMaterial3d(finish.clone()), Transform::default(), Visibility::Inherited)).id();
    // A tine folded: up along the shank, with its point turned in.
    let mut tine = Casting::default();
    tine.case(ALLOY, [0.0, 26.0, 0.0], [7.0, 56.0, 8.0], 2.0);
    tine.prism(RED, [-10.0, 63.0, 0.0], Quat::from_rotation_z(0.85), 9.0, &[[-4.5, -14.0], [4.5, -14.0], [4.0, 8.0], [0.0, 24.0], [-4.0, 8.0]]);
    let tine = meshes.add(tine.mesh());
    for k in 0..4 {
        commands.spawn((Tine(k as f32 * FRAC_PI_2), Mesh3d(tine.clone()), MeshMaterial3d(finish.clone()), Transform::default(), Visibility::Inherited, ChildOf(shank)));
    }
}

/// The grapnel in his throat or wherever it has got to, and one straight
/// length of cable between each corner and the next.
#[allow(clippy::type_complexity)]
pub(super) fn sync(
    mut commands: Commands,
    play: Res<crate::Play>,
    cord: Res<Cord>,
    mut shank: Single<&mut Transform, (With<Shank>, Without<Tine>, Without<Length>)>,
    mut tines: Query<(&Tine, &mut Transform), (Without<Shank>, Without<Length>)>,
    mut lengths: Query<(&Length, &mut Transform, &mut Visibility), (Without<Shank>, Without<Tine>)>,
    mut open: Local<f32>,
) {
    let game = &play.game;
    let (at, rot) = game.shown_rover();
    let rover = Transform::from_translation(at).with_rotation(rot);
    let mouth = rover * throat(&game.arm);
    let (want, spin) = match game.arm.line.as_ref().map(|l| (l.stage, l.since)) {
        Some((Stage::Out { .. }, since)) => (SPREAD, since * SPINS),
        Some((Stage::Fast(_), _)) => (CAUGHT, 0.0),
        _ => (0.0, 0.0),
    };
    *open += (want - *open) * (1.0 - (-SPRINGS * play.frame_dt.min(0.1)).exp());
    let mut path = Vec::new();
    match game.shown_line() {
        Some((corners, way)) => {
            let end = corners[corners.len() - 1];
            let turn = Quat::from_rotation_arc(Vec3::NEG_Y, way) * Quat::from_rotation_y(spin);
            shank.settle(Transform::from_translation(end).with_rotation(turn));
            path.extend([mouth.translation, rover * lips(&game.arm)]);
            path.extend(&corners[1..corners.len() - 1]);
            path.push(end - way * 0.078);
        }
        None => shank.settle(mouth),
    }
    for (tine, mut at) in &mut tines {
        let round = Quat::from_rotation_y(tine.0);
        at.settle(Transform::from_translation(round * Vec3::new(0.011, 0.012, 0.0)).with_rotation(round * Quat::from_rotation_z(-*open)));
    }
    let spans = path.len().saturating_sub(1);
    let there = lengths.iter().count();
    for k in there..spans {
        commands.spawn((Length(k), Mesh3d(cord.0.clone()), MeshMaterial3d(cord.1.clone()), stretch(path[k], path[k + 1]), Visibility::Inherited));
    }
    for (length, mut at, mut seen) in &mut lengths {
        let show = length.0 < spans;
        seen.set_if_neq(if show { Visibility::Inherited } else { Visibility::Hidden });
        if show {
            at.settle(stretch(path[length.0], path[length.0 + 1]));
        }
    }
}

fn stretch(a: Vec3, b: Vec3) -> Transform {
    let way = b - a;
    Transform {
        translation: (a + b) * 0.5,
        rotation: Quat::from_rotation_arc(Vec3::Y, way.normalize_or(Vec3::Y)),
        scale: Vec3::new(1.0, way.length().max(0.001), 1.0),
    }
}

pub(super) fn light(play: Res<crate::Play>, mut spot: Single<(&mut Transform, &mut Visibility), With<Spot>>) {
    let slow = play.game.rover.vel.length() < PASSING || play.glance > 0.0;
    let on = play.chomp.cast.filter(|(_, end)| end.solid() && slow);
    spot.1.set_if_neq(if on.is_some() { Visibility::Inherited } else { Visibility::Hidden });
    if let Some((at, _)) = on {
        let far = play.view.0.distance(at);
        spot.0.settle(Transform::from_translation(at).with_scale(Vec3::splat((SPOT * far).max(0.01))));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tango_core::{arm::Arm, rover::{Rover, RoverSpec}, world::{Surface, World as Island}};

    #[test]
    fn it_leaves_by_his_mouth_whichever_way_he_looks() {
        let island = Island::bench(Surface::Asphalt, 0.0, 0.0);
        let rover = Rover::parked(RoverSpec::runabout(), &island, Vec2::splat(1000.0), 0.0);
        let mut arm = Arm::stock(&rover);
        for way in [Vec3::NEG_Z, Vec3::new(0.7, 0.2, -0.7).normalize(), Vec3::new(-0.6, -0.5, -0.6).normalize()] {
            (arm.gaze, arm.regard) = (1.0, way);
            let out = (lips(&arm) - throat(&arm).translation).normalize();
            assert!(out.dot(way) > 0.999, "looking {way}, and it comes out {out}");
        }
    }
}
