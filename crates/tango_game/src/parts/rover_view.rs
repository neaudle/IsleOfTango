// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The rover: Chompy (`crane`), the runabout it stands
//! on (`body`), the parts that are on it (`fittings`) and the trailer it can put on (`trailer`).

use crate::rest::Settle;
use bevy::prelude::*;
use body::Piece;
use tango_core::cargo::ItemKind;
use tango_core::rover::parts::{self, Slot};

#[path = "rover_view/body.rs"]
mod body;
#[path = "rover_view/bench.rs"]
pub(crate) mod bench;
#[path = "rover_view/coat.rs"]
pub(crate) mod coat;
#[path = "rover_view/casting.rs"]
mod casting;
#[path = "rover_view/crane.rs"]
mod crane;
#[path = "rover_view/fittings.rs"]
pub mod fittings;
#[path = "rover_view/jets.rs"]
mod jets;
#[path = "rover_view/legs.rs"]
mod legs;
#[path = "rover_view/wings.rs"]
mod wings;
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
    coat::plugin(app);
    app.add_systems(Startup, (build, trailer::build))
        .add_systems(Update, ((refit, sync, body::sync, legs::sync, wings::sync).chain(), body::shine, jets::swing, jets::burn, offer, trailer::sync).in_set(crate::Stage::Show));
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
    crane::build(&mut commands, &mut meshes, &mut materials, foot, spec);
}

/// Build the body round what is on it, at the start and whenever that changes.
#[allow(clippy::too_many_arguments)]
fn refit(
    mut commands: Commands,
    play: Res<crate::Play>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut coats: ResMut<Assets<coat::Coated>>,
    whole: Single<Entity, With<Whole>>,
    old: Query<Entity, With<Bodywork>>,
    joints: Query<(Entity, &crane::Joint)>,
    mut on: Local<Option<(bool, Vec<(Slot, ItemKind)>)>>,
) {
    let view = play.workshop.as_ref().map(|b| b.view(&play.game));
    let current = || parts::fitted(&play.game.items).map(|(_, slot, kind)| (slot, kind));
    if let Some((servicing, old)) = on.as_ref()
        && *servicing == view.is_some()
        && match view { Some(v) => v.parts == *old, None => current().eq(old.iter().copied()) }
    {
        return;
    }
    let fitted = view.map_or_else(|| current().collect(), |v| v.parts.clone());
    let spec = view.map_or(&play.game.rover.spec, |v| &v.spec);
    let kinds: Vec<ItemKind> = fitted.iter().map(|(_, kind)| *kind).collect();
    for entity in &old {
        commands.entity(entity).despawn();
    }
    let root = commands.spawn((Bodywork, Transform::IDENTITY, Visibility::Inherited, ChildOf(*whole))).id();
    body::build(&mut commands, &mut meshes, &mut materials, &mut coats, root, spec, &fitted);
    // The headlights illuminate the verge ahead. Give the fitter a
    // pool of warm light over the chassis while the bench is open.
    if view.is_some() && play.game.rover.dusk(play.game.light()) {
        commands.spawn((
            PointLight {
                color: Color::srgb(1.0, 0.91, 0.78),
                intensity: 68_000.0,
                range: 2.8,
                radius: 0.18,
                ..default()
            },
            Transform::from_xyz(-0.25, 1.15, spec.tail() * 0.65),
            ChildOf(root),
        ));
    }
    if view.is_some() && spec.has_bed() && kinds.contains(&ItemKind::StockMotor) {
        let motor = fittings::motor(ItemKind::StockMotor);
        commands.spawn((Mesh3d(meshes.add(motor.mesh())), MeshMaterial3d(materials.add(StandardMaterial::default())),
            Transform::from_xyz(0., -0.04, spec.tail()+0.055), ChildOf(root)));
    }
    let brow = joints.iter().find(|(_, joint)| matches!(joint, crane::Joint::Jaw(side) if *side > 0.0));
    if let (Some(hat), Some((brow, _))) = (kinds.iter().find(|k| k.is_hat()), brow) {
        let paint = materials.add(StandardMaterial { perceptual_roughness: 0.7, ..default() });
        commands.spawn((Bodywork, Mesh3d(meshes.add(fittings::worn(*hat).mesh())), MeshMaterial3d(paint), Transform::IDENTITY, ChildOf(brow)));
    }
    *on = Some((view.is_some(), fitted));
}

/// What a click would bolt on, faint, where it would go.
#[derive(Component)]
struct Offered(ItemKind);

fn offer(
    mut commands: Commands,
    play: Res<crate::Play>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    whole: Single<Entity, With<Whole>>,
    mut old: Query<(Entity, &Offered, &mut Transform)>,
) {
    let held = play.game.arm.held.map(|h| play.game.items[h.item].kind).filter(|kind| kind.comes_off());
    let goes = held.zip(play.chomp.slot);
    let mut there = false;
    // A wheel is the size of the thing in his mouth, and its place goes by how wide that is.
    let place = |slot: Slot, kind: ItemKind| {
        let (at, turn) = play.game.rover.spec.place(slot, kind);
        (if matches!(slot, Slot::Wheel(_)) { at.with_x(at.x.signum() * (0.215 + kind.facts().half.y)) } else { at }, turn)
    };
    for (entity, shown, mut at) in &mut old {
        if let Some((kind, slot)) = goes.filter(|(kind, _)| *kind == shown.0) {
            let (to, turn) = place(slot, kind);
            at.set_if_neq(Transform::from_translation(to).with_rotation(turn));
            there = true;
        } else {
            commands.entity(entity).despawn();
        }
    }
    let Some((kind, slot)) = goes.filter(|_| !there) else { return };
    let Some(mesh) = fittings::lying(kind, kind.build().0) else { return };
    let (at, turn) = place(slot, kind);
    let faint = materials.add(StandardMaterial { base_color: Color::srgba(1.0, 0.95, 0.8, 0.45), alpha_mode: AlphaMode::Blend, perceptual_roughness: 0.8, ..default() });
    commands.spawn((Offered(kind), Mesh3d(meshes.add(mesh)), MeshMaterial3d(faint), bevy::light::NotShadowCaster, Transform::from_translation(at).with_rotation(turn), ChildOf(*whole)));
}

fn sync(
    play: Res<crate::Play>,
    mut whole: Single<&mut Transform, With<Whole>>,
    mut arm: Query<(&mut Transform, &crane::Joint), Without<Whole>>,
) {
    let (at, rotation) = play.game.shown_rover();
    whole.settle(Transform::from_translation(at).with_rotation(rotation));
    let pose = play.workshop.as_ref().map_or(&play.game.arm, |b| &b.view(&play.game).arm);
    for (mut at, joint) in &mut arm {
        at.settle(joint.pose(pose));
    }
}
