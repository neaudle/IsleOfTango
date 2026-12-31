// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The bank at Hagg End where peat is cut (`tango_core::peat`): the black face with
//! the marks of the spade in it, the turf over it, and the spades. They
//! stand in the turf until somebody takes one up, and what comes off
//! the blade lies by their feet until there is a load of it.

use crate::rest::Settle;
use crate::scene::{paint, srgb};
use crate::village::Bag;
use crate::wild::{Batch, blend, hex};
use bevy::prelude::*;
use tango_core::peat::{PLACES, SODS, STROKE, heap, place};
use tango_core::world::{Look, World};

/// From the handle to the tip of the blade, as a share of whoever has it, and how long it is, m.
const REACH: f32 = 0.6;
const LONG: f32 = 1.12;
/// Seconds between the turf and somebody's hands.
const TAKES: f32 = 0.45;
const SOD: Vec3 = Vec3::new(0.15, 0.09, 0.26);

/// How a spade is held, this far into it. Lengths are shares of their height, with -z in front of them.
pub(crate) struct Dig {
    pub lean: f32,
    grip: Vec3,
    way: Vec3,
    /// Turned over about the shaft, radians.
    roll: f32,
    /// How far through the spadeful, 0..1.
    u: f32,
}

/// Low in front of the face, in, prised up, out, round to the left, over, and back.
pub(crate) fn dig(seconds: f32) -> Dig {
    // When, the handle, round to the left, up, over, and how far down they are.
    const KEYS: [(f32, [f32; 7]); 8] = [
        (0.0, [0.08, 0.50, 0.10, 0.0, -0.78, 0.0, 0.24]),
        (0.10, [0.08, 0.50, 0.14, 0.0, -0.66, 0.0, 0.22]),
        (0.24, [0.05, 0.44, -0.08, 0.0, -0.42, 0.0, 0.46]),
        (0.36, [0.05, 0.40, -0.05, 0.0, -0.20, 0.0, 0.40]),
        (0.50, [0.08, 0.50, 0.08, 0.25, -0.24, 0.0, 0.20]),
        (0.66, [0.12, 0.50, -0.02, 1.25, -0.42, 0.0, 0.22]),
        (0.76, [0.12, 0.52, -0.02, 1.35, -0.50, 1.7, 0.24]),
        (1.0, [0.08, 0.50, 0.10, 0.0, -0.78, 0.0, 0.24]),
    ];
    let u = (seconds / STROKE).rem_euclid(1.0);
    let n = KEYS.windows(2).position(|w| u < w[1].0).unwrap_or(KEYS.len() - 2);
    let ((from, a), (to, b)) = (KEYS[n], KEYS[n + 1]);
    let x = ((u - from) / (to - from)).clamp(0.0, 1.0);
    let x = x * x * (3.0 - 2.0 * x);
    let k: [f32; 7] = std::array::from_fn(|i| a[i] + (b[i] - a[i]) * x);
    let way = Vec3::new(-k[3].sin() * k[4].cos(), k[4].sin(), -k[3].cos() * k[4].cos());
    Dig { lean: k[6], grip: Vec3::new(k[0], k[1], k[2]), way, roll: k[5], u }
}

impl Dig {
    /// The right hand and the left, in the space of somebody this tall.
    pub fn hands(&self, tall: f32) -> [Vec3; 2] {
        [self.grip, self.grip + self.way * 0.27].map(|p| p * tall)
    }

    /// The spade, with its handle at its origin and its blade down -z.
    fn spade(&self, tall: f32) -> Transform {
        let turn = Transform::IDENTITY.looking_to(self.way, Vec3::Y).rotation * Quat::from_rotation_z(self.roll);
        Transform { translation: self.grip * tall, rotation: turn, scale: Vec3::splat(REACH * tall / LONG) }
    }
}

#[derive(Component)]
struct Spade(usize, f32);

/// One spadeful: at which place, and which of the load it is.
#[derive(Component)]
struct Sod(usize, usize);

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, setup).add_systems(Update, work.in_set(crate::Stage::Surroundings));
}

fn setup(mut commands: Commands, play: Res<crate::Play>, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>) {
    let world = &play.game.world;
    let Some(ob) = world.obstacles.iter().find(|o| o.look == Look::PeatBank) else { return };
    let earth = materials.add(StandardMaterial { base_color: Color::WHITE, perceptual_roughness: 0.93, reflectance: 0.2, cull_mode: None, ..default() });
    commands.spawn((Mesh3d(meshes.add(bank(world, ob.centre, ob.half))), MeshMaterial3d(earth), Transform::from_translation(ob.centre)));
    let (ash, iron, wet) = (paint(&mut materials, 0xb98f5a, 0.7), paint(&mut materials, 0x6b7072, 0.4), materials.add(StandardMaterial { base_color: srgb(0x2a1d14), perceptual_roughness: 0.72, reflectance: 0.3, ..default() }));
    let sod = meshes.add(Cuboid::from_size(SOD));
    for k in 0..PLACES {
        let root = commands.spawn((Spade(k, 0.0), resting(world, k), Visibility::Visible)).id();
        let along = Quat::from_rotation_x(std::f32::consts::FRAC_PI_2);
        let mut bag = Bag::default();
        bag.round(&ash, 0.018, 0.84, Transform::from_xyz(0.0, 0.0, -0.42).with_rotation(along));
        bag.round(&ash, 0.02, 0.17, Transform::from_rotation(Quat::from_rotation_z(std::f32::consts::FRAC_PI_2)));
        // Narrow and long, with a wing up one side to cut two faces of a brick at once.
        bag.block(&iron, Vec3::new(0.15, 0.012, 0.32), Vec3::new(0.0, -0.01, -LONG + 0.16));
        bag.block(&iron, Vec3::new(0.012, 0.075, 0.26), Vec3::new(0.075, 0.025, -LONG + 0.13));
        bag.spawn(&mut commands, &mut meshes, root);
        for n in 0..SODS {
            commands.spawn((Sod(k, n), Mesh3d(sod.clone()), MeshMaterial3d(wet.clone()), Transform::IDENTITY, Visibility::Hidden));
        }
    }
}

/// Stuck in the turf on top of the bank, leaning a little.
fn resting(world: &World, k: usize) -> Transform {
    let s = place(k);
    let into = Vec2::new(s.face.sin(), -s.face.cos());
    let at = s.at + into * 1.05 + into.perp() * 0.35;
    let top = world.obstacles.iter().find(|o| o.look == Look::PeatBank).map_or(0.0, |o| o.centre.y + o.half.y);
    let way = Vec3::new(into.x * 0.16, -1.0, 0.1 * (k as f32 - 1.0)).normalize();
    let tip = Vec3::new(at.x, top - 0.2, at.y);
    Transform::from_translation(tip - way * LONG).looking_to(way, Vec3::new(into.x, 0.0, into.y))
}

/// The moss with its side cut away, in the frame of its box: the face looks along x.
fn bank(world: &World, mid: Vec3, h: Vec3) -> Mesh {
    let mut out = Batch::default();
    let r = |a: i32, b: i32, salt: u32| world.scatter(a + 4000, b + 4000, 1760 + salt);
    let ground = |x: f32, z: f32| world.height(mid.x + x, mid.z + z) - mid.y;
    let (black, brown, turf, straw, moss) = (hex(0x1f1610), hex(0x46321f), hex(0x5a6a31), hex(0x837843), hex(0x43522a));
    let mut quad = |q: [Vec3; 4], n: Vec3, c: [[f32; 3]; 4]| {
        for k in [0, 1, 2, 0, 2, 3] {
            out.put(q[k], n, c[k]);
        }
    };
    // Spadefuls out of the face, three high, some of them taken further back.
    const WIDE: f32 = 0.18;
    let cols = (h.z * 2.0 / WIDE) as i32;
    let lip = h.y - 0.17;
    // Whatever shows between them is as dark.
    let deep = black.map(|c| c * 0.5);
    quad([Vec3::new(h.x - 0.2, -h.y - 0.4, -h.z), Vec3::new(h.x - 0.2, -h.y - 0.4, h.z), Vec3::new(h.x - 0.2, lip + 0.1, h.z), Vec3::new(h.x - 0.2, lip + 0.1, -h.z)], Vec3::X, [deep; 4]);
    for k in 0..cols {
        let z0 = -h.z + k as f32 * WIDE;
        let foot = ground(h.x, z0).min(ground(h.x, z0 + WIDE)) - 0.15;
        let tall = (lip - foot) / 3.0;
        for row in 0..3 {
            let back = |k: i32, row: i32| h.x - 0.02 - 0.1 * r(k / 2, row, 1) - 0.03 * r(k, row, 2);
            let x = back(k, row);
            let (lo, hi) = (foot + tall * row as f32, foot + tall * (row + 1) as f32);
            let tone = blend(blend(black, brown, row as f32 * 0.32), black, 0.5 * r(k, row, 3));
            let dark = tone.map(|c| c * 0.62);
            quad([Vec3::new(x, lo, z0 + 0.008), Vec3::new(x, lo, z0 + WIDE), Vec3::new(x, hi - 0.012, z0 + WIDE), Vec3::new(x, hi - 0.012, z0 + 0.008)], Vec3::X, [dark, tone, tone, dark]);
            // The step to the next column, and the ledge on top.
            let next = back(k + 1, row);
            quad([Vec3::new(x, lo, z0 + WIDE), Vec3::new(next, lo, z0 + WIDE), Vec3::new(next, hi, z0 + WIDE), Vec3::new(x, hi, z0 + WIDE)], Vec3::Z * (x - next).signum(), [dark; 4]);
            let above = if row < 2 { back(k, row + 1) } else { x - 0.1 };
            quad([Vec3::new(x, hi - 0.012, z0), Vec3::new(x, hi - 0.012, z0 + WIDE), Vec3::new(above, hi, z0 + WIDE), Vec3::new(above, hi, z0)], Vec3::Y, [tone.map(|c| c * 1.2); 4]);
        }
    }
    // The moss over it: thick at the lip, and running down into the hill behind and at both ends.
    const NX: usize = 12;
    const NZ: usize = 44;
    let (x0, x1) = (-h.x - 1.7, h.x + 0.05);
    let long = h.z + 1.5;
    let top = |i: usize, j: usize| {
        let x = x0 + (x1 - x0) * i as f32 / NX as f32;
        let z = -long + 2.0 * long * j as f32 / NZ as f32;
        let ease = |t: f32| t.clamp(0.0, 1.0).powi(2) * (3.0 - 2.0 * t.clamp(0.0, 1.0));
        let up = ease((x - x0) / 1.9) * ease((long - z.abs()) / 1.7);
        let g = ground(x, z) - 0.06;
        let lump = 0.045 * (z * 1.7).sin() * (x * 2.1).cos() + 0.02 * (z * 5.3 + x * 3.0).sin();
        Vec3::new(x + if i == NX { 0.07 * (z * 2.7).sin() } else { 0.0 }, g + (h.y - g) * up + lump * up, z)
    };
    let tone = |p: Vec3| blend(blend(turf, moss, 0.5 + 0.5 * (p.z * 1.1).sin()), straw, 0.35 + 0.35 * (p.x * 2.3 + p.z * 1.9).sin());
    for i in 0..NX {
        for j in 0..NZ {
            let q = [top(i, j), top(i, j + 1), top(i + 1, j + 1), top(i + 1, j)];
            let n = (q[1] - q[0]).cross(q[3] - q[0]).normalize_or(Vec3::Y);
            quad(q, if n.y < 0.0 { -n } else { n }, q.map(tone));
        }
    }
    for j in 0..NZ {
        let (a, b) = (top(NX, j), top(NX, j + 1));
        let down = |p: Vec3| p.with_y((p.y - 0.2).max(ground(p.x, p.z) - 0.1));
        quad([down(a), down(b), b, a], Vec3::X, [brown, brown, tone(b), tone(a)]);
        let under = |p: Vec3| down(p) - Vec3::X * 0.35;
        quad([under(a), under(b), down(b), down(a)], Vec3::NEG_Y, [black; 4]);
        // The banked ends, where nobody has cut.
        if a.z.abs() > h.z - 0.1 {
            let foot = |p: Vec3| Vec3::new(p.x + 0.1, ground(p.x, p.z) - 0.15, p.z);
            quad([foot(a), foot(b), down(b), down(a)], Vec3::X, [blend(brown, moss, 0.5), blend(brown, moss, 0.5), moss, moss]);
        }
    }
    // Rushes and moor grass along the lip and over the top.
    for k in 0..520 {
        let f = |salt: u32| r(k, 7, 10 + salt);
        let lipped = k % 3 == 0;
        let (i, j) = (if lipped { NX as f32 - 0.1 } else { f(0) * NX as f32 * 0.98 }, 2.0 + f(1) * (NZ as f32 - 4.0));
        let (a, b) = (top(i as usize, j as usize), top((i as usize + 1).min(NX), (j as usize + 1).min(NZ)));
        let foot = Vec3::new(a.x + (b.x - a.x) * i.fract(), a.y + (b.y - a.y) * i.fract().min(j.fract()), a.z + (b.z - a.z) * j.fract());
        let turn = f(2) * 6.28;
        let wide = Vec3::new(turn.cos(), 0.0, turn.sin()) * 0.016;
        let tall = 0.18 + 0.3 * f(3);
        let over = if lipped { Vec3::X * 0.16 } else { Vec3::new(f(4) - 0.5, 0.0, f(5) - 0.5) * 0.25 };
        for s in [1.0, 0.7] {
            out.leaf(foot - Vec3::Y * 0.03, foot + (Vec3::Y * tall + over * (2.0 - s)) * s + wide * 4.0 * (s - 0.8), wide, Vec3::Y, moss, blend(turf, straw, f(6)));
        }
    }
    out.mesh()
}

/// Each spade is in somebody's hands or on its way to or from the turf, and
/// each spadeful on the blade, in the air or on the ground.
fn work(play: Res<crate::Play>, time: Res<Time>, mut spades: Query<(&mut Spade, &mut Transform), Without<Sod>>, mut sods: Query<(&Sod, &mut Transform, &mut Visibility)>) {
    let game = &play.game;
    let dt = if play.paused || play.waiting { 0.0 } else { play.fixed_dt.unwrap_or(time.delta_secs()).min(0.1) };
    // Where the one at this place is, if there is somebody at it.
    let held = |k: usize| {
        let (who, dug) = game.digging(k)?;
        let p = &game.people[who];
        let now = game.shown_person(p);
        let them = Transform::from_translation(now.pos).with_rotation(Quat::from_rotation_y(-now.heading));
        let dig = dig(dug);
        Some((them * dig.spade(p.build.height), dig.u, dug))
    };
    let held: [Option<(Transform, f32, f32)>; PLACES] = std::array::from_fn(held);
    for (mut s, mut at) in &mut spades {
        let step = if play.shot.is_some() { 1.0 } else { dt / TAKES };
        let own = held[s.0];
        let share = (s.1 + if own.is_some() { step } else { -step }).clamp(0.0, 1.0);
        if share != s.1 {
            s.1 = share;
        }
        let rest = resting(&game.world, s.0);
        let to = match own {
            Some((to, ..)) if share >= 1.0 => to,
            Some((to, ..)) => mix(rest, to, share),
            None if share <= 0.0 => rest,
            // Wherever it had got to, on its way back.
            None => mix(*at, rest, (step / (share + step)).min(1.0)),
        };
        at.settle(to);
    }
    for (&Sod(k, n), mut at, mut seen) in &mut sods {
        let to = held[k].and_then(|(spade, u, dug)| {
            let load = (dug / STROKE).floor() as usize;
            let on = spade * Transform::from_xyz(-0.005, 0.05, -LONG + 0.15);
            let on = Transform { scale: Vec3::ONE, ..on };
            match n.cmp(&load) {
                std::cmp::Ordering::Greater => None,
                std::cmp::Ordering::Less => Some(lies(&game.world, k, n)),
                std::cmp::Ordering::Equal if u < 0.27 => None,
                std::cmp::Ordering::Equal => {
                    let fall = ((u - 0.70) / 0.11).clamp(0.0, 1.0);
                    let down = lies(&game.world, k, n);
                    let mut to = mix(on, down, fall);
                    to.translation.y = on.translation.y + (down.translation.y - on.translation.y) * fall * fall;
                    Some(to)
                }
            }
        });
        seen.set_if_neq(if to.is_some() { Visibility::Visible } else { Visibility::Hidden });
        if let Some(to) = to {
            at.settle(to);
        }
    }
}

fn mix(a: Transform, b: Transform, t: f32) -> Transform {
    Transform { translation: a.translation.lerp(b.translation, t), rotation: a.rotation.slerp(b.rotation, t), scale: a.scale.lerp(b.scale, t) }
}

/// As they fell: two abreast and a few high.
fn lies(world: &World, k: usize, n: usize) -> Transform {
    let at = heap(k);
    let (row, side) = (n / 2, (n % 2) as f32 - 0.5);
    let (x, z) = (at.x + side * 0.03, at.y + side * 0.17);
    Transform::from_xyz(x, world.height(x, z) + SOD.y * (row as f32 + 0.5), z).with_rotation(Quat::from_rotation_y(std::f32::consts::FRAC_PI_2 + 0.5 * ((n * 5 % 7) as f32 / 6.0 - 0.5)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_spadeful_goes_into_the_face_and_comes_out_on_the_left() {
        let tip = |u: f32| {
            let d = dig(u * STROKE);
            d.grip + d.way * REACH
        };
        assert!(tip(0.0).distance(tip(0.9999)) < 0.01, "it jumps between one and the next");
        assert!(tip(0.24).z < tip(0.08).z - 0.15, "it never goes in");
        assert!(tip(0.72).x < -0.3 && (0..50).all(|n| tip(n as f32 / 50.0).y > 0.0), "into the ground or not clear of the face");
        // Both hands within reach of a shoulder.
        assert!((0..50).all(|n| dig(n as f32 / 50.0 * STROKE).hands(1.0).iter().all(|p| p.distance(Vec3::new(0.0, 0.75, -0.1)) < 0.5)));
    }
}
