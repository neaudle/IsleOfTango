// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The depot's sled: a cut-down fish box on two wooden runners, with a
//! rope bridle and a steel ring. Unhitched, the ring hangs on a peg on the
//! nose board. Hitched, it sits on the hook under the rover's tail and the
//! rope runs between the two, sagging when it is slack.

use super::*;
use tango_core::cargo::{BOARD_H, BOARD_T};
use tango_core::tow;

pub struct View;

/// A piece of one sled's tow gear, drawn where the game has it each frame.
#[derive(Component)]
struct Gear {
    sled: usize,
    piece: Piece,
}

#[derive(Clone, Copy, PartialEq)]
enum Piece {
    /// The rope from the nose down to the low point of its sag, and on up.
    Near,
    Far,
    Ring,
}

/// The hook under the rover's tail.
#[derive(Component)]
struct Hook;

const ROPE_HEX: u32 = 0xc8b98c;
const STEEL_HEX: u32 = 0x3a3d40;

impl Drawn for View {
    fn build(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, root: Entity, thing: &Thing) {
        let h = thing.half;
        let timber = paint(materials, 0x86755c, 0.95);
        let shoe = paint(materials, STEEL_HEX, 0.6);
        let slat = [paint(materials, 0xa8946f, 0.95), paint(materials, 0x9a8663, 0.95)];
        let boxed = paint(materials, 0x4d7d8f, 0.85);
        let worn = paint(materials, 0x6f97a3, 0.9);
        let rope = paint(materials, ROPE_HEX, 1.0);
        // Two runners shod with strap iron, turned up at the nose.
        let runner_x = h.x - 0.035;
        for side in [-1.0, 1.0] {
            let x = side * runner_x;
            part(commands, meshes, root, block(0.034, 0.05, h.z * 2.0 - 0.10), timber.clone(), Transform::from_xyz(x, -h.y + 0.031, 0.05));
            part(commands, meshes, root, block(0.036, 0.008, h.z * 2.0 - 0.10), shoe.clone(), Transform::from_xyz(x, -h.y + 0.004, 0.05));
            let nose = Transform::from_xyz(x, -h.y + 0.052, -h.z + 0.055).with_rotation(Quat::from_rotation_x(-0.6));
            part(commands, meshes, root, block(0.034, 0.05, 0.13), timber.clone(), nose);
            part(commands, meshes, root, block(0.036, 0.008, 0.13), shoe.clone(), Transform::from_xyz(x, -h.y + 0.026, -h.z + 0.05).with_rotation(Quat::from_rotation_x(-0.6)));
        }
        // Three bearers across the runners and a deck of odd slats.
        for z in [-0.26, 0.0, 0.26] {
            part(commands, meshes, root, block(h.x * 2.0 - 0.02, 0.022, 0.045), timber.clone(), Transform::from_xyz(0.0, h.y - 0.026, z));
        }
        for k in 0..5 {
            let x = (k as f32 - 2.0) * (h.x * 2.0 - 0.03) / 5.0;
            part(commands, meshes, root, block((h.x * 2.0 - 0.03) / 5.0 - 0.006, 0.014, h.z * 2.0 - 0.02), slat[k % 2].clone(), Transform::from_xyz(x, h.y - 0.007, 0.0));
        }
        // What is left of the fish box: four low boards, one of them a replacement.
        let y = h.y + BOARD_H * 0.5;
        for (side, paint) in [(-1.0, boxed.clone()), (1.0, boxed.clone())] {
            part(commands, meshes, root, block(BOARD_T, BOARD_H, h.z * 2.0), paint, Transform::from_xyz(side * (h.x - BOARD_T * 0.5), y, 0.0));
        }
        part(commands, meshes, root, block(h.x * 2.0, BOARD_H, BOARD_T), worn, Transform::from_xyz(0.0, y, -h.z + BOARD_T * 0.5));
        part(commands, meshes, root, block(h.x * 2.0, BOARD_H, BOARD_T), slat[0].clone(), Transform::from_xyz(0.0, y, h.z - BOARD_T * 0.5));
        // The bridle: a rope from each runner's nose to the eye the tow rope is spliced to.
        let eye = tow::ring_local(&tango_core::cargo::Item::at(ItemKind::Sled, Vec3::ZERO, Quat::IDENTITY));
        for side in [-1.0, 1.0] {
            let from = Vec3::new(side * runner_x, -h.y + 0.07, -h.z + 0.03);
            part(commands, meshes, root, block(0.012, 0.012, 1.0), rope.clone(), span(from, eye, 0.0));
        }
        part(commands, meshes, root, block(0.022, 0.03, 0.022), shoe, Transform::from_translation(eye));
        // The tow rope and its ring are drawn in the world, not on the sled.
        let line = meshes.add(block(0.013, 0.013, 1.0));
        for piece in [Piece::Near, Piece::Far] {
            commands.spawn((Gear { sled: thing.index, piece }, Mesh3d(line.clone()), MeshMaterial3d(rope.clone()), Transform::default()));
        }
        let ring = meshes.add(Mesh::from(Torus::new(0.022, 0.034)));
        commands.spawn((Gear { sled: thing.index, piece: Piece::Ring }, Mesh3d(ring), MeshMaterial3d(paint(materials, STEEL_HEX, 0.45)), Transform::default()));
    }

    fn plugin(app: &mut App) {
        app.add_systems(Startup, hook).add_systems(Update, rig.in_set(crate::Stage::Show));
    }
}

/// A unit-long bar laid from `a` to `b`, with its ends drawn in a little.
fn span(a: Vec3, b: Vec3, trim: f32) -> Transform {
    let d = b - a;
    let len = d.length().max(1e-4);
    Transform { translation: (a + b) * 0.5, rotation: Quat::from_rotation_arc(Vec3::Z, d / len), scale: Vec3::new(1.0, 1.0, (len - trim).max(1e-3)) }
}

/// The hook: a bent bar bolted under the tail, open upward.
fn hook(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>) {
    let steel = paint(&mut materials, STEEL_HEX, 0.5);
    let root = commands.spawn((Hook, Transform::default(), Visibility::Visible)).id();
    part(&mut commands, &mut meshes, root, block(0.02, 0.014, 0.07), steel.clone(), Transform::from_xyz(0.0, -0.022, -0.02));
    part(&mut commands, &mut meshes, root, block(0.02, 0.05, 0.014), steel.clone(), Transform::from_xyz(0.0, 0.0, 0.016));
    part(&mut commands, &mut meshes, root, block(0.05, 0.03, 0.012), steel, Transform::from_xyz(0.0, 0.0, -0.05));
}

fn rig(play: Res<crate::Play>, mut gear: Query<(&Gear, &mut Transform, &mut Visibility), Without<Hook>>, mut hooks: Query<&mut Transform, With<Hook>>) {
    let game = &play.game;
    let (rover_at, rover_rot) = game.shown_rover();
    let hook_at = rover_at + rover_rot * tow::hook_local(&game.rover);
    for mut t in &mut hooks {
        t.settle(Transform { translation: hook_at, rotation: rover_rot, scale: Vec3::ONE });
    }
    for (g, mut t, mut visibility) in &mut gear {
        let Some(item) = game.items.get(g.sled) else { continue };
        let (at, rot) = if item.carried || item.asleep { (game.shown(item.pos, Vec3::ZERO), item.rot) } else { game.shown_pose(item.pos, item.rot, item.vel, item.ang) };
        let eye = at + rot * tow::ring_local(item);
        let hitched = game.towing() == Some(g.sled);
        if !hitched {
            // Coiled on the nose: the ring hangs flat against the nose board.
            visibility.set_if_neq(if g.piece == Piece::Ring { Visibility::Visible } else { Visibility::Hidden });
            if g.piece == Piece::Ring {
                let hung = at + rot * (tow::ring_local(item) + Vec3::new(0.0, 0.045, 0.012));
                t.settle(Transform { translation: hung, rotation: rot * Quat::from_rotation_x(std::f32::consts::FRAC_PI_2), scale: Vec3::ONE });
            }
            continue;
        }
        visibility.set_if_neq(Visibility::Visible);
        // A slack rope hangs between its ends, as far as the ground lets it.
        let out = eye.distance(hook_at);
        let sag = 0.5 * (tow::ROPE * tow::ROPE - out * out).max(0.0).sqrt();
        let mut low = (eye + hook_at) * 0.5 - Vec3::Y * sag;
        low.y = low.y.max(game.world.height(low.x, low.z) + 0.012).min(eye.y.max(hook_at.y));
        match g.piece {
            Piece::Near => *t = span(eye, low, 0.0),
            Piece::Far => *t = span(low, hook_at, 0.03),
            Piece::Ring => t.settle(Transform { translation: hook_at + rover_rot * Vec3::new(0.0, 0.006, 0.0), rotation: rover_rot, scale: Vec3::ONE }),
        }
    }
}
