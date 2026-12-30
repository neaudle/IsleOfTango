// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Chompy's cable (`tango_core/src/line.rs`), from the end of the boom round
//! every corner to the jaws, and a spot of light on what they would go for.
//! The jaws themselves are the crane's (`rover_view.rs`).

use crate::rest::Settle;
use crate::scene::srgb;
use bevy::light::NotShadowCaster;
use bevy::prelude::*;

/// Half the thickness of the cable, m.
const THICK: f32 = 0.0065;
/// How big the spot looks, whatever it is on: its radius at a metre, m.
const SPOT: f32 = 0.0065;
/// Quicker than this the spot is only shown to somebody looking about, m/s.
const PASSING: f32 = 3.0;

#[derive(Component)]
struct Length(usize);

#[derive(Component)]
struct Spot;

#[derive(Resource)]
struct Cord(Handle<Mesh>, Handle<StandardMaterial>);

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, build).add_systems(Update, (lay, light).in_set(crate::Stage::Surroundings));
}

fn build(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>) {
    let paint = materials.add(StandardMaterial { base_color: srgb(0xeb5428), perceptual_roughness: 0.8, ..default() });
    commands.insert_resource(Cord(meshes.add(Cylinder::new(THICK, 1.0).mesh().resolution(6)), paint));
    let glow = materials.add(StandardMaterial { base_color: srgb(0xffb347), unlit: true, ..default() });
    commands.spawn((Spot, Mesh3d(meshes.add(Sphere::new(1.0).mesh().ico(2).unwrap())), MeshMaterial3d(glow), NotShadowCaster, Transform::default(), Visibility::Hidden));
}

/// One straight length between each corner and the next.
fn lay(mut commands: Commands, play: Res<crate::Play>, cord: Res<Cord>, mut lengths: Query<(&Length, &mut Transform, &mut Visibility)>) {
    let game = &play.game;
    let path = game.shown_line().map(|(mut path, way)| {
        let (at, rot) = game.shown_rover();
        let arm = &game.arm;
        path[0] = at + rot * arm.along((arm.swing, arm.elev, arm.len), arm.bow, 1.0);
        if let Some(end) = path.last_mut() {
            *end -= way * arm.spec.drop;
        }
        path
    });
    let path = path.unwrap_or_default();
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

fn light(play: Res<crate::Play>, mut spot: Single<(&mut Transform, &mut Visibility), With<Spot>>) {
    let slow = play.game.rover.vel.length() < PASSING || play.glance > 0.0;
    let on = play.chomp.cast.filter(|(_, end)| end.solid() && slow);
    spot.1.set_if_neq(if on.is_some() { Visibility::Inherited } else { Visibility::Hidden });
    if let Some((at, _)) = on {
        let far = play.view.0.distance(at);
        spot.0.settle(Transform::from_translation(at).with_scale(Vec3::splat((SPOT * far).max(0.01))));
    }
}
