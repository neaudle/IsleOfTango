// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What is left where the rover came down (`tango_core::leaps`): a willow
//! wand with the metres on a bit of board, facing whoever comes over next,
//! and a ribbon off the top that goes with the wind. Run over, it lies down
//! and gets up again.

use crate::Play;
use crate::rest::Settle;
use crate::roadside::{board_image, board_width, face};
use crate::scene::{paint, part};
use bevy::prelude::*;
use tango_core::leaps::Stake;
use tango_core::people::heading_to;

/// How tall the wand is, how much of it is in the ground, and where on it the board is, m.
const TALL: f32 = 1.35;
const UNDER: f32 = 0.25;
const BOARD: f32 = 0.86;
/// Metres of board per painted dot, and dots from top to bottom.
const DOT: f32 = 0.0125;
const DOTS: f32 = 13.0;
/// The ribbon: how many pieces, and how long and how wide each is, m.
const PIECES: usize = 8;
const PIECE: (f32, f32) = (0.11, 0.075);
/// A rover nearer than this has the wand under it, m.
const UNDERFOOT: f32 = 0.5;
/// How hard a wand springs back up, and how soon it stops wagging, 1/s.
const SPRING: f32 = 11.0;
const WAGS: f32 = 0.16;
/// Further off than this nobody can see a ribbon flutter, m.
const FAR: f32 = 160.0;

#[derive(Component)]
struct Wand {
    stake: Stake,
    /// How far over it is, and how fast that is changing.
    lean: Vec2,
    going: Vec2,
}

#[derive(Component)]
struct Ribbon(usize);

pub fn plugin(app: &mut App) {
    app.add_systems(Update, (plant, sway).chain().in_set(crate::Stage::Show));
}

/// One for every stake there is, and none for any that has been moved.
fn plant(mut commands: Commands, play: Res<Play>, wands: Query<(Entity, &Wand)>, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>, mut images: ResMut<Assets<Image>>) {
    let stakes = &play.game.leaps.stakes;
    for (entity, wand) in &wands {
        if !stakes.contains(&wand.stake) {
            commands.entity(entity).despawn();
        }
    }
    for stake in stakes {
        if wands.iter().any(|(_, w)| w.stake == *stake) {
            continue;
        }
        let at = Vec3::new(stake.at.x, play.game.world.height(stake.at.x, stake.at.y), stake.at.y);
        // The board looks back the way the rover came.
        let turn = Quat::from_rotation_y(-heading_to(stake.way));
        let root = commands.spawn((Wand { stake: *stake, lean: Vec2::ZERO, going: Vec2::ZERO }, Transform::from_translation(at).with_rotation(turn), Visibility::Visible)).id();
        let bark = paint(&mut materials, 0x8a6a3e, 0.9);
        let stick = Mesh::from(ConicalFrustum { radius_top: 0.009, radius_bottom: 0.017, height: TALL + UNDER });
        part(&mut commands, &mut meshes, root, stick, bark, Transform::from_xyz(0.0, (TALL - UNDER) * 0.5, 0.0));
        let text = format!("{:.1} M", stake.long);
        let (w, h) = (board_width(&text) as f32 * DOT, DOTS * DOT);
        // Nailed on by one end, so that the wand is not across the figures from behind.
        let hung = Transform::from_xyz(w * 0.5 - 0.02, BOARD, 0.0);
        let wood = paint(&mut materials, 0xa98d63, 0.9);
        part(&mut commands, &mut meshes, root, Mesh::from(Cuboid::new(w, h, 0.016)), wood, hung * Transform::from_xyz(0.0, 0.0, 0.026));
        let letters = materials.add(StandardMaterial { base_color_texture: Some(images.add(board_image(&text, 0xf2e8cf, 0x2b3a44))), perceptual_roughness: 0.9, ..default() });
        for (turned, z) in [(false, 0.026 + 0.0085), (true, 0.026 - 0.0085)] {
            part(&mut commands, &mut meshes, root, face(-w * 0.5, w * 0.5, h, z, turned), letters.clone(), hung);
        }
        let strip = meshes.add(Cuboid::new(PIECE.0 * 1.06, 1.0, 0.004));
        let cloth = [0xe4532d, 0xf3c13a].map(|hex| paint(&mut materials, hex, 0.8));
        for k in 0..PIECES {
            commands.spawn((Ribbon(k), Mesh3d(strip.clone()), MeshMaterial3d(cloth[k / 2 % 2].clone()), Transform::IDENTITY, ChildOf(root)));
        }
    }
}

fn sway(play: Res<Play>, mut clock: Local<f32>, mut wands: Query<(&mut Wand, &mut Transform, &Children), Without<Ribbon>>, mut ribbons: Query<(&Ribbon, &mut Transform), Without<Wand>>) {
    let dt = play.fixed_dt.unwrap_or(play.frame_dt).min(0.05);
    if !play.paused {
        *clock += dt;
    }
    let (game, t) = (&play.game, *clock);
    let wind = game.sky.wind;
    for (mut wand, mut at, children) in &mut wands {
        let foot = at.translation;
        let off = foot - game.rover.pos;
        // Under the machine it goes the way the machine is going.
        let over = Vec2::new(off.x, off.z).length() < UNDERFOOT && off.y.abs() < 1.0;
        let to = if over { Vec2::new(game.rover.vel.x, game.rover.vel.z).normalize_or(wand.stake.way) * 2.6 } else { wind * 0.008 };
        if !play.paused {
            let pull = (to - wand.lean) * SPRING * SPRING * if over { 6.0 } else { 1.0 };
            let slow = wand.going * 2.0 * SPRING * if over { 2.4 } else { WAGS };
            let going = wand.going + (pull - slow) * dt;
            let lean = wand.lean + going * dt;
            (wand.going, wand.lean) = (going, lean.clamp_length_max(3.0));
        }
        let turn = Quat::from_rotation_y(-heading_to(wand.stake.way));
        let up = Vec3::new(wand.lean.x, 1.0, wand.lean.y).normalize();
        let stands = Quat::from_rotation_arc(Vec3::Y, up) * turn;
        at.settle(Transform::from_translation(foot).with_rotation(stands));
        if play.view.0.distance(foot) > FAR {
            continue;
        }
        // Out along the wind when there is any, and down the wand when there is not.
        let local = stands.inverse();
        let blows = wind.length();
        let full = (blows / 7.0).clamp(0.0, 1.0);
        let out = Vec3::new(wind.x, 0.0, wind.y).normalize_or(Vec3::X);
        let aside = Vec3::Y.cross(out);
        let phase = wand.stake.since as f32 * 0.7;
        let beat = 2.6 + 0.9 * blows;
        let along = |k: usize| {
            let s = k as f32 / PIECES as f32;
            let flap = (t * beat - 6.0 * s + phase).sin() * (0.2 + 0.5 * full) * (0.35 + s);
            let lift = (t * beat * 0.63 - 4.0 * s + phase).sin() * 0.16 * full;
            (out * (0.12 + full) + aside * flap * (0.25 + full) + Vec3::Y * (lift - 1.25 * (1.0 - full))).normalize()
        };
        for child in children.iter() {
            let Ok((&Ribbon(n), mut piece)) = ribbons.get_mut(child) else { continue };
            let start = foot + up * (TALL - 0.05) + (0..n).map(along).sum::<Vec3>() * PIECE.0;
            let way = along(n);
            let flat = way.cross(Vec3::Y).normalize_or(aside);
            let rotation = Quat::from_mat3(&Mat3::from_cols(way, flat.cross(way), flat));
            // It narrows to nothing much at the end.
            let wide = PIECE.1 * (1.0 - 0.55 * n as f32 / PIECES as f32);
            let to = Transform { translation: local * (start + way * PIECE.0 * 0.5 - foot), rotation: local * rotation, scale: Vec3::new(1.0, wide, 1.0) };
            piece.settle(to);
        }
    }
}
