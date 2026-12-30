// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The washer at work (`tango_core::game::washer`): the wand in Chompy's
//! beak, the hose hanging from it back to the reel, the jet, and the spray
//! that comes off whatever it lands on. The spray off a dirty wall is brown
//! until the wall is clean, so the water itself says when to move on.

use crate::Play;
use crate::scene::{paint, part, srgb};
use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use tango_core::game::washer::{RANGE, WAND, spread};
use tango_core::grime::{Coat, On};
use tango_core::kit::Fitting;
use tango_core::rover::GRAVITY;

/// How many straight pieces the hose is drawn in, and how long it is, m.
const PIECES: usize = 14;
const HOSE: f32 = 1.15;

#[derive(Component)]
struct Wand;

#[derive(Component)]
struct Hose(usize);

/// The jet is drawn in two: a bright core and the mist round it.
#[derive(Component)]
struct Jet(f32);

#[derive(Component)]
struct Drop {
    velocity: Vec3,
    age: f32,
    life: f32,
    size: f32,
}

#[derive(Resource)]
struct Water {
    mesh: Handle<Mesh>,
    clear: Handle<StandardMaterial>,
    dirty: Handle<StandardMaterial>,
    seed: u32,
    owed: f32,
}

impl Water {
    fn random(&mut self) -> f32 {
        self.seed = self.seed.wrapping_mul(1664525).wrapping_add(1013904223);
        (self.seed >> 8) as f32 / 16777216.0
    }
}

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, setup).add_systems(Update, (hold, splash).in_set(crate::Stage::Show));
}

/// The wand, its nozzle at the end of -Z and the hose's tail at the origin.
pub fn wand(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, root: Entity) {
    let along = Quat::from_rotation_x(std::f32::consts::FRAC_PI_2);
    let mut rod = |r: f32, from: f32, to: f32, hex: u32, rough: f32| {
        let paint = paint(materials, hex, rough);
        part(commands, meshes, root, Mesh::from(Cylinder::new(r, to - from)), paint, Transform::from_xyz(0.0, 0.0, -(from + to) * 0.5).with_rotation(along));
    };
    rod(0.0105, 0.0, 0.09, 0x26292c, 0.85);
    rod(0.0125, 0.085, 0.1, 0xe3b23a, 0.7);
    rod(0.0055, 0.1, 0.215, 0xb9bdb6, 0.4);
    rod(0.0095, 0.21, 0.235, 0xd8563f, 0.7);
}

/// How far behind the beak the end of the wand is: it is held by the grip.
const BEHIND: f32 = 0.06;
/// How long the wand is drawn; the game's nozzle is where it ends.
const LONG: f32 = 0.235;

fn setup(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>) {
    let held = commands.spawn((Wand, Transform::IDENTITY, Visibility::Hidden)).id();
    wand(&mut commands, &mut meshes, &mut materials, held);
    let blue = paint(&mut materials, 0x2f6ea3, 0.75);
    let strand = meshes.add(Mesh::from(Cylinder::new(0.0065, 1.0)));
    for i in 0..PIECES {
        commands.spawn((Hose(i), Mesh3d(strand.clone()), MeshMaterial3d(blue.clone()), Transform::IDENTITY, Visibility::Hidden));
    }
    let mut water = |hex: u32, alpha: f32, glow: f32| {
        materials.add(StandardMaterial {
            base_color: srgb(hex).with_alpha(alpha),
            emissive: srgb(hex).to_linear() * glow,
            alpha_mode: AlphaMode::Blend,
            perceptual_roughness: 0.25,
            reflectance: 0.3,
            ..default()
        })
    };
    // Narrow at the nozzle end, which is at +Y.
    let cone = meshes.add(ConicalFrustum { radius_top: 0.09, radius_bottom: 1.0, height: 1.0 }.mesh().resolution(12).segments(1));
    for (width, paint) in [(0.32, water(0xf4fbff, 0.62, 0.25)), (0.9, water(0xd8eef8, 0.2, 0.12))] {
        commands.spawn((Jet(width), Mesh3d(cone.clone()), MeshMaterial3d(paint), NotShadowCaster, Transform::IDENTITY, Visibility::Hidden));
    }
    let (clear, dirty) = (water(0xe9f6fd, 0.6, 0.18), water(0x6b5a41, 0.8, 0.0));
    commands.insert_resource(Water { mesh: meshes.add(Sphere::new(1.0).mesh().ico(1).unwrap()), clear, dirty, seed: 7, owed: 0.0 });
}

/// The beak and the way the wand points, as drawn this frame.
fn beak(play: &Play) -> (Vec3, Vec3) {
    let (arm, (at, rot)) = (&play.game.arm, play.game.shown_rover());
    (at + rot * arm.along((arm.swing, arm.elev, arm.len), arm.bow, 1.0), (rot * arm.regard).normalize_or(Vec3::NEG_Z))
}

#[allow(clippy::type_complexity)]
fn hold(
    play: Res<Play>,
    mut wands: Query<(&mut Transform, &mut Visibility), (With<Wand>, Without<Hose>, Without<Jet>)>,
    mut hoses: Query<(&Hose, &mut Transform, &mut Visibility), Without<Jet>>,
    mut jets: Query<(&Jet, &mut Transform, &mut Visibility)>,
) {
    let game = &play.game;
    let out = game.washer.out;
    let seen = |on: bool| if on { Visibility::Visible } else { Visibility::Hidden };
    let (at, dir) = beak(&play);
    let drop = game.arm.spec.drop;
    let grip = at + dir * drop;
    let tail = grip - dir * BEHIND;
    let aim = Transform::from_translation(tail).looking_to(dir, Vec3::Y);
    for (mut t, mut visibility) in &mut wands {
        visibility.set_if_neq(seen(out));
        if out {
            *t = aim;
        }
    }
    let (rover, rot) = game.shown_rover();
    // Off the reel, up over the lid and down to the wand's tail, hanging as
    // a hose does with what is left over.
    let spec = &game.rover.spec;
    let (mount, half) = Fitting::Washer.room(spec);
    let turn = spec.layout.washer.turn.rot();
    let reel = rover + rot * (mount + turn * Vec3::new(0.0, half.y * 0.55, 0.05));
    let span = reel.distance(tail).max(0.01);
    let sag = (0.375 * span * (HOSE - span).max(0.0)).sqrt().min(0.42);
    let lid = spec.body_offset.y + spec.body_half.y + 0.012;
    let point = |i: usize| {
        let u = i as f32 / PIECES as f32;
        let p = reel.lerp(tail, u) - Vec3::Y * sag * 4.0 * u * (1.0 - u) + rot * Vec3::X * 0.12 * (u * std::f32::consts::PI).sin();
        // It lies on the lid where the lid is under it.
        let mut local = rot.inverse() * (p - rover);
        if local.x.abs() < spec.body_half.x + 0.01 && local.z.abs() < spec.body_half.z + 0.3 {
            local.y = local.y.max(lid);
        }
        rover + rot * local
    };
    for (hose, mut t, mut visibility) in &mut hoses {
        visibility.set_if_neq(seen(out));
        if out {
            let (a, b) = (point(hose.0), point(hose.0 + 1));
            let run = b - a;
            *t = Transform { translation: (a + b) * 0.5, rotation: Quat::from_rotation_arc(Vec3::Y, run.normalize_or(Vec3::Y)), scale: Vec3::new(1.0, run.length().max(0.001) * 1.04, 1.0) };
        }
    }
    let jet = game.washer.jet;
    let from = tail + dir * LONG;
    // The game's own nozzle is a little further out; both end in one place.
    let far = game.washer.hit.map_or(RANGE, |h| h.far) + WAND - (from - at).dot(dir);
    for (width, mut t, mut visibility) in &mut jets {
        visibility.set_if_neq(seen(out && jet > 0.03));
        if out && jet > 0.03 {
            let far = (far * jet.sqrt()).max(0.05);
            // A pulse in it, so that it is never a still cone.
            let beat = 1.0 + 0.08 * (play.game.clock as f32 % 1000.0 * 1.7 + width.0 * 9.0).sin();
            let wide = spread(far) * width.0 * beat;
            *t = Transform { translation: from + dir * far * 0.5, rotation: Quat::from_rotation_arc(Vec3::NEG_Y, dir), scale: Vec3::new(wide, far, wide) };
        }
    }
}

/// Throw water off what the jet is on, and let what is in the air fall.
fn splash(mut commands: Commands, time: Res<Time>, play: Res<Play>, mut water: ResMut<Water>, mut drops: Query<(Entity, &mut Drop, &mut Transform)>) {
    let dt = if play.paused || play.waiting { 0.0 } else { play.fixed_dt.unwrap_or(time.delta_secs()).min(0.1) };
    if dt == 0.0 {
        return;
    }
    let game = &play.game;
    for (entity, mut drop, mut t) in &mut drops {
        drop.age += dt;
        drop.velocity.y -= GRAVITY * dt;
        drop.velocity *= 1.0 - 1.4 * dt;
        t.translation += drop.velocity * dt;
        let p = t.translation;
        if drop.age > drop.life || p.y < game.world.height(p.x, p.z) {
            commands.entity(entity).despawn();
            continue;
        }
        t.scale = Vec3::splat(drop.size * (1.0 - 0.5 * drop.age / drop.life));
    }
    let Some(hit) = game.washer.hit.filter(|_| game.washer.jet > 0.1) else { return };
    // What comes off is the colour of what is still on.
    let dirt = match hit.on {
        On::Wall(wall, at) => Coat::of(&game.world, wall).map_or(0.0, |coat| game.grime.left(&coat, wall, at)),
        _ if game.washer.own => game.wear.mud,
        On::Ground => 0.5,
        _ => 0.0,
    };
    let (_, dir) = game.nozzle();
    let off = dir - 2.0 * dir.dot(hit.normal) * hit.normal;
    let side = hit.normal.any_orthonormal_pair();
    water.owed += 150.0 * game.washer.jet * dt;
    while water.owed >= 1.0 {
        water.owed -= 1.0;
        let round = water.random() * std::f32::consts::TAU;
        let out = side.0 * round.cos() + side.1 * round.sin();
        let place = hit.at + hit.normal * 0.02 + out * spread(hit.far) * 0.6 * water.random();
        let size = 0.006 + 0.012 * water.random();
        let velocity = off * (0.3 + 0.5 * water.random()) + hit.normal * (0.5 + 1.1 * water.random()) + out * (0.4 + 1.5 * water.random());
        let paint = if water.random() < dirt { water.dirty.clone() } else { water.clear.clone() };
        commands.spawn((Mesh3d(water.mesh.clone()), MeshMaterial3d(paint), NotShadowCaster, Transform::from_translation(place).with_scale(Vec3::splat(size)), Drop { velocity, age: 0.0, life: 0.35 + 0.4 * water.random(), size }));
    }
}
