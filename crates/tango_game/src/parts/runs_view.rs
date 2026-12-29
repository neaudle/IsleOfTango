// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Regular work, as it looks in the world: the job boards (`notice_view.rs`
//! paints the cards) and what each load fills. A bare nail means they have
//! plenty. A little cooler hangs on a card while the rover has that load
//! aboard, a red tag under one means there is none of it left, and the slate
//! keeps count of what the rover has brought.
//!
//! What was brought is there to be seen going down: fish off the rack,
//! wool out of the bin, feed out of the trough, planks off the rack, and smoke from the bunker
//! on the saddle for as long as there is fuel for the stove.

use crate::notice_view;
use crate::roadside::{board_image, board_width, face};
use crate::scene::{paint, part, srgb};
use bevy::asset::RenderAssetUsages;
use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use tango_core::board::{self, Job, Pinned};
use tango_core::island::{FUEL_RUN, Town};
use tango_core::runs::{Icon, Run};
use tango_core::world::{Look, Obstacle};

/// A puff of smoke: thick in the middle and gone before the edge.
pub fn wisp() -> Image {
    const ACROSS: usize = 48;
    let mid = (ACROSS - 1) as f32 / 2.0;
    let data = (0..ACROSS * ACROSS)
        .flat_map(|n| {
            let r = Vec2::new((n % ACROSS) as f32 - mid, (n / ACROSS) as f32 - mid).length() / mid;
            [255, 255, 255, ((1.0 - r * r).max(0.0).powf(1.5) * 255.0) as u8]
        })
        .collect();
    Image::new(Extent3d { width: ACROSS as u32, height: ACROSS as u32, depth_or_array_layers: 1 }, TextureDimension::D2, data, TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::default())
}

/// A card on one board, and when it is the one that is up.
#[derive(Component)]
struct Card(Job, Pinned);
/// The little cooler hung on it.
#[derive(Component)]
struct Token(Job);
/// The red tag under a regular load they have run right out of.
#[derive(Component)]
struct Out(usize);
/// One of a board's chalk marks: there from this many loads on.
#[derive(Component)]
struct Chalk(u32);
/// Part of what a load filled: there while there is more than this left of it.
#[derive(Component)]
struct Stock(usize, f32);
/// What is in a container only while it is packed, by the thing's index.
#[derive(Component)]
pub struct Load(pub usize);

/// Gates of five the slate has room for.
const GATES: u32 = 10;

const PUFFS: usize = 40;
/// How long a puff lasts and how fast it goes up, s and m/s.
const LASTS: f32 = 15.0;
const RISES: f32 = 2.6;

#[derive(Component)]
struct Puff(usize, Handle<StandardMaterial>);

/// Top of the bunker's stovepipe, and how far the smoke has got.
#[derive(Resource, Default)]
struct Chimney {
    top: Vec3,
    clock: f32,
    /// How well it is drawing: it takes a while to catch and to die down.
    draw: f32,
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Chimney>().add_systems(Startup, setup).add_systems(Update, ((boards, stores, loads).in_set(crate::Stage::Show), smoke.in_set(crate::Stage::Surroundings)));
}

fn block(x: f32, y: f32, z: f32) -> Mesh {
    Mesh::from(Cuboid::new(x, y, z))
}

fn setup(
    mut commands: Commands,
    play: Res<crate::Play>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
    mut chimney: ResMut<Chimney>,
) {
    let game = &play.game;
    for ob in &game.world.obstacles {
        if !matches!(ob.look, Look::JobBoard | Look::Store) {
            continue;
        }
        let root = commands.spawn((Transform::from_translation(ob.centre).with_rotation(Quat::from_rotation_y(ob.yaw)), Visibility::Visible)).id();
        let floor = game.world.height(ob.centre.x, ob.centre.z) - ob.centre.y;
        if ob.look == Look::JobBoard {
            board(&mut commands, &mut meshes, &mut materials, &mut images, &play, root, ob);
        } else if let Some(run) = game.runs.all.get(ob.tint as usize) {
            store(&mut commands, &mut meshes, &mut materials, root, floor, ob.half, ob.tint as usize, run);
        }
    }
    // The bunker on the saddle has a stove in it, and a pipe through the roof.
    if let Some(ob) = game.world.obstacles.iter().find(|o| o.look == Look::Bunker && o.tint == 0) {
        let root = commands.spawn((Transform::from_translation(ob.centre).with_rotation(Quat::from_rotation_y(ob.yaw)), Visibility::Visible)).id();
        let foot = Vec3::new(-ob.half.x * 0.55, ob.half.y + 0.2, ob.half.z * 0.3);
        let iron = paint(&mut materials, 0x33302d, 0.7);
        part(&mut commands, &mut meshes, root, Mesh::from(Cylinder::new(0.09, 1.1)), iron.clone(), Transform::from_translation(foot + Vec3::Y * 0.55));
        part(&mut commands, &mut meshes, root, Mesh::from(Cylinder::new(0.17, 0.05)), iron.clone(), Transform::from_translation(foot + Vec3::Y * 1.2));
        part(&mut commands, &mut meshes, root, Mesh::from(Cylinder::new(0.14, 0.08)), iron, Transform::from_translation(foot + Vec3::Y * 0.06));
        chimney.top = ob.centre + ob.dir_to_world(foot + Vec3::Y * 1.2);
        chimney.draw = if game.runs.all.get(FUEL_RUN).is_some_and(|r| r.store > 0.0) { 1.0 } else { 0.0 };
        let ball = meshes.add(Rectangle::new(2.0, 2.0));
        let soft = images.add(wisp());
        for k in 0..PUFFS {
            let material = materials.add(StandardMaterial { base_color: srgb(0xe9ebec).with_alpha(0.0), base_color_texture: Some(soft.clone()), alpha_mode: AlphaMode::Blend, perceptual_roughness: 1.0, reflectance: 0.0, ..default() });
            commands.spawn((Puff(k, material.clone()), Mesh3d(ball.clone()), MeshMaterial3d(material), Transform::from_translation(chimney.top), Visibility::Hidden, NotShadowCaster));
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn board(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, images: &mut Assets<Image>, play: &crate::Play, root: Entity, ob: &Obstacle) {
    let (floor, half, town) = (play.game.world.height(ob.centre.x, ob.centre.z) - ob.centre.y, ob.half, Town::numbered(ob.tint));
    let post = paint(materials, 0x5b5046, 0.95);
    let planks = [paint(materials, 0x9a8a70, 0.95), paint(materials, 0x8d7d65, 0.95), paint(materials, 0xa3937a, 0.95)];
    let tin = paint(materials, 0x7c3a2c, 0.8);
    // Two posts, eight planks, and a tin lid to keep the rain off the cards.
    for sx in [-1.0, 1.0] {
        part(commands, meshes, root, block(0.1, 2.32, 0.1), post.clone(), Transform::from_xyz(sx * (half.x - 0.05), floor + 1.16, -0.05));
    }
    for k in 0..8 {
        part(commands, meshes, root, block(half.x * 2.0 - 0.02, 0.203, 0.03), planks[k % 3].clone(), Transform::from_xyz(0.004 * (k % 2) as f32, floor + 0.68 + k as f32 * 0.205, 0.015));
    }
    part(commands, meshes, root, block(half.x * 2.0 + 0.24, 0.025, 0.5), tin, Transform::from_xyz(0.0, floor + 2.33, 0.08).with_rotation(Quat::from_rotation_x(0.22)));
    let nail = paint(materials, 0xb23a2c, 0.4);
    let game = &play.game;
    let size = board::CARD;
    for (slot, job) in game.nails(town).into_iter().enumerate().take(board::room(town)) {
        // Pinned by hand, so none hangs quite straight.
        let at = board::hangs(&game.world, ob, slot);
        let lean = Quat::from_rotation_z([0.014, -0.02, -0.01, 0.018, -0.016][slot % 5]);
        part(commands, meshes, root, Mesh::from(Sphere::new(0.014)), nail.clone(), Transform::from_translation(at + Vec3::new(0.0, size.y * 0.5 - 0.014, 0.008)));
        for state in [Pinned::Wanted, Pinned::Thanks] {
            let Some(image) = notice_view::card(game, job, state) else { continue };
            let hung = commands.spawn((Card(job, state), Transform::from_translation(at).with_rotation(lean), Visibility::Hidden, ChildOf(root))).id();
            let painted = materials.add(StandardMaterial { base_color_texture: Some(images.add(image)), perceptual_roughness: 0.9, ..default() });
            part(commands, meshes, hung, face(-size.x * 0.5, size.x * 0.5, size.y, 0.004, false), painted, Transform::IDENTITY);
            part(commands, meshes, hung, block(size.x, size.y, 0.004), paint(materials, 0xcfc6ae, 0.9), Transform::from_xyz(0.0, 0.0, 0.001));
            if state == Pinned::Thanks {
                continue;
            }
            // The rover in tin, hung over the corner of a card it has taken.
            let token = commands.spawn((Token(job), Transform::from_xyz(size.x * 0.5 - 0.13, -size.y * 0.5 + 0.02, 0.02).with_scale(Vec3::splat(1.7)), Visibility::Hidden, ChildOf(hung))).id();
            let (tub, lid, tyre) = (paint(materials, 0xe6dcc3, 0.6), paint(materials, 0xd2562c, 0.6), paint(materials, 0x1b1b1d, 0.8));
            part(commands, meshes, token, block(0.13, 0.065, 0.012), tub, Transform::IDENTITY);
            part(commands, meshes, token, block(0.14, 0.022, 0.014), lid, Transform::from_xyz(0.0, 0.043, 0.0));
            for sx in [-1.0, 1.0] {
                part(commands, meshes, token, Mesh::from(Cylinder::new(0.024, 0.014)), tyre.clone(), Transform::from_xyz(sx * 0.042, -0.036, 0.002).with_rotation(Quat::from_rotation_x(std::f32::consts::FRAC_PI_2)));
            }
            if let Job::Run(k) = job {
                const WORDS: &str = "NONE LEFT";
                const TAG: f32 = 0.0088;
                let (wide, tall) = (board_width(WORDS) as f32 * TAG, 13.0 * TAG);
                let red = materials.add(StandardMaterial { base_color_texture: Some(images.add(board_image(WORDS, 0xb8372b, 0xf4ecd8))), perceptual_roughness: 0.85, ..default() });
                let tag = commands.spawn((Out(k), Transform::from_xyz(-size.x * 0.5 + wide * 0.5 + 0.05, -(size.y + tall) * 0.5 + 0.004, 0.003).with_rotation(Quat::from_rotation_z(-0.02)), Visibility::Hidden, ChildOf(hung))).id();
                part(commands, meshes, tag, face(-wide * 0.5, wide * 0.5, tall, 0.003, false), red, Transform::IDENTITY);
            }
        }
    }
    // The slate, and the marks on it: gates of five, two abreast.
    let slate = Vec3::new(half.x - 0.14, floor + 1.45, 0.036);
    part(commands, meshes, root, block(0.21, 0.72, 0.012), paint(materials, 0x2f3336, 0.9), Transform::from_translation(slate));
    let chalk = paint(materials, 0xe9e7df, 1.0);
    for n in 0..GATES * 5 {
        let (gate, mark) = (n / 5, n % 5);
        let middle = slate + Vec3::new(((gate % 2) as f32 - 0.5) * 0.095, 0.28 - (gate / 2) as f32 * 0.135, 0.008);
        let (shape, at) = if mark < 4 {
            (block(0.011, 0.095, 0.002), Transform::from_translation(middle + Vec3::X * (mark as f32 - 1.5) * 0.02))
        } else {
            (block(0.1, 0.011, 0.002), Transform::from_translation(middle + Vec3::Z * 0.001).with_rotation(Quat::from_rotation_z(0.6)))
        };
        commands.spawn((Chalk(n), Mesh3d(meshes.add(shape)), MeshMaterial3d(chalk.clone()), at, Visibility::Hidden, ChildOf(root)));
    }
}

#[allow(clippy::too_many_arguments)]
fn store(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, root: Entity, floor: f32, h: Vec3, k: usize, run: &Run) {
    let wood = paint(materials, 0x8f8676, 0.95);
    match run.route.icons[1] {
        Icon::Fish => {
            // Two trestles, three rails, split fish hung over them in pairs.
            let tall = h.y * 2.0;
            for (sx, sz) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                let at = Transform::from_xyz(sx * h.x * 0.7, floor + tall * 0.5, sz * (h.z - 0.1)).with_rotation(Quat::from_rotation_z(sx * 0.12));
                part(commands, meshes, root, block(0.07, tall, 0.07), wood.clone(), at);
            }
            let flesh = [paint(materials, 0xe8cfa4, 0.8), paint(materials, 0xd9b27c, 0.8)];
            const PAIRS: usize = 21;
            for rail in 0..3 {
                let y = floor + tall * (1.0 - 0.3 * rail as f32) - 0.04;
                part(commands, meshes, root, block(0.05, 0.05, h.z * 2.0), wood.clone(), Transform::from_xyz(0.0, y, 0.0));
                for n in 0..PAIRS / 3 {
                    // Taken from here and there, not one end first.
                    let order = (rail * 7 + n) * 8 % PAIRS;
                    let pair = commands.spawn((Stock(k, order as f32 / PAIRS as f32), Transform::from_xyz(0.0, y - 0.13, -h.z + 0.28 + n as f32 * 0.24), Visibility::Hidden, ChildOf(root))).id();
                    for side in [-1.0, 1.0] {
                        let lie = Transform::from_xyz(side * 0.045, 0.0, 0.0).with_rotation(Quat::from_rotation_z(side * 0.16));
                        // Tied at the tail, broad at the shoulders.
                        part(commands, meshes, pair, Mesh::from(Sphere::new(1.0)), flesh[(n + rail) % 2].clone(), lie.with_scale(Vec3::new(0.014, 0.15, 0.046)));
                        part(commands, meshes, pair, Mesh::from(Cone::new(0.04, 0.07)), flesh[(n + rail) % 2].clone(), Transform::from_xyz(side * 0.02, 0.15, 0.0).with_rotation(Quat::from_rotation_x(std::f32::consts::PI)).with_scale(Vec3::new(0.2, 1.0, 1.0)));
                    }
                }
            }
        }
        Icon::Wool => {
            let slat = paint(materials, 0x9c8f7a, 0.95);
            let tall = h.y * 2.0;
            part(commands, meshes, root, block(h.x * 2.0, 0.04, h.z * 2.0), slat.clone(), Transform::from_xyz(0.0, floor + 0.06, 0.0));
            for (sx, sz) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                part(commands, meshes, root, block(0.06, tall, 0.06), wood.clone(), Transform::from_xyz(sx * (h.x - 0.045), floor + tall * 0.5, sz * (h.z - 0.045)));
            }
            for t in [0.22, 0.55, 0.88] {
                for s in [-1.0, 1.0] {
                    part(commands, meshes, root, block(0.03, 0.13, h.z * 2.0), slat.clone(), Transform::from_xyz(s * (h.x - 0.015), floor + tall * t, 0.0));
                    part(commands, meshes, root, block(h.x * 2.0, 0.13, 0.03), slat.clone(), Transform::from_xyz(0.0, floor + tall * t, s * (h.z - 0.015)));
                }
            }
            let fleece = [paint(materials, 0xf1ead9, 1.0), paint(materials, 0xdcd3c0, 1.0), paint(materials, 0xb9a98f, 1.0)];
            for n in 0..18 {
                let (x, y, z) = ((n % 2) as f32 - 0.5, (n / 6) as f32, ((n / 2) % 3) as f32 - 1.0);
                let ball = Transform::from_xyz(x * h.x, floor + 0.2 + y * 0.22, z * h.z * 0.6).with_scale(Vec3::new(1.0, 0.8, 1.15));
                commands.spawn((Stock(k, n as f32 / 18.0), Mesh3d(meshes.add(Sphere::new(0.185))), MeshMaterial3d(fleece[n * 5 % 3].clone()), ball, Visibility::Hidden, ChildOf(root)));
            }
        }
        Icon::Timber => {
            // Three bearers, and planks laid on them a row at a time.
            const ACROSS: usize = 4;
            for z in [-0.7, 0.0, 0.7] {
                part(commands, meshes, root, block(h.x * 2.0, 0.12, 0.1), wood.clone(), Transform::from_xyz(0.0, floor + 0.06, z * h.z));
            }
            for (sx, sz) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                part(commands, meshes, root, block(0.06, h.y * 2.0, 0.06), wood.clone(), Transform::from_xyz(sx * (h.x + 0.01), floor + h.y, sz * h.z * 0.7));
            }
            let sawn = [0xe0bd80, 0xd4ae6e, 0xe6c78e].map(|hex| paint(materials, hex, 0.9));
            for n in 0..ACROSS * 6 {
                let (row, col) = (n / ACROSS, n % ACROSS);
                let wide = (h.x * 2.0 - 0.08) / ACROSS as f32;
                let at = Transform::from_xyz((col as f32 - 1.5) * wide, floor + 0.145 + row as f32 * 0.07, ((n * 7 % 5) as f32 - 2.0) * 0.012);
                commands.spawn((Stock(k, n as f32 / (ACROSS * 6) as f32), Mesh3d(meshes.add(block(wide - 0.012, 0.05, h.z * 2.0 - 0.06))), MeshMaterial3d(sawn[n * 5 % 3].clone()), at, Visibility::Hidden, ChildOf(root)));
            }
        }
        Icon::Loaf => {
            // A chest with its lid propped up, so anybody can see how it stands.
            let blue = paint(materials, 0x5b7f96, 0.9);
            let tall = h.y * 2.0;
            for s in [-1.0, 1.0] {
                part(commands, meshes, root, block(0.03, tall, h.z * 2.0), blue.clone(), Transform::from_xyz(s * (h.x - 0.015), floor + tall * 0.5, 0.0));
                part(commands, meshes, root, block(h.x * 2.0, tall, 0.03), blue.clone(), Transform::from_xyz(0.0, floor + tall * 0.5, s * (h.z - 0.015)));
            }
            part(commands, meshes, root, block(h.x * 2.0, 0.03, h.z * 2.0), wood.clone(), Transform::from_xyz(0.0, floor + 0.06, 0.0));
            part(commands, meshes, root, block(0.03, h.x * 2.0, h.z * 2.0 + 0.04), blue, Transform::from_xyz(-h.x - 0.12, floor + tall + h.x * 0.92, 0.0).with_rotation(Quat::from_rotation_z(0.3)));
            let white = paint(materials, 0xf3efe2, 1.0);
            const DEEP: usize = 8;
            for n in 0..DEEP {
                let y = floor + 0.1 + (tall - 0.18) * n as f32 / DEEP as f32;
                commands.spawn((Stock(k, n as f32 / DEEP as f32), Mesh3d(meshes.add(block(h.x * 2.0 - 0.06, (tall - 0.18) / DEEP as f32, h.z * 2.0 - 0.06))), MeshMaterial3d(white.clone()), Transform::from_xyz(0.0, y, 0.0), Visibility::Hidden, ChildOf(root)));
            }
        }
        _ => {
            // Two tarred boards in a V, stopped at the ends, on crossed legs.
            let tar = paint(materials, 0x3d342c, 0.9);
            let top = floor + h.y * 2.0;
            for s in [-1.0, 1.0] {
                part(commands, meshes, root, block(h.x * 2.0, 0.03, 0.26), tar.clone(), Transform::from_xyz(0.0, top - 0.1, s * 0.09).with_rotation(Quat::from_rotation_x(-s * 0.85)));
                part(commands, meshes, root, block(0.03, 0.24, 0.34), tar.clone(), Transform::from_xyz(s * (h.x - 0.02), top - 0.1, 0.0));
                for t in [-1.0, 1.0] {
                    part(commands, meshes, root, block(0.06, h.y * 2.0, 0.05), wood.clone(), Transform::from_xyz(s * (h.x - 0.2), floor + h.y, t * 0.1).with_rotation(Quat::from_rotation_x(t * 0.35)));
                }
            }
            let nuts = [paint(materials, 0xb8935a, 1.0), paint(materials, 0xa37f48, 1.0)];
            for n in 0..12 {
                let order = n * 5 % 12;
                let x = -h.x + 0.14 + n as f32 * (h.x * 2.0 - 0.28) / 11.0;
                let heap = Transform::from_xyz(x, top - 0.1, 0.0).with_scale(Vec3::new(1.3, 0.75, 1.15));
                commands.spawn((Stock(k, order as f32 / 12.0), Mesh3d(meshes.add(Sphere::new(0.1))), MeshMaterial3d(nuts[n % 2].clone()), heap, Visibility::Hidden, ChildOf(root)));
            }
        }
    }
}

fn shown(yes: bool) -> Visibility {
    if yes { Visibility::Inherited } else { Visibility::Hidden }
}

#[allow(clippy::type_complexity)]
fn boards(
    play: Res<crate::Play>,
    mut cards: Query<(&Card, &mut Visibility), (Without<Token>, Without<Out>, Without<Chalk>)>,
    mut tokens: Query<(&Token, &mut Visibility), (Without<Out>, Without<Chalk>)>,
    mut outs: Query<(&Out, &mut Visibility), Without<Chalk>>,
    mut marks: Query<(&Chalk, &mut Visibility)>,
) {
    let game = &play.game;
    for (card, mut seen) in &mut cards {
        seen.set_if_neq(shown(game.pinned(card.0) == Some(card.1)));
    }
    for (token, mut seen) in &mut tokens {
        seen.set_if_neq(shown(game.pinned(token.0) == Some(Pinned::Wanted) && game.aboard(game.job_item(token.0))));
    }
    for (out, mut seen) in &mut outs {
        seen.set_if_neq(shown(game.runs.all.get(out.0).is_some_and(|r| r.store <= 0.05)));
    }
    // A full slate is wiped and begun again.
    let trips = match game.runs.trips() {
        0 => 0,
        n => (n - 1) % (GATES * 5) + 1,
    };
    for (mark, mut seen) in &mut marks {
        seen.set_if_neq(shown(mark.0 < trips));
    }
}

fn stores(play: Res<crate::Play>, mut stock: Query<(&Stock, &mut Visibility)>) {
    for (part, mut seen) in &mut stock {
        seen.set_if_neq(shown(play.game.runs.all.get(part.0).is_some_and(|r| r.store > part.1)));
    }
}

fn loads(play: Res<crate::Play>, mut loads: Query<(&Load, &mut Visibility)>) {
    for (load, mut seen) in &mut loads {
        seen.set_if_neq(shown(play.game.runs.of(load.0).is_some_and(|r| r.packed)));
    }
}

/// Where a puff is this long out of the pipe, how big, and how thick.
fn puff(age: f32, wind: Vec2, wander: f32) -> (Vec3, f32, f32) {
    let t = age * LASTS;
    // The wind takes hold of it as it loses the heat that lifts it.
    let lean = wind * 0.32 * t * (0.25 + 0.75 * age);
    let sway = (wander + t * 0.5).sin() * 0.25 * age;
    let rise = RISES * t * (1.0 - 0.3 * age);
    (Vec3::new(lean.x + sway, rise, lean.y - sway), 0.22 + 4.4 * age.powf(0.8), 0.7 *(age * 14.0).min(1.0) * (1.0 - age).powf(1.2))
}

fn smoke(
    play: Res<crate::Play>,
    time: Res<Time>,
    mut chimney: ResMut<Chimney>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    eye: Single<&Transform, (With<Camera3d>, Without<Puff>)>,
    mut puffs: Query<(&Puff, &mut Transform, &mut Visibility)>,
) {
    let dt = if play.paused || play.waiting { 0.0 } else { play.fixed_dt.unwrap_or(time.delta_secs()).min(0.1) };
    let game = &play.game;
    let lit = game.runs.all.get(FUEL_RUN).is_some_and(|r| r.store > 0.0);
    chimney.draw = (chimney.draw + if lit { dt / 8.0 } else { -dt / 8.0 }).clamp(0.0, 1.0);
    chimney.clock += dt;
    let wind = game.sky_at(Vec2::new(chimney.top.x, chimney.top.z)).wind;
    for (Puff(k, material), mut at, mut seen) in &mut puffs {
        let age = (chimney.clock / LASTS + *k as f32 / PUFFS as f32).fract();
        let (off, size, thick) = puff(age, wind, *k as f32 * 2.4);
        let alpha = thick * chimney.draw;
        seen.set_if_neq(if alpha > 0.004 { Visibility::Visible } else { Visibility::Hidden });
        if alpha > 0.004 {
            *at = Transform::from_translation(chimney.top + off).with_rotation(eye.rotation).with_scale(Vec3::splat(size));
            if let Some(m) = materials.get_mut(material) {
                m.base_color.set_alpha(alpha);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn smoke_goes_up_and_thins_out() {
        let (low, small, _) = puff(0.1, Vec2::new(3.0, 0.0), 0.0);
        let (high, big, thin) = puff(0.95, Vec2::new(3.0, 0.0), 0.0);
        assert!(high.y > low.y + 15.0 && high.x > low.x && big > small * 2.0 && thin < 0.05);
    }
}
