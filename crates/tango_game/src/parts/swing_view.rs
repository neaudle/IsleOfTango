// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The Long Swing (`tango_core::island::swing`): its spars, the mast across them and
//! the ropes. The board it has for a seat is a loose thing like any other, and draws itself.

use crate::village::{Bag, Kit};
use bevy::prelude::*;
use std::f32::consts::{FRAC_PI_2, TAU};
use tango_core::island::swing::{APART, Hung, SPAN};

/// Spars that have been in the sea, and a mast that was painted once.
const SPARS: [u32; 4] = [0xa79c86, 0x978b76, 0xb0a58d, 0x8d826e];
const MAST: u32 = 0xd9a63c;
const BARE: u32 = 0x9a8d78;
const LASHING: u32 = 0xc9bfa2;
const ROPE: u32 = 0x3f7f9c;
const FLOATS: [u32; 3] = [0xf07a24, 0xe9e2d6, 0xd8452e];
/// How thick a rope is, m, and how much of the end of it was a loop round the old seat.
const THICK: f32 = 0.017;
const LOOP: f32 = 0.17;

/// One of the two, -1 or 1, with the loop on its end.
#[derive(Component)]
struct Rope(f32);

/// Seconds the wind has had to play with them.
#[derive(Resource, Default)]
struct Idle(f32);

pub fn plugin(app: &mut App) {
    app.init_resource::<Idle>().add_systems(Startup, setup.after(crate::scene::setup)).add_systems(Update, sway.in_set(crate::Stage::Show));
}

/// A pole from here to there, thicker at the first end.
fn pole(from: Vec3, to: Vec3, thick: f32, thin: f32) -> (Mesh, Transform) {
    let long = from.distance(to);
    let mesh = ConicalFrustum { radius_top: thin, radius_bottom: thick, height: long }.mesh().resolution(9).build();
    (mesh, Transform::from_translation((from + to) * 0.5).with_rotation(Quat::from_rotation_arc(Vec3::Y, (to - from) / long)))
}

fn setup(mut commands: Commands, play: Res<crate::Play>, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>, mut kit: ResMut<Kit>) {
    let world = &play.game.world;
    let Some(hung) = Hung::of(world) else { return };
    let mut paint = |hex: u32| kit.flat(&mut materials, hex);
    let spars = SPARS.map(&mut paint);
    let floats = FLOATS.map(&mut paint);
    let [mast, bare, lashing, rope] = [MAST, BARE, LASHING, ROPE].map(paint);
    let origin = hung.pivot;
    let mut bag = Bag::default();
    for (n, (end, way)) in [(-1.0, -1.0), (-1.0, 1.0), (1.0, -1.0), (1.0, 1.0)].into_iter().enumerate() {
        let (top, foot) = hung.spar(world, end, way);
        let along = (top - foot).normalize();
        // Set in the ground, and crossed over the mast at the top.
        let (mesh, at) = pole(foot - along * 0.25 - origin, top + along * (0.42 + 0.06 * n as f32) + Vec3::X * way * 0.07 - origin, 0.095, 0.062);
        bag.add(&spars[n], mesh, at);
    }
    // The mast, with the paint gone where the ropes and the weather have been at it.
    let long = SPAN * 2.0 + 0.9;
    let lie = Quat::from_rotation_z(FRAC_PI_2);
    bag.round(&mast, 0.07, long, Transform::from_xyz(0.1, 0.09, 0.0).with_rotation(lie));
    for (x, wide) in [(-APART, 0.26), (APART, 0.24), (1.18, 0.12), (-2.0, 0.2)] {
        bag.round(&bare, 0.0725, wide, Transform::from_xyz(x, 0.09, 0.0).with_rotation(lie));
    }
    for end in [-1.0f32, 1.0] {
        let x = end * (SPAN - 0.12);
        for k in 0..5 {
            let tilt = Quat::from_rotation_y(0.35 * (k as f32 - 2.0) * 0.5) * lie;
            bag.round(&lashing, 0.105, 0.03, Transform::from_xyz(x + (k as f32 - 2.0) * 0.042, 0.07, 0.0).with_rotation(tilt));
        }
        for k in 0..4 {
            bag.round(&lashing, 0.09, 0.022, Transform::from_xyz(end * APART + (k as f32 - 1.5) * 0.03, 0.09, 0.0).with_rotation(lie));
        }
    }
    // Net floats strung off one end, for no reason but that somebody had them.
    for (k, float) in floats.iter().enumerate() {
        let at = Vec3::new(SPAN + 0.42, -0.12 - 0.19 * k as f32, 0.0);
        bag.add(float, Sphere::new(0.085 - 0.008 * k as f32).mesh().ico(3).unwrap(), Transform::from_translation(at));
        bag.round(&lashing, 0.008, 0.2, Transform::from_translation(at + Vec3::Y * 0.1));
    }
    let root = commands.spawn((Transform::from_translation(origin), Visibility::Visible)).id();
    bag.spawn(&mut commands, &mut meshes, root);

    for side in [-1.0f32, 1.0] {
        let mut bag = Bag::default();
        let straight = hung.long - LOOP;
        bag.round(&rope, THICK, straight, Transform::from_xyz(0.0, -straight * 0.5, 0.0));
        // The knot, and the loop below it that a board goes through.
        bag.round(&rope, THICK * 2.1, 0.07, Transform::from_xyz(0.0, -straight, 0.0));
        bag.round(&lashing, THICK * 1.5, 0.05, Transform::from_xyz(0.0, -straight + 0.08, 0.0));
        let ring: Vec<Vec3> = (0..=14)
            .map(|k| {
                let a = k as f32 / 14.0 * TAU;
                Vec3::new(0.0, -straight - 0.1 + 0.1 * a.cos(), 0.15 * a.sin() * (1.0 - 0.45 * a.cos()).min(1.0))
            })
            .collect();
        for leg in ring.windows(2) {
            let (mesh, at) = pole(leg[0], leg[1], THICK, THICK);
            bag.add(&rope, mesh, at);
        }
        let top = commands.spawn((Rope(side), Transform::from_translation(origin + Vec3::X * side * APART), Visibility::Visible)).id();
        bag.spawn(&mut commands, &mut meshes, top);
    }
}

fn sway(play: Res<crate::Play>, time: Res<Time>, mut idle: ResMut<Idle>, mut ropes: Query<(&Rope, &mut Transform)>) {
    let game = &play.game;
    if !(play.paused || play.waiting) {
        idle.0 = (idle.0 + play.fixed_dt.unwrap_or(time.delta_secs()).min(0.1)) % 3600.0;
    }
    let blows = (game.sky.wind.length() / 12.0).min(1.0);
    for (rope, mut at) in &mut ropes {
        let turn = if game.swing.board.is_some() {
            Quat::from_rotation_x(-(game.swing.angle + game.swing.rate * game.lead()))
        } else {
            // Each on its own, with nothing to keep them together.
            let t = idle.0 + rope.0;
            let play = 0.012 + 0.07 * blows;
            Quat::from_rotation_x(play * (t * 1.4 + 0.3 * (t * 0.37).sin()).sin()) * Quat::from_rotation_z(play * 0.5 * (t * 1.13 + rope.0).sin())
        };
        if at.rotation.angle_between(turn) > 1e-5 {
            at.rotation = turn;
        }
    }
}
