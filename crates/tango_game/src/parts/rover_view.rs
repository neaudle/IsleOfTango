// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Chompy follows the simulated arm mount.

use crate::rest::Settle;
use crate::scene::srgb;
use bevy::prelude::*;

#[path = "rover_view/crane.rs"]
mod crane;

#[derive(Component)]
struct Pedestal;

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, build)
        .add_systems(Update, sync.in_set(crate::Stage::Show));
}

fn build(
    mut commands: Commands,
    play: Res<crate::Play>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let foot = commands.spawn((Pedestal, Transform::IDENTITY, Visibility::Inherited)).id();
    crane::build(&mut commands, &mut meshes, &mut materials, foot, Some(&play.game.arm.spec));
}

fn sync(
    play: Res<crate::Play>,
    mut foot: Single<&mut Transform, With<Pedestal>>,
    mut arm: Query<(&mut Transform, &crane::Joint), Without<Pedestal>>,
) {
    let (at, rotation) = play.game.shown_rover();
    foot.settle(Transform::from_translation(at + rotation * play.game.arm.spec.base).with_rotation(rotation));
    for (mut at, joint) in &mut arm {
        at.settle(joint.pose(&play.game.arm));
    }
}
