// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! One screen-space camera for the menu, inspection, what people say, the hints and the fixed centre ring.
use crate::{Play, Stage, harness, roadside::glyph};
use bevy::asset::RenderAssetUsages;
use bevy::camera::{ScalingMode, visibility::RenderLayers};
use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::image::ImageSampler;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

pub type Ink = [u8; 4];
const GLASS: Ink = [9, 18, 23, 222];
const RIM: Ink = [92, 106, 104, 255];
pub const AMBER: Ink = [255, 196, 90, 255];
pub const PAPER: Ink = [255, 243, 214, 255];
pub const DIM: Ink = [150, 158, 146, 255];
pub const DARK: Ink = [22, 24, 22, 255];

/// A piece of the glass, dot by dot. `look` writes on one too.
pub struct Sheet {
    pub wide: usize,
    pub tall: usize,
    pub dots: Vec<Ink>,
}

impl Sheet {
    pub fn new(wide: usize, tall: usize) -> Self {
        let dots = (0..wide * tall).map(|k| {
            let (x, y) = (k % wide, k / wide);
            let (left, top) = (x.min(wide - 1 - x), y.min(tall - 1 - y));
            match () {
                _ if left + top < 4 => [0; 4],
                _ if left < 1 || top < 1 || left + top < 5 => RIM,
                // The lines of the screen, only just there.
                _ if y % 2 == 0 => [GLASS[0] + 4, GLASS[1] + 5, GLASS[2] + 5, GLASS[3]],
                _ => GLASS,
            }
        });
        Self { wide, tall, dots: dots.collect() }
    }

    /// Nothing on it yet, to be written on over the whole picture.
    pub fn clear(wide: usize, tall: usize) -> Self {
        Self { wide, tall, dots: vec![[0; 4]; wide * tall] }
    }

    /// A slip of glass on it, to read by.
    pub fn slip(&mut self, x: std::ops::Range<usize>, y: std::ops::Range<usize>, rim: Ink) {
        self.fill(x.clone(), y.clone(), rim);
        self.fill(x.start + 1..x.end.saturating_sub(1), y.start + 1..y.end.saturating_sub(1), GLASS);
    }

    pub fn fill(&mut self, x: std::ops::Range<usize>, y: std::ops::Range<usize>, ink: Ink) {
        for y in y.start..y.end.min(self.tall) {
            for x in x.start..x.end.min(self.wide) {
                self.dots[y * self.wide + x] = ink;
            }
        }
    }

    pub fn write(&mut self, text: &str, x: usize, y: usize, big: usize, ink: Ink) {
        for (k, c) in text.chars().flat_map(char::to_uppercase).enumerate() {
            for (row, bits) in glyph(c).iter().enumerate() {
                for col in (0..5).filter(|col| bits >> (4 - col) & 1 == 1) {
                    let (px, py) = (x + (k * 6 + col) * big, y + row * big);
                    self.fill(px..px + big, py..py + big, ink);
                }
            }
        }
    }

    pub fn image(self) -> Image {
        let mut image = Image::new(
            Extent3d { width: self.wide as u32, height: self.tall as u32, depth_or_array_layers: 1 },
            TextureDimension::D2,
            self.dots.into_flattened(),
            TextureFormat::Rgba8UnormSrgb,
            RenderAssetUsages::default(),
        );
        image.sampler = ImageSampler::nearest();
        image
    }
}

pub const MENU: RenderLayers = RenderLayers::layer(1);
pub const LOOK: RenderLayers = RenderLayers::layer(4);
const RING: RenderLayers = RenderLayers::layer(5);
pub const SPEECH: RenderLayers = RenderLayers::layer(6);
pub const HINTS: RenderLayers = RenderLayers::layer(7);
pub const WORKSHOP: RenderLayers = RenderLayers::layer(8);

#[derive(Component, Default)]
pub struct Lens {
    pub inspecting: bool,
    pub speaking: bool,
    pub hinting: bool,
}

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, setup).add_systems(Update, show.in_set(Stage::Report));
}

fn setup(mut commands: Commands, target: Res<harness::Target>, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>) {
    commands.spawn((
        Lens::default(),
        MENU,
        Camera3d::default(),
        Camera { order: 3, clear_color: ClearColorConfig::None, is_active: false, ..default() },
        harness::camera_target(target.windowless),
        Tonemapping::None,
        Projection::Orthographic(OrthographicProjection { scaling_mode: ScalingMode::WindowSize, ..OrthographicProjection::default_3d() }),
        Transform::from_xyz(0., 0., 10.),
    ));

    // A dark edge on either side keeps the fine pale line visible against sky and shade.
    for (inner, outer, colour) in [(3., 4., DARK), (4., 5.5, PAPER), (5.5, 6.5, DARK)] {
        let [r, g, b, _] = colour;
        commands.spawn((
            RING,
            Mesh3d(meshes.add(Annulus::new(inner, outer))),
            MeshMaterial3d(materials.add(StandardMaterial { base_color: Color::srgb_u8(r, g, b), unlit: true, ..default() })),
        ));
    }
}

fn show(play: Res<Play>, lens: Single<(&Lens, &mut Camera, &mut RenderLayers)>) {
    let (lens, mut camera, mut layers) = lens.into_inner();
    let visible = if play.chart.open || play.still.is_some() {
        RenderLayers::none()
    } else if play.menu_up() {
        MENU
    } else if play.workshop.is_some() {
        WORKSHOP
    } else {
        let all = [(play.menu.original.is_some(), MENU), (lens.inspecting, LOOK), (play.menu.centre_ring, RING), (lens.speaking, SPEECH), (lens.hinting, HINTS)];
        all.into_iter().filter(|(on, _)| *on).fold(RenderLayers::none(), |sum, (_, layer)| sum.union(&layer))
    };
    let active = visible != RenderLayers::none();
    if camera.is_active != active {
        camera.is_active = active;
    }
    layers.set_if_neq(visible);
}
