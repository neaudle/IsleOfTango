// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The island truck, drawn on the body the game moves (`tango_core::truck`):
//! a small cab-over pickup that has been mended with whatever was to hand.
//! One door is off another truck, the sides of the bed are fence boards,
//! and there is a bench down each side for whoever is coming.

use crate::rover_view::set_glow;
use crate::scene::{paint, part, srgb};
use bevy::prelude::*;
use std::f32::consts::{FRAC_PI_2, PI};
use tango_core::game::DUSK;
use tango_core::people::SEAT;
use tango_core::truck::{CAB, CAB_FLOOR, CAB_TOP, FLOOR, HALF_WIDTH as W, HITCH, NOSE, ROPE, SIDES, TAIL, TRACK, Truck, WHEEL_RADIUS, WHEELBASE};

/// How many straight pieces the tow rope is drawn in.
const PIECES: usize = 10;

#[derive(Component)]
struct Body;
/// Front left, front right, rear left, rear right.
#[derive(Component)]
struct Wheel(usize);
#[derive(Component)]
struct Beam;
#[derive(Component)]
struct Strand(usize);

#[derive(Resource)]
struct Lenses {
    head: Handle<StandardMaterial>,
    tail: Handle<StandardMaterial>,
    reverse: Handle<StandardMaterial>,
}

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, setup).add_systems(Update, (sync, rope).in_set(crate::Stage::Show));
}

fn setup(mut commands: Commands, play: Res<crate::Play>, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>) {
    if play.game.truck.is_none() {
        return;
    }
    let sage = paint(&mut materials, 0x7fa08c, 0.7);
    let faded = paint(&mut materials, 0x93ad98, 0.85);
    let odd_door = paint(&mut materials, 0xd9c79c, 0.75);
    let primer = paint(&mut materials, 0x8d6a5a, 0.95);
    let rust = paint(&mut materials, 0x7a4528, 1.0);
    let frame = paint(&mut materials, 0x2e3130, 0.9);
    let steel = paint(&mut materials, 0x8b8f8c, 0.55);
    let rubber = paint(&mut materials, 0x1d1d1f, 0.95);
    let hub = paint(&mut materials, 0xd6cfba, 0.7);
    let board = paint(&mut materials, 0x9a7f5e, 0.95);
    let board_worn = paint(&mut materials, 0xb09a78, 0.95);
    let seat = paint(&mut materials, 0x5b4a3c, 0.9);
    let tarp = paint(&mut materials, 0x3d6f86, 0.9);
    let glass = materials.add(StandardMaterial { base_color: Color::srgba(0.72, 0.84, 0.86, 0.16), alpha_mode: AlphaMode::Blend, perceptual_roughness: 0.08, ..default() });
    let head = paint(&mut materials, 0xf2ecd2, 0.25);
    let tail = paint(&mut materials, 0x8c1d16, 0.3);
    let reverse = paint(&mut materials, 0xd8dcd8, 0.3);

    let root = commands.spawn((Body, Transform::default(), Visibility::Visible)).id();
    let mut add = |mesh: Mesh, m: &Handle<StandardMaterial>, at: Transform| part(&mut commands, &mut meshes, root, mesh, m.clone(), at);
    let block = |x: f32, y: f32, z: f32| Mesh::from(Cuboid::new(x, y, z));
    let (front, back) = CAB;
    let (cab_long, cab_mid) = (back - front, 0.5 * (front + back));
    let bed_mid = 0.5 * (back + TAIL);
    let bed_long = TAIL - back;

    // Two rails, axles, and what hangs between them.
    for sx in [-1.0, 1.0] {
        add(block(0.09, 0.14, NOSE + TAIL - 0.3), &frame, Transform::from_xyz(sx * 0.42, 0.52, 0.5 * (TAIL - NOSE)));
    }
    for z in [0.0, -WHEELBASE] {
        add(Mesh::from(Cylinder::new(0.05, TRACK * 2.0)), &frame, Transform::from_xyz(0.0, WHEEL_RADIUS + 0.02, z).with_rotation(Quat::from_rotation_z(FRAC_PI_2)));
    }
    add(block(0.5, 0.26, 0.8), &frame, Transform::from_xyz(0.05, 0.46, -1.05));
    add(Mesh::from(Cylinder::new(0.035, 0.9)), &rust, Transform::from_xyz(0.55, 0.4, 0.4).with_rotation(Quat::from_rotation_x(FRAC_PI_2)));

    // The cab: a floor, a flat face, two doors, a back and a lid on posts.
    let sill = 1.38;
    add(block(1.2, 0.08, cab_long), &frame, Transform::from_xyz(0.0, CAB_FLOOR - 0.04, cab_mid));
    add(block(W * 2.0, sill - 0.42, 0.07), &sage, Transform::from_xyz(0.0, 0.5 * (sill + 0.42), front + 0.035));
    add(block(W * 2.0 + 0.01, 0.13, 0.075), &faded, Transform::from_xyz(0.0, sill - 0.1, front + 0.03));
    add(block(W * 2.0, CAB_TOP - CAB_FLOOR - 0.75, 0.05), &faded, Transform::from_xyz(0.0, CAB_FLOOR + 0.5 * (CAB_TOP - CAB_FLOOR - 0.75), back - 0.025));
    for (sx, door) in [(-1.0, &odd_door), (1.0, &sage)] {
        // Doors are cut off square above the wheels, with a bit of sill behind.
        add(block(0.05, sill - 0.77, cab_long - 0.34), door, Transform::from_xyz(sx * (W - 0.025), 0.5 * (sill + 0.77), cab_mid + 0.13));
        add(block(0.05, 0.33, 0.32), door, Transform::from_xyz(sx * (W - 0.025), 0.605, back - 0.18));
        add(block(0.24, 0.05, 0.86), &frame, Transform::from_xyz(sx * (W - 0.14), 0.75, -WHEELBASE));
        add(block(0.045, sill - 0.44, 0.3), &sage, Transform::from_xyz(sx * (W - 0.03), 0.5 * (sill + 0.44), front + 0.17));
        // Arches over the front wheels, and the sills the salt has got at.
        add(block(0.06, 0.07, 0.86), &frame, Transform::from_xyz(sx * (W + 0.01), 0.76, -WHEELBASE));
        add(block(0.055, 0.1, 0.4), &rust, Transform::from_xyz(sx * (W - 0.022), 0.46, back - 0.22));
        add(block(0.03, 0.035, 0.14), &steel, Transform::from_xyz(sx * (W + 0.012), 1.16, back - 0.24));
        // Posts, front ones raked.
        add(block(0.06, CAB_TOP - sill + 0.03, 0.07), &sage, Transform::from_xyz(sx * (W - 0.04), 0.5 * (CAB_TOP + sill), front + 0.13).with_rotation(Quat::from_rotation_x(-0.16)));
        add(block(0.06, CAB_TOP - sill, 0.09), &faded, Transform::from_xyz(sx * (W - 0.03), 0.5 * (CAB_TOP + sill), back - 0.05));
        add(block(0.012, CAB_TOP - sill - 0.1, cab_long - 0.42), &glass, Transform::from_xyz(sx * (W - 0.03), 0.5 * (CAB_TOP + sill), cab_mid + 0.06));
        // Mirrors on stalks, one of them at an angle of its own.
        add(block(0.24, 0.02, 0.02), &steel, Transform::from_xyz(sx * (W + 0.1), 1.62, front + 0.16));
        add(block(0.13, 0.24, 0.03), &frame, Transform::from_xyz(sx * (W + 0.22), 1.68, front + 0.16).with_rotation(Quat::from_rotation_y(sx * 0.2) * Quat::from_rotation_z(if sx > 0.0 { 0.18 } else { 0.0 })));
    }
    add(block(W * 2.0 + 0.04, 0.07, cab_long - 0.08), &faded, Transform::from_xyz(0.0, CAB_TOP - 0.02, cab_mid + 0.08));
    add(block(0.7, 0.012, 0.5), &primer, Transform::from_xyz(-0.3, CAB_TOP + 0.02, cab_mid + 0.2));
    add(block(W * 2.0 - 0.14, CAB_TOP - sill - 0.08, 0.012), &glass, Transform::from_xyz(0.0, 0.5 * (CAB_TOP + sill), front + 0.12).with_rotation(Quat::from_rotation_x(-0.16)));
    // One wiper. The other fell off.
    add(block(0.62, 0.014, 0.014), &frame, Transform::from_xyz(-0.34, sill + 0.1, front + 0.02).with_rotation(Quat::from_rotation_z(0.14)));
    // A bench across the cab, and a wheel for whoever has the left of it.
    add(block(1.5, 0.16, 0.46), &seat, Transform::from_xyz(0.0, CAB_FLOOR + SEAT - 0.1, -2.02));
    add(block(1.5, 0.5, 0.1), &seat, Transform::from_xyz(0.0, CAB_FLOOR + SEAT + 0.2, -1.76));
    add(Mesh::from(Torus { minor_radius: 0.014, major_radius: 0.19 }), &frame, Transform::from_xyz(-0.4, 1.42, -2.62).with_rotation(Quat::from_rotation_x(0.95)));
    add(Mesh::from(Cylinder::new(0.018, 0.5)), &frame, Transform::from_xyz(-0.4, 1.22, -2.78).with_rotation(Quat::from_rotation_x(-0.62)));

    // Its face: round lamps, a slatted mouth, and a bumper that has met things.
    for sx in [-1.0, 1.0] {
        let flat = Quat::from_rotation_x(FRAC_PI_2);
        add(Mesh::from(Cylinder::new(0.155, 0.05)), &steel, Transform::from_xyz(sx * 0.58, 0.96, front - 0.005).with_rotation(flat));
        add(Mesh::from(Cylinder::new(0.12, 0.05)), &head, Transform::from_xyz(sx * 0.58, 0.96, front - 0.02).with_rotation(flat));
    }
    for k in 0..4 {
        add(block(0.66, 0.026, 0.03), &frame, Transform::from_xyz(0.0, 0.86 + 0.065 * k as f32, front - 0.005));
    }
    add(block(0.3, 0.24, 0.012), &primer, Transform::from_xyz(0.3, 1.2, front - 0.003).with_rotation(Quat::from_rotation_z(0.1)));
    add(block(1.1, 0.13, 0.08), &steel, Transform::from_xyz(-0.32, 0.5, front - 0.03));
    add(block(0.66, 0.13, 0.08), &steel, Transform::from_xyz(0.54, 0.485, front + 0.02).with_rotation(Quat::from_rotation_y(-0.17) * Quat::from_rotation_z(-0.05)));

    // The bed: boards underfoot, fence boards for sides, a bench each side.
    add(block(W * 2.0, 0.05, bed_long), &frame, Transform::from_xyz(0.0, FLOOR - 0.06, bed_mid));
    for k in 0..7 {
        let x = -W + 0.14 + k as f32 * (W * 2.0 - 0.28) / 6.0;
        add(block(0.225, 0.03, bed_long - 0.03), if k % 3 == 1 { &board_worn } else { &board }, Transform::from_xyz(x, FLOOR - 0.015, bed_mid));
    }
    let high = (SIDES - FLOOR) * 0.5;
    for sx in [-1.0, 1.0] {
        for (k, m) in [&board, &board_worn].into_iter().enumerate() {
            let y = FLOOR + high * (k as f32 + 0.5);
            let sag = if sx > 0.0 && k == 1 { 0.012 } else { 0.0 };
            add(block(0.035, high - 0.03, bed_long), m, Transform::from_xyz(sx * (W - 0.03), y, bed_mid).with_rotation(Quat::from_rotation_x(sag)));
        }
        for z in [back + 0.08, bed_mid, TAIL - 0.08] {
            add(block(0.05, SIDES - FLOOR + 0.12, 0.06), &rust, Transform::from_xyz(sx * (W + 0.005), 0.5 * (SIDES + FLOOR) - 0.03, z));
        }
        add(block(0.3, 0.05, bed_long - 0.24), &board_worn, Transform::from_xyz(sx * (W - 0.24), FLOOR + SEAT - 0.03, bed_mid - 0.06));
        for z in [back + 0.2, bed_mid, TAIL - 0.35] {
            add(block(0.24, SEAT - 0.06, 0.05), &board, Transform::from_xyz(sx * (W - 0.24), FLOOR + 0.5 * (SEAT - 0.06), z));
        }
        add(block(0.05, 0.3, 0.02), &rubber, Transform::from_xyz(sx * (TRACK + 0.02), 0.4, WHEEL_RADIUS + 0.16));
        // Lamps on the tail: a red one and a white one a side.
        add(block(0.2, 0.09, 0.04), &tail, Transform::from_xyz(sx * (W - 0.16), FLOOR - 0.12, TAIL + 0.02));
        add(block(0.08, 0.08, 0.04), &reverse, Transform::from_xyz(sx * (W - 0.34), FLOOR - 0.12, TAIL + 0.02));
    }
    for (k, m) in [&sage, &board].into_iter().enumerate() {
        add(block(W * 2.0 - 0.04, high - 0.02, 0.04), m, Transform::from_xyz(0.0, FLOOR + high * (k as f32 + 0.5), TAIL - 0.03));
    }
    // A step to climb up by, and the eye the rope is made fast to.
    add(block(0.7, 0.04, 0.16), &frame, Transform::from_xyz(0.0, 0.42, TAIL + 0.08));
    add(Mesh::from(Torus { minor_radius: 0.014, major_radius: 0.05 }), &steel, Transform::from_translation(HITCH).with_rotation(Quat::from_rotation_z(FRAC_PI_2)));
    // A spare against the back of the cab, and a rolled tarpaulin on the roof.
    add(Mesh::from(Cylinder::new(WHEEL_RADIUS - 0.03, 0.16)), &rubber, Transform::from_xyz(0.0, SIDES + 0.12, back + 0.1).with_rotation(Quat::from_rotation_x(FRAC_PI_2)));
    add(Mesh::from(Cylinder::new(0.15, 0.17)), &hub, Transform::from_xyz(0.0, SIDES + 0.12, back + 0.1).with_rotation(Quat::from_rotation_x(FRAC_PI_2)));
    add(Mesh::from(Capsule3d::new(0.1, 1.15)), &tarp, Transform::from_xyz(0.05, CAB_TOP + 0.11, back - 0.24).with_rotation(Quat::from_rotation_z(FRAC_PI_2)));
    for x in [-0.4, 0.45] {
        add(Mesh::from(Cylinder::new(0.108, 0.04)), &frame, Transform::from_xyz(x, CAB_TOP + 0.11, back - 0.24).with_rotation(Quat::from_rotation_z(FRAC_PI_2)));
    }

    for k in 0..4 {
        let sx = if k % 2 == 0 { -1.0 } else { 1.0 };
        let wheel = commands.spawn((Wheel(k), Transform::default(), Visibility::Inherited, ChildOf(root))).id();
        let over = Quat::from_rotation_z(FRAC_PI_2);
        part(&mut commands, &mut meshes, wheel, Mesh::from(Cylinder::new(WHEEL_RADIUS, 0.18)), rubber.clone(), Transform::from_rotation(over));
        part(&mut commands, &mut meshes, wheel, Mesh::from(Cylinder::new(0.19, 0.19)), if k == 1 { steel.clone() } else { hub.clone() }, Transform::from_rotation(over));
        part(&mut commands, &mut meshes, wheel, Mesh::from(Cylinder::new(0.06, 0.215)), rust.clone(), Transform::from_rotation(over));
        for n in 0..4 {
            let (y, z) = (n as f32 * FRAC_PI_2).sin_cos();
            part(&mut commands, &mut meshes, wheel, Mesh::from(Cylinder::new(0.022, 0.2)), frame.clone(), Transform::from_xyz(sx * 0.002, y * 0.12, z * 0.12).with_rotation(over));
        }
    }
    // One lamp stands for the pair.
    commands.spawn((
        Beam,
        SpotLight { color: srgb(0xffdf9e), intensity: 0.0, range: 34.0, inner_angle: 0.25, outer_angle: 0.62, shadows_enabled: false, ..default() },
        Transform::from_xyz(0.0, 1.0, front - 0.08).looking_to(Vec3::new(0.0, -0.13, -1.0), Vec3::Y),
        ChildOf(root),
    ));
    let line = paint(&mut materials, 0xcdb98a, 0.95);
    let strand = meshes.add(Mesh::from(Cylinder::new(0.012, 1.0)));
    for k in 0..PIECES {
        commands.spawn((Strand(k), Mesh3d(strand.clone()), MeshMaterial3d(line.clone()), Transform::IDENTITY, Visibility::Hidden));
    }
    commands.insert_resource(Lenses { head, tail, reverse });
}

fn sync(
    play: Res<crate::Play>,
    lenses: Option<Res<Lenses>>,
    mut body: Query<&mut Transform, (With<Body>, Without<Wheel>)>,
    mut wheels: Query<(&Wheel, &mut Transform), Without<Body>>,
    mut beams: Query<&mut SpotLight, With<Beam>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let (Some(truck), Some(lenses)) = (&play.game.truck, lenses) else { return };
    let (pos, rot) = play.game.shown_pose(truck.pos, truck.rot, truck.vel, truck.ang);
    for mut t in &mut body {
        t.set_if_neq(Transform::from_translation(pos).with_rotation(rot));
    }
    for (Wheel(k), mut t) in &mut wheels {
        let (sx, z) = (if k % 2 == 0 { -1.0 } else { 1.0 }, if *k < 2 { -WHEELBASE } else { 0.0 });
        // Each stays on the road while the body moves on the springs above.
        let mut at = Vec3::new(sx * TRACK, 0.0, z);
        let over = truck.to_world(at);
        at.y = (truck.under[*k] - over.y).clamp(-0.14, 0.12) + WHEEL_RADIUS;
        let steer = if *k < 2 { truck.steer } else { 0.0 };
        t.set_if_neq(Transform::from_translation(at).with_rotation(Quat::from_rotation_y(-steer) * Quat::from_rotation_x(-(truck.roll % (2.0 * PI)))));
    }
    let lit = truck.lamps(play.game.light_at(truck.pos.xz()) < DUSK);
    for mut beam in &mut beams {
        let want = if lit { 420_000.0 } else { 0.0 };
        if beam.intensity != want {
            beam.intensity = want;
        }
    }
    let stopping = truck.braking && truck.along.is_some();
    set_glow(&mut materials, &lenses.head, lit, LinearRgba::rgb(5.0, 4.2, 2.6));
    set_glow(&mut materials, &lenses.tail, stopping || lit, if stopping { LinearRgba::rgb(5.0, 0.35, 0.2) } else { LinearRgba::rgb(1.1, 0.06, 0.04) });
    set_glow(&mut materials, &lenses.reverse, truck.backing && truck.along.is_some(), LinearRgba::rgb(2.6, 2.6, 2.4));
}

/// The rope to the rover: slack in a curve on the road, or bar straight.
fn rope(play: Res<crate::Play>, mut strands: Query<(&Strand, &mut Transform, &mut Visibility)>) {
    let game = &play.game;
    let ends = game.truck.as_ref().and_then(|t| {
        let rope = t.rope?;
        let (pos, rot) = game.shown_pose(t.pos, t.rot, t.vel, t.ang);
        Some((pos + rot * HITCH, game.shown(Truck::eye(&game.rover, rope.nose), game.rover.vel)))
    });
    let Some((from, to)) = ends else {
        for (_, _, mut seen) in &mut strands {
            seen.set_if_neq(Visibility::Hidden);
        }
        return;
    };
    let span = from.distance(to).max(0.01);
    let sag = (0.375 * span * (ROPE - span).max(0.0)).sqrt();
    let point = |k: usize| {
        let t = k as f32 / PIECES as f32;
        let mut p = from.lerp(to, t) - Vec3::Y * sag * 4.0 * t * (1.0 - t);
        if k > 0 && k < PIECES {
            p.y = p.y.max(game.world.height(p.x, p.z) + 0.015);
        }
        p
    };
    for (Strand(k), mut t, mut seen) in &mut strands {
        let (a, b) = (point(*k), point(k + 1));
        let run = b - a;
        *t = Transform { translation: (a + b) * 0.5, rotation: Quat::from_rotation_arc(Vec3::Y, run.normalize_or(Vec3::Y)), scale: Vec3::new(1.0, run.length().max(0.001), 1.0) };
        seen.set_if_neq(Visibility::Visible);
    }
}
