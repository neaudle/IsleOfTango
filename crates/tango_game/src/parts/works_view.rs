// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Bridges as far as they are built (`tango_core::works`): a floor that gets
//! longer by a board at a time with its timbers coming up under it, the
//! stack that it comes off, and the board beside it with a place for each
//! load. What was left of the last bridge is there from the start.

use crate::roadside::{board_image, board_width, face};
use crate::scene::{paint, part};
use crate::village::Bag;
use bevy::prelude::*;
use tango_core::works::{BEARERS, LOADS, lie};
use tango_core::world::Look;
use tango_core::world::spans::{BOARD, HALF, KERB, KERB_WIDE, LEAD, RUN_ON, Span};

/// Boards to one stretch of the timbers under them.
const BAY: u32 = 8;
/// How thick a board is, m.
const THICK: f32 = 0.055;
/// Timbers in the stack to a load.
const EACH: usize = 4;
/// Marks on the notice for how far the floor has got.
const MARKS: usize = 14;

#[derive(Component, Clone, Copy)]
enum Bit {
    /// There once this many boards of this span are.
    Floor(usize, u32),
    /// One of the timbers in the stack at one of the works.
    Stack(usize, usize),
    /// A load on the notice, and whether it is the rover's colour.
    Slot(usize, usize, bool),
    Mark(usize, usize),
}

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, setup).add_systems(Update, show.in_set(crate::Stage::Show));
}

/// The same small number for the same board every time, -1 to 1.
fn odd(k: u32, salt: u32) -> f32 {
    let n = (k + 1).wrapping_mul(374_761_393) ^ salt.wrapping_mul(668_265_263);
    let n = (n ^ (n >> 13)).wrapping_mul(1_274_126_177);
    ((n ^ (n >> 16)) & 0xffff) as f32 / 32768.0 - 1.0
}

fn setup(mut commands: Commands, play: Res<crate::Play>, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>, mut images: ResMut<Assets<Image>>) {
    let game = &play.game;
    let world = &game.world;
    let boards = [0xb59a6c, 0xa98d60, 0xc0a577, 0x9f8559, 0xb29b78].map(|hex| paint(&mut materials, hex, 0.92));
    let [beam, old, stone, iron, tin] = [0x8c7048, 0x6f6a61, 0x77736a, 0x35322f, 0x7c3a2c].map(|hex| paint(&mut materials, hex, 0.95));
    let plank = meshes.add(Cuboid::new(1.0, THICK, BOARD - 0.018));
    for (s, span) in world.spans.iter().enumerate() {
        let way = span.way();
        let root = commands.spawn((Transform::from_translation(span.from).with_rotation(Quat::from_rotation_y(way.x.atan2(way.y))), Visibility::Visible)).id();
        let tilt = |along: f32| Quat::from_rotation_x(-((span.level(along + 0.2) - span.level(along - 0.2)) / 0.4).atan());
        let up = |along: f32| span.level(along) - span.from.y;
        for k in 0..span.boards() {
            let z = ((k as f32 + 0.5) * BOARD).min(span.long() - BOARD * 0.5);
            // Cut by eye, and laid the same way.
            let long = HALF * 2.0 + 0.05 + 0.04 * odd(k, 1);
            let at = Transform::from_xyz(0.02 * odd(k, 2), up(z) - THICK * 0.5, z).with_rotation(tilt(z) * Quat::from_rotation_y(0.008 * odd(k, 3))).with_scale(Vec3::new(long, 1.0, 1.0));
            commands.spawn((Bit::Floor(s, k + 1), Mesh3d(plank.clone()), MeshMaterial3d(boards[(k as usize * 7 + k as usize / 3) % boards.len()].clone()), at, Visibility::Hidden, ChildOf(root)));
        }
        for bay in 0..span.boards().div_ceil(BAY) {
            timbers(&mut commands, &mut meshes, world, span, s, bay, root, [&beam, &iron], &tilt);
        }
        // And up to it from the road, each board a little more on the tilt
        // of the ground than the one before.
        for far in [false, true] {
            let there = if far { span.boards() } else { 1 };
            for n in 0..(RUN_ON / BOARD).round() as u32 {
                let k = n + if far { 200 } else { 100 };
                let out = (n as f32 + 0.5) * BOARD;
                let z = if far { span.long() + out } else { -out };
                // Right of the way it is built is left in here.
                let top = |x: f32, out: f32| span.ramp(far, -x, out) - span.from.y;
                let roll = ((top(HALF, out) - top(-HALF, out)) / (HALF * 2.0)).atan();
                let fall = (top(0.0, out - 0.1) - top(0.0, out + 0.1)) / 0.2;
                let pitch = fall.atan() * if far { 1.0 } else { -1.0 };
                let turn = Quat::from_rotation_z(roll) * Quat::from_rotation_x(pitch);
                let at = Transform::from_translation(Vec3::new(0.02 * odd(k, 2), top(0.0, out), z) - turn * Vec3::Y * (THICK * 0.5)).with_rotation(turn).with_scale(Vec3::new(HALF * 2.0 + 0.04 * odd(k, 1), 1.0, 1.0));
                commands.spawn((Bit::Floor(s, there), Mesh3d(plank.clone()), MeshMaterial3d(boards[k as usize * 7 % boards.len()].clone()), at, Visibility::Hidden, ChildOf(root)));
            }
        }
        // Stone at either end for the first and last of it to sit on.
        let mut ends = Bag::default();
        for (far, z, y) in [(false, -0.22, 0.0), (true, span.long() + 0.22, up(span.long()))] {
            for n in 0..5u32 {
                let size = Vec3::new(0.6 + 0.05 * odd(n, 4), 0.62, 0.42 + 0.05 * odd(n, 5));
                let x = (n as f32 - 2.0) * 0.61;
                // Under the boards that lead over it.
                let top = (span.ramp(far, -x, 0.46) - span.from.y).min(y) - THICK - 0.03;
                ends.block(&stone, size, Vec3::new(x, top - 0.31 + 0.02 * odd(n, 6), z));
            }
        }
        // And in the burn, what the last one stood on.
        for (n, along) in [6.4f32, 9.7, 13.6].into_iter().enumerate() {
            for side in [-0.8, 0.85] {
                let p = span.at(-side, along);
                let ground = world.land_height(p.x, p.y) - span.from.y;
                let n = n as u32 * 2 + (side > 0.0) as u32;
                let tall = 0.42 + 0.16 * odd(n, 7);
                let lean = Quat::from_rotation_x(0.12 * odd(n, 8)) * Quat::from_rotation_z(0.14 * odd(n, 9));
                ends.round(&old, 0.085, tall + 0.4, Transform::from_xyz(side, ground + tall * 0.5 - 0.2, along).with_rotation(lean));
            }
        }
        ends.spawn(&mut commands, &mut meshes, root);
    }

    for (w, work) in game.works.all.iter().enumerate() {
        let at = work.site().pile;
        let root = commands.spawn((Transform::from_xyz(at.x, world.height(at.x, at.y), at.y).with_rotation(Quat::from_rotation_y(lie(world, work))), Visibility::Visible)).id();
        let mut site = Bag::default();
        for z in [-0.42, 0.42] {
            site.block(&old, Vec3::new(0.8, BEARERS + 0.1, 0.1), Vec3::new(0.0, BEARERS * 0.5 - 0.05, z));
        }
        // A keg of nails.
        let aside = Vec3::new(-0.62, 0.0, -0.5);
        let p = at + (Quat::from_rotation_y(lie(world, work)) * aside).xz();
        let foot = aside + Vec3::Y * (world.height(p.x, p.y) - world.height(at.x, at.y));
        site.round(&beam, 0.14, 0.34, Transform::from_translation(foot + Vec3::Y * 0.17));
        for y in [0.07, 0.27] {
            site.round(&iron, 0.146, 0.03, Transform::from_translation(foot + Vec3::Y * y));
        }
        site.spawn(&mut commands, &mut meshes, root);
        for n in 0..LOADS * EACH {
            let (layer, k) = (n / EACH, n % EACH);
            let at = Vec3::new(((k % 2) as f32 - 0.5) * 0.112, BEARERS + 0.037 + 0.15 * layer as f32 + 0.075 * (k / 2) as f32, 0.025 * odd(n as u32, 10));
            let timber = meshes.add(Cuboid::new(0.106, 0.071, 1.17));
            commands.spawn((Bit::Stack(w, n), Mesh3d(timber), MeshMaterial3d(boards[n % boards.len()].clone()), Transform::from_translation(at), Visibility::Hidden, ChildOf(root)));
        }
    }

    for ob in world.obstacles.iter().filter(|o| o.look == Look::Works) {
        let Some((w, work)) = game.works.all.iter().enumerate().find(|(_, w)| w.span == ob.tint as usize) else { continue };
        let root = commands.spawn((Transform::from_translation(ob.centre).with_rotation(Quat::from_rotation_y(ob.yaw)), Visibility::Visible)).id();
        let floor = world.height(ob.centre.x, ob.centre.z) - ob.centre.y;
        let wide = ob.half.x;
        let mut frame = Bag::default();
        for sx in [-1.0, 1.0] {
            frame.block(&old, Vec3::new(0.09, 1.95, 0.09), Vec3::new(sx * (wide - 0.05), floor + 0.75, -0.05));
        }
        for n in 0..5 {
            frame.block(&boards[n % 5], Vec3::new(wide * 2.0 - 0.02, 0.196, 0.03), Vec3::new(0.004 * (n % 2) as f32, floor + 0.62 + n as f32 * 0.2, 0.012));
        }
        frame.turned(&tin, Vec3::new(wide * 2.0 + 0.2, 0.022, 0.36), Transform::from_xyz(0.0, floor + 1.7, 0.04).with_rotation(Quat::from_rotation_x(0.22)));
        frame.spawn(&mut commands, &mut meshes, root);
        let words = work.site().name.to_uppercase();
        let dot = 0.0125;
        let sign = board_image(&words, 0x1f3550, 0xf0e6cf);
        let (long, tall) = (board_width(&words) as f32 * dot, sign.height() as f32 * dot);
        let lettered = materials.add(StandardMaterial { base_color_texture: Some(images.add(sign)), perceptual_roughness: 0.8, ..default() });
        part(&mut commands, &mut meshes, root, face(-long * 0.5, long * 0.5, tall, 0.004, false), lettered, Transform::from_xyz(0.0, floor + 1.43, 0.03));
        // Three timbers in outline, painted in as they come.
        let [ink, spruce, orange] = [0x2b3138, 0xe3c68c, 0xd2562c].map(|hex| paint(&mut materials, hex, 0.8));
        for k in 0..LOADS {
            let at = Vec3::new((k as f32 - 1.0) * 0.36, floor + 1.12, 0.03);
            part(&mut commands, &mut meshes, root, Mesh::from(Cuboid::new(0.31, 0.17, 0.006)), ink.clone(), Transform::from_translation(at));
            for (mine, colour) in [(false, &spruce), (true, &orange)] {
                let slot = commands.spawn((Bit::Slot(w, k, mine), Transform::from_translation(at), Visibility::Hidden, ChildOf(root))).id();
                for (x, y) in [(-0.072, -0.038), (0.072, -0.038), (-0.072, 0.038), (0.072, 0.038)] {
                    part(&mut commands, &mut meshes, slot, Mesh::from(Cuboid::new(0.13, 0.062, 0.012)), colour.clone(), Transform::from_xyz(x, y, 0.004));
                }
            }
        }
        // Two banks, and the floor between them so far.
        part(&mut commands, &mut meshes, root, Mesh::from(Cuboid::new(1.04, 0.05, 0.006)), paint(&mut materials, 0x3f7fa3, 0.8), Transform::from_xyz(0.0, floor + 0.76, 0.03));
        for sx in [-1.0, 1.0] {
            part(&mut commands, &mut meshes, root, Mesh::from(Cuboid::new(0.12, 0.13, 0.008)), ink.clone(), Transform::from_xyz(sx * 0.46, floor + 0.8, 0.031));
        }
        for n in 0..MARKS {
            let x = 0.4 * (2.0 * (n as f32 + 0.5) / MARKS as f32 - 1.0);
            let mark = meshes.add(Cuboid::new(0.047, 0.04, 0.012));
            commands.spawn((Bit::Mark(w, n), Mesh3d(mark), MeshMaterial3d(spruce.clone()), Transform::from_xyz(x, floor + 0.855, 0.031), Visibility::Hidden, ChildOf(root)));
        }
    }
}

/// What is under one stretch of floor, and the kerbs that go on top of it.
#[allow(clippy::too_many_arguments)]
fn timbers(commands: &mut Commands, meshes: &mut Assets<Mesh>, world: &tango_core::world::World, span: &Span, s: usize, bay: u32, root: Entity, [beam, iron]: [&Handle<StandardMaterial>; 2], tilt: &impl Fn(f32) -> Quat) {
    let last = ((bay + 1) * BAY).min(span.boards());
    let (from, to) = ((bay * BAY) as f32 * BOARD, (last as f32 * BOARD).min(span.long()));
    let (mid, up) = ((from + to) * 0.5, |along: f32| span.level(along) - span.from.y);
    // Flat stretches under a floor that bends: let in a little at the ends.
    let long = to - from + 0.03;
    let mut under = Bag::default();
    for x in [-0.95, 0.0, 0.95] {
        under.turned(beam, Vec3::new(0.14, 0.2, long), Transform::from_xyz(x, up(mid) - THICK - 0.105, mid).with_rotation(tilt(mid)));
    }
    if to < span.long() - 0.5 {
        let head = up(to) - THICK - 0.21;
        under.block(beam, Vec3::new(HALF * 2.0 - 0.1, 0.16, 0.18), Vec3::new(0.0, head - 0.08, to));
        let feet = [-1.0f32, 1.0].map(|side| {
            let p = span.at(-side * 1.12, to);
            (side, world.land_height(p.x, p.y) - span.from.y)
        });
        for (side, foot) in feet {
            let (top, foot) = (Vec3::new(side * 0.92, head - 0.1, to), Vec3::new(side * 1.12, foot - 0.4, to));
            if top.y - foot.y > 0.45 {
                let leg = top - foot;
                under.round(beam, 0.09, leg.length(), Transform::from_translation((top + foot) * 0.5).with_rotation(Quat::from_rotation_arc(Vec3::Y, leg.normalize())));
            }
        }
        let clear = head - 0.16 - feet[0].1.max(feet[1].1);
        if clear > 0.35 {
            for (z, turn) in [(-0.1, 1.0f32), (0.1, -1.0)] {
                let slope = turn * (clear - 0.1).atan2(1.9);
                under.turned(beam, Vec3::new(1.9 / slope.cos(), 0.11, 0.05), Transform::from_xyz(0.0, head - 0.16 - clear * 0.5, to + z).with_rotation(Quat::from_rotation_z(slope)));
            }
        }
    }
    let lot = commands.spawn((Bit::Floor(s, bay * BAY + 1), Transform::IDENTITY, Visibility::Hidden, ChildOf(root))).id();
    under.spawn(commands, meshes, lot);
    let mut kerbs = Bag::default();
    // At either end of the bridge a short one leads up to the rest.
    let first = if bay == 0 { LEAD } else { from };
    let end = if last == span.boards() { to - LEAD } else { to };
    let (middle, length) = ((first + end) * 0.5, end - first - 0.02);
    for side in [-1.0, 1.0] {
        let x = side * (HALF - KERB_WIDE * 0.5);
        if length > 0.1 {
            let turn = tilt(middle);
            let at = Vec3::new(x, up(middle), middle) + turn * Vec3::Y * (KERB * 0.5);
            kerbs.turned(beam, Vec3::new(KERB_WIDE - 0.02, KERB, length), Transform::from_translation(at).with_rotation(turn));
            for z in [-0.35, 0.35] {
                let bolt = at + turn * Vec3::new(0.0, KERB * 0.5, z * length);
                kerbs.round(iron, 0.022, 0.02, Transform::from_translation(bolt).with_rotation(turn));
            }
        }
        for (there, low, high) in [(bay == 0, 0.0, LEAD), (last == span.boards(), to, to - LEAD)] {
            if there {
                let (a, b) = (Vec3::new(x, up(low), low), Vec3::new(x, up(high) + KERB, high));
                let turn = Quat::from_rotation_arc(Vec3::Z, (b - a).normalize() * (high - low).signum());
                let at = (a + b) * 0.5 - turn * Vec3::Y * (KERB * 0.5);
                kerbs.turned(beam, Vec3::new(KERB_WIDE - 0.02, KERB, a.distance(b)), Transform::from_translation(at).with_rotation(turn));
            }
        }
    }
    let lot = commands.spawn((Bit::Floor(s, last), Transform::IDENTITY, Visibility::Hidden, ChildOf(root))).id();
    kerbs.spawn(commands, meshes, lot);
}

fn show(play: Res<crate::Play>, mut bits: Query<(&Bit, &mut Visibility)>) {
    let game = &play.game;
    let spans = &game.world.spans;
    for (bit, mut seen) in &mut bits {
        let there = match *bit {
            Bit::Floor(s, from) => spans[s].laid() >= from,
            Bit::Stack(w, n) => game.works.all[w].stacked() * EACH as f64 > n as f64 + 0.02,
            Bit::Slot(w, k, mine) => {
                // Filled from the left in the order they came.
                let mut came: Vec<_> = game.works.all[w].came.iter().flatten().collect();
                came.sort_by(|a, b| a.t.total_cmp(&b.t));
                came.get(k).is_some_and(|c| c.by_rover == mine)
            }
            Bit::Mark(w, n) => {
                let span = &spans[game.works.all[w].span];
                span.laid() as usize * MARKS >= span.boards() as usize * (n + 1)
            }
        };
        seen.set_if_neq(if there { Visibility::Inherited } else { Visibility::Hidden });
    }
}
