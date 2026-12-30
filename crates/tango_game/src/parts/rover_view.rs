// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The rover: Chompy (`crane`), the runabout it stands on (`body`), the parts
//! that are on it (`fittings`) and the trailer it can put on (`trailer`).

use crate::rest::Settle;
use crate::scene::srgb;
use bevy::prelude::*;
use tango_core::cargo::ItemKind;
use tango_core::rover::parts::{self, Slot};

#[path = "rover_view/body.rs"]
mod body;
#[path = "rover_view/crane.rs"]
mod crane;
#[path = "rover_view/fittings.rs"]
pub mod fittings;
#[path = "rover_view/trailer.rs"]
mod trailer;

/// It is on the trailer, and not on the rover.
#[derive(Component)]
struct Behind;

#[derive(Component)]
struct Whole;

#[derive(Component)]
struct Pedestal;

/// Whatever is built again when a part goes on or comes off.
#[derive(Component)]
struct Bodywork;

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, (build, trailer::build))
        .add_systems(Update, ((refit, sync, body::sync).chain(), body::shine, trailer::sync).in_set(crate::Stage::Show));
}

fn build(
    mut commands: Commands,
    play: Res<crate::Play>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let spec = &play.game.arm.spec;
    let whole = commands.spawn((Whole, Transform::IDENTITY, Visibility::Inherited)).id();
    let foot = commands.spawn((Pedestal, Transform::from_translation(spec.base), Visibility::Inherited, ChildOf(whole))).id();
    crane::build(&mut commands, &mut meshes, &mut materials, foot, Some(spec));
}

/// Build the body round what is on it, at the start and whenever that changes.
fn refit(
    mut commands: Commands,
    play: Res<crate::Play>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    whole: Single<Entity, With<Whole>>,
    old: Query<Entity, With<Bodywork>>,
    joints: Query<(Entity, &crane::Joint)>,
    mut on: Local<Option<Vec<ItemKind>>>,
) {
    if on.as_ref().is_some_and(|on| parts::fitted(&play.game.items).map(|(_, kind)| kind).eq(on.iter().copied())) {
        return;
    }
    let kinds: Vec<ItemKind> = parts::fitted(&play.game.items).map(|(_, kind)| kind).collect();
    for entity in &old {
        commands.entity(entity).despawn();
    }
    let root = commands.spawn((Bodywork, Transform::IDENTITY, Visibility::Inherited, ChildOf(*whole))).id();
    body::build(&mut commands, &mut meshes, &mut materials, root, &play.game.rover.spec, &kinds);
    let brow = joints.iter().find(|(_, joint)| matches!(joint, crane::Joint::Jaw(side) if *side > 0.0));
    if let (Some(hat), Some((brow, _))) = (kinds.iter().find(|k| k.slot() == Some(Slot::Hat)), brow) {
        let paint = materials.add(StandardMaterial { perceptual_roughness: 0.7, ..default() });
        commands.spawn((Bodywork, Mesh3d(meshes.add(fittings::worn(*hat).mesh())), MeshMaterial3d(paint), Transform::IDENTITY, ChildOf(brow)));
    }
    *on = Some(kinds);
}

fn sync(
    play: Res<crate::Play>,
    mut whole: Single<&mut Transform, With<Whole>>,
    mut arm: Query<(&mut Transform, &crane::Joint), Without<Whole>>,
) {
    let (at, rotation) = play.game.shown_rover();
    whole.settle(Transform::from_translation(at).with_rotation(rotation));
    let arms = &play.game.arm;
    // The head is wherever the cable ends, while it is out on one.
    let away = play.game.shown_line().map(|(path, way)| {
        let way = rotation.inverse() * way;
        let end = rotation.inverse() * (path[path.len() - 1] - at) - way * arms.spec.drop;
        crane::on_the_line(arms, end, way)
    });
    for (mut at, joint) in &mut arm {
        at.settle(match (joint, away) {
            (crane::Joint::Wrist, Some(away)) => away,
            _ => joint.pose(arms),
        });
    }
}
