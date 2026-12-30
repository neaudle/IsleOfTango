// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The converter that feeds the camera, the lamps, the blower and the tyre
//! pump (`tango_core::power`), on the tail with its pilot lamp. That is green
//! while it copes, amber when it runs short, and out with the power.

use crate::rover_view::{RoverBody, set_glow};
use crate::scene::srgb;
use bevy::prelude::*;
use tango_core::rover::RoverSpec;

/// Half the size of its case.
const CASE: Vec3 = Vec3::new(0.024, 0.027, 0.014);

/// The middle of it: high on the left of the tail, where the driver of a
/// rover seen from behind can keep an eye on its lamp.
fn place(spec: &RoverSpec) -> Vec3 {
    let h = spec.body_half;
    spec.body_offset + Vec3::new(0.034 - h.x, h.y - 0.05, h.z + CASE.z)
}

pub fn plugin(app: &mut App) {
    app.add_systems(Update, (mount, pilot).chain().in_set(crate::Stage::Show));
}

#[derive(Component)]
struct Converter {
    lamp: Handle<StandardMaterial>,
}

fn mount(
    mut commands: Commands,
    play: Res<crate::Play>,
    body: Query<Entity, With<RoverBody>>,
    mut there: Query<&mut Transform, With<Converter>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let at = Transform::from_translation(place(&play.game.rover.spec));
    if let Ok(mut now) = there.single_mut() {
        now.set_if_neq(at);
        return;
    }
    let Ok(body) = body.single() else { return };
    let mut paint = |hex: u32, rough: f32| materials.add(StandardMaterial { base_color: srgb(hex), perceptual_roughness: rough, ..default() });
    let lamp = paint(0x20241f, 0.3);
    let root = commands.spawn((ChildOf(body), Converter { lamp: lamp.clone() }, at, Visibility::Inherited)).id();
    let mut block = |size: Vec3, paint: Handle<StandardMaterial>, at: Vec3| {
        commands.spawn((ChildOf(root), Mesh3d(meshes.add(Cuboid::from_size(size))), MeshMaterial3d(paint), Transform::from_translation(at)));
    };
    block(CASE * 2.0, paint(0x3a3f45, 0.6), Vec3::ZERO);
    let fins = paint(0x9a9d96, 0.5);
    for k in 0..3 {
        block(Vec3::new(CASE.x * 2.0 + 0.006, 0.004, CASE.z * 2.0 + 0.004), fins.clone(), Vec3::Y * (k as f32 * 0.011 - 0.022));
    }
    block(Vec3::new(0.015, 0.011, 0.005), lamp, Vec3::new(0.009, 0.017, CASE.z + 0.002));
}

fn pilot(play: Res<crate::Play>, converter: Query<&Converter>, mut materials: ResMut<Assets<StandardMaterial>>) {
    let Ok(converter) = converter.single() else { return };
    let r = &play.game.rover;
    let glow = if r.rail > 0.97 { LinearRgba::rgb(0.5, 3.4, 0.7) } else { LinearRgba::rgb(4.2, 1.5, 0.1) };
    set_glow(&mut materials, &converter.lamp, r.powered() && !r.flooded, glow);
}
