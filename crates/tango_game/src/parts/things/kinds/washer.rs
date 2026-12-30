// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The pressure washer: a yellow tank with a window down it that shows the
//! water, a pump underneath, a reel of blue hose on its end and the wand
//! clipped along the top. Once it is on the rover it is this same thing on
//! the lid, and the clip is empty while Chompy has the wand
//! (`washer_view.rs`).

use super::*;
use crate::washer_view::wand;
use std::f32::consts::FRAC_PI_2;

pub struct View;

/// The foot of the window down the tank, and how tall it is.
const GLASS: Vec3 = Vec3::new(0.0592, -0.008, -0.03);
const TALL: f32 = 0.058;

/// The water behind the window.
#[derive(Component)]
struct Level;

/// The wand in its clip: which thing it is on.
#[derive(Component)]
struct Clipped(usize);

impl Drawn for View {
    fn build(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, root: Entity, thing: &Thing) {
        let h = thing.half;
        let yellow = paint(materials, 0xe3b23a, 0.7);
        let worn = paint(materials, 0xc3922c, 0.85);
        let dark = paint(materials, 0x26292c, 0.85);
        let steel = paint(materials, 0x9a9d96, 0.5);
        let hose = paint(materials, 0x2f6ea3, 0.75);
        let across = Quat::from_rotation_z(FRAC_PI_2);
        let along = Quat::from_rotation_x(FRAC_PI_2);
        let rod = |r: f32, long: f32| Mesh::from(Cylinder::new(r, long));

        // The pump and its feet.
        part(commands, meshes, root, block(0.112, 0.012, 0.15), dark.clone(), Transform::from_xyz(0.0, 0.006 - h.y, 0.0));
        part(commands, meshes, root, rod(0.021, 0.08), steel.clone(), Transform::from_xyz(-0.02, 0.034 - h.y, 0.0).with_rotation(along));
        part(commands, meshes, root, block(0.044, 0.04, 0.05), dark.clone(), Transform::from_xyz(0.03, 0.032 - h.y, -0.03));
        for z in [-0.026, 0.0, 0.026] {
            part(commands, meshes, root, rod(0.0235, 0.004), dark.clone(), Transform::from_xyz(-0.02, 0.034 - h.y, z).with_rotation(along));
        }
        // The tank, moulded in one with a waist round it.
        part(commands, meshes, root, block(0.116, 0.07, 0.128), yellow.clone(), Transform::from_xyz(0.0, 0.021, -0.014));
        part(commands, meshes, root, block(0.1, 0.01, 0.112), yellow, Transform::from_xyz(0.0, 0.059, -0.014));
        part(commands, meshes, root, block(0.119, 0.006, 0.131), worn, Transform::from_xyz(0.0, 0.0, -0.014));
        part(commands, meshes, root, rod(0.015, 0.012), dark.clone(), Transform::from_xyz(-0.03, 0.067, -0.05));
        // Its window.
        part(commands, meshes, root, block(0.003, TALL + 0.006, 0.02), dark.clone(), Transform::from_translation(GLASS + Vec3::new(-0.0005, TALL * 0.5, 0.0)));
        let water = materials.add(StandardMaterial { base_color: srgb(0x6cc4e8), emissive: LinearRgba::rgb(0.05, 0.22, 0.32), perceptual_roughness: 0.2, ..default() });
        let level = commands.spawn((Level, Mesh3d(meshes.add(block(0.003, 1.0, 0.014))), MeshMaterial3d(water), Transform::from_translation(GLASS), Visibility::Inherited)).id();
        commands.entity(root).add_child(level);
        // The reel at the back.
        for x in [-0.044, 0.044] {
            part(commands, meshes, root, rod(0.036, 0.005), steel.clone(), Transform::from_xyz(x, 0.006, 0.05).with_rotation(across));
        }
        part(commands, meshes, root, rod(0.029, 0.084), hose, Transform::from_xyz(0.0, 0.006, 0.05).with_rotation(across));
        part(commands, meshes, root, rod(0.007, 0.104), dark.clone(), Transform::from_xyz(0.0, 0.006, 0.05).with_rotation(across));
        // Two clips, and the wand in them.
        for z in [-0.055, 0.025] {
            part(commands, meshes, root, block(0.02, 0.014, 0.008), dark.clone(), Transform::from_xyz(0.034, 0.068, z));
        }
        let clipped = commands.spawn((Clipped(thing.index), Transform::from_xyz(0.034, 0.08, 0.12), Visibility::Inherited)).id();
        commands.entity(root).add_child(clipped);
        wand(commands, meshes, materials, clipped);
        tag(commands, meshes, materials, root, thing, Vec3::new(-0.02, h.y + 0.001, 0.02));
    }

    fn plugin(app: &mut App) {
        app.add_systems(Update, show.in_set(crate::Stage::Show));
    }
}

fn show(play: Res<crate::Play>, mut levels: Query<&mut Transform, With<Level>>, mut wands: Query<(&Clipped, &mut Visibility)>) {
    let washer = &play.game.washer;
    let tall = (washer.water / tango_core::game::washer::TANK * TALL).max(0.0005);
    for mut t in &mut levels {
        t.set_if_neq(Transform::from_translation(GLASS + Vec3::new(0.0008, tall * 0.5, 0.0)).with_scale(Vec3::new(1.0, tall, 1.0)));
    }
    for (clip, mut visibility) in &mut wands {
        let away = washer.out && play.game.items.get(clip.0).is_some_and(|it| play.game.kit.wears(it.tag));
        visibility.set_if_neq(if away { Visibility::Hidden } else { Visibility::Inherited });
    }
}
