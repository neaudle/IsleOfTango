// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Smoke from the stove in the old bunker on the saddle, to be seen from
//! a long way down the road.

use crate::scene::{paint, part, srgb};
use bevy::asset::RenderAssetUsages;
use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use tango_core::world::Look;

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
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Chimney>().add_systems(Startup, setup).add_systems(Update, smoke.in_set(crate::Stage::Surroundings));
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
    // The bunker on the saddle has a stove in it, and a pipe through the roof.
    if let Some(ob) = game.world.obstacles.iter().find(|o| o.look == Look::Bunker && o.tint == 0) {
        let root = commands.spawn((Transform::from_translation(ob.centre).with_rotation(Quat::from_rotation_y(ob.yaw)), Visibility::Visible)).id();
        let foot = Vec3::new(-ob.half.x * 0.55, ob.half.y + 0.2, ob.half.z * 0.3);
        let iron = paint(&mut materials, 0x33302d, 0.7);
        part(&mut commands, &mut meshes, root, Mesh::from(Cylinder::new(0.09, 1.1)), iron.clone(), Transform::from_translation(foot + Vec3::Y * 0.55));
        part(&mut commands, &mut meshes, root, Mesh::from(Cylinder::new(0.17, 0.05)), iron.clone(), Transform::from_translation(foot + Vec3::Y * 1.2));
        part(&mut commands, &mut meshes, root, Mesh::from(Cylinder::new(0.14, 0.08)), iron, Transform::from_translation(foot + Vec3::Y * 0.06));
        chimney.top = ob.centre + ob.dir_to_world(foot + Vec3::Y * 1.2);
        let ball = meshes.add(Rectangle::new(2.0, 2.0));
        let soft = images.add(wisp());
        for k in 0..PUFFS {
            let material = materials.add(StandardMaterial { base_color: srgb(0xe9ebec).with_alpha(0.0), base_color_texture: Some(soft.clone()), alpha_mode: AlphaMode::Blend, perceptual_roughness: 1.0, reflectance: 0.0, ..default() });
            commands.spawn((Puff(k, material.clone()), Mesh3d(ball.clone()), MeshMaterial3d(material), Transform::from_translation(chimney.top), Visibility::Hidden, NotShadowCaster));
        }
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
    chimney.clock += dt;
    let wind = game.sky_at(Vec2::new(chimney.top.x, chimney.top.z)).wind;
    for (Puff(k, material), mut at, mut seen) in &mut puffs {
        let age = (chimney.clock / LASTS + *k as f32 / PUFFS as f32).fract();
        let (off, size, alpha) = puff(age, wind, *k as f32 * 2.4);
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
