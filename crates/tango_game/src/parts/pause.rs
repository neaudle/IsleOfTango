// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The card that is up while the island is stopped: that it is, and whether
//! it is safe to get up and go. Cut from the same paper as the map, with a
//! small camera of its own, as the folded map has.

use crate::chart::ink::{ALWAYS, Hand, Ink, On, Pen, colour};
use crate::chart::sheet::{INK, PAPER};
use crate::{Play, Stage, harness};
use bevy::camera::visibility::{NoFrustumCulling, RenderLayers};
use bevy::camera::{ClearColorConfig, Viewport};
use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::light::{NotShadowCaster, NotShadowReceiver};
use bevy::prelude::*;

const ON_THE_CARD: RenderLayers = RenderLayers::layer(2);
/// How big it is and how far up from the foot of the window, in pixels of
/// one 900 high.
const HIGH: f32 = 104.0;
const UP: f32 = 36.0;

#[derive(Component)]
struct Eye;

/// The writing on it, and what it says.
#[derive(Component)]
struct Writing(String);

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, setup).add_systems(Update, show.in_set(Stage::Camera));
}

fn setup(mut commands: Commands, target: Res<harness::Target>, mut pens: ResMut<Assets<Pen>>) {
    commands.spawn((
        Eye,
        Camera3d::default(),
        Camera { order: 2, is_active: false, clear_color: ClearColorConfig::None, ..default() },
        harness::camera_target(target.windowless),
        Transform::default(),
        Tonemapping::None,
        ON_THE_CARD,
    ));
    let pen = MeshMaterial3d(pens.add(Pen { scale: Vec4::X, order: 1.0 }));
    commands.spawn((Writing(String::new()), pen, Transform::default(), ON_THE_CARD, NoFrustumCulling, NotShadowCaster, NotShadowReceiver));
}

/// Whether it is safe to go, in one line.
fn line(play: &Play) -> String {
    let shelf = &play.shelf;
    if shelf.path.is_none() {
        return shelf.news.clone().unwrap_or("Nothing is kept of this visit".into());
    }
    if let Some(said) = shelf.trouble.as_ref().or(shelf.news.as_ref()) {
        return said.clone();
    }
    match shelf.kept.map(|t| t.elapsed().as_secs() / 60) {
        _ if shelf.busy() => "Saving".into(),
        None => "Not saved yet".into(),
        Some(0) => "Saved just now".into(),
        Some(1) => "Saved a minute ago".into(),
        Some(n) => format!("Saved {n} minutes ago"),
    }
}

fn show(
    mut commands: Commands,
    play: Res<Play>,
    eye: Single<&mut Camera, With<Eye>>,
    writing: Single<(Entity, &mut Writing, &MeshMaterial3d<Pen>)>,
    mut pens: ResMut<Assets<Pen>>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    let mut camera = eye.into_inner();
    let up = play.paused && !play.still && !play.chart.open;
    if camera.is_active != up {
        camera.is_active = up;
    }
    let Some(glass) = camera.physical_target_size().filter(|s| up && s.min_element() > 0) else { return };
    let what = line(&play);
    let title = Hand { spread: 3.0, ..Hand::plain(14.0, INK) };
    let small = Hand { spread: 0.4, ..Hand::plain(7.4, if play.shelf.trouble.is_some() || play.shelf.news.is_some() { 0xb02a24 } else { INK }) };
    let faint = Hand { ink: 0x7a4a28, ..Hand::plain(6.6, INK) };
    const HOW: &str = "Click, Escape or Menu to go on";
    let wide = small.width(&what).max(faint.width(HOW)).max(title.width("Paused")) + 60.0;

    let pixel = glass.y as f32 / 900.0;
    let size = (Vec2::new(wide, HIGH) * pixel).as_uvec2().clamp(UVec2::ONE, glass);
    let at = UVec2::new((glass.x - size.x) / 2, (glass.y - size.y).saturating_sub((UP * pixel) as u32));
    if camera.viewport.as_ref().is_none_or(|v| (v.physical_position, v.physical_size) != (at, size)) {
        camera.viewport = Some(Viewport { physical_position: at, physical_size: size, ..default() });
    }
    let (entity, mut writing, pen) = writing.into_inner();
    if pens.get(pen).is_some_and(|p| p.scale.x != pixel)
        && let Some(pen) = pens.get_mut(pen)
    {
        pen.scale = Vec4::new(pixel, 1.0, 0.0, 0.0);
    }
    if writing.0 == what {
        return;
    }
    let mut ink = Ink::default();
    // The paper: one stroke of it, broad enough to go over every edge.
    ink.line(On::Glass(Vec2::NEG_X), On::Glass(Vec2::X), HIGH * 2.0, 0.0, colour(PAPER), ALWAYS);
    let corners = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0)].map(|c| On::Glass(c.into()));
    for (thick, rgb) in [(9.0, INK), (6.0, PAPER)] {
        for side in corners.windows(2) {
            ink.line(side[0], side[1], thick, 0.0, colour(rgb), ALWAYS);
        }
    }
    let middle = On::Glass(Vec2::ZERO);
    ink.centred(middle, Vec2::new(0.0, 16.0), "Paused", title);
    ink.centred(middle, Vec2::new(0.0, -9.0), &what, small);
    ink.centred(middle, Vec2::new(0.0, -33.0), HOW, faint);
    commands.entity(entity).insert(Mesh3d(meshes.add(ink.mesh())));
    writing.0 = what;
}
