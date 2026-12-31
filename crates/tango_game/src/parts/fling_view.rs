// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The Fling (`tango_core::island::fling`): the frame on its rail, the arms and springs, the
//! platform on the end of them, and the lever. A red float climbs the mast by a band for
//! every notch there is in the springs.

use crate::village::{Bag, Kit};
use bevy::prelude::*;
use std::f32::consts::{FRAC_PI_2, TAU};
use tango_core::fling::NOTCHES;
use tango_core::island::fling::{APART, ARM, AXLE, CHOCK, DECK, HITCH, KERB, Rig, STROKE, TURNS};

/// Iron that was yellow at the airfield, arms painted to be seen from the air, and boards.
const IRON: u32 = 0xd9a63c;
const DARK: u32 = 0x4b4a47;
const PALE: u32 = 0xe9e2d6;
const BAND: u32 = 0xe0662c;
const BOARDS: [u32; 3] = [0xb5a180, 0xa4906f, 0xc0ad8c];
const STEEL: u32 = 0x8d979b;
const RED: u32 = 0xd8452e;
/// How far the arms go on past the axle to where the springs have them, m.
const TAIL: f32 = 0.8;
/// How far out the two arms and the legs are at the axle, and the feet, m.
const WIDE: f32 = 0.36;
const LEGS: f32 = 0.62;
const FEET: f32 = 0.85;
/// The mast on the frame, how far up the first band is and how far apart they are, m.
const FIRST: f32 = 0.35;
const BANDS: f32 = 0.24;
/// The hook the springs go down to, with nothing in them, and how far each notch has it down, m.
const HOOK: f32 = 1.22;
const PULLS: f32 = 0.105;

/// Whatever moves, and how.
#[derive(Component, Clone, Copy)]
enum Moves {
    Frame,
    Arm,
    Deck,
    Spring(f32),
    Float,
    Handle,
    Bar,
}

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, setup.after(crate::scene::setup)).add_systems(Update, follow.in_set(crate::Stage::Show));
}

fn pole(from: Vec3, to: Vec3, thick: f32) -> (Mesh, Transform) {
    let long = from.distance(to);
    (Cylinder::new(thick, long).mesh().resolution(9).build(), Transform::from_translation((from + to) * 0.5).with_rotation(Quat::from_rotation_arc(Vec3::Y, (to - from) / long)))
}

fn hang(commands: &mut Commands, meshes: &mut Assets<Mesh>, what: Moves, to: Entity, at: Vec3, bag: Bag) -> Entity {
    let one = commands.spawn((what, Transform::from_translation(at), Visibility::Inherited, ChildOf(to))).id();
    bag.spawn(commands, meshes, one);
    one
}

fn setup(mut commands: Commands, play: Res<crate::Play>, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>, mut kit: ResMut<Kit>) {
    let Some(rig) = play.game.fling.rig else { return };
    let boards = BOARDS.map(|hex| kit.flat(&mut materials, hex));
    let [iron, dark, pale, band, steel, red] = [IRON, DARK, PALE, BAND, STEEL, RED].map(|hex| kit.flat(&mut materials, hex));
    let across = Quat::from_rotation_z(FRAC_PI_2);
    let axle = Rig::axle();

    // What stays put: the rails, their sleepers, and the box the lever comes out of.
    let still = commands.spawn((Transform::from_translation(rig.floor).with_rotation(Rig::turn(0.0)), Visibility::Visible)).id();
    let mut bag = Bag::default();
    let steps = 30;
    let round = |k: i32, out: f32, y: f32| {
        let a = (k as f32 / steps as f32 * 2.0 - 1.0) * (TURNS + 0.2);
        Quat::from_rotation_y(-a) * Vec3::new(0.0, y, -out)
    };
    for k in 0..steps {
        for out in [-0.45, 0.45] {
            let (mesh, at) = pole(round(k, out - axle.z, 0.045), round(k + 1, out - axle.z, 0.045), 0.03);
            bag.add(&steel, mesh, at);
        }
        if k % 2 == 1 {
            let (a, b) = (round(k, -axle.z - 0.68, 0.0), round(k, -axle.z + 0.68, 0.0));
            let lie = Transform::from_translation((a + b) * 0.5).with_rotation(Quat::from_rotation_arc(Vec3::Z, (b - a).normalize()));
            bag.turned(&boards[(k / 2) as usize % 3], Vec3::new(0.17, 0.06, a.distance(b)), lie);
        }
    }
    let post = Rig::turn(0.0).inverse() * (rig.post() - rig.floor);
    bag.block(&iron, Vec3::new(0.14, 0.3, 0.14), post + Vec3::Y * 0.15);
    bag.block(&dark, Vec3::new(0.17, 0.04, 0.17), post + Vec3::Y * 0.32);
    bag.block(&dark, Vec3::new(0.24, 0.03, 0.24), post + Vec3::Y * 0.015);
    bag.spawn(&mut commands, &mut meshes, still);

    let mut bag = Bag::default();
    let knob = rig.knob(0.0).y - rig.floor.y;
    bag.round(&steel, 0.016, 0.3, Transform::from_xyz(0.0, -0.15, 0.0));
    bag.round(&red, 0.026, 0.26, Transform::from_rotation(across));
    hang(&mut commands, &mut meshes,Moves::Handle, still, post.with_y(knob), bag);

    // The frame: two pairs of legs, what holds them together, the axle, and the mast.
    let mut bag = Bag::default();
    for x in [-1.0f32, 1.0] {
        let top = Vec3::new(x * LEGS, AXLE, axle.z);
        for z in [-0.45, 0.45] {
            let foot = Vec3::new(x * FEET, 0.12, axle.z + z);
            let (mesh, at) = pole(foot, top, 0.045);
            bag.add(&iron, mesh, at);
            bag.round(&dark, 0.1, 0.07, Transform::from_translation(foot - Vec3::Y * 0.02).with_rotation(across));
        }
        bag.block(&iron, Vec3::new(0.06, 0.06, 0.8), Vec3::new(x * (FEET - 0.03), 0.3, axle.z));
        bag.round(&dark, 0.11, 0.08, Transform::from_translation(top).with_rotation(across));
    }
    for z in [-0.4, 0.4] {
        bag.block(&iron, Vec3::new(FEET * 2.0 - 0.1, 0.06, 0.06), Vec3::new(0.0, 0.3, axle.z + z));
    }
    bag.round(&dark, 0.04, LEGS * 2.0 + 0.1, Transform::from_translation(axle).with_rotation(across));
    bag.round(&dark, 0.05, 1.0, Transform::from_xyz(0.0, 0.34, axle.z - TAIL + 0.1).with_rotation(across));
    let foot = Vec3::new(LEGS, AXLE, axle.z);
    let tall = FIRST + BANDS * NOTCHES as f32 + 0.16;
    bag.round(&pale, 0.028, tall, Transform::from_translation(foot + Vec3::Y * tall * 0.5));
    for n in 1..=NOTCHES {
        let paint = if n == NOTCHES { &red } else { &dark };
        bag.round(paint, 0.034, 0.045, Transform::from_translation(foot + Vec3::Y * (FIRST + BANDS * n as f32)));
    }
    let frame = commands.spawn((Moves::Frame, Transform::from_translation(rig.floor).with_rotation(Rig::turn(0.0)), Visibility::Visible)).id();
    bag.spawn(&mut commands, &mut meshes, frame);

    let mut bag = Bag::default();
    bag.add(&red, Torus::new(0.034, 0.1).mesh().build(), Transform::IDENTITY);
    hang(&mut commands, &mut meshes,Moves::Float, frame, foot, bag);

    // One arm over the other, so that the platform stays level.
    for (up, paint, thick) in [(-0.5f32, &pale, 0.045), (0.5, &pale, 0.036)] {
        let mut bag = Bag::default();
        for x in [-WIDE, WIDE] {
            let tail = if up < 0.0 { TAIL } else { 0.0 };
            let (mesh, at) = pole(Vec3::new(x, 0.0, -tail), Vec3::new(x, 0.0, ARM), thick);
            bag.add(paint, mesh, at);
            for k in 0..4 {
                let lie = Transform::from_xyz(x, 0.0, 0.7 + k as f32 * 0.95).with_rotation(Quat::from_rotation_x(FRAC_PI_2));
                bag.round(&band, thick + 0.004, 0.38, lie);
            }
            bag.round(&dark, thick + 0.02, 0.09, Transform::from_xyz(x, 0.0, ARM).with_rotation(across));
        }
        for z in [1.4, 3.0] {
            bag.round(paint, 0.024, WIDE * 2.0, Transform::from_xyz(0.0, 0.0, z).with_rotation(across));
        }
        if up < 0.0 {
            bag.round(&dark, 0.05, 1.0, Transform::from_xyz(0.0, 0.0, -TAIL).with_rotation(across));
        }
        hang(&mut commands, &mut meshes,Moves::Arm, frame, axle + Vec3::Y * up * APART, bag);
    }

    // Three springs, a metre long until they are stretched.
    for x in [-0.4, 0.0, 0.4] {
        let mut bag = Bag::default();
        let coil: Vec<Vec3> = (0..=90)
            .map(|k| {
                let (t, a) = (k as f32 / 90.0, k as f32 / 9.0 * TAU);
                Vec3::new(0.065 * a.cos(), -t, 0.065 * a.sin())
            })
            .collect();
        for leg in coil.windows(2) {
            let (mesh, at) = pole(leg[0], leg[1], 0.013);
            bag.add(&steel, mesh, at);
        }
        hang(&mut commands, &mut meshes,Moves::Spring(x), frame, axle, bag);
    }

    // The platform, with a gate at the front that the arms have hold of.
    let mut bag = Bag::default();
    for k in 0..7 {
        let z = (k as f32 - 3.0) * DECK.y * 2.0 / 7.0;
        bag.block(&boards[(k * 2) as usize % 3], Vec3::new(DECK.x * 2.0, 0.03, DECK.y * 2.0 / 7.0 - 0.018), Vec3::new(0.0, 0.004, z));
    }
    for x in [-1.0f32, 1.0] {
        bag.block(&band, Vec3::new(0.05, 0.055, DECK.y * 2.0), Vec3::new(x * (DECK.x + 0.02), 0.012, 0.0));
        bag.block(&iron, Vec3::new(0.05, HITCH + APART * 0.5 + 0.08, 0.05), Vec3::new(x * WIDE, (HITCH + APART * 0.5 + 0.08) * 0.5, -DECK.y));
        bag.block(&dark, Vec3::new(0.06, 0.06, DECK.y * 2.0), Vec3::new(x * WIDE, -0.04, 0.0));
    }
    bag.block(&iron, Vec3::new(DECK.x * 2.0, 0.05, 0.05), Vec3::new(0.0, 0.14, -DECK.y));
    // The chock: a baulk of wood with the end of each side painted.
    bag.block(&boards[1], KERB * 2.0, CHOCK);
    for x in [-1.0f32, 1.0] {
        bag.block(&band, KERB * 2.0 * Vec3::new(0.16, 1.03, 1.06), CHOCK + Vec3::X * x * KERB.x * 0.84);
    }
    let deck = hang(&mut commands, &mut meshes,Moves::Deck, frame, Vec3::ZERO, bag);
    let mut bag = Bag::default();
    bag.round(&red, 0.024, 0.34, Transform::from_rotation(across));
    for x in [-0.12, 0.12] {
        bag.round(&steel, 0.012, 0.26, Transform::from_xyz(x, -0.13, 0.0));
    }
    hang(&mut commands, &mut meshes,Moves::Bar, deck, Rig::turn(0.0).inverse() * (rig.bar(0.0, 0.0) - rig.floor), bag);
}

fn follow(play: Res<crate::Play>, mut parts: Query<(&Moves, &mut Transform)>) {
    let (f, lead) = (&play.game.fling, play.game.lead());
    let angle = f.angle() + f.rate * lead;
    let wound = f.notches as f32 + if f.notches < NOTCHES { f.pressed() * 0.5 } else { 0.0 };
    let axle = Rig::axle();
    for (what, mut at) in &mut parts {
        let mut to = *at;
        match *what {
            Moves::Frame => to.rotation = Rig::turn(f.yaw + f.slew * lead),
            Moves::Arm => to.rotation = Quat::from_rotation_x(-angle),
            Moves::Deck => to.translation = Rig::risen(angle),
            Moves::Spring(x) => {
                let end = axle - Vec3::Y * APART * 0.5 - TAIL * Vec3::new(0.0, angle.sin(), angle.cos());
                let hook = Vec3::new(x, HOOK - PULLS * wound, axle.z - TAIL + 0.1);
                let top = end.with_x(x);
                let long = top.distance(hook).max(0.05);
                to.translation = top;
                to.rotation = Quat::from_rotation_arc(Vec3::NEG_Y, (hook - top) / long);
                to.scale = Vec3::new(1.0, long, 1.0);
            }
            Moves::Float => to.translation.y = AXLE + FIRST + BANDS * f.notches as f32,
            Moves::Handle => to.translation.y = play.game.fling.rig.map_or(at.translation.y, |r| r.knob(f.pressed()).y - r.floor.y),
            Moves::Bar => to.translation.y = 0.42 - STROKE * 0.6 * f.pressed(),
        }
        if *at != to {
            *at = to;
        }
    }
}
