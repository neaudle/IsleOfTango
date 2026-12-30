// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The depot's wagon: planks off three different things on a welded frame,
//! two fat tyres that do not match on trailing arms at the back and a pair
//! of trolley casters under the nose. The drawbar stands upright until it is
//! wanted and drops onto the hook under the rover's tail. Everything that
//! turns, gives or swings goes by `Hitch::gear`.

use super::*;
use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use std::f32::consts::{FRAC_PI_2, TAU};
use tango_core::wagon::{self, BAR, BOARD_H, BOARD_T, Gear, HUBS, RADII};

pub struct View;

/// Something on a wagon that moves about on it.
#[derive(Component)]
struct Moves {
    wagon: usize,
    piece: Piece,
}

#[derive(Clone, Copy)]
enum Piece {
    /// A caster's fork, turning about its pin.
    Fork(usize),
    Wheel(usize),
    /// The arm a back wheel trails on.
    Arm(usize),
    Bar,
}

/// How far a caster's wheel sits behind its pin, m.
const TRAIL: f32 = 0.018;
/// Where a back wheel's arm is hinged, ahead of its hub and above it, m.
const ARM: Vec3 = Vec3::new(0.0, 0.035, -0.15);
const LUGS: usize = 14;

const STEEL: u32 = 0x3b3e40;
const FRAME: u32 = 0x59685a;
const RUST: u32 = 0x7a4a30;

impl Drawn for View {
    fn build(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, root: Entity, thing: &Thing) {
        let h = thing.half;
        let metal = |materials: &mut Assets<StandardMaterial>, hex: u32| materials.add(StandardMaterial { base_color: srgb(hex), perceptual_roughness: 0.6, metallic: 0.35, ..default() });
        let steel = metal(materials, STEEL);
        let frame = metal(materials, FRAME);
        let rust = paint(materials, RUST, 0.95);
        let plank = [0x9a8a6c, 0x8a7a60, 0xa89878, 0x7d705a].map(|hex| paint(materials, hex, 0.95));
        let blue = paint(materials, 0x4a7386, 0.88);
        let faded = paint(materials, 0x6d8f98, 0.92);
        let rope = paint(materials, 0xc8b98c, 1.0);
        let red = materials.add(StandardMaterial { base_color: srgb(0xb03a2c), perceptual_roughness: 0.35, ..default() });
        let rubber = paint(materials, 0x1b1b1d, 0.95);
        let along = Quat::from_rotation_x(FRAC_PI_2);
        let across = Quat::from_rotation_z(FRAC_PI_2);
        let mut put = |mesh: Mesh, paint: &Handle<StandardMaterial>, at: Transform| part(commands, meshes, root, mesh, paint.clone(), at);

        // The frame: two long rails, cross bearers, and gussets where it
        // has cracked and been welded again.
        for sx in [-1.0, 1.0] {
            put(block(0.02, 0.04, h.z * 2.0 - 0.01), &frame, Transform::from_xyz(sx * (h.x - 0.012), -0.012, 0.0));
            put(block(0.004, 0.034, 0.09), &rust, Transform::from_xyz(sx * (h.x - 0.001), -0.012, 0.03 + sx * 0.05));
        }
        for (k, z) in [-h.z + 0.012, -0.12, 0.06, h.z - 0.012].into_iter().enumerate() {
            put(block(h.x * 2.0 - 0.04, 0.036, 0.022), if k == 2 { &rust } else { &frame }, Transform::from_xyz(0.0, -0.012, z));
        }
        // Five floor planks, no two cut to the same length.
        let wide = (h.x * 2.0 - 0.012) / 5.0;
        for k in 0..5 {
            let long = h.z * 2.0 - 0.012 - [0.0, 0.014, 0.004, 0.02, 0.008][k];
            put(block(wide - 0.006, 0.016, long), &plank[k % 4], Transform::from_xyz((k as f32 - 2.0) * wide, h.y - 0.008, 0.0));
            for z in [-0.12, 0.06] {
                put(Mesh::from(Cylinder::new(0.0045, 0.002)), &steel, Transform::from_xyz((k as f32 - 2.0) * wide, h.y + 0.0005, z));
            }
        }
        // Sides of two slats with a gap between: fish box, mostly.
        let slat = BOARD_H * 0.5 - 0.005;
        for row in 0..2 {
            let y = h.y + slat * 0.5 + row as f32 * (slat + 0.01);
            for sx in [-1.0, 1.0] {
                let paint = match (row, sx > 0.0) { (0, _) => &blue, (_, true) => &faded, _ => &plank[2] };
                put(block(BOARD_T, slat, h.z * 2.0 - 0.004), paint, Transform::from_xyz(sx * (h.x - BOARD_T * 0.5), y, 0.0));
            }
            for sz in [-1.0, 1.0] {
                let paint = if row == 0 && sz < 0.0 { &blue } else if sz < 0.0 { &plank[0] } else { &plank[1 + row] };
                put(block((h.x - BOARD_T) * 2.0, slat, BOARD_T), paint, Transform::from_xyz(0.0, y, sz * (h.z - BOARD_T * 0.5)));
            }
        }
        // Stakes up the outside, strapped round at the corners.
        for sx in [-1.0, 1.0] {
            for z in [-h.z + 0.016, 0.0, h.z - 0.016] {
                put(block(0.007, BOARD_H + 0.045, 0.024), &steel, Transform::from_xyz(sx * (h.x + 0.0035), h.y + BOARD_H * 0.5 - 0.02, z));
                for y in [0.02, 0.085] {
                    put(Mesh::from(Cylinder::new(0.0055, 0.004)), &rust, Transform::from_xyz(sx * (h.x + 0.008), h.y + y, z).with_rotation(across));
                }
            }
            for sz in [-1.0, 1.0] {
                put(block(0.04, 0.016, 0.004), &steel, Transform::from_xyz(sx * (h.x - 0.02), h.y + 0.082, sz * (h.z + 0.002)));
            }
            // Reflectors on the tail, off a bicycle and off something else.
            let r = if sx > 0.0 { 0.017 } else { 0.013 };
            put(Mesh::from(Cylinder::new(r, 0.006)), &red, Transform::from_xyz(sx * (h.x - 0.05), -0.01, h.z + 0.004).with_rotation(along));
        }
        // A coil of line hung on the side for lashing things down.
        for k in 0..3 {
            let coil = Mesh::from(Torus { minor_radius: 0.005, major_radius: 0.036 + k as f32 * 0.002 });
            put(coil, &rope, Transform::from_xyz(h.x + 0.007 + k as f32 * 0.007, h.y + 0.032, -0.16 + k as f32 * 0.004).with_rotation(across));
        }
        put(block(0.03, 0.01, 0.01), &steel, Transform::from_xyz(h.x + 0.014, h.y + 0.072, -0.16));
        // The lugs the drawbar is hinged between.
        for sx in [-1.0, 1.0] {
            put(block(0.008, 0.05, 0.05), &steel, Transform::from_xyz(sx * 0.03, -0.012, -h.z - 0.012));
        }

        let hang =|commands: &mut Commands, parent: Entity, piece: Piece, at: Vec3| {
            commands.spawn((Moves { wagon: thing.index, piece }, ChildOf(parent), Transform::from_translation(at), Visibility::Inherited)).id()
        };
        for i in 0..4 {
            let (hub, r) = (HUBS[i], RADII[i]);
            let sx = hub.x.signum();
            let carrier = if i < 2 {
                let fork = hang(commands, root, Piece::Fork(i), hub);
                part(commands, meshes, fork, Mesh::from(Cylinder::new(0.022, 0.012)), steel.clone(), Transform::from_xyz(0.0, r + 0.002, 0.0));
                for side in [-1.0, 1.0] {
                    let leg = Transform::from_xyz(side * 0.022, r * 0.45, TRAIL * 0.5).with_rotation(Quat::from_rotation_x(-0.28));
                    part(commands, meshes, fork, block(0.004, r + 0.016, 0.024), steel.clone(), leg);
                }
                part(commands, meshes, fork, block(0.048, 0.004, 0.034), steel.clone(), Transform::from_xyz(0.0, r - 0.004 + 0.002, 0.002));
                fork
            } else {
                let arm = hang(commands, root, Piece::Arm(i), hub + ARM);
                let long = ARM.length();
                part(commands, meshes, arm, block(0.018, 0.026, long + 0.02), frame.clone(), Transform::from_xyz(-sx * 0.052, 0.0, long * 0.5));
                part(commands, meshes, arm, Mesh::from(Cylinder::new(0.016, 0.03)), steel.clone(), Transform::from_xyz(-sx * 0.05, 0.0, 0.0).with_rotation(across));
                root
            };
            let wheel = hang(commands, carrier, Piece::Wheel(i), hub);
            if i < 2 {
                part(commands, meshes, wheel, Mesh::from(Cylinder::new(r, 0.03)), rubber.clone(), Transform::from_rotation(across));
                part(commands, meshes, wheel, Mesh::from(Cylinder::new(r * 0.66, 0.032)), rust.clone(), Transform::from_rotation(across));
                part(commands, meshes, wheel, block(0.034, 0.012, r * 1.1), steel.clone(), Transform::IDENTITY);
                continue;
            }
            part(commands, meshes, wheel, casing(r), rubber.clone(), Transform::IDENTITY);
            for k in 0..LUGS {
                part(commands, meshes, wheel, block(0.074, 0.012, 0.024), rubber.clone(), tread(TAU * k as f32 / LUGS as f32, r));
            }
            // One hub is a rover's, the other off a barrow.
            let hub_paint = if i == 2 { paint(materials, 0xcfc5ab, 0.75) } else { paint(materials, 0xb5622f, 0.8) };
            part(commands, meshes, wheel, Mesh::from(Cylinder::new(r * 0.5, 0.066)), hub_paint, Transform::from_rotation(across));
            for k in 0..if i == 2 { 3 } else { 5 } {
                let a = TAU * k as f32 / if i == 2 { 3.0 } else { 5.0 };
                part(commands, meshes, wheel, block(0.072, 0.01, 0.01), steel.clone(), Transform::from_xyz(0.0, a.cos() * r * 0.28, a.sin() * r * 0.28));
            }
        }

        // The drawbar, lying along -z from its hinge: a tube, a ring forged
        // on the end of it, and a grip to lift it by.
        let bar = hang(commands, root, Piece::Bar, Vec3::new(0.0, -0.02, -h.z - 0.02));
        let ring = 0.024;
        let long = BAR - ring - 0.01;
        part(commands, meshes, bar, Mesh::from(Cylinder::new(0.0125, long)), frame.clone(), Transform::from_xyz(0.0, 0.0, -long * 0.5).with_rotation(along));
        part(commands, meshes, bar, Mesh::from(Cylinder::new(0.0145, 0.05)), red.clone(), Transform::from_xyz(0.0, 0.0, -long + 0.06).with_rotation(along));
        part(commands, meshes, bar, Mesh::from(Cylinder::new(0.012, 0.056)), steel.clone(), Transform::from_rotation(across));
        part(commands, meshes, bar, Mesh::from(Torus { minor_radius: 0.0065, major_radius: ring }), steel.clone(), Transform::from_xyz(0.0, 0.0, -BAR));
        part(commands, meshes, bar, Mesh::from(Cylinder::new(0.007, 0.11)), steel, Transform::from_xyz(0.0, 0.012, -long + 0.11).with_rotation(across));
        part(commands, meshes, bar, Mesh::from(Cylinder::new(0.0035, long * 0.8)), rust, Transform::from_xyz(0.022, -0.004, -long * 0.42).with_rotation(along));
    }

    fn plugin(app: &mut App) {
        app.add_systems(Update, turn.in_set(crate::Stage::Show));
    }
}

// Revolve a rounded shoulder and a recessed bead around the axle.
fn casing(r: f32) -> Mesh {
    let profile = [
        (-0.032, 0.47), (-0.036, 0.54), (-0.036, 0.59), (-0.041, 0.74),
        (-0.040, 0.86), (-0.033, 0.94), (0.033, 0.94), (0.040, 0.86),
        (0.041, 0.74), (0.036, 0.59), (0.036, 0.54), (0.032, 0.47),
    ];
    let mut points = Vec::new();
    let mut indices = Vec::new();
    const N: u32 = 40;
    let stride = profile.len() as u32;
    for i in 0..N {
        let (z, y) = (std::f32::consts::TAU * i as f32 / N as f32).sin_cos();
        for (j, (x, radius)) in profile.into_iter().enumerate() {
            points.push([x, y * radius * r, z * radius * r]);
            if j > 0 {
                let a = i * stride + j as u32 - 1;
                let b = (a + stride) % (N * stride);
                indices.extend([a, b, a+1, b, b+1, a+1]);
            }
        }
    }
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, points)
        .with_inserted_indices(Indices::U32(indices))
        .with_computed_smooth_normals()
}

fn tread(angle: f32, r: f32) -> Transform {
    let (z, y) = angle.sin_cos();
    let height = y * (r - 0.006);
    Transform::from_xyz(0.0, height, z * (r - 0.006)).with_rotation(Quat::from_rotation_x(angle))
}

/// Which way the bar lies in the wagon's frame, and how much of its length
/// shows: it is drawn in while the two are still coming true.
fn bar(game: &tango_core::game::Game, gear: &Gear) -> (Quat, f32) {
    let raised = Quat::from_rotation_x(1.42);
    if game.towing() != Some(gear.item) {
        return (raised.slerp(Quat::IDENTITY, gear.bar), 1.0);
    }
    let it = &game.items[gear.item];
    let (at, rot) = game.shown_pose(it.pos, it.rot, it.vel, it.ang);
    let (rover, facing) = game.shown_rover();
    let to = rot.inverse() * (rover + facing * wagon::hook_local(&game.rover) - at) - wagon::hinge_local(it);
    let down = if to.z < -0.1 { Quat::from_rotation_arc(Vec3::NEG_Z, to.normalize()) } else { Quat::IDENTITY };
    // It falls as a bar does, slowly and then all at once.
    let fallen = gear.bar * gear.bar;
    (raised.slerp(down, fallen), 1.0 + ((to.length() / BAR).clamp(0.5, 1.2) - 1.0) * fallen)
}

fn turn(play: Res<crate::Play>, mut pieces: Query<(&Moves, &mut Transform)>) {
    let game = &play.game;
    for (moves, mut t) in &mut pieces {
        let Some(gear) = game.hitch.gear.iter().find(|g| g.item == moves.wagon) else { continue };
        let next = match moves.piece {
            Piece::Fork(i) => Transform::from_translation(HUBS[i] + Vec3::Y * gear.give[i]).with_rotation(Quat::from_rotation_y(-gear.caster[i])),
            Piece::Wheel(i) if i < 2 => Transform::from_xyz(0.0, 0.0, TRAIL).with_rotation(Quat::from_rotation_x(-gear.turned[i])),
            Piece::Wheel(i) => Transform::from_translation(HUBS[i] + Vec3::Y * gear.give[i]).with_rotation(Quat::from_rotation_x(-gear.turned[i])),
            Piece::Arm(i) => {
                let hub = Vec3::Y * gear.give[i] - ARM;
                Transform::from_translation(HUBS[i] + ARM).with_rotation(Quat::from_rotation_x(-hub.y.atan2(hub.z)))
            }
            Piece::Bar => {
                let (rotation, long) = bar(game, gear);
                Transform { translation: t.translation, rotation, scale: Vec3::new(1.0, 1.0, long) }
            }
        };
        t.settle(next);
    }
}
