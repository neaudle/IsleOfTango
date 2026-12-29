// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The rover you can see: a scuffed, flat picnic cooler let down into an old
//! olive logistics frame, with its arm on the steel cowl at the nose. It is
//! assembled from the same `RoverSpec` the physics uses, so the wheels sit
//! where the forces act, and each wheel shows its own spin, steer and
//! suspension travel.

use crate::scene::srgb;
use crate::rest::Settle;
use bevy::asset::RenderAssetUsages;
use bevy::image::ImageSampler;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use tango_core::face::{GRID, Glyph};
use tango_core::frame::Frame;
use tango_core::kit::{Fitting, SCREEN_Y};
use tango_core::rover::RoverSpec;

#[derive(Component)]
pub struct RoverBody;
/// The size of frame the rover was last put together on.
#[derive(Component)]
struct BuiltOn(Frame);
/// The antenna whip: it lags behind every shove the chassis gets.
#[derive(Component, Default)]
pub struct Whip {
    lean: Vec2,
    rate: Vec2,
    last_vel: Vec3,
}
/// What the haul motor's maker painted it, and the buggy its diff locks.
pub const OCHRE: u32 = 0xc98a2e;

/// The lamps behind the glass of the screen on the nose.
#[derive(Component)]
pub struct Face {
    lamps: Handle<Image>,
    last: Glyph,
}

/// A part of the rover that is only there while its fitting is on (`kit.rs`).
#[derive(Component)]
pub struct Fitted(pub Fitting);
/// The cloth on the aerial: whichever pennant was chosen.
#[derive(Component)]
pub struct PennantCloth(Option<&'static str>);

/// What is left of the paint on the trailing axle.
pub const AXLE_RED: u32 = 0x93452f;

/// Dots of this many pixels, with a dark pixel between neighbours.
const DOT: usize = 4;

pub fn lamp_image(glyph: &Glyph) -> Image {
    let side = GRID * DOT;
    let mut data = vec![0u8; side * side * 4];
    for (y, row) in glyph.iter().enumerate() {
        for x in (0..GRID).filter(|x| row >> (GRID - 1 - x) & 1 == 1) {
            for (py, px) in (0..DOT - 1).flat_map(|py| (0..DOT - 1).map(move |px| (py, px))) {
                let at = ((y * DOT + py) * side + x * DOT + px) * 4;
                data[at..at + 4].copy_from_slice(&[255, 255, 255, 255]);
            }
        }
    }
    let mut image = Image::new(
        Extent3d { width: side as u32, height: side as u32, depth_or_array_layers: 1 },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    );
    image.sampler = ImageSampler::nearest();
    image
}

/// Repaint the screen when what it shows has changed.
pub fn face(play: Res<crate::Play>, mut screens: Query<(&mut Face, &MeshMaterial3d<StandardMaterial>)>, mut images: ResMut<Assets<Image>>, mut materials: ResMut<Assets<StandardMaterial>>) {
    let glyph = play.game.face_glyph();
    for (mut face, material) in &mut screens {
        if face.last == glyph {
            continue;
        }
        face.last = glyph;
        let _ = images.insert(face.lamps.id(), lamp_image(&glyph));
        // The material has to notice its picture is new.
        let _ = materials.get_mut(&material.0);
    }
}

/// What a pennant of this colour is dyed.
pub fn pennant_hex(colour: &str) -> u32 {
    match colour {
        "blue" => 0x2f6fd0,
        "yellow" => 0xf2c21a,
        _ => 0xf0732a,
    }
}

/// Only what is fitted shows on the rover, and the cloth is the one chosen.
pub fn kit(play: Res<crate::Play>, mut parts: Query<(&Fitted, &mut Visibility)>, mut cloth: Query<(&mut PennantCloth, &MeshMaterial3d<StandardMaterial>)>, mut materials: ResMut<Assets<StandardMaterial>>) {
    let kit = &play.game.kit;
    for (part, mut visibility) in &mut parts {
        visibility.set_if_neq(if kit.has(part.0) { Visibility::Inherited } else { Visibility::Hidden });
    }
    for (mut cloth, material) in &mut cloth {
        let colour = kit.pennant();
        if cloth.0 != colour {
            cloth.0 = colour;
            if let (Some(colour), Some(m)) = (colour, materials.get_mut(&material.0)) {
                m.base_color = srgb(pennant_hex(colour));
            }
        }
    }
}

fn paint(materials: &mut Assets<StandardMaterial>, hex: u32, rough: f32, metal: f32) -> Handle<StandardMaterial> {
    materials.add(StandardMaterial { base_color: srgb(hex), perceptual_roughness: rough, metallic: metal, ..default() })
}

fn part(commands: &mut Commands, meshes: &mut Assets<Mesh>, root: Entity, mesh: Mesh, material: &Handle<StandardMaterial>, at: Transform) -> Entity {
    let child = commands.spawn((Mesh3d(meshes.add(mesh)), MeshMaterial3d(material.clone()), at)).id();
    commands.entity(root).add_child(child);
    child
}

/// The arm's turntable: it swings about the rover's up axis.
#[derive(Component)]
pub struct ArmSwing;
/// The boom: it tips up and down at the shoulder.
#[derive(Component)]
pub struct ArmBoom;
/// The sliding inner section of the boom.
#[derive(Component)]
pub struct ArmSlide;
/// The wrist keeps the claw hanging straight down.
#[derive(Component)]
pub struct ArmWrist;
/// One finger of the claw: -1 left, 1 right.
#[derive(Component)]
pub struct ArmFinger(f32);

pub fn plugin(app: &mut App) {
    // Cut to another size, or loaded from a game where it was, it is put
    // together again from the start before anything on it is moved.
    app.add_systems(Startup, setup).add_systems(Update, (scrap, setup).chain().run_if(recut).after(crate::Stage::Simulate).before(crate::Stage::Show)).add_systems(Update, (sync, face, lights, kit, layout).in_set(crate::Stage::Show));
}

fn recut(play: Res<crate::Play>, built: Query<&BuiltOn>) -> bool {
    built.iter().any(|b| b.0 != play.game.rover.spec.frame)
}

fn scrap(mut commands: Commands, body: Single<Entity, With<BuiltOn>>) {
    commands.entity(*body).despawn();
}

/// The lid rack, and the stretch of lid it was built to cover.
#[derive(Component)]
struct Rails(f32, f32);
/// Where the crane is bolted down: its housing and everything it swings.
#[derive(Component)]
struct CraneFoot;

/// The crane stands where it is bolted, and the rails close up or open out
/// to whatever lid is left (`RoverSpec::rack`).
fn layout(
    play: Res<crate::Play>,
    mut rails: Query<(&Rails, &mut Transform), Without<CraneFoot>>,
    mut feet: Query<&mut Transform, With<CraneFoot>>,
) {
    let game = &play.game;
    let spec = &game.rover.spec;
    let (front, back) = spec.rack();
    for (built, mut at) in &mut rails {
        let stretch = (back - front) / (built.1 - built.0);
        at.settle(Transform::from_xyz(0.0, 0.0, front - built.0 * stretch).with_scale(Vec3::new(1.0, 1.0, stretch)));
    }
    if game.arm.foot.is_some() {
        for mut at in &mut feet {
            at.settle(Transform::from_translation(game.arm.spec.base));
        }
    }
}

fn setup(mut commands: Commands, play: Res<crate::Play>, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>, mut images: ResMut<Assets<Image>>) {
    let spec: RoverSpec = play.game.rover.spec.clone();
    let teal = paint(&mut materials, 0x2c8a86, 0.55, 0.0);
    let teal_worn = paint(&mut materials, 0x3f9a92, 0.8, 0.0);
    let cream = paint(&mut materials, 0xe6dcc3, 0.6, 0.0);
    let olive = paint(&mut materials, 0x4b5340, 0.75, 0.3);
    let steel = paint(&mut materials, 0x2b2d30, 0.5, 0.6);
    let rubber = paint(&mut materials, 0x1b1b1d, 0.95, 0.0);
    let tape = paint(&mut materials, 0xb9b8ae, 0.7, 0.2);
    let sticker = paint(&mut materials, 0xe2b23a, 0.6, 0.0);
    let glass = paint(&mut materials, 0x0d1412, 0.2, 0.0);

    let root = commands.spawn((RoverBody, BuiltOn(spec.frame), Transform::IDENTITY, Visibility::Visible)).id();
    let h = spec.body_half;
    let o = spec.body_offset;
    let block = |x: f32, y: f32, z: f32| Mesh::from(Cuboid::new(x, y, z));
    let at = |x: f32, y: f32, z: f32| Transform::from_xyz(o.x + x, o.y + y, o.z + z);

    // The hull: teal, with a cream lid, behind an olive cowl (`chassis_view.rs`).
    let lid = crate::chassis_view::LID;
    let mid = crate::chassis_view::BAY * 0.5;
    let deck = crate::chassis_view::DECK;
    let gear = crate::chassis_view::Look::new(&mut materials, 0x4b5340, 0xd9a520, 0xc9622f);
    let pairs = crate::chassis_view::install(&mut commands, &mut meshes, &mut materials, root, &play.game.rover, false, &gear);
    crate::chassis_view::bay(&mut commands, &mut meshes, root, &spec, &gear);
    crate::chassis_view::tub(&mut commands, &mut meshes, root, &spec, &gear, &teal, &cream);
    // Lid hinges down the left side, a latch on the right, a drain bung on the tail.
    for z in [-0.15, 0.15] {
        part(&mut commands, &mut meshes, root, block(0.01, 0.03, 0.05), &steel, at(-(h.x + 0.011), h.y - lid, mid + z));
    }
    part(&mut commands, &mut meshes, root, block(0.016, 0.036, 0.04), &cream, at(h.x + 0.01, h.y - lid, mid));
    part(&mut commands, &mut meshes, root, block(0.014, 0.012, 0.05), &steel, at(h.x + 0.014, h.y - lid + 0.01, mid));
    part(&mut commands, &mut meshes, root, Cylinder::new(0.012, 0.012).into(), &cream, at(-0.11, -h.y + deck + 0.018, h.z + 0.005).with_rotation(Quat::from_rotation_x(std::f32::consts::FRAC_PI_2)));
    // Moulded grips to lift it by, over the wheels.
    let edge = -h.y + deck + 0.018;
    for (sx, z) in [(-1.0, -0.12), (1.0, -0.12), (1.0, 0.24)] {
        part(&mut commands, &mut meshes, root, block(0.02, 0.022, 0.08), &teal_worn, at(sx * (h.x + 0.007), edge, z));
    }
    // The lid rack: a low welded rail that keeps a load from sliding off.
    {
        use tango_core::cargo::{RACK_FRONT, RAIL_H, RAIL_T};
        let bare = root;
        let root = commands.spawn((Fitted(Fitting::Rack), Rails(-h.z + RACK_FRONT, h.z), Transform::IDENTITY, Visibility::Inherited)).id();
        commands.entity(bare).add_child(root);
        // Under the mat the lid keeps four worn lugs the rails drop onto.
        for (sx, sz) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
            let z = if sz < 0.0 { -h.z + RACK_FRONT + 0.012 } else { h.z - 0.012 };
            part(&mut commands, &mut meshes, bare, block(0.022, 0.006, 0.022), &olive, at(sx * (h.x - 0.012), h.y + 0.003, z));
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
        // A worn rubber mat on the rack floor.
        part(&mut commands, &mut meshes, root, block(h.x * 2.0 - 0.05, 0.004, len - 0.04), &rubber, at(0.0, h.y + 0.002, mid));
    }
    // The arm: a removable pedestal, a telescoping boom and a claw.
    {
        let arm = &play.game.arm.spec;
        let yellow = paint(&mut materials, 0xd9a520, 0.55, 0.1);
        let foot = commands.spawn((Fitted(Fitting::Crane), CraneFoot, Transform::from_translation(arm.base), Visibility::Inherited)).id();
        commands.entity(root).add_child(foot);
        // A post through the lid with a plate on it, wherever it stands, and
        // the slew ring's housing bolted down to that.
        part(&mut commands, &mut meshes, foot, block(0.07, 0.03, 0.07), &olive, Transform::from_xyz(0.0, -0.086, 0.0));
        part(&mut commands, &mut meshes, foot, block(0.11, 0.012, 0.11), &steel, Transform::from_xyz(0.0, -0.07, 0.0));
        part(&mut commands, &mut meshes, foot, block(0.09, 0.03, 0.09), &olive, Transform::from_xyz(0.0, -0.05, 0.0));
        let swing = commands.spawn((ArmSwing, Transform::IDENTITY, Visibility::Inherited)).id();
        commands.entity(foot).add_child(swing);
        part(&mut commands, &mut meshes, swing, Mesh::from(Cylinder::new(0.045, 0.03)), &steel, Transform::from_xyz(0.0, -0.02, 0.0));
        for sx in [-1.0, 1.0] {
            part(&mut commands, &mut meshes, swing, block(0.008, 0.05, 0.04), &steel, Transform::from_xyz(sx * 0.024, 0.0, 0.0));
        }
        let boom = commands.spawn((ArmBoom, Transform::IDENTITY, Visibility::Inherited)).id();
        commands.entity(swing).add_child(boom);
        part(&mut commands, &mut meshes, boom, block(0.036, 0.036, arm.min_len - 0.02), &yellow, Transform::from_xyz(0.0, 0.0, -(arm.min_len - 0.02) * 0.5));
        part(&mut commands, &mut meshes, boom, block(0.04, 0.04, 0.012), &steel, Transform::from_xyz(0.0, 0.0, -(arm.min_len - 0.02)));
        let slide = commands
            .spawn((ArmSlide, Mesh3d(meshes.add(block(0.022, 0.022, 1.0))), MeshMaterial3d(tape.clone()), Transform::IDENTITY))
            .id();
        commands.entity(boom).add_child(slide);
        let wrist = commands.spawn((ArmWrist, Transform::IDENTITY, Visibility::Inherited)).id();
        commands.entity(boom).add_child(wrist);
        let drop = arm.drop;
        part(&mut commands, &mut meshes, wrist, Mesh::from(Sphere::new(0.018)), &steel, Transform::IDENTITY);
        // The palm sits 7 cm above the grip, the fingers reach 3 cm below it.
        let palm = drop - 0.07;
        part(&mut commands, &mut meshes, wrist, block(0.012, palm, 0.012), &steel, Transform::from_xyz(0.0, -palm * 0.5, 0.0));
        part(&mut commands, &mut meshes, wrist, block(arm.jaw + 0.03, 0.014, 0.034), &yellow, Transform::from_xyz(0.0, -palm, 0.0));
        for side in [-1.0, 1.0] {
            let finger = commands
                .spawn((
                    ArmFinger(side),
                    Mesh3d(meshes.add(block(0.012, 0.10, 0.03))),
                    MeshMaterial3d(steel.clone()),
                    Transform::from_xyz(side * arm.jaw * 0.5, -palm - 0.05, 0.0),
                ))
                .id();
            commands.entity(wrist).add_child(finger);
            part(&mut commands, &mut meshes, finger, block(0.005, 0.03, 0.032), &rubber, Transform::from_xyz(-side * 0.008, -0.03, 0.0));
        }
    }
    // Years of use: tape folded over a split in the lid's edge, a faded
    // panel, a sticker somebody chose.
    part(&mut commands, &mut meshes, root, block(0.054, 0.003, 0.05), &tape, at(h.x - 0.015, h.y + 0.0045, h.z - 0.1));
    part(&mut commands, &mut meshes, root, block(0.003, 0.034, 0.05), &tape, at(h.x + 0.0115, h.y - 0.011, h.z - 0.1));
    part(&mut commands, &mut meshes, root, block(0.004, 0.034, 0.15), &teal_worn, at(-(h.x + 0.001), edge, 0.2));
    part(&mut commands, &mut meshes, root, block(0.004, 0.034, 0.034), &sticker, at(h.x + 0.011, h.y - 0.0225, -0.12).with_rotation(Quat::from_rotation_x(0.2)));

    // Bumpers across the ends of the old logistics frame's rails.
    let belly = -h.y;
    for sz in [-1.0, 1.0] {
        part(&mut commands, &mut meshes, root, block(h.x * 2.0 + 0.1, 0.035, 0.03), &olive, at(0.0, belly + 0.02, sz * (h.z + 0.035)));
    }
    // A pair of low driving lights and split red/clear rear lenses.
    let warm = paint(&mut materials, 0xffefc4, 0.25, 0.1);
    let rear = RearLenses::install(&mut commands, &mut meshes, &mut materials, root, &rubber, h, o);
    // The trailing axle, in its own faded red, with lamps of its own.
    let axle = commands.spawn((Fitted(Fitting::Axle), Transform::IDENTITY, Visibility::Inherited)).id();
    commands.entity(root).add_child(axle);
    let red = crate::chassis_view::Look::new(&mut materials, AXLE_RED, 0x8f9a96, 0xc9622f);
    let boards = [paint(&mut materials, 0x9a8a6c, 0.95, 0.0), paint(&mut materials, 0x7f7058, 0.95, 0.0)];
    crate::chassis_view::axle(&mut commands, &mut meshes, axle, &spec, &red, &boards);
    rear.mount(&mut commands, &mut meshes, axle, &rubber, Vec3::new(h.x, h.y, h.z + tango_core::kit::axle::DECK), o);
    commands.insert_resource(Lenses { warm: warm.clone(), rear });
    let lamp_bar = commands.spawn((Fitted(Fitting::Lamps), Transform::IDENTITY, Visibility::Inherited)).id();
    commands.entity(root).add_child(lamp_bar);
    part(&mut commands, &mut meshes, lamp_bar, block(h.x * 1.4 + 0.086, 0.012, 0.012), &steel, at(0.0, belly + 0.02, -(h.z + 0.05)));
    for sx in [-1.0, 1.0] {
        let x = sx * h.x * 0.7;
        let y = belly + 0.02;
        let z = h.z + 0.058;
        part(&mut commands, &mut meshes, lamp_bar, block(0.086, 0.046, 0.018), &rubber, at(x, y, -(z - 0.005)));
        part(&mut commands, &mut meshes, lamp_bar, block(0.072, 0.034, 0.012), &warm, at(x, y, -z));
        // The bare bracket the bar bolts to.
        part(&mut commands, &mut meshes, root, block(0.03, 0.03, 0.008), &steel, at(x, y, -(h.z + 0.054)));
        for rear in [false, true] {
            let side = if rear { 1.0 } else { -1.0 };
            let origin = at(if rear { x - sx * 0.023 } else { x }, y, side * (z + 0.012));
            let aim = Vec3::new(sx * 0.12, if rear { -0.14 } else { 0.06 }, side);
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

    // The face: a small round screen on the nose, tilted up to be read by
    // someone standing over it.
    // Where it plugs in: a round socket plate with a dangling lead.
    let socket = at(0.0, SCREEN_Y, -(h.z + 0.003)).with_rotation(Quat::from_rotation_x(std::f32::consts::FRAC_PI_2));
    part(&mut commands, &mut meshes, root, Cylinder::new(0.05, 0.006).into(), &steel, socket);
    part(&mut commands, &mut meshes, root, Cylinder::new(0.02, 0.01).into(), &rubber, socket);
    let screen = commands
        .spawn((Fitted(Fitting::Screen), at(0.0, SCREEN_Y, -(h.z + 0.008)).with_rotation(Quat::from_rotation_x(0.22)), Visibility::Inherited))
        .id();
    commands.entity(root).add_child(screen);
    let bezel = commands
        .spawn((
            Mesh3d(meshes.add(Cylinder::new(0.078, 0.02))),
            MeshMaterial3d(steel.clone()),
            Transform::from_rotation(Quat::from_rotation_x(std::f32::consts::FRAC_PI_2)),
        ))
        .id();
    let pane = commands
        .spawn((
            Mesh3d(meshes.add(Cylinder::new(0.066, 0.004))),
            MeshMaterial3d(glass),
            Transform::from_xyz(0.0, 0.0, -0.011).with_rotation(Quat::from_rotation_x(std::f32::consts::FRAC_PI_2)),
        ))
        .id();
    commands.entity(screen).add_children(&[bezel, pane]);
    // Behind the glass, a square of lamps. Whatever the game says is lit
    // is painted into this picture every time it changes.
    let lamps = images.add(lamp_image(&play.game.face_glyph()));
    // Lamps make their own light: the same by night as by day, and nothing
    // of the square shows where no lamp is lit.
    let lit = materials.add(StandardMaterial {
        base_color: srgb(0xc8ff5a),
        base_color_texture: Some(lamps.clone()),
        alpha_mode: AlphaMode::Mask(0.5),
        unlit: true,
        ..default()
    });
    let grid = commands
        .spawn((
            Face { lamps, last: play.game.face_glyph() },
            Mesh3d(meshes.add(Rectangle::new(0.094, 0.094))),
            MeshMaterial3d(lit),
            Transform::from_xyz(0.0, 0.0, -0.0135).with_rotation(Quat::from_rotation_y(std::f32::consts::PI)),
        ))
        .id();
    commands.entity(screen).add_child(grid);

    // Antenna whip with a little orange pennant, so it can be found in the grass.
    let whip = commands.spawn((Whip::default(), at(-h.x + 0.03, h.y, h.z - 0.04), Visibility::Visible)).id();
    commands.entity(root).add_child(whip);
    let rod = commands
        .spawn((Mesh3d(meshes.add(Cylinder::new(0.004, 0.5))), MeshMaterial3d(steel.clone()), Transform::from_xyz(0.0, 0.25, 0.0)))
        .id();
    let pennant = commands
        .spawn((
            PennantCloth(None),
            Fitted(Fitting::Pennant),
            Mesh3d(meshes.add(block(0.004, 0.05, 0.1))),
            MeshMaterial3d(paint(&mut materials, 0xf0732a, 0.7, 0.0)),
            Transform::from_xyz(0.0, 0.46, 0.055),
            Visibility::Inherited,
        ))
        .id();
    commands.entity(whip).add_children(&[rod, pennant]);
    // The meter box stands on edge on the right flank, its sockets outward.
    let (at_flank, _) = Fitting::Meters.room(&spec);
    let flank = commands
        .spawn((Fitted(Fitting::Meters), Transform::from_translation(at_flank).with_rotation(Quat::from_rotation_y(std::f32::consts::FRAC_PI_2) * Quat::from_rotation_x(std::f32::consts::FRAC_PI_2)), Visibility::Hidden))
        .id();
    commands.entity(root).add_child(flank);
    crate::things::meter_case(&mut commands, &mut meshes, &mut materials, flank);
    // The haul motor takes the old one's place on the end of the drive's
    // case, and stands out behind it.
    let (at_motor, _) = Fitting::Motors.room(&spec);
    let motor = commands.spawn((Fitted(Fitting::Motors), Transform::from_translation(at_motor), Visibility::Hidden)).id();
    commands.entity(root).add_child(motor);
    crate::things::motor_can(&mut commands, &mut meshes, &mut materials, motor);
    let (tyre_paint, hub_paint) = crate::wear_view::wheel_paint(&mut materials);
    crate::wear_view::install(&mut commands, &mut meshes, &mut materials, &mut images, root, whip, &spec, tyre_paint.clone(), hub_paint.clone());

    // Wheels: cream hubs, on the carriers the wishbones hold.
    // Model at stock size even when starting from a modified save.
    let r = RoverSpec::cooler().wheel_radius;
    let tyres = crate::tyre_view::Tyres::new(&mut meshes, r);
    let cap = meshes.add(Cylinder::new(r * 0.5, 0.076));
    let bolt = meshes.add(block(0.012, 0.03, 0.03));
    let trailing = tango_core::kit::axle::wheels(spec.trailing(), true);
    for (i, w) in spec.wheels.iter().take(4).chain(&trailing).enumerate() {
        let (from, gear) = if i < 4 { (pairs[i / 2], &gear) } else { (axle, &red) };
        let (wheel, hub) = tyres.install(&mut commands, from, i, false, &tyre_paint);
        crate::chassis_view::carrier(&mut commands, &mut meshes, wheel, w.attach.x.signum(), w.steers, gear);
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
                        Transform::from_xyz(w.attach.x.signum() * 0.036, a.cos() * r * 0.3, a.sin() * r * 0.3).with_rotation(Quat::from_rotation_x(a)),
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
    mut arm: Query<
        (&mut Transform, Has<ArmSwing>, Has<ArmBoom>, Has<ArmSlide>, Has<ArmWrist>, Option<&ArmFinger>),
        (Or<(With<ArmSwing>, With<ArmBoom>, With<ArmSlide>, With<ArmWrist>, With<ArmFinger>)>, Without<RoverBody>, Without<Whip>),
    >,
) {
    let rover = &play.game.rover;
    let a = &play.game.arm;
    for (mut at, swing, boom, slide, wrist, finger) in &mut arm {
        let mut t = *at;
        if swing {
            t.rotation = Quat::from_rotation_y(-a.swing);
        } else if boom {
            t.rotation = Quat::from_rotation_x(a.elev);
        } else if slide {
            // From inside the outer tube to the wrist.
            let from = a.spec.min_len * 0.4;
            t.translation = Vec3::new(0.0, 0.0, -(from + a.len) * 0.5);
            t.scale = Vec3::new(1.0, 1.0, (a.len - from).max(0.01));
        } else if wrist {
            t.translation = Vec3::new(0.0, 0.0, -a.len);
            t.rotation = Quat::from_rotation_x(-a.elev) * Quat::from_rotation_y(-a.wrist);
        } else if let Some(finger) = finger {
            t.translation.x = finger.0 * (a.gap * 0.5 + 0.006);
        }
        at.settle(t);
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
