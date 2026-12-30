// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Firewood as it stands (`tango_core::hearth`). Each woodpile is a rack
//! with as much on it as the house has left, the rounds still to split lie
//! by the block, and the axe is in the block until somebody picks it up.
//! Every house with a fire in has smoke at its chimney.

use crate::scene::{paint, srgb};
use crate::village::Bag;
use bevy::asset::RenderAssetUsages;
use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use std::f32::consts::{FRAC_PI_2, PI};
use tango_core::game::Game;
use tango_core::hearth::{self, FULL, LANDS, Pile};
use tango_core::people::{Act, Resident};

pub const BARK: u32 = 0x6d5641;
pub const SPLIT: u32 = 0xd0a873;

/// Some of the logs on a pile: there while it has more than this many evenings.
#[derive(Component)]
struct Logs(usize, f32);
/// One round by the block, likewise.
#[derive(Component)]
struct Round(usize, f32);
/// The axe while it is nobody's.
#[derive(Component)]
struct Axe(usize);
/// What is being split: 0 is the whole log, -1 and 1 the halves of it.
#[derive(Component)]
struct Log(usize, f32);

/// Puffs to a chimney, how long each lasts, s, and how fast it goes up, m/s.
const PUFFS: usize = 20;
const LASTS: f32 = 9.0;
const RISES: f32 = 1.25;
/// How long a fire takes to draw or die down, s.
const CATCHES: f32 = 9.0;
/// Smoke further off than this is not drawn, m.
const FAR: f32 = 900.0;
/// How many thicknesses of smoke there are.
const SHADES: usize = 10;
const THICKEST: f32 = 0.34;

struct Flue {
    house: usize,
    top: Vec3,
    draw: f32,
}

#[derive(Resource, Default)]
struct Smoke {
    flues: Vec<Flue>,
    shades: Vec<Handle<StandardMaterial>>,
    clock: f32,
}

/// Which flue, and which puff of its smoke.
#[derive(Component)]
struct Puff(usize, usize);

/// A puff of smoke: thick in the middle and gone before the edge.
fn wisp() -> Image {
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

pub fn plugin(app: &mut App) {
    app.init_resource::<Smoke>().add_systems(Startup, setup).add_systems(Update, ((stock, chopping).in_set(crate::Stage::Show), smoke.in_set(crate::Stage::Surroundings)));
}

/// Half a log lying along z, flat side down: its bark, and the split wood
/// of its flat side and its ends. The flag says which is which.
pub fn split_log(r: f32, long: f32) -> [(Mesh, bool); 2] {
    let half = Extrusion::new(CircularSegment::new(r, FRAC_PI_2), long);
    let inner = Extrusion::new(CircularSegment::new(r * 0.93, FRAC_PI_2), long + 0.006);
    let drop = Transform::from_xyz(0.0, -r * 0.08, 0.0);
    [(Mesh::from(half), false), (Mesh::from(inner).transformed_by(drop), true)]
}

/// An axe with the end of its handle at the origin, its head up +y and its
/// edge towards -z.
pub fn axe() -> [(Mesh, u32, Transform); 3] {
    let edge = Transform::from_xyz(0.0, 0.66, -0.085);
    [
        (Mesh::from(Cuboid::new(0.026, 0.76, 0.034)), 0xb89a6a, Transform::from_xyz(0.0, 0.32, 0.0)),
        (Mesh::from(Cuboid::new(0.04, 0.075, 0.13)), 0x8c3a2d, Transform::from_xyz(0.0, 0.66, -0.01)),
        (Mesh::from(Cuboid::new(0.014, 0.12, 0.05)), 0xaab0b3, edge),
    ]
}

/// At the block and not stopped for a word.
fn working(p: &Resident) -> bool {
    p.act() == Some(Act::Split) && p.talk.is_none_or(|t| t.passing)
}

fn at_block<'a>(game: &'a Game, pile: &Pile) -> Option<&'a Resident> {
    let (_, spot) = pile.block?;
    game.people.iter().find(|p| working(p) && p.at().distance(spot.at) < 0.8)
}

/// Where the hands of somebody with an axe are, in the world: the left at
/// the end of the handle, and the right further up it.
pub fn hands(game: &Game, p: &Resident) -> Option<[Vec3; 2]> {
    if !working(p) {
        return None;
    }
    let (block, _) = game.hearths.piles.iter().filter_map(|q| q.block).find(|(_, s)| s.at.distance(p.at()) < 0.8)?;
    let ob = &game.world.obstacles[block];
    let s = hearth::swing(hearth::stroke(game.clock, Vec2::new(ob.centre.x, ob.centre.z)));
    let to = Vec3::new(ob.centre.x - p.pos.x, 0.0, ob.centre.z - p.pos.z);
    let (gap, ahead, h) = (to.length(), to.normalize_or(p.forward()), p.build.height);
    // Up over the head with the axe hanging back, and down to the block.
    let struck = ahead * (gap - 0.64) + Vec3::Y * (ob.centre.y + ob.half.y + 0.1 - p.pos.y);
    let raised = ahead * 0.12 * h + Vec3::Y * 0.94 * h;
    let at = p.pos + raised.lerp(struck, s) + ahead * 0.16 * (PI * s).sin();
    let angle = 2.1 + (0.04 - 2.1) * s;
    Some([at, at + (ahead * angle.cos() + Vec3::Y * angle.sin()) * 0.2])
}

fn setup(mut commands: Commands, play: Res<crate::Play>, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>, mut images: ResMut<Assets<Image>>, mut smoke: ResMut<Smoke>) {
    let game = &play.game;
    let world = &game.world;
    let [bark, split, grey, cut] = [BARK, SPLIT, 0x8f8676, 0xb98a52].map(|hex| paint(&mut materials, hex, 0.95));
    for (k, pile) in game.hearths.piles.iter().enumerate() {
        let ob = &world.obstacles[pile.ob];
        let (h, floor) = (ob.half, world.height(ob.centre.x, ob.centre.z) - ob.centre.y);
        let root = commands.spawn((Transform::from_translation(ob.centre).with_rotation(Quat::from_rotation_y(ob.yaw)), Visibility::Visible)).id();
        // Two bearers and a pair of stakes at either end, which stay when the wood has gone.
        let mut rack = Bag::default();
        for x in [-0.6, 0.6] {
            rack.block(&grey, Vec3::new(0.07, 0.08, h.z * 2.0), Vec3::new(x * h.x, floor + 0.04, 0.0));
            for z in [-1.0, 1.0] {
                rack.block(&grey, Vec3::new(0.06, h.y - floor + 0.3, 0.06), Vec3::new(x * h.x, (h.y + floor - 0.3) * 0.5, z * (h.z - 0.03)));
            }
        }
        for z in [-1.0, 1.0] {
            rack.block(&grey, Vec3::new(h.x * 1.5, 0.05, 0.04), Vec3::new(0.0, h.y - 0.1, z * (h.z - 0.03)));
        }
        rack.spawn(&mut commands, &mut meshes, root);
        // Splits across it in rows, gone half a row at a time from the top.
        const THICK: f32 = 0.082;
        let rows = ((h.y - floor - 0.08) / (THICK * 1.75)).floor().max(1.0) as usize;
        let per = ((h.z * 2.0 - 0.14) / (THICK * 1.95)).floor() as usize;
        for row in 0..rows {
            for side in 0..2 {
                let mut bag = Bag::default();
                for n in (0..per).filter(|n| (n * 2 / per).min(1) == side) {
                    let draw = |salt: u32| world.scatter(ob.centre.x as i32 * 7 + n as i32, ob.centre.z as i32 * 5 + row as i32, 960 + salt);
                    let z = (n as f32 - (per - 1) as f32 * 0.5) * THICK * 1.95;
                    let turn = Quat::from_rotation_y(FRAC_PI_2) * Quat::from_rotation_z(draw(0) * 6.3);
                    let at = Transform::from_xyz((draw(1) - 0.5) * 0.06, floor + 0.08 + THICK + row as f32 * THICK * 1.75, z).with_rotation(turn);
                    for (mesh, inner) in split_log(THICK * (1.0 + 0.2 * draw(2)), h.x * 2.0) {
                        bag.add(if inner { &split } else { &bark }, mesh, at);
                    }
                }
                let from = FULL * (row * 2 + side) as f32 / (rows * 2) as f32;
                let lot = commands.spawn((Logs(k, from), Transform::IDENTITY, Visibility::Hidden, ChildOf(root))).id();
                bag.spawn(&mut commands, &mut meshes, lot);
            }
        }

        let Some((b, spot)) = pile.block else { continue };
        let ob = &world.obstacles[b];
        let root = commands.spawn((Transform::from_translation(ob.centre).with_rotation(Quat::from_rotation_y(ob.yaw)), Visibility::Visible)).id();
        let mut bag = Bag::default();
        bag.round(&bark, 0.21, ob.half.y * 2.0, Transform::IDENTITY);
        bag.round(&cut, 0.195, 0.01, Transform::from_xyz(0.0, ob.half.y + 0.002, 0.0));
        bag.spawn(&mut commands, &mut meshes, root);
        // The rounds are tipped out on the far side of it from the pile.
        let from_pile = Vec2::new(ob.centre.x, ob.centre.z) - pile.at;
        let along = (from_pile - (spot.at - Vec2::new(ob.centre.x, ob.centre.z)).normalize_or_zero() * 0.3).normalize_or(Vec2::X);
        for n in 0..6 {
            let out = along * (0.62 + 0.3 * (n % 3) as f32) + along.perp() * ((n / 3) as f32 * 0.36 - 0.18);
            let at = Vec2::new(ob.centre.x, ob.centre.z) + out;
            let ground = world.height(at.x, at.y);
            let mut bag = Bag::default();
            // Some stood on end and some rolled over.
            let lie = if n % 2 == 0 { Quat::from_rotation_y(n as f32) } else { Quat::from_rotation_y(n as f32 * 1.3) * Quat::from_rotation_x(FRAC_PI_2) };
            bag.round(&bark, 0.125, 0.3, Transform::IDENTITY);
            bag.round(&cut, 0.115, 0.306, Transform::IDENTITY);
            let heap = commands.spawn((Round(k, n as f32 * 0.8), Transform::from_xyz(at.x, ground + if n % 2 == 0 { 0.15 } else { 0.12 }, at.y).with_rotation(lie), Visibility::Hidden)).id();
            bag.spawn(&mut commands, &mut meshes, heap);
        }
        // Bitten into the top, with its handle out towards whoever is next.
        let to = ob.to_local(Vec3::new(spot.at.x, ob.centre.y, spot.at.y)).normalize_or(Vec3::X);
        let up = (to * Vec3::new(1.0, 0.0, 1.0)).normalize_or(Vec3::X) * 0.72 + Vec3::Y * 0.69;
        // From the head back down to the end of the handle.
        let y = -up.normalize();
        let edge = (Vec3::NEG_Y - y * -y.y).normalize_or(Vec3::NEG_Z);
        let turn = Quat::from_mat3(&Mat3::from_cols(y.cross(-edge), y, -edge));
        let head = Vec3::new(0.0, ob.half.y + 0.05, 0.0);
        let idle = commands.spawn((Axe(k), Transform::from_translation(head - turn * Vec3::new(0.0, 0.66, -0.06)).with_rotation(turn), Visibility::Hidden, ChildOf(root))).id();
        for (mesh, hex, at) in axe() {
            commands.spawn((Mesh3d(meshes.add(mesh)), MeshMaterial3d(paint(&mut materials, hex, 0.6)), at, ChildOf(idle)));
        }
        let mut whole = Bag::default();
        whole.round(&bark, 0.1, 0.3, Transform::IDENTITY);
        whole.round(&cut, 0.092, 0.306, Transform::IDENTITY);
        let log = commands.spawn((Log(k, 0.0), Transform::IDENTITY, Visibility::Hidden, ChildOf(root))).id();
        whole.spawn(&mut commands, &mut meshes, log);
        for side in [-1.0, 1.0] {
            let mut bag = Bag::default();
            // Stood on end with the flat side inwards.
            let stood = Transform::from_rotation(Quat::from_rotation_y(FRAC_PI_2 * side) * Quat::from_rotation_x(FRAC_PI_2) * Quat::from_rotation_z(PI));
            for (mesh, inner) in split_log(0.1, 0.3) {
                bag.add(if inner { &split } else { &bark }, mesh, stood);
            }
            let half = commands.spawn((Log(k, side), Transform::IDENTITY, Visibility::Hidden, ChildOf(root))).id();
            bag.spawn(&mut commands, &mut meshes, half);
        }
    }

    // A flue for every house anybody lives in. The rest have no use for one.
    let homes: std::collections::BTreeSet<usize> = game.people.iter().filter_map(|p| p.house).collect();
    let soft = images.add(wisp());
    smoke.shades = (0..SHADES)
        .map(|n| {
            let alpha = THICKEST * (n + 1) as f32 / SHADES as f32;
            materials.add(StandardMaterial { base_color: srgb(0xdfe3e6).with_alpha(alpha), base_color_texture: Some(soft.clone()), alpha_mode: AlphaMode::Blend, perceptual_roughness: 1.0, reflectance: 0.0, ..default() })
        })
        .collect();
    let sheet = meshes.add(Rectangle::new(2.0, 2.0));
    for house in homes {
        let top = hearth::flue(world, house);
        let f = smoke.flues.len();
        smoke.flues.push(Flue { house, top, draw: if game.hearths.lit.contains(&house) { 1.0 } else { 0.0 } });
        for n in 0..PUFFS {
            commands.spawn((Puff(f, n), Mesh3d(sheet.clone()), MeshMaterial3d(smoke.shades[0].clone()), Transform::from_translation(top), Visibility::Hidden, NotShadowCaster));
        }
    }
}

fn shown(yes: bool) -> Visibility {
    if yes { Visibility::Inherited } else { Visibility::Hidden }
}

fn stock(play: Res<crate::Play>, mut logs: Query<(&Logs, &mut Visibility), Without<Round>>, mut rounds: Query<(&Round, &mut Visibility), Without<Logs>>) {
    let piles = &play.game.hearths.piles;
    for (lot, mut seen) in &mut logs {
        seen.set_if_neq(shown(piles.get(lot.0).is_some_and(|p| p.wood > lot.1)));
    }
    for (round, mut seen) in &mut rounds {
        seen.set_if_neq(shown(piles.get(round.0).is_some_and(|p| p.rounds > round.1)));
    }
}

fn chopping(play: Res<crate::Play>, mut axes: Query<(&Axe, &mut Visibility), Without<Log>>, mut logs: Query<(&Log, &mut Transform, &mut Visibility), Without<Axe>>) {
    let game = &play.game;
    let busy: Vec<bool> = game.hearths.piles.iter().map(|p| at_block(game, p).is_some()).collect();
    for (axe, mut seen) in &mut axes {
        seen.set_if_neq(shown(!busy[axe.0]));
    }
    for (Log(k, side), mut at, mut seen) in &mut logs {
        let block = game.hearths.piles[*k].block.filter(|_| busy[*k]).map(|(b, _)| &game.world.obstacles[b]);
        let Some(ob) = block else {
            seen.set_if_neq(Visibility::Hidden);
            continue;
        };
        let t = hearth::stroke(game.clock, Vec2::new(ob.centre.x, ob.centre.z));
        let top = ob.half.y + 0.155;
        if *side == 0.0 {
            // Stood up on the block once the axe is out of the way.
            seen.set_if_neq(shown((0.5..LANDS).contains(&t)));
            *at = Transform::from_xyz(0.0, top, 0.0).with_scale(Vec3::splat(((t - 0.5) / 0.15).clamp(0.01, 1.0)));
        } else {
            // And off it either way in halves.
            let since = t - LANDS;
            seen.set_if_neq(shown((0.0..1.5).contains(&since)));
            let floor = game.world.height(ob.centre.x, ob.centre.z) - ob.centre.y + 0.06;
            let y = (top + 0.9 * since - 4.9 * since * since).max(floor);
            let down = ((top + 0.02 - y) / (top - floor)).clamp(0.0, 1.0);
            *at = Transform::from_xyz(side * (0.05 + 0.32 * (since / 0.45).clamp(0.0, 1.0)), y, 0.0).with_rotation(Quat::from_rotation_z(-side * FRAC_PI_2 * down));
        }
    }
}

/// Where a puff is this far through its time, how big, and how thick.
fn puff(age: f32, wind: Vec2, wander: f32) -> (Vec3, f32, f32) {
    let t = age * LASTS;
    let lean = wind * 0.3 * t * (0.2 + 0.8 * age);
    let sway = (wander + t * 0.6).sin() * 0.2 * age;
    (Vec3::new(lean.x + sway, RISES * t * (1.0 - 0.35 * age), lean.y - sway), 0.16 + 2.1 * age.powf(0.65), (age * 12.0).min(1.0) * (1.0 - age).powf(1.3))
}

fn smoke(
    play: Res<crate::Play>,
    time: Res<Time>,
    mut smoke: ResMut<Smoke>,
    eye: Single<&Transform, (With<crate::MainCam>, Without<Puff>)>,
    mut puffs: Query<(&Puff, &mut Transform, &mut Visibility, &mut MeshMaterial3d<StandardMaterial>)>,
) {
    let dt = if play.paused || play.waiting { 0.0 } else { play.fixed_dt.unwrap_or(time.delta_secs()).min(0.1) };
    let game = &play.game;
    smoke.clock += dt;
    let still = play.shot.is_some();
    for flue in &mut smoke.flues {
        let lit = game.hearths.lit.contains(&flue.house);
        // A picture of a minute is of a fire that has been in a while.
        let step = if still { 1.0 } else { dt / CATCHES };
        flue.draw = (flue.draw + if lit { step } else { -step }).clamp(0.0, 1.0);
    }
    let winds: Vec<Option<Vec2>> = smoke.flues.iter().map(|f| (f.draw > 0.0 && f.top.distance(eye.translation) < FAR).then(|| game.sky_at(Vec2::new(f.top.x, f.top.z)).wind)).collect();
    for (Puff(f, n), mut at, mut seen, mut paint) in &mut puffs {
        let Some(wind) = winds[*f] else {
            seen.set_if_neq(Visibility::Hidden);
            continue;
        };
        let flue = &smoke.flues[*f];
        let age = (smoke.clock / LASTS + *n as f32 / PUFFS as f32 + *f as f32 * 0.137).fract();
        let (off, size, thick) = puff(age, wind, (*n * 5 + *f) as f32);
        let shade = (thick * flue.draw * SHADES as f32) as usize;
        seen.set_if_neq(if shade > 0 { Visibility::Visible } else { Visibility::Hidden });
        if shade > 0 {
            *at = Transform::from_translation(flue.top + off).with_rotation(eye.rotation).with_scale(Vec3::splat(size));
            let of = &smoke.shades[(shade - 1).min(SHADES - 1)];
            if paint.0 != *of {
                paint.0 = of.clone();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn smoke_goes_up_and_downwind_and_thins_out() {
        let (low, small, _) = puff(0.1, Vec2::new(3.0, 0.0), 0.0);
        let (high, big, thin) = puff(0.95, Vec2::new(3.0, 0.0), 0.0);
        assert!(high.y > low.y + 5.0 && high.x > low.x && big > small * 2.0 && thin < 0.05);
    }
}
