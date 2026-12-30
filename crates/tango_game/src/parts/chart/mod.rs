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

pub use view::{Chart, Hands, hands};

use crate::{CamMode, Island, MainCam, Play, Stage, harness};
use bevy::camera::visibility::{NoFrustumCulling, RenderLayers};
use bevy::camera::{ClearColorConfig, Viewport};
use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::light::{NotShadowCaster, NotShadowReceiver};
use bevy::math::Vec3Swizzles;
use bevy::prelude::*;
use bevy::tasks::{AsyncComputeTaskPool, Task, block_on, poll_once};
use ink::{Ink, Pen};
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
struct Eye;

/// Strokes that change, and what they were last drawn for.
#[derive(Component)]
struct Loose {
    draws: fn(&Play) -> Option<(String, Ink)>,
    drawn: String,
}

#[derive(Resource)]
struct Printing(Task<Sheet>);

/// One pen to a layer, the first of them at the bottom.
#[derive(Resource)]
struct Pens([Handle<Pen>; 8]);

/// The layers the sheet itself uses. The rest are `Loose`.
const ROADS: usize = 0;
const NAMES: usize = 3;

pub fn plugin(app: &mut App) {
    let mut shaders = app.world_mut().resource_mut::<Assets<Shader>>();
    let _ = shaders.insert(ink::SHADER.id(), Shader::from_wgsl(include_str!("ink.wgsl"), "ink.wgsl"));
    let _ = shaders.insert(sheet::SHADER.id(), Shader::from_wgsl(include_str!("relief.wgsl"), "relief.wgsl"));
    app.add_plugins((MaterialPlugin::<Pen>::default(), MaterialPlugin::<Relief>::default()))
        .add_systems(Startup, setup)
        .add_systems(Update, (unroll.run_if(resource_exists::<Printing>), (show, redraw).chain().after(crate::camera::place).in_set(Stage::Camera)));
}

fn setup(mut commands: Commands, island: Res<Island>, target: Res<harness::Target>, mut pens: ResMut<Assets<Pen>>) {
    let world = island.0.clone();
    commands.insert_resource(Printing(AsyncComputeTaskPool::get().spawn(async move { Sheet::print(&world) })));
    commands.spawn((
        Eye,
        Camera3d::default(),
        // Over the island and under the pause sign and the almanac.
        Camera { order: 1, is_active: false, clear_color: ClearColorConfig::Custom(Color::srgb_u8(150, 195, 202)), ..default() },
        harness::camera_target(target.windowless),
        Projection::Perspective(PerspectiveProjection { fov: view::FOV, near: 10.0, far: 90_000.0, ..default() }),
        Transform::default(),
        Tonemapping::None,
        ON_THE_MAP,
    ));
    let pens = std::array::from_fn(|k| pens.add(Pen { scale: Vec4::X, order: k as f32 + 1.0 }));
    let loose = [(1, margin::comes_and_goes as fn(&Play) -> _), (2, margin::way), (4, margin::written), (5, margin::stops), (6, margin::rover), (7, margin::margin)];
    for (pen, draws) in loose {
        commands.spawn((Loose { draws, drawn: String::new() }, MeshMaterial3d::<Pen>(pens[pen].clone()), Transform::default(), Visibility::Hidden, printed()));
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
    eye: Single<(&mut Camera, &mut Transform, &mut Projection), With<Eye>>,
    mut main: Single<&mut Camera, (With<MainCam>, Without<Eye>)>,
) {
    let play = &mut *play;
    let dt = play.fixed_dt.unwrap_or(play.frame_dt).min(0.1);
    let (mut camera, mut at, mut lens) = eye.into_inner();
    let open = play.chart.open;
    let corner = play.chart.in_the_corner(play.cam, play.shot.is_some());
    if main.is_active == open {
        main.is_active = !open;
    }
    if camera.is_active != (open || corner) {
        camera.is_active = open || corner;
    }
    if let Some(size) = camera.physical_target_size() {
        play.chart.glass = size.as_vec2();
    }
    if !(open || corner) {
        return;
    }
    let pixel = play.chart.glass.y / 900.0;
    let viewport = corner.then(|| {
        let size = (FOLDED * pixel).as_uvec2().max(UVec2::ONE);
        let from = (Vec2::new(IN, 900.0 - IN - FOLDED.y) * pixel).as_uvec2();
        Viewport { physical_position: from, physical_size: size, ..default() }
    });
    let was = camera.viewport.as_ref().map(|v| (v.physical_position, v.physical_size));
    if was != viewport.as_ref().map(|v| (v.physical_position, v.physical_size)) {
        camera.viewport = viewport;
    }
    play.chart.plan(&play.game);
    play.chart.settle(dt);
    let pose = if open { play.chart.now() } else { play.chart.corner(&play.game.world, play.game.shown_rover().0.xz()) };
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
fn redraw(mut commands: Commands, play: Res<Play>, mut meshes: ResMut<Assets<Mesh>>, mut all: Query<(Entity, &mut Loose, &mut Visibility)>) {
    if !play.chart.open && !play.chart.in_the_corner(play.cam, play.shot.is_some()) {
        return;
    }
    for (entity, mut loose, mut seen) in &mut all {
        let Some((what, ink)) = (loose.draws)(&play) else {
            seen.set_if_neq(Visibility::Hidden);
            continue;
        };
        seen.set_if_neq(Visibility::Inherited);
        if loose.drawn != what {
            loose.drawn = what;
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
