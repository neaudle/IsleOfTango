// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The menu's glass: amber letters on a dark screen with the island behind
//! it, every dot of it a whole number of pixels.

use super::{Menu, Page};
use crate::shelf::Next;
use crate::{Play, Stage, harness, roadside::glyph};
use bevy::asset::RenderAssetUsages;
use bevy::camera::{ScalingMode, visibility::RenderLayers};
use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::image::ImageSampler;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use std::sync::atomic::Ordering;

pub type Ink = [u8; 4];
const GLASS: Ink = [9, 18, 23, 222];
const RIM: Ink = [92, 106, 104, 255];
pub const AMBER: Ink = [255, 196, 90, 255];
pub const PAPER: Ink = [255, 243, 214, 255];
pub const DIM: Ink = [150, 158, 146, 255];
pub const DARK: Ink = [22, 24, 22, 255];

/// Dots: in from the rim, down to the first row, and from row to row.
const IN: usize = 12;
const HEAD: usize = 46;
const ROW: usize = 14;
const LINE: usize = 11;
const FOOT: usize = 18;
/// As many rows as there is room for at once.
const SHOWN: usize = 9;
/// The window is at least this many dots across and down.
const ROOM: Vec2 = Vec2::new(256.0, 240.0);
/// From the corner of the window, in dots.
const OFF: f32 = 12.0;

const KEYS: [(&str, &str); 14] = [
    ("W A S D", "DRIVE"),
    ("SPACE", "HANDBRAKE"),
    ("RIGHT CLICK", "LOOK CLOSER"),
    ("CLICK", "CHOMPY FETCHES OR FITS"),
    ("HOLD CLICK", "CHOMPY REELS YOU IN"),
    ("N", "WATCH OR DRIVE"),
    ("A D", "NEXT STORY, WATCHING"),
    ("C  V", "DRIVER'S VIEW  FREE VIEW"),
    ("M  TAB", "MAP  SMALL MAP"),
    ("F", "HEADLAMPS"),
    ("H", "TRAILER ON OR OFF"),
    ("HOLD R", "TOW HOME WHEN STUCK"),
    ("T", "TIME. HOLD TO SKIP AHEAD"),
    ("ESC", "THIS MENU"),
];
const PADS: [(&str, &str); 14] = [
    ("RT LT STICK", "DRIVE"),
    ("A", "HANDBRAKE"),
    ("HOLD LB", "LOOK CLOSER"),
    ("X OR RB", "CHOMPY FETCHES OR FITS"),
    ("HOLD X", "CHOMPY REELS YOU IN"),
    ("Y", "WATCH OR DRIVE"),
    ("LB RB", "NEXT STORY, WATCHING"),
    ("R3  LEFT", "DRIVER'S VIEW  FREE VIEW"),
    ("RIGHT", "MAP. HOLD FOR SMALL MAP"),
    ("UP", "HEADLAMPS"),
    ("B", "TRAILER ON OR OFF"),
    ("HOLD DOWN", "TOW HOME WHEN STUCK"),
    ("VIEW", "TIME. HOLD TO SKIP AHEAD"),
    ("MENU", "THIS MENU"),
];

impl Menu {
    fn lines(&self) -> &'static [(&'static str, &'static str)] {
        match self.page {
            Page::Controls if self.by_pad => &PADS,
            Page::Controls => &KEYS,
            _ => &[],
        }
    }

    /// Where the first row is, and which one it is.
    fn window(&self, rows: usize) -> (usize, usize) {
        let first = (self.at + 1).saturating_sub(SHOWN - 1).min(rows.saturating_sub(SHOWN));
        let lines = self.lines().len() * LINE;
        (HEAD + if lines > 0 { lines + 6 } else { 0 }, first)
    }

    fn size(&self) -> (usize, usize) {
        let rows = self.rows().len();
        let wide = match self.page {
            Page::Controls => 244,
            Page::Front => 188,
            _ => 224,
        };
        (wide, self.window(rows).0 + rows.min(SHOWN) * ROW + FOOT)
    }

    /// The row under a dot of the panel.
    pub(super) fn row_at(&self, dot: Vec2) -> Option<usize> {
        let (rows, wide) = (self.rows().len(), self.size().0 as f32);
        let (top, first) = self.window(rows);
        let k = ((dot.y - top as f32) / ROW as f32).floor();
        ((0.0..rows.min(SHOWN) as f32).contains(&k) && (0.0..wide).contains(&dot.x)).then_some(first + k as usize)
    }

    #[cfg(test)]
    pub(super) fn middle(&self, k: usize) -> Vec2 {
        let (top, first) = self.window(self.rows().len());
        Vec2::new(40.0, (top + (k - first) * ROW + ROW / 2) as f32)
    }
}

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
}

fn draw(menu: &Menu, clock: f64) -> Sheet {
    let (wide, tall) = menu.size();
    let mut sheet = Sheet::new(wide, tall);
    sheet.write("ISLE OF TANGO", IN, 11, 2, AMBER);
    sheet.write(&menu.heading(clock), IN, 31, 1, DIM);
    for (k, (key, what)) in menu.lines().iter().enumerate() {
        sheet.write(key, IN, HEAD + k * LINE, 1, AMBER);
        sheet.write(what, IN + 72, HEAD + k * LINE, 1, PAPER);
    }
    let rows = menu.rows();
    let (top, first) = menu.window(rows.len());
    for (k, row) in rows.iter().enumerate().skip(first).take(SHOWN) {
        let y = top + (k - first) * ROW;
        let (ink, aside) = if k == menu.at { (DARK, DARK) } else { (PAPER, DIM) };
        if k == menu.at {
            sheet.fill(IN - 5..wide - IN + 5, y..y + ROW - 1, AMBER);
        }
        sheet.write(&row.label, IN, y + 3, 1, ink);
        sheet.write(&row.aside, (wide - IN + 1).saturating_sub(row.aside.chars().count() * 6), y + 3, 1, aside);
    }
    // Rows there is no room for.
    for (more, y) in [(first > 0, top - 4), (first + SHOWN < rows.len(), top + SHOWN * ROW + 2)] {
        if more {
            for k in 0..3 {
                sheet.fill(wide / 2 - 6 + k * 5..wide / 2 - 4 + k * 5, y..y + 2, AMBER);
            }
        }
    }
    let foot = match &menu.leave {
        Some(Next::Quit) => "GOODBYE",
        Some(_) => "ONE MOMENT",
        None if crate::save::FAILED.load(Ordering::Relaxed) => "THE LAST SAVE FAILED",
        None => &menu.note,
    };
    sheet.write(foot, IN, tall - 13, 1, AMBER);
    sheet
}

#[derive(Component)]
struct Lens;

#[derive(Component)]
struct Pane;

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, setup)
        .add_systems(Update, (show.in_set(Stage::Show), leave.in_set(Stage::Report)));
}

fn setup(mut commands: Commands, target: Res<harness::Target>, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>) {
    let layer = RenderLayers::layer(1);
    commands.spawn((
        Lens,
        layer.clone(),
        Camera3d::default(),
        Camera { order: 3, clear_color: ClearColorConfig::None, is_active: false, ..default() },
        harness::camera_target(target.windowless),
        Tonemapping::None,
        Projection::Orthographic(OrthographicProjection { scaling_mode: ScalingMode::WindowSize, ..OrthographicProjection::default_3d() }),
        Transform::from_xyz(0., 0., 10.),
    ));
    commands.spawn((
        Pane,
        layer,
        Mesh3d(meshes.add(Rectangle::new(1.0, 1.0))),
        MeshMaterial3d(materials.add(StandardMaterial { unlit: true, alpha_mode: AlphaMode::Blend, ..default() })),
        Transform::default(),
    ));
}

/// What the glass was last drawn for, so that it is drawn only when it changes.
type Drawn = Option<(Vec<super::Row>, usize, String, String, Option<Next>, bool, bool)>;

fn show(
    mut play: ResMut<Play>,
    mut lens: Single<&mut Camera, With<Lens>>,
    pane: Single<(&mut Transform, &MeshMaterial3d<StandardMaterial>), With<Pane>>,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut drawn: Local<Drawn>,
) {
    let up = play.menu_up() && !play.chart.open;
    if lens.is_active != up {
        lens.is_active = up;
    }
    let (Some(glass), Some(logical)) = (lens.physical_target_size(), lens.logical_target_size()) else { return };
    if !up {
        return;
    }
    let (wide, tall) = play.menu.size();
    let (glass, size) = (glass.as_vec2(), Vec2::new(wide as f32, tall as f32));
    let pixels = (glass / ROOM).min_element().floor().max(1.0);
    // From here on in logical pixels, which is what the lens and the mouse go by.
    let dot = pixels * logical.x / glass.x;
    let corner = Vec2::new(OFF * dot, ((logical.y - size.y * dot) * 0.5 / dot).floor().max(0.0) * dot);
    if play.menu.place != Some((corner, dot)) {
        play.menu.place = Some((corner, dot));
    }
    let (mut at, material) = pane.into_inner();
    let middle = corner + size * dot * 0.5;
    let put = Transform::from_xyz(middle.x - logical.x * 0.5, logical.y * 0.5 - middle.y, 0.0).with_scale((size * dot).extend(1.0));
    at.set_if_neq(put);

    let clock = play.game.clock;
    let menu = &play.menu;
    let now = (menu.rows(), menu.at, menu.heading(clock), menu.note.clone(), menu.leave.clone(), menu.by_pad, crate::save::FAILED.load(Ordering::Relaxed));
    if drawn.as_ref() == Some(&now) {
        return;
    }
    let sheet = draw(menu, clock);
    *drawn = Some(now);
    let mut image = Image::new(
        Extent3d { width: sheet.wide as u32, height: sheet.tall as u32, depth_or_array_layers: 1 },
        TextureDimension::D2,
        sheet.dots.into_flattened(),
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    );
    image.sampler = ImageSampler::nearest();
    if let Some(material) = materials.get_mut(&material.0) {
        material.base_color_texture = Some(images.add(image));
    }
}

/// Going is the last thing in a frame, a few after it was asked for, so the
/// glass can say so. What comes next is `main`'s business.
fn leave(play: Res<Play>, mut said: Local<u32>, mut exit: MessageWriter<AppExit>) {
    if let Some(next) = &play.menu.leave {
        *said += 1;
        if *said == 4 {
            if let Ok(mut then) = crate::THEN.lock() {
                *then = next.clone();
            }
            exit.write(AppExit::Success);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everything_fits_the_glass() {
        let mut menu = Menu::default();
        let long = "SEA GLASS 2".to_owned();
        for by_pad in [false, true] {
            for page in [Page::Front, Page::Islands, Page::Island(long.clone()), Page::Sure(long.clone()), Page::Controls] {
                (menu.page, menu.by_pad, menu.name) = (page, by_pad, long.clone());
                let (wide, tall) = menu.size();
                let room = (wide - IN * 2) / 6;
                assert!(menu.heading(1e7).len() <= room, "{:?}", menu.page);
                assert!(Vec2::new(wide as f32 + OFF, tall as f32).cmple(ROOM).all(), "{:?} is {wide} by {tall}", menu.page);
                for (key, what) in menu.lines() {
                    assert!(key.len() <= 11 && 12 + what.len() <= room, "{key} {what}");
                }
            }
        }
    }
}
