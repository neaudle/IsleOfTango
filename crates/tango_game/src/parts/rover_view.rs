// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The rover: Chompy (`crane`) and the runabout it stands on (`body`).

use crate::rest::Settle;
use crate::scene::srgb;
use bevy::prelude::*;

#[path = "rover_view/body.rs"]
mod body;
#[path = "rover_view/crane.rs"]
mod crane;

#[derive(Component)]
struct Whole;

#[derive(Component)]
struct Pedestal;

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, build)
        .add_systems(Update, (sync, body::sync, body::shine).in_set(crate::Stage::Show));
}

fn build(
    mut commands: Commands,
    play: Res<crate::Play>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let spec = &play.game.arm.spec;
    let whole = commands.spawn((Whole, Transform::IDENTITY, Visibility::Inherited)).id();
    body::build(&mut commands, &mut meshes, &mut materials, whole, &play.game.rover.spec);
    let foot = commands.spawn((Pedestal, Transform::from_translation(spec.base), Visibility::Inherited, ChildOf(whole))).id();
    crane::build(&mut commands, &mut meshes, &mut materials, foot, Some(spec));
}

fn sync(
    play: Res<crate::Play>,
    mut whole: Single<&mut Transform, With<Whole>>,
    mut arm: Query<(&mut Transform, &crane::Joint), Without<Whole>>,
) {
    let (at, rotation) = play.game.shown_rover();
    whole.settle(Transform::from_translation(at).with_rotation(rotation));
    for (mut at, joint) in &mut arm {
        at.settle(joint.pose(&play.game.arm));
    }
}
