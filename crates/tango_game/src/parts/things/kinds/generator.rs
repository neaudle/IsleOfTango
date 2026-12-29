// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The generator: a two-stroke and its dynamo in a tube frame, tin panels
//! painted twice and rubbed through at the corners, and the tank over the
//! top with a sight glass on its end that shows what is left. Running, it
//! shivers on its feet, its fan goes round and the pipe smokes. Fitted, it
//! is this same thing riding on the lid.

use super::*;
use std::f32::consts::{FRAC_PI_2, TAU};

pub struct View;

/// Where the pipe ends, in the generator's own frame.
const PIPE: Vec3 = Vec3::new(-0.034, 0.012, 0.094);
/// The sight glass: its foot on the end of the tank, and how high it is.
const GLASS: Vec3 = Vec3::new(0.03, 0.024, 0.0735);
const TALL: f32 = 0.032;

impl Drawn for View {
    fn build(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, root: Entity, thing: &Thing) {
        let h = thing.half;
        let blue = paint(materials, 0x557a80, 0.75);
        let cream = paint(materials, 0xd9ceb0, 0.85);
        let bare = paint(materials, 0x8d8f88, 0.55);
        let rust = paint(materials, 0x7d4b32, 0.95);
        let dark = paint(materials, 0x1b1c1d, 0.9);
        let tube = paint(materials, 0x2e3133, 0.6);
        let along = Quat::from_rotation_x(FRAC_PI_2);
        let across = Quat::from_rotation_z(FRAC_PI_2);
        let rod = |r: f32, long: f32| Mesh::from(Cylinder::new(r, long));

        // The frame stands still: two hoops, and rails from one to the other.
        let (fx, fz) = (h.x - 0.005, h.z - 0.006);
        for sz in [-1.0, 1.0] {
            for sx in [-1.0, 1.0] {
                part(commands, meshes, root, rod(0.0045, h.y * 2.0), tube.clone(), Transform::from_xyz(sx * fx, 0.0, sz * fz));
            }
            part(commands, meshes, root, rod(0.0045, fx * 2.0), tube.clone(), Transform::from_xyz(0.0, h.y - 0.005, sz * fz).with_rotation(across));
        }
        for sx in [-1.0, 1.0] {
            for y in [h.y - 0.005, 0.005 - h.y] {
                part(commands, meshes, root, rod(0.0045, fz * 2.0), tube.clone(), Transform::from_xyz(sx * fx, y, 0.0).with_rotation(along));
            }
        }

        // All the rest sits on rubber inside it.
        let body = commands.spawn((Shaker(0.0), Transform::default(), Visibility::Inherited)).id();
        commands.entity(root).add_child(body);
        part(commands, meshes, body, block(0.096, 0.07, 0.136), dark.clone(), Transform::from_xyz(0.0, -0.024, -0.002));
        for side in [-1.0, 1.0] {
            // Cream below, blue above, and a bright seam where they lap.
            part(commands, meshes, body, block(0.006, 0.036, 0.142), cream.clone(), Transform::from_xyz(side * 0.051, -0.041, -0.002));
            part(commands, meshes, body, block(0.006, 0.034, 0.142), blue.clone(), Transform::from_xyz(side * 0.051, -0.005, -0.002));
            part(commands, meshes, body, block(0.0075, 0.003, 0.144), bare.clone(), Transform::from_xyz(side * 0.051, -0.0225, -0.002));
            // Knocked through to the metal at a corner, and rusted at the foot.
            part(commands, meshes, body, block(0.0068, 0.012, 0.015), bare.clone(), Transform::from_xyz(side * 0.051, 0.006, -side * 0.063));
            part(commands, meshes, body, block(0.0068, 0.006, 0.034), rust.clone(), Transform::from_xyz(side * 0.051, -0.0565, side * 0.03));
        }
        // Louvres on one side, the starter's drum and its handle on the other.
        for k in 0..5 {
            let at = Transform::from_xyz(0.0555, 0.007 - k as f32 * 0.0062, 0.02).with_rotation(Quat::from_rotation_z(-0.7));
            part(commands, meshes, body, block(0.007, 0.0016, 0.062), dark.clone(), at);
        }
        part(commands, meshes, body, rod(0.027, 0.01), tube.clone(), Transform::from_xyz(-0.056, -0.02, -0.024).with_rotation(across));
        part(commands, meshes, body, rod(0.012, 0.012), bare.clone(), Transform::from_xyz(-0.057, -0.02, -0.024).with_rotation(across));
        part(commands, meshes, body, rod(0.0045, 0.03), paint(materials, 0xb8452e, 0.7), Transform::from_xyz(-0.06, 0.004, 0.012).with_rotation(along));

        // The tank, with a cap on it and a cream band round it.
        part(commands, meshes, body, block(0.106, 0.036, 0.142), blue.clone(), Transform::from_xyz(0.0, 0.036, 0.0));
        part(commands, meshes, body, block(0.09, 0.006, 0.126), blue, Transform::from_xyz(0.0, 0.056, 0.0));
        part(commands, meshes, body, block(0.1075, 0.012, 0.1435), cream.clone(), Transform::from_xyz(0.0, 0.031, 0.0));
        part(commands, meshes, body, block(0.03, 0.0015, 0.022), bare.clone(), Transform::from_xyz(0.02, 0.0594, 0.036).with_rotation(Quat::from_rotation_y(0.3)));
        part(commands, meshes, body, rod(0.014, 0.01), dark.clone(), Transform::from_xyz(-0.018, 0.0625, -0.026));
        part(commands, meshes, body, block(0.026, 0.004, 0.005), bare.clone(), Transform::from_xyz(-0.018, 0.0675, -0.026).with_rotation(Quat::from_rotation_y(0.5)));
        // The glass, and the petrol standing in it.
        part(commands, meshes, body, block(0.018, TALL + 0.006, 0.004), dark.clone(), Transform::from_translation(GLASS + Vec3::new(0.0, TALL * 0.5, -0.001)));
        let petrol = materials.add(StandardMaterial { base_color: srgb(0xf0a53a), emissive: LinearRgba::rgb(0.5, 0.22, 0.03), perceptual_roughness: 0.25, ..default() });
        let level = commands.spawn((Level, Mesh3d(meshes.add(block(0.011, 1.0, 0.003))), MeshMaterial3d(petrol), Transform::from_translation(GLASS), Visibility::Inherited)).id();
        commands.entity(body).add_child(level);

        // The silencer across the back, and its pipe.
        part(commands, meshes, body, rod(0.015, 0.078), rust.clone(), Transform::from_xyz(0.0, -0.016, 0.08).with_rotation(across));
        for x in [-0.03, 0.03] {
            part(commands, meshes, body, rod(0.0158, 0.005), tube.clone(), Transform::from_xyz(x, -0.016, 0.08).with_rotation(across));
        }
        part(commands, meshes, body, rod(0.0055, 0.032), rust, Transform::from_xyz(PIPE.x, PIPE.y - 0.014, PIPE.z - 0.008).with_rotation(Quat::from_rotation_x(0.45)));
        let mouth = commands.spawn((Mouth::default(), Transform::from_translation(PIPE))).id();
        commands.entity(body).add_child(mouth);

        // The fan at the other end, behind its guard.
        part(commands, meshes, body, rod(0.036, 0.01), tube, Transform::from_xyz(0.0, -0.022, -0.073).with_rotation(along));
        let fan = commands.spawn((Fan(0.0), Transform::from_xyz(0.0, -0.022, -0.0795), Visibility::Inherited)).id();
        commands.entity(body).add_child(fan);
        for k in 0..3 {
            let turn = Quat::from_rotation_z(k as f32 * TAU / 6.0);
            part(commands, meshes, fan, block(0.064, 0.008, 0.002), cream.clone(), Transform::from_rotation(turn));
        }
        for x in [-0.022, 0.0, 0.022] {
            part(commands, meshes, body, block(0.0025, 0.072, 0.0025), bare.clone(), Transform::from_xyz(x, -0.022, -0.0835));
        }

        // One lamp: green while it runs, red while it ought to and cannot.
        part(commands, meshes, body, block(0.014, 0.014, 0.003), dark, Transform::from_xyz(-0.034, 0.041, 0.0725));
        for (well, hex, glow) in [(true, 0x8ff06a, LinearRgba::rgb(0.8, 4.2, 0.5)), (false, 0xff5a3a, LinearRgba::rgb(5.0, 0.5, 0.15))] {
            let lit = materials.add(StandardMaterial { base_color: srgb(hex), emissive: glow, ..default() });
            let lamp = commands.spawn((Lamp(well), Mesh3d(meshes.add(block(0.009, 0.009, 0.003))), MeshMaterial3d(lit), Transform::from_xyz(-0.034, 0.041, 0.0745), Visibility::Hidden)).id();
            commands.entity(body).add_child(lamp);
        }
    }

    fn plugin(app: &mut App) {
        app.init_resource::<Smoke>().add_systems(Startup, setup).add_systems(Update, (run, show, fume, ride.after(super::follow)).in_set(crate::Stage::Show));
    }
}

/// What shivers, and how far through its shiver it is.
#[derive(Component)]
struct Shaker(f32);

#[derive(Component)]
struct Fan(f32);

/// The petrol in the glass.
#[derive(Component)]
struct Level;

/// The lamp for running, or the one for trouble.
#[derive(Component)]
struct Lamp(bool);

/// The end of the pipe, and the part of a puff it owes.
#[derive(Component, Default)]
struct Mouth(f32);

/// Fitted, it stays this thing, in sight on its mount.
fn ride(play: Res<crate::Play>, mut views: Query<(&ItemView, &mut Visibility)>) {
    for (view, mut visibility) in &mut views {
        if play.game.items.get(view.0).is_some_and(|it| it.kind == ItemKind::Generator) {
            visibility.set_if_neq(Visibility::Visible);
        }
    }
}

/// Seconds that have gone by for the look of it.
fn passed(time: &Time, play: &crate::Play) -> f32 {
    if play.paused || play.waiting { 0.0 } else { play.fixed_dt.unwrap_or(time.delta_secs()).min(0.1) }
}

fn run(time: Res<Time>, play: Res<crate::Play>, mut bodies: Query<(&mut Shaker, &mut Transform), Without<Fan>>, mut fans: Query<(&mut Fan, &mut Transform), Without<Shaker>>) {
    let (revs, dt) = (play.game.rover.engine.revs, passed(&time, &play));
    for (mut shake, mut t) in &mut bodies {
        if revs > 0.0 && dt > 0.0 {
            // Worst just as it catches, and smoother the faster it goes.
            shake.0 = (shake.0 + (38.0 + 34.0 * revs) * dt) % (TAU * 10.0);
            let by = 0.0011 * (revs * 6.0).min(1.0) * (1.25 - 0.5 * revs);
            t.translation = Vec3::new(shake.0.sin(), 0.7 * (shake.0 * 1.7).sin().abs(), 0.4 * (shake.0 * 0.6).cos()) * by;
            t.rotation = Quat::from_rotation_z(6.0 * by * (shake.0 * 0.9).cos());
        } else if revs == 0.0 {
            t.set_if_neq(Transform::IDENTITY);
        }
    }
    for (mut fan, mut t) in &mut fans {
        if revs > 0.0 && dt > 0.0 {
            // Slow enough that the blades are seen going round.
            fan.0 = (fan.0 + revs * 23.0 * dt) % TAU;
            t.rotation = Quat::from_rotation_z(fan.0);
        }
    }
}

fn show(play: Res<crate::Play>, mut levels: Query<&mut Transform, With<Level>>, mut lamps: Query<(&Lamp, &mut Visibility)>) {
    let engine = &play.game.rover.engine;
    let tall = (play.game.kit.fuel_ml / tango_core::engine::TANK_ML * TALL).max(0.0005);
    for mut t in &mut levels {
        let to = Transform::from_translation(GLASS + Vec3::new(0.0, tall * 0.5, 0.0005)).with_scale(Vec3::new(1.0, tall, 1.0));
        t.set_if_neq(to);
    }
    for (lamp, mut visibility) in &mut lamps {
        let lit = if lamp.0 { engine.running() } else { engine.on && engine.fault().is_some() };
        visibility.set_if_neq(if lit { Visibility::Inherited } else { Visibility::Hidden });
    }
}

/// A puff from the pipe.
#[derive(Component)]
struct Puff {
    velocity: Vec3,
    age: f32,
    life: f32,
    size: f32,
}

/// How many steps a puff fades through.
const FADE: usize = 6;

#[derive(Resource, Default)]
struct Smoke {
    seed: u32,
    mesh: Handle<Mesh>,
    fades: [Handle<StandardMaterial>; FADE],
}

impl Smoke {
    fn random(&mut self) -> f32 {
        self.seed = self.seed.wrapping_mul(1664525).wrapping_add(1013904223);
        (self.seed >> 8) as f32 / 16777216.0
    }
}

fn setup(mut smoke: ResMut<Smoke>, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>) {
    smoke.mesh = meshes.add(Sphere::new(1.0).mesh().ico(1).unwrap());
    smoke.fades = std::array::from_fn(|i| {
        materials.add(StandardMaterial {
            base_color: srgb(0xa9b3bd).with_alpha(0.34 * (i as f32 + 0.6) / FADE as f32),
            alpha_mode: AlphaMode::Blend,
            perceptual_roughness: 1.0,
            reflectance: 0.0,
            ..default()
        })
    });
}

/// Blue two-stroke smoke: a gout of it when it catches, then a thin string.
fn fume(
    mut commands: Commands,
    time: Res<Time>,
    play: Res<crate::Play>,
    mut smoke: ResMut<Smoke>,
    mut mouths: Query<(&mut Mouth, &GlobalTransform)>,
    mut puffs: Query<(Entity, &mut Puff, &mut Transform, &mut MeshMaterial3d<StandardMaterial>)>,
) {
    let dt = passed(&time, &play);
    if dt == 0.0 {
        return;
    }
    let (game, engine) = (&play.game, &play.game.rover.engine);
    for (mut mouth, at) in &mut mouths {
        if !engine.running() {
            mouth.0 = 0.0;
            continue;
        }
        let thick = if engine.barks() { 1.7 } else { 1.0 };
        mouth.0 += (5.0 + 6.0 * engine.revs) * thick * dt;
        while mouth.0 >= 1.0 {
            mouth.0 -= 1.0;
            let out = at.rotation() * Vec3::new(0.0, 0.5, 0.85);
            let puff = Puff {
                velocity: game.rover.vel * 0.3 + out * (0.35 + 0.45 * engine.revs) * (0.8 + 0.4 * smoke.random()),
                age: 0.0,
                life: 0.9 + 0.7 * smoke.random(),
                size: (0.012 + 0.008 * smoke.random()) * thick,
            };
            let t = Transform::from_translation(at.translation()).with_scale(Vec3::splat(puff.size));
            commands.spawn((Mesh3d(smoke.mesh.clone()), MeshMaterial3d(smoke.fades[FADE - 1].clone()), t, bevy::light::NotShadowCaster, puff));
        }
    }
    for (entity, mut puff, mut t, mut material) in &mut puffs {
        puff.age += dt;
        let u = puff.age / puff.life;
        if u >= 1.0 {
            commands.entity(entity).despawn();
            continue;
        }
        let wind = game.sky_at(Vec2::new(t.translation.x, t.translation.z)).wind;
        let drift = Vec3::new(wind.x * 0.1, 0.16, wind.y * 0.1);
        puff.velocity = puff.velocity.lerp(drift, (2.4 * dt).min(1.0));
        t.translation += puff.velocity * dt;
        t.scale = Vec3::splat(puff.size * (1.0 + 3.6 * u));
        let step = (((1.0 - u).powf(1.4) * FADE as f32) as usize).min(FADE - 1);
        if material.0 != smoke.fades[step] {
            material.0 = smoke.fades[step].clone();
        }
    }
}
