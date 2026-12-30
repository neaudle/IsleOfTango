// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The rover you can see: Chompy on the nose of a small rounded van with a
//! boarded bed, on four fat tyres under mudguards. It is
//! assembled from the same `RoverSpec` the physics uses, so the wheels sit
//! where the forces act, and each wheel shows its own spin, steer and
//! suspension travel.

use crate::scene::srgb;
use crate::rest::Settle;
use bevy::prelude::*;
use tango_core::rover::{Build, RoverSpec};

#[derive(Component)]
pub struct RoverBody;
/// The antenna whip: it lags behind every shove the chassis gets.
#[derive(Component, Default)]
pub struct Whip {
    lean: Vec2,
    rate: Vec2,
    last_vel: Vec3,
}
fn paint(materials: &mut Assets<StandardMaterial>, hex: u32, rough: f32, metal: f32) -> Handle<StandardMaterial> {
    materials.add(StandardMaterial { base_color: srgb(hex), perceptual_roughness: rough, metallic: metal, ..default() })
}

fn part(commands: &mut Commands, meshes: &mut Assets<Mesh>, root: Entity, mesh: Mesh, material: &Handle<StandardMaterial>, at: Transform) -> Entity {
    let child = commands.spawn((Mesh3d(meshes.add(mesh)), MeshMaterial3d(material.clone()), at)).id();
    commands.entity(root).add_child(child);
    child
}

#[path = "rover_view/crane.rs"]
pub(crate) mod crane;

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, build)
        .add_systems(Update, (build.in_set(crate::Stage::Simulate).after(crate::play::simulate), (sync, lights).in_set(crate::Stage::Show)));
}

/// Put it together, and again from nothing whenever it has become something
/// else: a part was fitted, or another game was opened.
fn build(mut commands: Commands, play: Res<crate::Play>, mut drawn: Local<Option<Build>>, old: Query<Entity, With<RoverBody>>, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>, mut images: ResMut<Assets<Image>>) {
    let spec: RoverSpec = play.game.rover.spec.clone();
    if !old.is_empty() && *drawn == Some(spec.build) {
        return;
    }
    *drawn = Some(spec.build);
    for body in &old {
        commands.entity(body).despawn();
    }
    let cream = paint(&mut materials, 0xe6dcc3, 0.6, 0.0);
    let olive = paint(&mut materials, 0x4b5340, 0.75, 0.3);
    let steel = paint(&mut materials, 0x2b2d30, 0.5, 0.6);
    let rubber = paint(&mut materials, 0x1b1b1d, 0.95, 0.0);
    let tape = paint(&mut materials, 0xb9b8ae, 0.7, 0.2);
    let sticker = paint(&mut materials, 0xe2b23a, 0.6, 0.0);
    let glass = paint(&mut materials, 0x0d1412, 0.2, 0.0);

    let root = commands.spawn((RoverBody, Transform::IDENTITY, Visibility::Visible)).id();
    let h = spec.body_half;
    let o = spec.body_offset;
    let block = |x: f32, y: f32, z: f32| Mesh::from(Cuboid::new(x, y, z));
    let at = |x: f32, y: f32, z: f32| Transform::from_xyz(o.x + x, o.y + y, o.z + z);

    // `chassis_view.rs` has the frame, the deck, the nose and the running gear.
    let gear = crate::chassis_view::Look::new(&mut materials, 0x46504f, 0xd9a520, 0xc9622f);
    let planks = [0x9b7a52, 0x8a6b48, 0xa88a62].map(|wood| paint(&mut materials, wood, 0.9, 0.0));
    crate::chassis_view::install(&mut commands, &mut meshes, root, &play.game.rover, &gear);
    crate::chassis_view::nose(&mut commands, &mut meshes, root, &spec, &gear);
    crate::chassis_view::deck(&mut commands, &mut meshes, root, &spec, &gear, &planks);
    // The deck's rack: a low welded rail that keeps a load from sliding off.
    {
        use tango_core::cargo::{RACK_FRONT, RAIL_H, RAIL_T};
        // The lugs the rails were dropped onto.
        for (sx, sz) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
            let z = if sz < 0.0 { -h.z + RACK_FRONT + 0.012 } else { h.z - 0.012 };
            part(&mut commands, &mut meshes, root, block(0.022, 0.006, 0.022), &olive, at(sx * (h.x - 0.012), h.y + 0.003, z));
        }
        let front = -h.z + RACK_FRONT;
        let (mid, len) = ((front + h.z) * 0.5, h.z - front);
        let bar = 0.012;
        for sx in [-1.0, 1.0] {
            part(&mut commands, &mut meshes, root, block(bar, bar, len), &steel, at(sx * (h.x - RAIL_T * 0.5), h.y + RAIL_H - bar * 0.5, mid));
            for z in [front + RAIL_T * 0.5, mid, h.z - RAIL_T * 0.5] {
                part(&mut commands, &mut meshes, root, block(bar, RAIL_H, bar), &steel, at(sx * (h.x - RAIL_T * 0.5), h.y + RAIL_H * 0.5, z));
            }
        }
        for z in [front + RAIL_T * 0.5, h.z - RAIL_T * 0.5] {
            part(&mut commands, &mut meshes, root, block(h.x * 2.0, bar, bar), &steel, at(0.0, h.y + RAIL_H - bar * 0.5, z));
            part(&mut commands, &mut meshes, root, block(bar, RAIL_H, bar), &steel, at(0.0, h.y + RAIL_H * 0.5, z));
        }
    }
    // The arm: a removable pedestal, a telescoping boom and a claw.
    {
        let arm = &play.game.arm.spec;
        let foot = commands.spawn((Transform::from_translation(arm.base), Visibility::Inherited)).id();
        commands.entity(root).add_child(foot);
        crane::build(&mut commands, &mut meshes, &mut materials, foot, Some(arm));
    }
    // Years of use: tape over a split plank, and a sticker somebody chose.
    part(&mut commands, &mut meshes, root, block(0.07, 0.003, 0.05), &tape, at(h.x - 0.06, h.y + 0.001, h.z - 0.1));
    part(&mut commands, &mut meshes, root, block(0.002, 0.034, 0.034), &sticker, at(-crate::chassis_view::BELT - 0.001, h.y - 0.05, 0.19 - h.z).with_rotation(Quat::from_rotation_x(0.2)));

    // The bar across the tail that the rear lamps are on.
    let belly = -h.y;
    part(&mut commands, &mut meshes, root, block(h.x * 1.4 + 0.07, 0.03, 0.03), &olive, at(0.0, belly + 0.02, h.z + 0.03));
    // Two big round lamps in the face of the nose, and split red/clear rear lenses.
    let warm = paint(&mut materials, 0xffefc4, 0.25, 0.1);
    let rear = RearLenses::install(&mut commands, &mut meshes, &mut materials, root, &rubber, h, o);
    commands.insert_resource(Lenses { warm: warm.clone(), rear });
    let forward = Quat::from_rotation_x(std::f32::consts::FRAC_PI_2);
    for sx in [-1.0, 1.0] {
        let lamp = Vec3::new(sx * 0.084, 0.048, -(h.z + 0.004));
        for (radius, out, material) in [(0.043, 0.0, &gear.alloy), (0.0385, 0.003, &rubber), (0.0355, 0.0065, &warm)] {
            let ring = Cylinder::new(radius, 0.034).mesh().resolution(28).build();
            part(&mut commands, &mut meshes, root, ring, material, at(lamp.x, lamp.y, lamp.z - out).with_rotation(forward));
        }
        for rear in [false, true] {
            let side = if rear { 1.0 } else { -1.0 };
            let origin = if rear { at(sx * (h.x * 0.7 - 0.023), belly + 0.02, h.z + 0.07) } else { at(lamp.x, lamp.y, lamp.z - 0.03) };
            let aim = Vec3::new(sx * 0.12, if rear { -0.14 } else { -0.03 }, side);
            commands.spawn((
                ChildOf(root),
                Beam { rear },
                SpotLight {
                    color: srgb(if rear { 0xe5efff } else { 0xffdfac }),
                    intensity: 0.0,
                    range: if rear { 7.0 } else { 19.0 },
                    inner_angle: if rear { 0.24 } else { 0.12 },
                    outer_angle: if rear { 0.81 } else { 0.48 },
                    shadows_enabled: true,
                    shadow_depth_bias: 0.005,
                    shadow_normal_bias: 2.0,
                    ..default()
                },
                origin.looking_to(aim, Vec3::Y),
            ));
        }
    }

    // A rubber boot, cream bezel and dark wide-angle lens under the lid.
    let lens = crate::mount::lens(&spec);
    let ring = |z| Transform::from_translation(lens + Vec3::Z * z)
        .with_rotation(Quat::from_rotation_x(std::f32::consts::FRAC_PI_2));
    part(&mut commands, &mut meshes, root, block(0.064, 0.062, 0.049), &rubber,
        Transform::from_translation(lens + Vec3::Z * 0.04));
    part(&mut commands, &mut meshes, root, Cylinder::new(0.027, 0.012).into(), &cream, ring(0.011));
    part(&mut commands, &mut meshes, root, Cylinder::new(0.021, 0.008).into(), &glass, ring(0.004));

    // Antenna whip with a little orange pennant, so it can be found in the grass.
    let whip = commands.spawn((Whip::default(), at(-h.x + 0.03, h.y, h.z - 0.04), Visibility::Visible)).id();
    commands.entity(root).add_child(whip);
    let rod = commands
        .spawn((Mesh3d(meshes.add(Cylinder::new(0.004, 0.5))), MeshMaterial3d(steel.clone()), Transform::from_xyz(0.0, 0.25, 0.0)))
        .id();
    let pennant = commands
        .spawn((
            Mesh3d(meshes.add(block(0.004, 0.05, 0.1))),
            MeshMaterial3d(paint(&mut materials, 0xf0732a, 0.7, 0.0)),
            Transform::from_xyz(0.0, 0.46, 0.055),
        ))
        .id();
    commands.entity(whip).add_children(&[rod, pennant]);
    let (tyre_paint, hub_paint) = crate::wear_view::wheel_paint(&mut materials);
    crate::wear_view::install(&mut commands, &mut meshes, &mut materials, &mut images, root, &spec, tyre_paint.clone(), hub_paint.clone());

    // Wheels: cream hubs, on the carriers the wishbones hold.
    let r = spec.wheel_radius;
    let tyres = crate::tyre_view::Tyres::new(&mut meshes, r, spec.tyre_half(), spec.build.tyre.loose > 1.2);
    let cap = meshes.add(Cylinder::new(r * 0.5, spec.tyre_half() * 1.75));
    let bolt = meshes.add(block(0.012, 0.03, 0.03));
    for (i, w) in spec.wheels.iter().enumerate() {
        let (wheel, hub) = tyres.install(&mut commands, root, i, &tyre_paint);
        crate::chassis_view::mudguard(&mut commands, &mut meshes, wheel, &spec, w.attach.x.signum(), &gear);
        crate::chassis_view::carrier(&mut commands, &mut meshes, wheel, w.attach.x.signum(), w.steers, &gear);
        let side = Quat::from_rotation_z(std::f32::consts::FRAC_PI_2);
        let mut kids = vec![
            commands.spawn((Mesh3d(cap.clone()), MeshMaterial3d(hub_paint.clone()), Transform::from_rotation(side))).id(),
        ];
        // Hub bolts make the spin readable at a glance.
        for k in 0..3 {
            let a = k as f32 / 3.0 * std::f32::consts::TAU;
            kids.push(
                commands
                    .spawn((
                        Mesh3d(bolt.clone()),
                        MeshMaterial3d(olive.clone()),
                        Transform::from_xyz(w.attach.x.signum() * spec.tyre_half() * 0.84, a.cos() * r * 0.3, a.sin() * r * 0.3).with_rotation(Quat::from_rotation_x(a)),
                    ))
                    .id(),
            );
        }
        commands.entity(hub).add_children(&kids);
    }
}

pub fn sync(
    play: Res<crate::Play>,
    time: Res<Time>,
    mut body: Single<&mut Transform, With<RoverBody>>,
    mut whip: Single<(&mut Whip, &mut Transform), Without<RoverBody>>,
    mut arm: Query<(&mut Transform, &crane::Joint), (Without<RoverBody>, Without<Whip>)>,
) {
    let rover = &play.game.rover;
    for (mut at, joint) in &mut arm {
        at.settle(joint.pose(&play.game.arm));
    }
    // Drawn where it is this frame, which is seldom where a step left it.
    // Parked, it is left exactly where it stands.
    let (translation, rotation) = play.game.shown_rover();
    let scale = body.scale;
    body.settle(Transform { translation, rotation, scale });
    // The whip is a damped spring pushed by whatever the chassis just did.
    let dt = time.delta_secs().clamp(0.001, 0.05);
    let (state, transform) = &mut *whip;
    let accel = (rover.vel - state.last_vel) / dt;
    state.last_vel = rover.vel;
    let local = rover.rot.inverse() * accel;
    let push = Vec2::new(local.x, local.z).clamp_length_max(40.0) * -0.012;
    if !play.paused {
        let spring = (push - state.lean) * 160.0 - state.rate * 5.0;
        state.rate += spring * dt;
        let rate = state.rate;
        state.lean += rate * dt;
        state.lean = state.lean.clamp_length_max(0.6);
    }
    // The whip comes to rest: stop short of chasing the last hair of sway.
    if push.length() < 1e-4 && state.lean.length() < 2e-4 && state.rate.length() < 2e-3 {
        (state.lean, state.rate) = (Vec2::ZERO, Vec2::ZERO);
    }
    let rotation = Quat::from_rotation_z(-state.lean.x) * Quat::from_rotation_x(state.lean.y);
    let now = **transform;
    transform.settle(Transform { rotation, ..now });
}

#[derive(Component)]
pub struct Beam {
    rear: bool,
}

#[derive(Resource)]
pub struct Lenses {
    warm: Handle<StandardMaterial>,
    rear: RearLenses,
}

pub struct RearLenses {
    stop: Handle<StandardMaterial>,
    red: Handle<StandardMaterial>,
    clear: Handle<StandardMaterial>,
}

pub fn lights(
    play: Res<crate::Play>,
    time: Res<Time>,
    lenses: Res<Lenses>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut beams: Query<(&Beam, &mut SpotLight, &mut Visibility)>,
) {
    let game = &play.game;
    let sun = game.light();
    let (head, reverse) = game.rover.lamps(sun);
    let fed = game.rover.lamplight(time.elapsed_secs());
    for (beam, mut light, mut visibility) in &mut beams {
        let on = if beam.rear { reverse } else { head };
        visibility.set_if_neq(if on { Visibility::Inherited } else { Visibility::Hidden });
        let intensity = if !on { 0.0 } else if beam.rear { 55_000.0 } else { 1_650_000.0 * fed };
        if light.intensity != intensity {
            light.intensity = intensity;
        }
    }
    // A starved filament goes red before it goes out.
    set_glow(&mut materials, &lenses.warm, head, LinearRgba::rgb(6.0 * fed, 4.8 * fed * fed, 2.6 * fed * fed));
    lenses.rear.update(&mut materials, head, reverse, game.rover.brake_lights());
}

pub fn set_glow(materials: &mut Assets<StandardMaterial>, handle: &Handle<StandardMaterial>, on: bool, glow: LinearRgba) {
    let emission = if on { glow } else { LinearRgba::BLACK };
    if materials.get(handle).is_some_and(|m| m.emissive != emission) {
        materials.get_mut(handle).unwrap().emissive = emission;
    }
}

impl RearLenses {
    pub fn install(
        commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>,
        root: Entity, trim: &Handle<StandardMaterial>, h: Vec3, o: Vec3,
    ) -> Self {
        let red = paint(materials, 0xab1814, 0.25, 0.1);
        let clear = paint(materials, 0xdce6e8, 0.25, 0.1);
        let stop = paint(materials, 0x651813, 0.25, 0.1);
        let lenses = Self { red, clear, stop };
        lenses.mount(commands, meshes, root, trim, h, o);
        lenses
    }

    /// A set of them across a tail `h.z` back from the middle.
    pub fn mount(&self, commands: &mut Commands, meshes: &mut Assets<Mesh>, root: Entity, trim: &Handle<StandardMaterial>, h: Vec3, o: Vec3) {
        let mut fit = |size: [f32; 3], material, x, y, z| {
            let mesh = Mesh::from(Cuboid::from_size(size.into()));
            part(commands, meshes, root, mesh, material, Transform::from_translation(o + Vec3::new(x, y, h.z + z)));
        };
        for sx in [-1.0, 1.0] {
            let x = sx * h.x * 0.7;
            let y = -h.y + 0.02;
            fit([0.086, 0.046, 0.018], trim, x, y, 0.053);
            fit([0.042, 0.034, 0.012], &self.red, x + sx * 0.015, y, 0.058);
            fit([0.026, 0.034, 0.012], &self.clear, x - sx * 0.023, y, 0.058);
        }
        // A separate stop strip stays legible over the running lights at night.
        fit([0.164, 0.038, 0.016], trim, 0.0, h.y - 0.0225, 0.02);
        fit([0.146, 0.026, 0.012], &self.stop, 0.0, h.y - 0.0225, 0.027);
    }

    pub fn update(&self, materials: &mut Assets<StandardMaterial>, head: bool, reverse: bool, braking: bool) {
        let bright = LinearRgba::rgb(3.8, 0.015, 0.005);
        let tail = LinearRgba::rgb(0.85, 0.012, 0.006);
        set_glow(materials, &self.red, head || braking, if braking { bright } else { tail });
        set_glow(materials, &self.stop, braking, bright);
        set_glow(materials, &self.clear, reverse, LinearRgba::rgb(4.0, 4.4, 5.0));
    }
}
