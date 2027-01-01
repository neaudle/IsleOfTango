// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What people are making out of doors (`tango_core::makings`): what each one stands on, the string
//! that says how big it is going to be until it is that big, and what somebody puts on a table once
//! there is one. The pieces are loose things like any other, and draw themselves.

use crate::village::{Bag, Kit};
use bevy::prelude::*;
use std::f32::consts::TAU;
use tango_core::game::sun_height;
use tango_core::island::plans::{PLANS, Plan};
use tango_core::sitting::Kind;

const POLE: u32 = 0x9b8a6c;
const BARK: u32 = 0x5a4a3b;
const CUT: u32 = 0xd3b787;
const RINGS: u32 = 0xa9885a;
const STAKE: u32 = 0xc9ad7e;
const STRING: u32 = 0xf07a24;
const GLASS: u32 = 0xa9c9c4;
const STEM: u32 = 0x4f7a3e;
const LUPIN: [u32; 3] = [0x6a55b8, 0x8a6fd0, 0xc47fc0];
const IRON: u32 = 0x3b3d3f;
/// How bright the lantern is, and how low the sun is when anybody lights it.
const BRIGHT: f32 = 42_000.0;
const DUSK: f32 = 0.06;

/// Shown while the one with this number is not finished, or once it is.
#[derive(Component)]
struct While(usize, bool);

/// The lantern on it: whose light, what glows, and whether it does.
#[derive(Component)]
struct Lantern(usize, Handle<StandardMaterial>, bool);

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, setup.after(crate::scene::setup)).add_systems(Update, (show, light).in_set(crate::Stage::Surroundings));
}

fn pole(bag: &mut Bag, paint: &Handle<StandardMaterial>, from: Vec3, to: Vec3, thick: f32) {
    let way = to - from;
    bag.round(paint, thick, way.length(), Transform::from_translation((from + to) * 0.5).with_rotation(Quat::from_rotation_arc(Vec3::Y, way.normalize())));
}

/// A round thing stood on end, this thick and this tall.
fn upright(bag: &mut Bag, paint: &Handle<StandardMaterial>, thick: f32, tall: f32, middle: Vec3) {
    bag.round(paint, thick, tall, Transform::from_translation(middle));
}

/// Something for a piece to lie on: a trestle if it is thin, and a length of log if it is not.
fn foot(bag: &mut Bag, [wood, bark, cut, rings]: [&Handle<StandardMaterial>; 4], top: Vec3, half: Vec3) {
    if half.x > 0.1 {
        upright(bag, bark, half.x + 0.03, top.y + 0.1, top.with_y((top.y - 0.1) * 0.5 - 0.004));
        upright(bag, cut, half.x + 0.012, 0.01, top - Vec3::Y * 0.005);
        upright(bag, rings, half.x * 0.55, 0.0104, top - Vec3::Y * 0.005);
        upright(bag, cut, half.x * 0.42, 0.0108, top - Vec3::Y * 0.005);
        return;
    }
    bag.block(wood, Vec3::new(half.x * 2.0, 0.075, half.z * 2.0), top - Vec3::Y * 0.0375);
    for side in [-1.0f32, 1.0] {
        let head = top + Vec3::new(0.0, -0.05, side * half.z * 0.72);
        pole(bag, wood, Vec3::new(top.x, -0.1, side * (half.z + 0.02)), head, 0.034);
    }
    pole(bag, wood, Vec3::new(top.x, top.y * 0.36, -half.z * 0.95), Vec3::new(top.x, top.y * 0.36, half.z * 0.95), 0.024);
}

/// How far it reaches either way from the middle, with everything on.
fn reach(plan: &Plan) -> Vec2 {
    let half = plan.wants.build().0;
    plan.pieces.iter().fold(Vec2::ZERO, |far, p| far.max(Vec2::new(p.top.x.abs() + half.z, p.top.z.abs() + half.x)))
}

fn setup(mut commands: Commands, play: Res<crate::Play>, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>, mut kit: ResMut<Kit>) {
    let world = &play.game.world;
    let mut paint = |hex: u32| kit.flat(&mut materials, hex);
    let lupin = LUPIN.map(&mut paint);
    let [wood, bark, cut, rings, stake, string, glass, stem, iron] = [POLE, BARK, CUT, RINGS, STAKE, STRING, GLASS, STEM, IRON].map(paint);
    for (n, m) in play.game.makings.all.iter().enumerate() {
        let plan = m.plan();
        let base = Transform::from_translation(plan.place(world, Vec3::ZERO)).with_rotation(plan.rot());
        let mut bag = Bag::default();
        for &(top, half) in plan.feet {
            foot(&mut bag, [&wood, &bark, &cut, &rings], top, half);
        }
        let root = commands.spawn((base, Visibility::Visible)).id();
        bag.spawn(&mut commands, &mut meshes, root);

        // Pegged out by eye, and nobody has minded that it is not square.
        let mut bag = Bag::default();
        let far = reach(plan) + 0.16;
        let pegs = [(-1.0, -1.0, 0.03), (1.0, -1.0, -0.05), (1.0, 1.0, 0.04), (-1.0, 1.0, -0.03)].map(|(x, z, off)| Vec3::new(x * far.x + off, 0.0, z * far.y - off));
        for (k, &peg) in pegs.iter().enumerate() {
            let lean = Vec3::new(0.03 * (k as f32 - 1.5), 0.0, 0.02);
            pole(&mut bag, &stake, peg - Vec3::Y * 0.1, peg + Vec3::Y * 0.3 + lean, 0.014);
            let next = pegs[(k + 1) % 4];
            // It sags.
            let (a, b) = (peg + Vec3::Y * 0.2, next + Vec3::Y * 0.2);
            let low = (a + b) * 0.5 - Vec3::Y * 0.05;
            pole(&mut bag, &string, a, low, 0.004);
            pole(&mut bag, &string, low, b, 0.004);
            upright(&mut bag, &string, 0.018, 0.02, peg + Vec3::Y * 0.2);
        }
        let root = commands.spawn((While(n, false), base, Visibility::Hidden)).id();
        bag.spawn(&mut commands, &mut meshes, root);

        if plan.seats.is_empty() {
            continue;
        }
        let top = plan.pieces[0].top.y;
        let mut bag = Bag::default();
        // Lupins out of the ditch, in a jar.
        // The middle is for the pot (`feast.rs`), and so is the way to it from either end.
        let jar = Vec3::new(-0.27, top, 0.27);
        upright(&mut bag, &glass, 0.042, 0.11, jar + Vec3::Y * 0.055);
        upright(&mut bag, &iron, 0.035, 0.008, jar + Vec3::Y * 0.113);
        for k in 0..6 {
            let round = k as f32 / 6.0 * TAU + 0.4;
            let out = Vec3::new(round.cos(), 0.0, round.sin()) * (0.05 + 0.022 * (k % 3) as f32);
            let (low, high) = (jar + Vec3::Y * 0.08, jar + out + Vec3::Y * (0.24 + 0.03 * ((k * 5) % 4) as f32));
            pole(&mut bag, &stem, low, high, 0.0035);
            let up = (high - low).normalize();
            for ring in 0..5 {
                let thin = 0.019 - 0.003 * ring as f32;
                bag.add(&lupin[(k + ring / 3) % 3], Sphere::new(thin).mesh().ico(1).unwrap(), Transform::from_translation(high + up * (0.019 * ring as f32 - 0.03)));
            }
        }
        // Each table has its own light. The other island may be asleep.
        let glow = materials.add(lens(false));
        let lamp = Vec3::new(0.27, top, -0.27);
        upright(&mut bag, &iron, 0.052, 0.02, lamp + Vec3::Y * 0.01);
        upright(&mut bag, &iron, 0.05, 0.016, lamp + Vec3::Y * 0.158);
        upright(&mut bag, &iron, 0.028, 0.03, lamp + Vec3::Y * 0.178);
        for k in 0..4 {
            let round = (k as f32 + 0.5) / 4.0 * TAU;
            let at = lamp + Vec3::new(round.cos(), 0.0, round.sin()) * 0.045;
            pole(&mut bag, &iron, at + Vec3::Y * 0.015, at + Vec3::Y * 0.155, 0.004);
        }
        for side in [-1.0f32, 1.0] {
            pole(&mut bag, &iron, lamp + Vec3::new(side * 0.05, 0.16, 0.0), lamp + Vec3::new(side * 0.02, 0.245, 0.0), 0.003);
        }
        pole(&mut bag, &iron, lamp + Vec3::new(-0.021, 0.244, 0.0), lamp + Vec3::new(0.021, 0.244, 0.0), 0.004);
        upright(&mut bag, &glow, 0.033, 0.115, lamp + Vec3::Y * 0.082);
        let root = commands.spawn((While(n, true), base, Visibility::Hidden)).id();
        bag.spawn(&mut commands, &mut meshes, root);
        // Over the top of it, or the table would be all it lit.
        commands.spawn((
            Lantern(n, glow.clone(), false),
            PointLight { color: Color::srgb(1.0, 0.72, 0.4), intensity: 0.0, range: 8.0, shadows_enabled: false, ..default() },
            Transform::from_translation(lamp + Vec3::Y * 0.42),
            ChildOf(root),
        ));
    }
    // There is nothing in `PLANS` that two houses could both be making.
    debug_assert!(play.game.makings.all.len() <= PLANS.len());
}

fn lens(lit: bool) -> StandardMaterial {
    let (hex, emissive) = if lit { (0xffe2a8, LinearRgba::rgb(9.0, 5.2, 1.8)) } else { (0xb9c4bd, LinearRgba::BLACK) };
    StandardMaterial { base_color: crate::scene::srgb(hex), emissive, perceptual_roughness: 0.3, ..default() }
}

fn show(play: Res<crate::Play>, mut parts: Query<(&While, &mut Visibility)>) {
    for (part, mut seen) in &mut parts {
        let there = play.game.makings.all.get(part.0).is_some_and(|m| m.done() == part.1);
        seen.set_if_neq(if there { Visibility::Inherited } else { Visibility::Hidden });
    }
}

/// Lit while there is somebody there to see by it.
fn light(play: Res<crate::Play>, mut lamps: Query<(&mut Lantern, &mut PointLight)>, mut materials: ResMut<Assets<StandardMaterial>>) {
    let game = &play.game;
    let dark = sun_height(game.minute_of_day()) - game.sky.gloom() < DUSK;
    for (mut lamp, mut light) in &mut lamps {
        let lit = dark && game.sitting.find(Kind::Table(lamp.0)).is_some_and(|n| game.sitting.places[n].in_use());
        if lit == lamp.2 {
            continue;
        }
        lamp.2 = lit;
        light.intensity = if lit { BRIGHT } else { 0.0 };
        if let Some(material) = materials.get_mut(&lamp.1) {
            *material = lens(lit);
        }
    }
}
