// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A small illuminated legend above the picture, independent of lens and weather.
use crate::{Play, Stage, harness, roadside};
use bevy::camera::{ScalingMode, visibility::RenderLayers};
use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::prelude::*;

#[derive(Component)]
struct PauseDisplay;

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, setup)
        .add_systems(Update, display.in_set(Stage::Show));
}

fn display(play: Res<Play>, mut camera: Single<&mut Camera, With<PauseDisplay>>) {
    camera.is_active = play.paused && !play.still && !play.chart.open;
}

fn setup(
    mut commands: Commands,
    target: Res<harness::Target>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let layer = RenderLayers::layer(1);
    commands.spawn((
        PauseDisplay,
        layer.clone(),
        Camera3d::default(),
        Camera { order: 3, clear_color: ClearColorConfig::None, is_active: false, ..default() },
        harness::camera_target(target.windowless),
        Tonemapping::None,
        Projection::Orthographic(OrthographicProjection {
            scaling_mode: ScalingMode::AutoMin { min_width: 190., min_height: 360. },
            ..OrthographicProjection::default_3d()
        }),
        Transform::from_xyz(0., 0., 10.),
    ));

    let mut label = |words, ink, x| {
        let image = roadside::board_image(words, 0x17252a, ink);
        let size = image.size_f32();
        commands.spawn((
            layer.clone(),
            Mesh3d(meshes.add(Rectangle::from_size(size))),
            MeshMaterial3d(materials.add(StandardMaterial {
                base_color_texture: Some(images.add(image)),
                unlit: true,
                ..default()
            })),
            Transform::from_xyz(x, 160., 0.),
        ));
    };
    let hint = "ESC OR MENU TO RESUME";
    label("PAUSED", 0xffc45a, -(roadside::board_width(hint) as f32) * 0.5);
    label(hint, 0xfff3d6, roadside::board_width("PAUSED") as f32 * 0.5);
}
