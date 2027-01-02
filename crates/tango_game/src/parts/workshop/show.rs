// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What stands in the scene with the rover: the shelf and the spares on it, whatever is in the hand or on its
//! way back, a light on each mount it could go to, and a glow on what it has hold of.
//! All of it hangs from the camera, so it is where the picture was worked out to be.

use super::{To, Workshop};
use crate::rover_view::{bench::Grip, fittings};
use crate::scene::srgb;
use crate::{MainCam, Play, Stage};
use bevy::light::{NotShadowCaster, NotShadowReceiver};
use bevy::prelude::*;
use tango_core::cargo::ItemKind;

/// Towards the camera far enough to be seen through the rover.
const THROUGH: f32 = 6_000_000.;

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, setup.after(crate::camera::setup)).add_systems(Update, (stand, props, lights, glow).chain().in_set(Stage::Show));
}

/// Everything there is of the workshop.
#[derive(Component)]
struct Stall;

#[derive(Component)]
struct Board;

#[derive(Component, Clone, Copy, PartialEq)]
pub(super) enum Prop {
    Shelf(usize),
    Hand,
    Flight(usize),
}

/// What is drawn for it, and whether only faintly.
#[derive(Component, Clone, Copy, PartialEq)]
pub(super) struct Of(pub ItemKind, pub bool);

#[derive(Component)]
struct Mark(usize);

#[derive(Component)]
struct Glow;

#[derive(Resource)]
struct Kit {
    solid: Handle<StandardMaterial>,
    faint: Handle<StandardMaterial>,
    bulb: Handle<Mesh>,
    free: Handle<StandardMaterial>,
    chosen: Handle<StandardMaterial>,
    refused: Handle<StandardMaterial>,
    hover: Handle<StandardMaterial>,
    glow: Handle<StandardMaterial>,
    warning: Handle<StandardMaterial>,
    shapes: Vec<(ItemKind, Handle<Mesh>)>,
}

fn setup(mut commands: Commands, cam: Single<Entity, With<MainCam>>, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>) {
    let stall = commands.spawn((Stall, Transform::IDENTITY, Visibility::Hidden, ChildOf(*cam))).id();
    let board = commands.spawn((Board, Transform::IDENTITY, Visibility::Inherited, ChildOf(stall))).id();
    let bench = |rgb, rough| StandardMaterial { base_color: srgb(rgb), perceptual_roughness: rough, ..default() };
    let cube = meshes.add(Cuboid::new(1., 1., 1.));
    // A dark back, leaning away, and an oiled edge to it.
    commands.spawn((Mesh3d(cube.clone()), MeshMaterial3d(materials.add(bench(0x23302f, 0.9))), Transform::from_xyz(0., 0., 0.), NotShadowCaster, NotShadowReceiver, ChildOf(board)));
    commands.spawn((Mesh3d(cube), MeshMaterial3d(materials.add(bench(0xa9794a, 0.7))), Transform::from_xyz(0., 0.5, 0.5).with_scale(Vec3::new(1., 0.045, 3.)), NotShadowCaster, NotShadowReceiver, ChildOf(board)));
    // Its own lamp, or there is no telling a motor from a boot indoors.
    commands.spawn((PointLight { color: Color::srgb(1., 0.93, 0.82), intensity: 0., range: 2.2, radius: 0.1, shadows_enabled: false, ..default() }, Transform::from_xyz(-0.25, 0.15, -0.35), ChildOf(stall)));
    let light = |rgb: u32, alpha: f32, through: f32| StandardMaterial {
        base_color: srgb(rgb).with_alpha(alpha),
        unlit: true,
        alpha_mode: if alpha < 1. { AlphaMode::Blend } else { AlphaMode::Opaque },
        depth_bias: through,
        fog_enabled: false,
        ..default()
    };
    let kit = Kit {
        solid: materials.add(StandardMaterial { perceptual_roughness: 0.62, ..default() }),
        faint: materials.add(StandardMaterial { base_color: Color::srgba(0.75, 0.85, 0.85, 0.16), alpha_mode: AlphaMode::Blend, perceptual_roughness: 0.9, ..default() }),
        bulb: meshes.add(Sphere::new(0.016).mesh().ico(3).unwrap()),
        free: materials.add(light(0x66d3da, 1., THROUGH)),
        chosen: materials.add(light(0xffc45a, 1., THROUGH)),
        refused: materials.add(light(0xff805e, 1., THROUGH)),
        hover: materials.add(light(0xffc45a, 0.16, 30.)),
        glow: materials.add(light(0xffc45a, 0.38, 30.)),
        warning: materials.add(light(0xff805e, 0.34, 30.)),
        shapes: default(),
    };
    commands.insert_resource(kit);
}

fn open(play: &Play) -> Option<&Workshop> {
    play.workshop.as_ref()
}

/// The shelf comes up as the rover does.
fn stand(
    play: Res<Play>,
    mut stall: Single<(&mut Transform, &mut Visibility), With<Stall>>,
    mut board: Single<&mut Transform, (With<Board>, Without<Stall>)>,
    mut lamp: Query<(&mut PointLight, &ChildOf)>,
    whose: Query<(), With<Stall>>,
) {
    let (at, seen) = &mut *stall;
    let Some(w) = open(&play) else {
        seen.set_if_neq(Visibility::Hidden);
        return;
    };
    seen.set_if_neq(Visibility::Inherited);
    let rise = 1. - ((play.lift - 0.35) / 0.65).clamp(0., 1.);
    at.set_if_neq(Transform::from_xyz(0., -0.5 * rise * rise, 0.));
    let (middle, size) = w.lens.board();
    board.set_if_neq(Transform::from_translation(middle).with_scale(Vec3::new(size.x, size.y, 0.012)));
    let game = &play.game;
    let dim = game.rover.dusk(game.light()) || game.world.hall_at(game.rover.pos.xz()).is_some();
    for (mut light, parent) in &mut lamp {
        let bright = if dim { 30_000. } else { 90_000. };
        if whose.contains(parent.0) && light.intensity != bright { light.intensity = bright; }
    }
}

pub(super) fn wanted(w: &Workshop) -> Vec<(Prop, Of, Transform)> {
    let mut all = Vec::new();
    let count = w.shelf.len();
    for (n, cell) in w.shelf.iter().enumerate() {
        // The last of them is in the hand, or still in the air.
        let out = usize::from(w.hand.as_ref().is_some_and(|h| h.from == super::From::Shelf && h.kind == Some(cell.kind)))
            + w.flights.iter().filter(|f| f.cell == n).count();
        let mut pose = w.lens.cell(n, count, cell.kind);
        if w.hand.is_none() && w.spot == Some(super::Spot::Shelf(n)) {
            pose.scale *= if w.selected { 1.2 } else { 1.08 };
            pose.translation.y += 2. * w.lens.at_shelf();
        }
        all.push((Prop::Shelf(n), Of(cell.kind, cell.spare <= out), pose));
    }
    if let Some(hand) = &w.hand && let Some(kind) = hand.kind && !w.fitted() {
        all.push((Prop::Hand, Of(kind, false), hand.pose));
    }
    for (n, f) in w.flights.iter().enumerate() {
        let to = w.lens.cell(f.cell, count, f.kind);
        let u = f.t * f.t * (3. - 2. * f.t);
        let mut pose = Transform {
            translation: f.from.translation.lerp(to.translation, u),
            rotation: f.from.rotation.slerp(to.rotation, u),
            scale: f.from.scale.lerp(to.scale, u),
        };
        // Tossed, and not slid.
        pose.translation.y += 0.12 * (4. * f.t * (1. - f.t)) * (1. - f.t);
        all.push((Prop::Flight(n), Of(f.kind, false), pose));
    }
    all
}

fn props(
    mut commands: Commands,
    play: Res<Play>,
    mut kit: ResMut<Kit>,
    mut meshes: ResMut<Assets<Mesh>>,
    stall: Single<Entity, With<Stall>>,
    mut old: Query<(Entity, &Prop, &Of, &mut Transform)>,
) {
    let mut all = open(&play).map(wanted).unwrap_or_default();
    for (entity, prop, of, mut at) in &mut old {
        if let Some(n) = all.iter().position(|(p, o, _)| p == prop && o == of) {
            at.set_if_neq(all.swap_remove(n).2);
        } else {
            commands.entity(entity).despawn();
        }
    }
    for (prop, of, at) in all {
        let shape = kit.shapes.iter().find(|(k, _)| *k == of.0).map(|(_, mesh)| mesh.clone()).unwrap_or_else(|| {
            let mesh = meshes.add(fittings::lying(of.0, of.0.build().0).expect("a part"));
            kit.shapes.push((of.0, mesh.clone()));
            mesh
        });
        let finish = if of.1 { &kit.faint } else { &kit.solid };
        commands.spawn((prop, of, Mesh3d(shape), MeshMaterial3d(finish.clone()), at, NotShadowCaster, NotShadowReceiver, ChildOf(*stall)));
    }
}

/// A light on every mount that what is in the hand could go to.
fn lights(
    mut commands: Commands,
    play: Res<Play>,
    kit: Res<Kit>,
    stall: Single<Entity, With<Stall>>,
    mut old: Query<(Entity, &Mark, &mut Transform, &mut MeshMaterial3d<StandardMaterial>)>,
    mut beat: Local<f32>,
) {
    *beat = (*beat + play.fixed_dt.unwrap_or(play.frame_dt) * 4.) % std::f32::consts::TAU;
    let pulse = 1. + 0.12 * beat.sin();
    let mut all: Vec<(Transform, Handle<StandardMaterial>)> = Vec::new();
    if let Some(w) = open(&play) && let Some(hand) = &w.hand {
        for (to, at) in &hand.targets {
            let here = hand.to == Some(*to);
            let size = if matches!(to, To::Rack(_)) { 0.5 } else { 1. } * if here { 1.5 } else { pulse };
            let coat = if here && hand.refused.is_some() { &kit.refused } else if here { &kit.chosen } else { &kit.free };
            all.push((w.lens.local(*at).with_scale(Vec3::splat(size)), coat.clone()));
        }
    }
    for (entity, mark, mut at, mut coat) in &mut old {
        match all.get(mark.0) {
            Some((pose, finish)) => {
                at.set_if_neq(*pose);
                if coat.0 != *finish { coat.0 = finish.clone(); }
            }
            None => commands.entity(entity).despawn(),
        }
    }
    for (n, (pose, finish)) in all.into_iter().enumerate().skip(old.iter().count()) {
        commands.spawn((Mark(n), Mesh3d(kit.bulb.clone()), MeshMaterial3d(finish), pose, NotShadowCaster, NotShadowReceiver, ChildOf(*stall)));
    }
}

fn glow(
    mut commands: Commands,
    play: Res<Play>,
    kit: Res<Kit>,
    mut meshes: ResMut<Assets<Mesh>>,
    stall: Single<Entity, With<Stall>>,
    mut old: Query<(Entity, &mut Transform), With<Glow>>,
    mut was: Local<Option<(Vec<Grip>, bool, bool, tango_core::rover::build::Build)>>,
) {
    let Some(w) = open(&play).filter(|_| play.lift >= 1.) else {
        *was = None;
        old.iter().for_each(|(entity, _)| commands.entity(entity).despawn());
        return;
    };
    let (grips, warn) = w.lit(&play.game);
    // Bring the overlay just ahead of its surface along each camera ray.
    let mut at = w.lens.local(Transform::IDENTITY);
    at.translation *= 0.997;
    at.scale *= 0.997;
    let strong = w.selected || w.hand.is_some();
    let now = (grips, warn, strong, w.shown.clone());
    if was.as_ref() == Some(&now) {
        for (_, mut pose) in &mut old { pose.set_if_neq(at); }
        return;
    }
    old.iter().for_each(|(entity, _)| commands.entity(entity).despawn());
    if let Some(mesh) = w.view.outline(&now.0) {
        let coat = if warn { &kit.warning } else if strong { &kit.glow } else { &kit.hover };
        commands.spawn((Glow, Mesh3d(meshes.add(mesh)), MeshMaterial3d(coat.clone()), at, NotShadowCaster, NotShadowReceiver, ChildOf(*stall)));
    }
    *was = Some(now);
}
