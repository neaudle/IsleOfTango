// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Render the world first, then enlarge it beneath the native map and instruments.
use crate::{MainCam, Play, Stage, harness};
use bevy::camera::{ImageRenderTarget, RenderTarget, ScalingMode, visibility::RenderLayers};
use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::image::{ImageSampler, ToExtents};
use bevy::prelude::*;
use bevy::render::render_resource::TextureFormat;
use bevy::window::PrimaryWindow;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Scale {
    #[default]
    Auto,
    Native,
    ThreeQuarters,
    Half,
}

impl Scale {
    pub fn next(self) -> Self {
        match self {
            Self::Auto => Self::Native,
            Self::Native => Self::ThreeQuarters,
            Self::ThreeQuarters => Self::Half,
            Self::Half => Self::Auto,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Auto => "AUTO",
            Self::Native => "NATIVE",
            Self::ThreeQuarters => "75%",
            Self::Half => "50%",
        }
    }

    pub fn size(self, screen: UVec2) -> UVec2 {
        let pixels = screen.as_vec2();
        let factor = match self {
            Self::Auto => (1440. * 900. / (pixels.x * pixels.y)).sqrt().min(1.),
            Self::Native => 1.,
            Self::ThreeQuarters => 0.75,
            Self::Half => 0.5,
        };
        (pixels * factor).round().as_uvec2().max(UVec2::ONE)
    }
}

#[derive(Component)]
struct Enlarge(Handle<Image>);

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, setup)
        .add_systems(Update, adjust.in_set(Stage::Report));
}

fn setup(
    mut commands: Commands, output: Res<harness::Target>, mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>, mut images: ResMut<Assets<Image>>,
) {
    let layer = RenderLayers::layer(8);
    let mut image = Image::new_target_texture(1, 1, TextureFormat::bevy_default(), None);
    image.data = None;
    image.sampler = ImageSampler::linear();
    let picture = images.add(image);
    commands.spawn((
        layer.clone(),
        Mesh3d(meshes.add(Rectangle::new(1., 1.))),
        MeshMaterial3d(materials.add(StandardMaterial { unlit: true, base_color_texture: Some(picture.clone()), ..default() })),
    ));
    commands.spawn((
        layer, Enlarge(picture), Camera3d::default(),
        Camera { is_active: false, ..default() },
        harness::camera_target(output.windowless),
        Tonemapping::None,
        Projection::Orthographic(OrthographicProjection {
            scaling_mode: ScalingMode::Fixed { width: 1., height: 1. },
            ..OrthographicProjection::default_3d()
        }),
        Transform::from_xyz(0., 0., 2.),
    ));
}

fn adjust(
    play: Res<Play>, output: Res<harness::Target>, window: Option<Single<&Window, With<PrimaryWindow>>>,
    main: Single<(&mut RenderTarget, &mut Projection, &Camera), With<MainCam>>,
    enlarge: Single<(&Enlarge, &mut Camera), Without<MainCam>>,
    mut layers: Query<&mut Msaa, (With<Camera3d>, Without<MainCam>)>,
    mut images: ResMut<Assets<Image>>,
) {
    let (screen, dpi) = match window {
        Some(w) => (w.physical_size(), w.scale_factor()),
        None => (UVec2::from(output.size), 1.),
    };
    if screen.min_element() == 0 { return; }
    let size = play.menu.scale.size(screen);
    let scaled = size != screen;
    let (picture, mut lens) = enlarge.into_inner();
    let (mut target, mut projection, world) = main.into_inner();
    let active = scaled && world.is_active;
    if lens.is_active != active { lens.is_active = active; }
    // Cameras compositing on the same target share their color buffer.
    // Avoid multisampling the enlarged picture and every subsequent overlay.
    for mut samples in &mut layers {
        samples.set_if_neq(if scaled { Msaa::Off } else { Msaa::default() });
    }
    let destination = if scaled {
        if images.get(&picture.0).unwrap().size() != size {
            images.get_mut(&picture.0).unwrap().resize(size.to_extents());
            projection.set_changed();
        }
        // Preserve logical coordinates for world_to_viewport (speech and inspection).
        RenderTarget::Image(ImageRenderTarget {
            handle: picture.0.clone(),
            scale_factor: dpi * size.x as f32 / screen.x as f32,
        })
    } else {
        harness::camera_target(output.windowless)
    };
    if target.normalize(None) != destination.normalize(None) {
        *target = destination;
        projection.set_changed();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn budget_follows_physical_pixels_and_aspect() {
        let retina = UVec2::new(2880, 1800);
        assert_eq!(Scale::Auto.size(retina), retina / 2);
        assert_eq!(Scale::Native.size(retina), retina);
        assert_eq!(Scale::Auto.size(retina / 3), retina / 3);
        assert_eq!(Scale::ThreeQuarters.size(retina), retina * 3 / 4);
        assert_eq!(Scale::Half.size(UVec2::new(901, 1441)), UVec2::new(451, 721));
        let wide = Scale::Auto.size(UVec2::new(3440, 1440));
        assert!((wide.x as f32 / wide.y as f32 - 3440. / 1440.).abs() < 0.002);
    }

    #[test]
    fn retina_window_keeps_logical_coordinates_when_switching_and_resizing() {
        let mut app = App::new();
        app.init_resource::<Assets<Image>>()
            .init_resource::<Assets<Mesh>>()
            .init_resource::<Assets<StandardMaterial>>()
            .insert_resource(Play::fresh())
            .insert_resource(harness::Target { windowless: false, size: (1440, 900) })
            .add_plugins(plugin);
        let mut window = Window::default();
        window.resolution.set_scale_factor(2.);
        window.resolution.set_physical_resolution(2880, 1800);
        let screen = app.world_mut().spawn((window, PrimaryWindow)).id();
        let camera = app.world_mut().spawn((Camera3d::default(), MainCam, RenderTarget::default())).id();
        app.update();
        let world = app.world();
        let RenderTarget::Image(image) = world.get::<RenderTarget>(camera).unwrap() else { panic!("expected auto scaling") };
        assert_eq!(image.scale_factor, 1.);
        assert_eq!(world.resource::<Assets<Image>>().get(&image.handle).unwrap().size(), UVec2::new(1440, 900));

        app.world_mut().resource_mut::<Play>().menu.scale = Scale::Native;
        app.update();
        assert!(matches!(app.world().get::<RenderTarget>(camera), Some(RenderTarget::Window(_))));
        app.world_mut().get_mut::<Window>(screen).unwrap().resolution.set_physical_resolution(2000, 1200);
        app.world_mut().resource_mut::<Play>().menu.scale = Scale::ThreeQuarters;
        app.update();
        let world = app.world();
        let RenderTarget::Image(image) = world.get::<RenderTarget>(camera).unwrap() else { panic!("expected manual scaling") };
        assert_eq!(image.scale_factor, 1.5);
        assert_eq!(world.resource::<Assets<Image>>().get(&image.handle).unwrap().size(), UVec2::new(1500, 900));
    }
}
