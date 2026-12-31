// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Fires (`tango_core::fires`) and the firewood racked by the houses
//! (`tango_core::woodpiles`), or the peat stacked there, as much of it as there is.
//! Every house with a fire in has smoke at its chimney.

use crate::scene::{paint, srgb};
use crate::village::Bag;
use bevy::asset::RenderAssetUsages;
use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use std::f32::consts::FRAC_PI_2;
use tango_core::fires;
use tango_core::woodpiles::FULL;
use tango_core::world::Look;

const BARK: u32 = 0x6d5641;
const SPLIT: u32 = 0xd0a873;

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

/// Some of the splits on a rack: whose pile, and how much there has to be of
/// it for these to be there.
#[derive(Component)]
struct Splits(usize, f32);

/// Which flue, and which puff of its smoke.
#[derive(Component)]
struct Puff(usize, usize);

/// A puff of smoke: thick in the middle and gone before the edge.
pub(crate) fn wisp() -> Image {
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
    app.init_resource::<Smoke>().add_systems(Startup, setup).add_systems(Update, (smoke, splits).in_set(crate::Stage::Surroundings));
}

/// Half a log lying along z, flat side down: its bark, and the split wood
/// of its flat side and its ends. The flag says which is which.
fn split_log(r: f32, long: f32) -> [(Mesh, bool); 2] {
    let half = Extrusion::new(CircularSegment::new(r, FRAC_PI_2), long);
    let inner = Extrusion::new(CircularSegment::new(r * 0.93, FRAC_PI_2), long + 0.006);
    let drop = Transform::from_xyz(0.0, -r * 0.08, 0.0);
    [(Mesh::from(half), false), (Mesh::from(inner).transformed_by(drop), true)]
}

fn setup(mut commands: Commands, play: Res<crate::Play>, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>, mut images: ResMut<Assets<Image>>, mut smoke: ResMut<Smoke>) {
    let game = &play.game;
    let world = &game.world;
    let [bark, split, grey] = [BARK, SPLIT, 0x8f8676].map(|hex| paint(&mut materials, hex, 0.95));
    let sods = [0x4b382b, 0x5b4535, 0x3d2e25].map(|hex| paint(&mut materials, hex, 1.0));
    for (place, ob) in world.obstacles.iter().enumerate().filter(|(_, o)| o.look == Look::Woodpile) {
        let (h, floor) = (ob.half, world.height(ob.centre.x, ob.centre.z) - ob.centre.y);
        let root = commands.spawn((Transform::from_translation(ob.centre).with_rotation(Quat::from_rotation_y(ob.yaw)), Visibility::Visible)).id();
        if let Some(pile) = game.woodpiles.yards.iter().position(|y| y.rack == place && y.peat) {
            // Bricks laid on the slant, each course the other way to the last.
            const BRICK: Vec3 = Vec3::new(0.29, 0.085, 0.125);
            let rows = ((h.y - floor) / (BRICK.y + 0.012)).floor().max(1.0) as usize;
            let per = (h.z * 2.0 / (BRICK.z + 0.02)).floor() as usize;
            for row in 0..rows {
                let mut halves = [Bag::default(), Bag::default()];
                // It is narrower towards the top.
                let inset = row as f32 / rows as f32 * 0.05;
                for n in 0..per * 2 {
                    let (k, side) = (n / 2, if n % 2 == 0 { -1.0 } else { 1.0 });
                    let draw = |salt: u32| world.scatter(ob.centre.x as i32 * 7 + n as i32, ob.centre.z as i32 * 5 + row as i32, 970 + salt);
                    let z = (k as f32 - (per - 1) as f32 * 0.5) * (BRICK.z + 0.02) * (1.0 - inset);
                    let slant = if row % 2 == 0 { 0.2 } else { -0.2 };
                    let at = Transform::from_xyz(side * (h.x * 0.5 - inset), floor + 0.05 + row as f32 * (BRICK.y + 0.012), z).with_rotation(Quat::from_rotation_y(slant + 0.12 * (draw(0) - 0.5)) * Quat::from_rotation_x(0.1 * (draw(1) - 0.5)));
                    halves[(k * 2 >= per) as usize].turned(&sods[(draw(2) * 3.0) as usize % 3], BRICK * (0.92 + 0.12 * draw(3)), at);
                }
                for (k, half) in halves.into_iter().enumerate() {
                    let needs = (row as f32 + 0.5 * k as f32) / rows as f32 * FULL;
                    let there = commands.spawn((Splits(pile, needs), Transform::IDENTITY, Visibility::Hidden, ChildOf(root))).id();
                    half.spawn(&mut commands, &mut meshes, there);
                }
            }
            continue;
        }
        // Two bearers and a pair of stakes at either end.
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
        // Splits across it in rows, for a house with somebody to burn them. The
        // rest stand empty.
        let Some(pile) = game.woodpiles.yards.iter().position(|y| y.rack == place) else { continue };
        const THICK: f32 = 0.082;
        let rows = ((h.y - floor - 0.08) / (THICK * 1.75)).floor().max(1.0) as usize;
        let per = ((h.z * 2.0 - 0.14) / (THICK * 1.95)).floor() as usize;
        for row in 0..rows {
            // Half a row at a time, so that the top one goes down from one end.
            let mut halves = [Bag::default(), Bag::default()];
            for n in 0..per {
                let draw = |salt: u32| world.scatter(ob.centre.x as i32 * 7 + n as i32, ob.centre.z as i32 * 5 + row as i32, 960 + salt);
                let z = (n as f32 - (per - 1) as f32 * 0.5) * THICK * 1.95;
                let turn = Quat::from_rotation_y(FRAC_PI_2) * Quat::from_rotation_z(draw(0) * 6.3);
                let at = Transform::from_xyz((draw(1) - 0.5) * 0.06, floor + 0.08 + THICK + row as f32 * THICK * 1.75, z).with_rotation(turn);
                for (mesh, inner) in split_log(THICK * (1.0 + 0.2 * draw(2)), h.x * 2.0) {
                    halves[(n * 2 >= per) as usize].add(if inner { &split } else { &bark }, mesh, at);
                }
            }
            for (k, half) in halves.into_iter().enumerate() {
                let needs = (row as f32 + 0.5 * k as f32) / rows as f32 * FULL;
                let there = commands.spawn((Splits(pile, needs), Transform::IDENTITY, Visibility::Hidden, ChildOf(root))).id();
                half.spawn(&mut commands, &mut meshes, there);
            }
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
        let top = fires::flue(world, house);
        let f = smoke.flues.len();
        smoke.flues.push(Flue { house, top, draw: if game.lit.contains(&house) { 1.0 } else { 0.0 } });
        for n in 0..PUFFS {
            commands.spawn((Puff(f, n), Mesh3d(sheet.clone()), MeshMaterial3d(smoke.shades[0].clone()), Transform::from_translation(top), Visibility::Hidden, NotShadowCaster));
        }
    }
}

/// Show as much on every rack as the household has.
fn splits(play: Res<crate::Play>, mut splits: Query<(&Splits, &mut Visibility)>) {
    for (Splits(pile, needs), mut seen) in &mut splits {
        let there = play.game.woodpiles.piles.get(*pile).is_some_and(|p| p.wood > *needs);
        seen.set_if_neq(if there { Visibility::Inherited } else { Visibility::Hidden });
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
        let lit = game.lit.contains(&flue.house);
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
