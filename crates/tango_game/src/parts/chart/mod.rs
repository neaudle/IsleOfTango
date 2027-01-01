// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The map: the island itself, small, drawn the way a walker's map is. It
//! has a camera of its own, and nothing on it is in the world. `sheet` is
//! what is printed on it, `view` is how it is held, `margin` is what goes on
//! it afterwards, and this puts them up.

mod ink;
mod letters;
mod margin;
mod sheet;
mod view;

#[cfg(test)]
pub use sheet::on_the_map;
pub use view::{Chart, Hands, hands};

use crate::{CamMode, Island, MainCam, Play, Stage, harness};
use bevy::camera::visibility::{NoFrustumCulling, RenderLayers};
use bevy::camera::{ClearColorConfig, Viewport};
use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::light::{NotShadowCaster, NotShadowReceiver};
use bevy::math::Vec3Swizzles;
use bevy::prelude::*;
use bevy::tasks::{AsyncComputeTaskPool, Task, block_on, poll_once};
use ink::Pen;
use margin::Layer;
use sheet::{Relief, Sheet};

/// What only the map's own camera sees.
const ON_THE_MAP: RenderLayers = RenderLayers::layer(3);
/// How big the folded map is and how far from the corner of the window, in
/// pixels of one 900 high.
const FOLDED: Vec2 = Vec2::new(330.0, 250.0);
const IN: f32 = 20.0;
/// The sea on it is moved once it is this far out, m.
const EBB: f32 = 0.02;

/// The map's camera.
#[derive(Component)]
struct Eye(Option<view::Pose>);

/// Strokes that change, and what they were last drawn for.
#[derive(Component)]
struct Loose {
    draws: fn(&Play, view::Pose) -> Option<Layer>,
    drawn: Option<Layer>,
}

#[derive(Resource)]
struct Printing(Task<Sheet>);

/// One pen to a layer, the first of them at the bottom.
#[derive(Resource)]
struct Pens([Handle<Pen>; 8]);

/// The layers the sheet itself uses. The rest are `Loose`.
const ROADS: usize = 0;
const NAMES: usize = 2;

pub fn plugin(app: &mut App) {
    let mut shaders = app.world_mut().resource_mut::<Assets<Shader>>();
    let _ = shaders.insert(ink::SHADER.id(), Shader::from_wgsl(include_str!("ink.wgsl"), "ink.wgsl"));
    let _ = shaders.insert(sheet::SHADER.id(), Shader::from_wgsl(include_str!("relief.wgsl"), "relief.wgsl"));
    app.add_plugins((MaterialPlugin::<Pen>::default(), MaterialPlugin::<Relief>::default()))
        .add_systems(Startup, (print_sheet, setup))
        .add_systems(Update, (unroll.run_if(resource_exists::<Printing>), (show, redraw).chain().after(crate::camera::place).in_set(Stage::Camera)));
}

fn print_sheet(mut commands: Commands, island: Res<Island>) {
    let world = island.0.clone();
    commands.insert_resource(Printing(AsyncComputeTaskPool::get().spawn(async move { Sheet::print(&world) })));
}

fn setup(mut commands: Commands, target: Res<harness::Target>, mut pens: ResMut<Assets<Pen>>) {
    commands.spawn((
        Eye(None),
        Camera3d::default(),
        // Over the island and under the pause sign and the almanac.
        Camera { order: 1, is_active: false, clear_color: ClearColorConfig::None, ..default() },
        harness::camera_target(target.windowless),
        Projection::Perspective(PerspectiveProjection { fov: view::FOV, near: 10.0, far: 90_000.0, ..default() }),
        Transform::default(),
        Tonemapping::None,
        ON_THE_MAP,
    ));
    let pens = std::array::from_fn(|k| pens.add(Pen { scale: Vec4::X, order: k as f32 + 1.0 }));
    let loose = [(1, margin::comes_and_goes as fn(&Play, view::Pose) -> _), (3, margin::written), (4, margin::stops), (5, margin::rover), (6, margin::margin), (7, margin::notebook)];
    for (pen, draws) in loose {
        commands.spawn((Loose { draws, drawn: None }, MeshMaterial3d::<Pen>(pens[pen].clone()), Transform::default(), Visibility::Hidden, printed()));
    }
    commands.insert_resource(Pens(pens));
}

fn printed() -> impl Bundle {
    (ON_THE_MAP, NoFrustumCulling, NotShadowCaster, NotShadowReceiver)
}

/// The sheet is back from the printer's.
fn unroll(
    mut commands: Commands,
    mut printing: ResMut<Printing>,
    pens: Res<Pens>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut images: ResMut<Assets<Image>>,
    mut reliefs: ResMut<Assets<Relief>>,
    mut plain: ResMut<Assets<StandardMaterial>>,
) {
    let Some(sheet) = block_on(poll_once(&mut printing.0)) else { return };
    commands.remove_resource::<Printing>();
    let relief = reliefs.add(Relief { heights: images.add(sheet.heights), cover: images.add(sheet.cover), tide: Vec4::ZERO });
    commands.spawn((Mesh3d(meshes.add(sheet.land)), MeshMaterial3d(relief), Transform::default(), printed()));
    let card = plain.add(StandardMaterial { unlit: true, cull_mode: None, ..default() });
    commands.spawn((Mesh3d(meshes.add(sheet.built)), MeshMaterial3d(card), Transform::default(), printed()));
    for (pen, mesh) in [(ROADS, sheet.roads), (NAMES, sheet.names)] {
        commands.spawn((Mesh3d(meshes.add(mesh)), MeshMaterial3d(pens.0[pen].clone()), Transform::default(), printed()));
    }
}

/// Which camera is looking, and where the map's one is.
fn show(
    mut play: ResMut<Play>,
    pens: Res<Pens>,
    mut inks: ResMut<Assets<Pen>>,
    mut reliefs: ResMut<Assets<Relief>>,
    eye: Single<(&mut Camera, &mut Transform, &mut Projection, &mut Eye)>,
    output: Res<harness::Target>,
    window: Option<Single<&Window, With<bevy::window::PrimaryWindow>>>,
    mut main: Single<&mut Camera, (With<MainCam>, Without<Eye>)>,
) {
    let play = &mut *play;
    let (mut camera, mut at, mut lens, mut eye) = eye.into_inner();
    let open = play.chart.open;
    let corner = play.chart.in_the_corner(play.cam, play.shot.is_some());
    if main.is_active == open {
        main.is_active = !open;
    }
    if camera.is_active != (open || corner) {
        camera.is_active = open || corner;
    }
    // Use the current output even when the chart camera was asleep last frame.
    let screen = window.map_or_else(|| UVec2::from(output.size), |w| w.physical_size()).max(UVec2::ONE);
    play.chart.glass = screen.as_vec2();
    if !(open || corner) {
        eye.0 = None;
        return;
    }
    // A GPU clear affects the entire shared texture, even outside a viewport.
    // Only the full sheet owns the screen. The relief mesh includes the open sea.
    if open != matches!(camera.clear_color, ClearColorConfig::Custom(_)) {
        camera.clear_color = if open { ClearColorConfig::Custom(Color::srgb_u8(150, 195, 202)) } else { ClearColorConfig::None };
    }
    let mut pixel = play.chart.glass.y / 900.0;
    let viewport = corner.then(|| {
        pixel = pixel.min(play.chart.glass.x / (FOLDED.x + 2.0 * IN));
        let size = (FOLDED * pixel).round().as_uvec2().max(UVec2::ONE);
        let inset = UVec2::splat((IN * pixel).round() as u32).min(screen - size);
        let from = UVec2::new(inset.x, screen.y - inset.y - size.y);
        Viewport { physical_position: from, physical_size: size, ..default() }
    });
    let was = camera.viewport.as_ref().map(|v| (v.physical_position, v.physical_size));
    if was != viewport.as_ref().map(|v| (v.physical_position, v.physical_size)) {
        camera.viewport = viewport;
    }
    let pose = if open { play.chart.now() } else { play.chart.corner(&play.game.world, play.game.shown_rover().0.xz()) };
    eye.0 = Some(pose);
    *at = pose.eye();
    if let Projection::Perspective(lens) = &mut *lens {
        lens.near = pose.away() * 0.08;
    }
    let scale = Vec4::new(pixel, if open { pose.metres() } else { pose.span / FOLDED.y }, 0.0, 0.0);
    for pen in &pens.0 {
        if inks.get(pen).is_some_and(|p| p.scale != scale)
            && let Some(pen) = inks.get_mut(pen)
        {
            pen.scale = scale;
        }
    }
    let sea = play.game.world.tide();
    if reliefs.iter().any(|(_, r)| (r.tide.x - sea).abs() > EBB) {
        for (_, relief) in reliefs.iter_mut() {
            relief.tide.x = sea;
        }
    }
}

/// Draw again whatever is not as it was drawn.
fn redraw(
    mut commands: Commands, play: Res<Play>, eye: Single<&Eye>, mut meshes: ResMut<Assets<Mesh>>,
    mut all: Query<(Entity, &mut Loose, &mut Visibility)>,
) {
    let Some(pose) = eye.0 else { return };
    for (entity, mut loose, mut seen) in &mut all {
        let Some(layer) = (loose.draws)(&play, pose) else {
            seen.set_if_neq(Visibility::Hidden);
            continue;
        };
        seen.set_if_neq(Visibility::Inherited);
        if loose.drawn.as_ref() != Some(&layer) {
            let ink = layer.draw(&play);
            loose.drawn = Some(layer);
            commands.entity(entity).insert(Mesh3d(meshes.add(ink.mesh())));
        }
    }
}

impl Chart {
    /// Folded small, and there is a drive to glance up from.
    fn in_the_corner(&self, cam: CamMode, posed: bool) -> bool {
        self.folded && !self.open && !posed && matches!(cam, CamMode::Chase | CamMode::Mount)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input::tests::{desk, hold};
    use crate::resolution;

    #[test]
    fn tab_keeps_the_drive_visible_even_after_planning_and_resizing() {
        let mut app = desk();
        app.init_resource::<Assets<Pen>>()
            .init_resource::<Assets<Relief>>()
            .init_resource::<Assets<Mesh>>()
            .init_resource::<Assets<Image>>()
            .init_resource::<Assets<StandardMaterial>>()
            .insert_resource(harness::Target { windowless: true, size: (2880, 1800) })
            .add_systems(Startup, setup)
            .add_systems(Update, (show, redraw).chain().after(crate::play::simulate).before(Stage::Report))
            .add_plugins(resolution::plugin);
        let main = app.world_mut().spawn((MainCam, Camera3d::default())).id();
        hold(&mut app, "TAB W", 0.6);
        let eye = app.world_mut().query_filtered::<Entity, With<Eye>>().single(app.world()).unwrap();
        let corner = |app: &App| {
            let world = app.world();
            assert!(world.get::<Camera>(main).unwrap().is_active);
            let camera = world.get::<Camera>(eye).unwrap();
            assert!(camera.is_active && matches!(camera.clear_color, ClearColorConfig::None));
            camera.viewport.as_ref().unwrap().clone()
        };
        let view = corner(&app);
        assert_eq!(view.physical_size, UVec2::new(660, 500));
        assert_eq!(view.physical_position, UVec2::new(40, 1260));
        let before = app.world().get::<Transform>(eye).unwrap().translation;
        hold(&mut app, "W", 0.8);
        assert!(before.distance(app.world().get::<Transform>(eye).unwrap().translation) > 2.0);

        hold(&mut app, "M", 0.1);
        assert!(!app.world().get::<Camera>(main).unwrap().is_active);
        let sheet = app.world().get::<Camera>(eye).unwrap();
        assert!(sheet.viewport.is_none() && matches!(sheet.clear_color, ClearColorConfig::Custom(_)));
        hold(&mut app, "SPACE", 0.1);
        app.world_mut().resource_mut::<harness::Target>().size = (640, 2048);
        app.world_mut().resource_mut::<Play>().menu.scale = resolution::Scale::Native;
        hold(&mut app, "ESC", 0.1);
        let view = corner(&app);
        assert!((view.physical_position + view.physical_size).cmple(UVec2::new(640, 2048)).all());
        hold(&mut app, "TAB", 0.1);
        assert!(!app.world().get::<Camera>(eye).unwrap().is_active);
        assert!(app.world().get::<Camera>(main).unwrap().is_active);
    }
}
