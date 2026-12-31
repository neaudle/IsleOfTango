// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The storm mast by the depot yard (`tango_core::island::MAST`). There is a big
//! cloth lantern on a halyard, and somebody runs it up when there is a gale coming
//! (`Weather::signal`). A board at the foot of it says so. It is lit after dark.

use crate::Play;
use crate::rest::Settle;
use crate::roadside::{board_image, board_width, face};
use crate::scene::{paint, part, srgb};
use crate::village::{Bag, Kit};
use bevy::prelude::*;
use std::f32::consts::{FRAC_PI_2, PI};
use tango_core::game::DUSK;
use tango_core::world::Look;

/// Half the lantern, across and up, m, and how high its middle is when it is down.
const WIDE: f32 = 0.4;
const HIGH: f32 = 0.5;
const DOWN: f32 = 1.05;
/// Below the top of the mast.
const UNDER: f32 = 0.75;
/// How far out from the mast the halyard hangs, m.
const OUT: f32 = 0.62;
/// How many ribs of cloth.
const RIBS: usize = 7;
const DOT: f32 = 0.013;

#[derive(Component)]
struct Lantern {
    foot: Vec3,
    tall: f32,
    skin: Handle<StandardMaterial>,
}

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, setup.after(crate::scene::setup)).add_systems(Update, hoist.in_set(crate::Stage::Show));
}

fn setup(mut commands: Commands, play: Res<Play>, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>, mut images: ResMut<Assets<Image>>, mut kit: ResMut<Kit>) {
    let world = &play.game.world;
    let Some(mast) = world.obstacles.iter().find(|ob| ob.look == Look::Mast) else { return };
    let tall = mast.half.y * 2.0;
    let foot = mast.centre - Vec3::Y * mast.half.y;
    let turn = Quat::from_rotation_y(mast.yaw);
    let root = commands.spawn((Transform::from_translation(foot).with_rotation(turn), Visibility::Visible)).id();
    let mut flat = |hex: u32| kit.flat(&mut materials, hex);
    let [white, red, iron, line, wood] = [0xe9e4d6, 0xc2402c, 0x2a2c2e, 0xb9a57e, 0x5b5046].map(&mut flat);
    let mut bag = Bag::default();
    let pole = ConicalFrustum { radius_top: 0.05, radius_bottom: 0.1, height: tall + 0.4 };
    bag.add(&white, pole.mesh().resolution(12).build(), Transform::from_xyz(0.0, tall * 0.5 - 0.2, 0.0));
    bag.round(&red, 0.104, 0.5, Transform::from_xyz(0.0, 0.62, 0.0));
    // A yard across the top, with the block for the halyard on the end of it.
    bag.round(&white, 0.035, OUT * 2.0 + 0.3, Transform::from_xyz(0.0, tall - 0.2, 0.0).with_rotation(Quat::from_rotation_z(FRAC_PI_2)));
    bag.block(&iron, Vec3::new(0.06, 0.12, 0.08), Vec3::new(OUT, tall - 0.27, 0.0));
    bag.round(&line, 0.008, tall - 0.9, Transform::from_xyz(OUT, tall * 0.5 + 0.15, 0.0));
    bag.block(&iron, Vec3::new(0.05, 0.05, 0.3), Vec3::new(0.0, 1.15, 0.0));
    // Stays, to three pegs.
    for k in 0..3 {
        let way = Quat::from_rotation_y(k as f32 * PI * 2.0 / 3.0 + 0.5) * Vec3::Z;
        let (top, peg) = (Vec3::Y * (tall - 0.45), way * 2.1);
        let ground = world.height((foot + turn * peg).x, (foot + turn * peg).z) - foot.y;
        let peg = peg.with_y(ground);
        let along = Quat::from_rotation_arc(Vec3::Y, (top - peg).normalize());
        bag.round(&iron, 0.007, top.distance(peg), Transform::from_translation((top + peg) * 0.5).with_rotation(along));
        bag.round(&wood, 0.03, 0.4, Transform::from_translation(peg + Vec3::Y * 0.08));
    }
    bag.spawn(&mut commands, &mut meshes, root);

    // What it is for, on both sides of a board.
    for (row, text) in ["LANTERN UP", "GALE COMING"].into_iter().enumerate() {
        let (w, h) = (board_width(text) as f32 * DOT, 13.0 * DOT);
        let at = Transform::from_xyz(0.0, 1.78 - row as f32 * (h + 0.02), 0.0);
        let back = paint(&mut materials, 0x8a3324, 0.9);
        part(&mut commands, &mut meshes, root, Mesh::from(Cuboid::new(w, h, 0.02)), back, at * Transform::from_xyz(0.0, 0.0, 0.11));
        let ink = materials.add(StandardMaterial { base_color_texture: Some(images.add(board_image(text, 0xc2402c, 0xf2e8cf))), perceptual_roughness: 0.9, ..default() });
        for (turned, z) in [(false, 0.1212), (true, 0.0988)] {
            part(&mut commands, &mut meshes, root, face(-w * 0.5, w * 0.5, h, z, turned), ink.clone(), at);
        }
    }

    // Oiled cloth over split cane, in ribs, between two tarred caps.
    let skin = materials.add(StandardMaterial { base_color: srgb(0xe8622a), perceptual_roughness: 0.85, ..default() });
    let place = foot + turn * Vec3::new(OUT, 0.0, 0.0);
    let lantern = commands.spawn((Lantern { foot: place, tall, skin: skin.clone() }, Transform::from_translation(place + Vec3::Y * DOWN), Visibility::Visible)).id();
    let cane = paint(&mut materials, 0x8a3324, 0.9);
    let tar = paint(&mut materials, 0x24211f, 0.8);
    let wide = |up: f32| WIDE * (1.0 - (up / HIGH).powi(2) * 0.62).sqrt();
    let rib = HIGH * 2.0 / RIBS as f32;
    for k in 0..RIBS {
        let low = -HIGH + rib * k as f32;
        // Each bellies out a little between its canes.
        let middle = wide(low + rib * 0.5) + 0.016;
        for (y, r0, r1) in [(low, wide(low), middle), (low + rib * 0.5, middle, wide(low + rib))] {
            let cloth = ConicalFrustum { radius_bottom: r0, radius_top: r1, height: rib * 0.5 }.mesh().resolution(28).build();
            part(&mut commands, &mut meshes, lantern, cloth, skin.clone(), Transform::from_xyz(0.0, y + rib * 0.25, 0.0));
        }
        if k > 0 {
            part(&mut commands, &mut meshes, lantern, Mesh::from(Torus { minor_radius: 0.008, major_radius: wide(low) + 0.003 }), cane.clone(), Transform::from_xyz(0.0, low, 0.0));
        }
    }
    for end in [-1.0f32, 1.0] {
        part(&mut commands, &mut meshes, lantern, Mesh::from(Cylinder::new(wide(HIGH) + 0.02, 0.09)), tar.clone(), Transform::from_xyz(0.0, end * (HIGH + 0.02), 0.0));
    }
    part(&mut commands, &mut meshes, lantern, Mesh::from(Torus { minor_radius: 0.012, major_radius: 0.06 }), tar, Transform::from_xyz(0.0, HIGH + 0.12, 0.0).with_rotation(Quat::from_rotation_x(FRAC_PI_2)));
}

fn hoist(play: Res<Play>, mut clock: Local<f32>, mut lanterns: Query<(&Lantern, &mut Transform)>, mut materials: ResMut<Assets<StandardMaterial>>, mut lit: Local<bool>) {
    if !play.paused {
        *clock += play.fixed_dt.unwrap_or(play.frame_dt).min(0.05);
    }
    let game = &play.game;
    let up = game.weather.signal(game.clock);
    let dark = up > 0.0 && game.light() < DUSK;
    for (lantern, mut at) in &mut lanterns {
        // Hand over hand, and it swings out on the wind once it is clear of the ground.
        let pulls = up * 14.0;
        let hauled = if up > 0.0 && up < 1.0 { (pulls.floor() + (pulls.fract() * 1.6).min(1.0)) / 14.0 } else { up };
        let high = DOWN + (lantern.tall - UNDER - HIGH * 0.5 - DOWN) * hauled;
        let wind = game.sky.wind;
        let swing = (*clock * (1.6 + 0.1 * wind.length())).sin();
        let lean = (wind * (0.011 + 0.005 * swing)).clamp_length_max(0.3) * hauled;
        let turn = Quat::from_rotation_arc(Vec3::Y, Vec3::new(-lean.x, 1.0, -lean.y).normalize());
        at.settle(Transform::from_translation(lantern.foot + Vec3::new(lean.x, high, lean.y)).with_rotation(turn));
        if dark != *lit
            && let Some(m) = materials.get_mut(&lantern.skin)
        {
            m.emissive = if dark { LinearRgba::rgb(2.6, 0.62, 0.1) } else { LinearRgba::BLACK };
        }
    }
    *lit = dark;
}
