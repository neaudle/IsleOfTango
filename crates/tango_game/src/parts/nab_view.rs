// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The trestle over the Gut and the lookout on the Nab
//! (`tango_core::island::nab`), drawn from the same boxes the wheels meet.
//! Boards that have been laid there are loose things and draw themselves.

use crate::village::{Bag, Kit};
use bevy::prelude::*;
use tango_core::island::nab::{self, Bridge, CONCRETE, HUT, RAIL, THICK};
use tango_core::world::Look;

/// Planks silvered by the weather, and the odd one that is newer.
const DECK: [u32; 5] = [0x9a9080, 0x8b8272, 0xa69b88, 0x7e7668, 0xb09a76];
const TIMBER: u32 = 0x6f6557;
const SILVER: u32 = 0xa39a89;
const TARRED: u32 = 0x453d35;
const WALL: u32 = 0x8b8a81;
const STAIN: u32 = 0x6d6d63;
const TURF: u32 = 0x74803f;

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, setup);
}

fn setup(mut commands: Commands, play: Res<crate::Play>, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>) {
    let world = &play.game.world;
    let mut kit = Kit::default();
    if let Some(bridge) = Bridge::of(world) {
        let mut paint = |hex: u32| kit.flat(&mut materials, hex);
        let deck = DECK.map(&mut paint);
        let [timber, rail, tarred] = [TIMBER, SILVER, TARRED].map(paint);
        // Everything is measured from the near end, so that no number is large.
        let origin = bridge.at(0.0, 0.0, 0.0);
        let turn = Quat::from_rotation_y(bridge.yaw);
        let back = turn.inverse();
        let mut bag = Bag::default();
        for (k, ob) in world.obstacles.iter().filter(|o| matches!(o.look, Look::Span | Look::Trestle)).enumerate() {
            let (at, size) = (back * (ob.centre - origin), ob.half * 2.0);
            match (ob.look, ob.tint) {
                (Look::Span, 0) => {
                    let r = |salt: u32| world.scatter(k as i32, 0, 700 + salt);
                    let top = at.y + ob.half.y - THICK * 0.5;
                    let lie = Transform::from_xyz(at.x + 0.05 * (r(1) - 0.5), top, at.z).with_rotation(Quat::from_rotation_y(0.03 * (r(2) - 0.5)));
                    bag.turned(&deck[(r(3) * 4.6) as usize], Vec3::new(size.x + 0.08 * r(4), THICK, size.z), lie);
                }
                (Look::Trestle, 0) if ob.half.x > 0.045 => bag.block(&timber, size, at),
                (Look::Trestle, 2) => bag.block(&tarred, size, at),
                (Look::Trestle, 3) => {
                    // Two boards on three stakes.
                    let lie = Transform::from_translation(at).with_rotation(back * Quat::from_rotation_y(ob.yaw));
                    let top = ob.half.y;
                    for y in [top - 0.09, top - 0.31] {
                        bag.turned(&rail, Vec3::new(0.035, 0.17, size.z), lie * Transform::from_xyz(0.0, y, 0.0));
                    }
                    for z in [-0.92, 0.0, 0.92] {
                        bag.turned(&timber, Vec3::new(0.075, size.y, 0.075), lie * Transform::from_xyz(0.0, 0.03, z * ob.half.z));
                    }
                }
                (Look::Trestle, _) => bag.block(&rail, size, at),
                _ => {}
            }
        }
        // A cap on each pair of legs, a cross between them, and stays that
        // run from the foot of one pair to the head of the next.
        let foot = |along: f32| {
            let at = bridge.at(along, 0.0, 0.0);
            world.height(at.x, at.z) - at.y
        };
        let mut stay = |a: Vec3, b: Vec3, thick: f32| {
            let way = b - a;
            let lie = Transform::from_translation((a + b) * 0.5).with_rotation(Quat::from_rotation_arc(Vec3::Y, way.normalize()));
            bag.turned(&timber, Vec3::new(thick, way.length(), thick * 0.6), lie);
        };
        let local = |along: f32, side: f32, up: f32| back * (bridge.at(along, side, up) - origin);
        let legs: Vec<f32> = bridge.legs().collect();
        for &along in &legs {
            let low = foot(along);
            if low > -1.6 {
                continue;
            }
            stay(local(along, -RAIL - 0.16, -0.34), local(along, RAIL + 0.16, -0.34), 0.2);
            let storeys = (-low / 3.6).ceil();
            for s in 0..storeys as i32 {
                let (top, bottom) = (low * s as f32 / storeys - 0.4, low * (s + 1) as f32 / storeys + 0.1);
                for side in [-1.0, 1.0] {
                    stay(local(along + 0.12 * side, side * 0.76, top), local(along + 0.12 * side, -side * 0.76, bottom), 0.1);
                }
            }
        }
        for pair in legs.windows(2) {
            let (a, b) = (foot(pair[0]), foot(pair[1]));
            for side in [-0.8, 0.8] {
                if a < -3.0 {
                    stay(local(pair[0], side, a * 0.55), local(pair[1], side, -0.4), 0.11);
                }
                if b < -3.0 {
                    stay(local(pair[1], side, b * 0.55), local(pair[0], side, -0.4), 0.11);
                }
            }
        }
        // What is left of a rail, hanging over the hole.
        let (from, to) = bridge.hole();
        stay(local(from - 0.9, RAIL, 0.66), local(from + 0.5, RAIL + 0.03, 0.1), 0.07);
        stay(local(to + 0.8, -RAIL, 0.64), local(to - 0.2, -RAIL - 0.07, -0.5), 0.07);
        let root = commands.spawn((Transform::from_translation(origin).with_rotation(turn), Visibility::Visible)).id();
        bag.spawn(&mut commands, &mut meshes, root);
    }

    let Some((floor, yaw)) = nab::lookout(world) else { return };
    let [wall, stain, turf, wood, white, dark] = [WALL, STAIN, TURF, 0x7b6b52, 0xd6d0be, 0x35342f].map(|hex| kit.flat(&mut materials, hex));
    let mut bag = Bag::default();
    let (w, h, l, t) = (HUT.x, HUT.y * 2.0, HUT.z, CONCRETE * 2.0);
    let v = Vec3::new;
    let sunk = 0.8;
    for side in [-1.0, 1.0] {
        bag.block(&wall, v(t, h + sunk, l * 2.0), v(side * (w - t * 0.5), (h - sunk) * 0.5, 0.0));
        // A buttress at the mouth, where shuttering boards have left their lines.
        bag.block(&wall, v(0.42, h * 0.8 + sunk, 0.5), v(side * (w + 0.12), (h * 0.8 - sunk) * 0.5, l - 0.3));
        for k in 0..5 {
            bag.block(&stain, v(0.012, 0.018, l * 2.0 - 0.02), v(side * (w + 0.002), 0.35 + 0.4 * k as f32, 0.0));
        }
    }
    // The slit it was all built for, right across the front.
    let front = -(l - t * 0.5);
    let (low, high) = (0.62, 1.12);
    bag.block(&wall, v(w * 2.0, low + sunk, t), v(0.0, (low - sunk) * 0.5, front));
    bag.block(&wall, v(w * 2.0, h - high, t), v(0.0, (h + high) * 0.5, front));
    for x in [-1.0, 1.0] {
        bag.block(&wall, v(0.7, high - low, t), v(x * (w - 0.35), (high + low) * 0.5, front));
    }
    bag.block(&wall, v(w * 2.0 + 0.5, 0.32, l * 2.0 + 0.7), v(0.0, h + 0.16, 0.0));
    bag.block(&stain, v(w * 2.0 + 0.52, 0.09, l * 2.0 + 0.72), v(0.0, h + 0.05, 0.0));
    // A century of soil on the roof, and what has grown in it.
    bag.block(&turf, v(w * 2.0 + 0.3, 0.1, l * 2.0 + 0.5), v(0.0, h + 0.36, 0.0));
    for k in 0..60 {
        let r = |salt: u32| world.scatter(k, 1, 720 + salt) * 2.0 - 1.0;
        let blade = Transform::from_xyz(r(1) * (w + 0.1), h + 0.5, r(2) * (l + 0.2)).with_rotation(Quat::from_euler(EulerRot::YXZ, r(3) * 3.0, r(4) * 0.5, 0.0));
        bag.turned(&turf, v(0.035, 0.24 + 0.12 * r(5), 0.012), blade);
    }
    // A shelf under the slit with somebody's mug on it, still.
    bag.block(&wood, v(w * 1.6, 0.05, 0.3), v(0.0, low - 0.1, front + t * 0.5 + 0.15));
    bag.round(&white, 0.045, 0.1, Transform::from_xyz(0.7, low - 0.025, front + t * 0.5 + 0.16));
    bag.round(&dark, 0.038, 0.004, Transform::from_xyz(0.7, low + 0.026, front + t * 0.5 + 0.16));
    // Days counted on the side wall, in fives.
    for k in 0..23 {
        let (five, one) = (k / 5, k % 5);
        let z = -0.9 + 0.36 * five as f32;
        let (at, lean) = if one == 4 { (z + 0.09, 1.1) } else { (z + 0.06 * one as f32, 0.04) };
        bag.turned(&white, v(0.006, 0.2, 0.014), Transform::from_xyz(w - t - 0.002, 1.35, at).with_rotation(Quat::from_rotation_x(lean)));
    }
    let root = commands.spawn((Transform::from_translation(floor).with_rotation(Quat::from_rotation_y(yaw)), Visibility::Visible)).id();
    bag.spawn(&mut commands, &mut meshes, root);
}
