// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The try-out yard behind the depot, drawn: banked earth on a finer mesh
//! than the land's, logs and beams as the timber they are, a name on a
//! post at the foot of each, and the slate by the way in. Its shape is
//! `tango_core`'s (`world/trials.rs`); nothing here is felt by a wheel.

use crate::roadside::{board_image, board_width, face};
use crate::scene::{paint, part};
use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use std::f32::consts::FRAC_PI_2;
use tango_core::tries::AUKLET;
use tango_core::world::trials::{BEAM, BEAM_HALF, BEAM_OUT, BEAM_RAMP, HILL, LOG, LOGS, Shape, TOP, Trial, beams_at, log_at};
use tango_core::world::{Look, World};

/// How finely the earth is drawn, m.
const CELL: f32 = 0.045;
/// Metres of board per painted dot: these are read from beside them.
const POST_DOT: f32 = 0.0085;
const SLATE_DOT: f32 = 0.0105;
const CREAM: u32 = 0xeee8d5;
const INK: u32 = 0x23262b;
const SLATE: u32 = 0x2f3336;
const BLUE: u32 = 0x86b8dc;
const ORANGE: u32 = 0xf0893c;

/// The rover's own tick on the slate, by trial.
#[derive(Component)]
struct Tick(usize);

/// What the earth is drawn with: rain darkens it like the ground round it.
#[derive(Resource)]
struct Earthwork(Handle<StandardMaterial>);

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, setup).add_systems(Update, (ticks.in_set(crate::Stage::Show), damp.in_set(crate::Stage::Surroundings)));
}

fn block(x: f32, y: f32, z: f32) -> Mesh {
    Mesh::from(Cuboid::new(x, y, z))
}

fn setup(mut commands: Commands, play: Res<crate::Play>, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>, mut images: ResMut<Assets<Image>>) {
    let world = &play.game.world;
    let earth = materials.add(StandardMaterial { base_color: Color::WHITE, perceptual_roughness: 0.95, reflectance: 0.12, ..default() });
    commands.insert_resource(Earthwork(earth.clone()));
    let timber = [0x8a7757, 0x7d6b4e, 0x95825f].map(|c| paint(&mut materials, c, 0.95));
    for t in &world.trials.all {
        match t.shape {
            Shape::Logs => logs(&mut commands, &mut meshes, &mut materials, world, t),
            Shape::Beams => beams(&mut commands, &mut meshes, &timber, world, t),
            Shape::Humps | Shape::Lean => {
                let (lo, hi) = (Vec2::new(-t.half - 0.7, -0.1), Vec2::new(t.half + 0.7, t.long + 0.1));
                commands.spawn((Mesh3d(meshes.add(earthwork(world, t, lo, hi))), MeshMaterial3d(earth.clone())));
            }
            Shape::Climb(_) => {}
        }
    }
    // The hill is one heap with several ways up it.
    if let Some(first) = world.trials.all.iter().find(|t| t.climb()) {
        let (mut lo, mut hi) = (Vec2::MAX, Vec2::MIN);
        for t in world.trials.all.iter().filter(|t| t.climb()) {
            for corner in [(-1.0, -0.1), (1.0, -0.1), (-1.0, t.long + TOP + HILL), (1.0, t.long + TOP + HILL)] {
                let p = first.local(t.at(Vec2::new(corner.0 * (t.half + HILL), corner.1)));
                (lo, hi) = (lo.min(p), hi.max(p));
            }
        }
        commands.spawn((Mesh3d(meshes.add(earthwork(world, first, lo, hi))), MeshMaterial3d(earth)));
    }
    for ob in world.obstacles.iter().filter(|o| matches!(o.look, Look::TrialPost | Look::TrialSlate)) {
        let root = commands.spawn((Transform::from_translation(ob.centre).with_rotation(Quat::from_rotation_y(ob.yaw)), Visibility::Visible)).id();
        let h = ob.half;
        if ob.look == Look::TrialSlate {
            let floor = world.height(ob.centre.x, ob.centre.z) - ob.centre.y;
            slate(&mut commands, &mut meshes, &mut materials, &mut images, &world.trials.all, root, floor, h);
            continue;
        }
        let Some(t) = world.trials.all.get(ob.tint as usize) else { continue };
        part(&mut commands, &mut meshes, root, block(h.x * 2.0, h.y * 2.0, h.z * 2.0), timber[0].clone(), Transform::IDENTITY);
        let (wide, tall) = (board_width(t.name) as f32 * POST_DOT, 13.0 * POST_DOT);
        let at = Vec3::new(0.0, h.y - tall * 0.5 + 0.02, h.z + 0.008);
        let painted = materials.add(StandardMaterial { base_color_texture: Some(images.add(board_image(t.name, CREAM, INK))), perceptual_roughness: 0.85, ..default() });
        part(&mut commands, &mut meshes, root, face(-wide * 0.5, wide * 0.5, tall, 0.009, false), painted, Transform::from_translation(at));
        part(&mut commands, &mut meshes, root, block(wide, tall, 0.016), timber[1].clone(), Transform::from_translation(at));
    }
}

/// What has been banked up over part of the yard, in one trial's own frame.
fn earthwork(world: &World, t: &Trial, lo: Vec2, hi: Vec2) -> Mesh {
    let (n, m) = (((hi - lo) / CELL).ceil().as_uvec2() + 1).into();
    // Down each row to the right, and row by row back towards the start.
    let points: Vec<Vec2> = (0..n * m).map(|k| t.at(Vec2::new(lo.x + (k % n) as f32 * CELL, hi.y - (k / n) as f32 * CELL))).collect();
    let up: Vec<_> = points.iter().map(|p| world.raised(p.x, p.y)).collect();
    let (mut positions, mut normals, mut colours) = (Vec::new(), Vec::new(), Vec::new());
    for (p, up) in points.iter().zip(&up) {
        // Its hem is tucked under the land.
        let rise = up.map_or(-0.012, |up| up.rise + 0.004);
        positions.push([p.x, world.untrodden(p.x, p.y) + rise, p.y]);
        let slope = up.map_or(Vec2::ZERO, |up| up.slope);
        normals.push(Vec3::new(-slope.x, 1.0, -slope.y).normalize().to_array());
        let [r, g, b] = world.colour(p.x, p.y, &world.land(p.x, p.y));
        colours.push(Color::srgb(r, g, b).to_linear().to_f32_array());
    }
    let mut indices: Vec<u32> = Vec::new();
    for j in 0..m - 1 {
        for i in 0..n - 1 {
            let (a, b, c, d) = (j * n + i, (j + 1) * n + i, j * n + i + 1, (j + 1) * n + i + 1);
            if [a, b, c, d].iter().any(|&k| up[k as usize].is_some()) {
                indices.extend([a, b, c, c, b, d]);
            }
        }
    }
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colours)
        .with_inserted_indices(Indices::U32(indices))
}

/// Where a point in a trial's frame is, so high above the yard, and turned
/// to look along it.
fn on(world: &World, t: &Trial, x: f32, y: f32, high: f32) -> Transform {
    let p = t.at(Vec2::new(x, y));
    Transform::from_xyz(p.x, world.untrodden(p.x, p.y) + high, p.y).looking_to(Vec3::new(t.way.x, 0.0, t.way.y), Vec3::Y)
}

fn logs(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, world: &World, t: &Trial) {
    let bark = [paint(materials, 0x6a5641, 0.95), paint(materials, 0x77624a, 0.95)];
    let sawn = paint(materials, 0xc9ab78, 0.9);
    for (k, proud) in LOGS.iter().enumerate() {
        let at = on(world, t, 0.0, log_at(k), proud - LOG);
        let lie = at.with_rotation(at.rotation * Quat::from_rotation_z(FRAC_PI_2));
        commands.spawn((Mesh3d(meshes.add(Cylinder::new(LOG, t.half * 2.0))), MeshMaterial3d(bark[k % 2].clone()), lie));
        // Pale where the saw went through.
        commands.spawn((Mesh3d(meshes.add(Cylinder::new(LOG - 0.012, t.half * 2.0 + 0.006))), MeshMaterial3d(sawn.clone()), lie));
    }
}

fn beams(commands: &mut Commands, meshes: &mut Assets<Mesh>, timber: &[Handle<StandardMaterial>; 3], world: &World, t: &Trial) {
    let mut put = |mesh: Mesh, k: usize, at: Transform| {
        commands.spawn((Mesh3d(meshes.add(mesh)), MeshMaterial3d(timber[k % 3].clone()), at));
    };
    let (from, to) = (BEAM_RAMP, t.long - BEAM_RAMP);
    const THICK: f32 = 0.05;
    // Short lengths butted end to end, which is how they come to wander.
    const LENGTHS: usize = 6;
    let each = (to - from) / LENGTHS as f32;
    for k in 0..LENGTHS {
        let (a, b) = (from + k as f32 * each, from + (k + 1) as f32 * each);
        let (xa, xb) = (beams_at(a, t.long), beams_at(b, t.long));
        let turn = Quat::from_rotation_y(-(xb - xa).atan2(each));
        for (n, side) in [-BEAM_OUT, BEAM_OUT].into_iter().enumerate() {
            let at = on(world, t, (xa + xb) * 0.5 + side, (a + b) * 0.5, BEAM - THICK * 0.5);
            put(block(BEAM_HALF * 2.0, THICK, each + 0.004), k + n, at.with_rotation(at.rotation * turn));
        }
    }
    // A trestle under every joint.
    for k in 0..=LENGTHS {
        let y = from + k as f32 * each;
        let x = beams_at(y, t.long);
        let cap = BEAM - THICK;
        put(block((BEAM_OUT + BEAM_HALF) * 2.0 + 0.04, 0.045, 0.06), 1, on(world, t, x, y, cap - 0.0225));
        for side in [-1.0, 1.0] {
            put(block(0.05, cap, 0.05), 0, on(world, t, x + side * BEAM_OUT, y, cap * 0.5 - 0.02));
        }
    }
    // A boarded ramp at either end, with cleats across it.
    let (run, tip) = (BEAM_RAMP.hypot(BEAM), BEAM.atan2(BEAM_RAMP));
    for (middle, tip) in [(BEAM_RAMP * 0.5, tip), (t.long - BEAM_RAMP * 0.5, -tip)] {
        let at = on(world, t, 0.0, middle, BEAM * 0.5 - 0.015);
        let at = at.with_rotation(at.rotation * Quat::from_rotation_x(tip));
        for k in 0..5 {
            let wide = t.half * 2.0 / 5.0;
            let x = -t.half + wide * (k as f32 + 0.5);
            put(block(wide - 0.006, 0.03, run), k, at * Transform::from_xyz(x, 0.0, 0.0));
        }
        for k in 0..4 {
            put(block(t.half * 2.0, 0.008, 0.02), 1, at * Transform::from_xyz(0.0, 0.018, (k as f32 - 1.5) * run * 0.24));
        }
    }
}

/// A chalked tick: a short stroke down and a long one up.
fn tick(meshes: &mut Assets<Mesh>, commands: &mut Commands, root: Entity, chalk: &Handle<StandardMaterial>) {
    part(commands, meshes, root, block(0.014, 0.05, 0.003), chalk.clone(), Transform::from_xyz(-0.028, -0.014, 0.0).with_rotation(Quat::from_rotation_z(0.7)));
    part(commands, meshes, root, block(0.014, 0.115, 0.003), chalk.clone(), Transform::from_xyz(0.022, 0.012, 0.001).with_rotation(Quat::from_rotation_z(-0.55)));
}

/// A line for everything in the yard, with the old cooler's ticks and yours.
#[allow(clippy::too_many_arguments)]
fn slate(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, images: &mut Assets<Image>, all: &[Trial], root: Entity, floor: f32, h: Vec3) {
    let post = paint(materials, 0x5b5046, 0.95);
    let tin = paint(materials, 0x7c3a2c, 0.8);
    let ground = paint(materials, SLATE, 0.9);
    let row = 13.0 * SLATE_DOT;
    let (wide, tall) = (h.x * 2.0 - 0.16, row * all.len() as f32 + 0.24);
    let top = floor + h.y * 2.0 - 0.08;
    for side in [-1.0, 1.0] {
        part(commands, meshes, root, block(0.09, h.y * 2.0, 0.09), post.clone(), Transform::from_xyz(side * (h.x - 0.045), floor + h.y, 0.0));
    }
    part(commands, meshes, root, block(wide, tall, 0.03), ground, Transform::from_xyz(0.0, top - tall * 0.5, 0.0));
    part(commands, meshes, root, block(h.x * 2.0 + 0.2, 0.025, 0.4), tin, Transform::from_xyz(0.0, floor + h.y * 2.0 + 0.03, 0.03).with_rotation(Quat::from_rotation_x(0.2)));
    let chalks = [BLUE, ORANGE].map(|c| paint(materials, c, 1.0));
    let column = [wide * 0.5 - 0.42, wide * 0.5 - 0.16];
    // Whose column is whose: a small cooler over each, in its own chalk.
    for (x, chalk) in column.into_iter().zip(&chalks) {
        let at = Vec3::new(x, top - 0.11, 0.018);
        part(commands, meshes, root, block(0.13, 0.06, 0.004), chalk.clone(), Transform::from_translation(at));
        part(commands, meshes, root, block(0.145, 0.016, 0.004), chalk.clone(), Transform::from_translation(at + Vec3::Y * 0.044));
        for side in [-0.04, 0.04] {
            part(commands, meshes, root, Mesh::from(Cylinder::new(0.02, 0.004)), chalk.clone(), Transform::from_translation(at + Vec3::new(side, -0.042, 0.0)).with_rotation(Quat::from_rotation_x(FRAC_PI_2)));
        }
    }
    for (k, t) in all.iter().enumerate() {
        let y = top - 0.2 - row * (k as f32 + 0.5);
        let long = board_width(t.name) as f32 * SLATE_DOT;
        let left = -wide * 0.5 + 0.03;
        let lettered = materials.add(StandardMaterial { base_color_texture: Some(images.add(board_image(t.name, SLATE, 0xe9e7df))), perceptual_roughness: 0.95, ..default() });
        part(commands, meshes, root, face(left, left + long, row * 0.94, 0.017, false), lettered, Transform::from_xyz(0.0, y, 0.0));
        if AUKLET.contains(&t.tag) {
            let it = commands.spawn((Transform::from_xyz(column[0], y, 0.018), Visibility::Inherited, ChildOf(root))).id();
            tick(meshes, commands, it, &chalks[0]);
        }
        let it = commands.spawn((Tick(k), Transform::from_xyz(column[1], y, 0.018).with_rotation(Quat::from_rotation_z([0.05, -0.08, 0.1][k % 3])), Visibility::Hidden, ChildOf(root))).id();
        tick(meshes, commands, it, &chalks[1]);
    }
}

fn ticks(play: Res<crate::Play>, mut marks: Query<(&Tick, &mut Visibility)>) {
    for (mark, mut seen) in &mut marks {
        seen.set_if_neq(if play.game.tries.done(mark.0) { Visibility::Inherited } else { Visibility::Hidden });
    }
}

fn damp(play: Res<crate::Play>, earth: Res<Earthwork>, mut materials: ResMut<Assets<StandardMaterial>>, mut shown: Local<Option<f32>>) {
    let wet = (play.game.sky.wet * 20.0).round() / 20.0;
    if *shown == Some(wet) {
        return;
    }
    if let Some(m) = materials.get_mut(&earth.0) {
        let shade = 1.0 - 0.38 * wet;
        m.base_color = Color::linear_rgb(shade, shade, shade);
        m.perceptual_roughness = 0.95 - 0.4 * wet;
        *shown = Some(wet);
    }
}
