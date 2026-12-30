// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The cart (`tango_core/src/cart.rs`), and the ball on the rover's tail that
//! it goes on. Boards, iron and paint are the rover's own.

use super::body::{AMBER, CREAM, DARK, IRON, OAK, STEEL, TEAL};
use super::crane::Casting;
use super::fittings;
use crate::rest::Settle;
use bevy::prelude::*;
use std::f32::consts::FRAC_PI_2;
use tango_core::cargo::ItemKind;
use tango_core::cart::{AXLE, BALL, BOARD, CUP, Cart, FEET, HALF, RADIUS, TAIL, TYRE};

/// How high its legs are hung, from the middle of the box, m.
const HUNG: f32 = -0.14;

#[derive(Component)]
pub(super) enum Piece {
    Box,
    Wheel(usize),
    Leg(usize),
}

impl Piece {
    /// Where it is, in the cart's own frame.
    fn pose(&self, cart: &Cart) -> Transform {
        match *self {
            Piece::Box => Transform::IDENTITY,
            Piece::Wheel(i) => {
                let side = if i == 0 { -1.0 } else { 1.0 };
                Transform::from_translation(AXLE * Vec3::new(side, 1.0, 1.0)).with_rotation(Quat::from_rotation_x(-cart.wheels[i].angle))
            }
            Piece::Leg(k) => {
                // The front one folds back along the bar, and the other forward
                // under the floor.
                let turn = [-1.0, 1.0][k] * FRAC_PI_2 * 0.96 * cart.folded;
                Transform::from_xyz(0.0, HUNG, FEET[k].z).with_rotation(Quat::from_rotation_x(turn))
            }
        }
    }
}

/// The box on its axle, and the bar out in front of it.
fn body() -> Casting {
    let mut c = Casting::default();
    let (w, h, l) = (HALF.x * 1000.0, HALF.y * 1000.0, HALF.z * 1000.0);
    let t = BOARD * 1000.0;
    // Five boards along the floor, with a crack between each and the next.
    let wide = w * 2.0 / 5.0;
    for k in 0..5 {
        c.case(OAK, [-w + wide * (k as f32 + 0.5), t * 0.5 - h, 0.0], [wide - 4.0, t, l * 2.0 - 2.0], 2.0);
    }
    // Two boards up each side and across the front, one above the other.
    let up = h * 2.0 - t;
    for k in 0..2 {
        let (y, tall) = (t - h + up * (0.25 + 0.5 * k as f32), up * 0.5 - 5.0);
        let paint = if k == 0 { TEAL } else { CREAM };
        for s in [-1.0, 1.0] {
            c.case(paint, [s * (w - t * 0.5), y, 0.0], [t, tall, l * 2.0], 2.0);
        }
        c.case(paint, [0.0, y, t * 0.5 - l], [w * 2.0 - t * 2.0, tall, t], 2.0);
    }
    // The low one at the tail, with a catch at each end of it.
    c.case(TEAL, [0.0, t - h + TAIL * 500.0, l - t * 0.5], [w * 2.0 - t * 2.0, TAIL * 1000.0, t], 2.0);
    for s in [-1.0, 1.0] {
        c.case(IRON, [s * (w - 34.0), TAIL * 1000.0 + t - h - 24.0, l + 3.0], [16.0, 40.0, 8.0], 2.0);
        // Straps round the corners, and one up the middle of each side.
        for z in [-l + 16.0, 0.0, l - 16.0] {
            c.case(IRON, [s * (w + 1.5), 0.0, z], [6.0, h * 2.0 + 4.0, 26.0], 1.5);
            for y in [-h * 0.55, h * 0.45] {
                c.boss(STEEL, [s * (w + 5.0), y, z], Vec3::X, 5.0, 4.0);
            }
        }
        // Amber on the end of each side, to be seen by.
        c.boss(AMBER, [s * (w - t * 0.5), h * 0.62, l + 2.0], Vec3::Z, 13.0, 8.0);
        // Runners under the floor.
        c.case(IRON, [s * w * 0.55, -h - 9.0, 0.0], [24.0, 18.0, l * 1.9], 3.0);
    }
    // The axle right across, and what holds it up.
    let (ax, ay, az) = (AXLE.x * 1000.0, AXLE.y * 1000.0, AXLE.z * 1000.0);
    c.boss(STEEL, [0.0, ay, az], Vec3::X, 13.0, ax * 2.0 - 30.0);
    for s in [-1.0, 1.0] {
        c.case(IRON, [s * w * 0.55, ay - 2.0, az], [30.0, 34.0, 60.0], 5.0);
        // A guard over each wheel, carried out from the side.
        let top = ay + RADIUS * 1000.0 + 22.0;
        c.case(TEAL, [s * ax, top, az], [TYRE * 2000.0 + 14.0, 7.0, 190.0], 2.0);
        for e in [-1.0, 1.0] {
            let slope = Quat::from_rotation_x(e * 0.62);
            let half = TYRE * 1000.0 + 7.0;
            c.prism(TEAL, [s * ax, top - 28.0, az + e * 131.0], slope * Quat::from_rotation_x(FRAC_PI_2), 7.0, &[[-half, -47.0], [half, -47.0], [half, 47.0], [-half, 47.0]]);
        }
    }
    // Two irons from under the front corners to where the cup is.
    let cup = CUP * 1000.0;
    for s in [-1.0, 1.0] {
        let from = Vec3::new(s * w * 0.62, -h - 12.0, -l + 40.0);
        let to = Vec3::new(s * 13.0, cup.y - 2.0, cup.z + 64.0);
        let way = to - from;
        let along = Quat::from_rotation_arc(Vec3::Z, way.normalize());
        c.prism(IRON, ((from + to) * 0.5).to_array(), along, way.length(), &[[-11.0, -13.0], [11.0, -13.0], [11.0, 13.0], [-11.0, 13.0]]);
    }
    c.case(IRON, [0.0, cup.y - 2.0, cup.z + 58.0], [46.0, 30.0, 70.0], 5.0);
    c.case(AMBER, [0.0, cup.y + 15.0, cup.z + 50.0], [16.0, 10.0, 60.0], 3.0);
    // The cup: open underneath, over the ball.
    c.set(Casting::round(STEEL, &[(33.0, -8.0), (33.0, 10.0), (24.0, 25.0), (10.0, 31.0), (0.0, 32.0)]), Quat::IDENTITY, cup);
    c
}

/// A leg, hung by its top.
fn leg(k: usize) -> Casting {
    let mut c = Casting::default();
    let long = (HUNG - FEET[k].y) * 1000.0;
    c.boss(STEEL, [0.0; 3], Vec3::X, 11.0, 44.0);
    c.case(STEEL, [0.0, -long * 0.5, 0.0], [20.0, long, 16.0], 3.0);
    c.boss(DARK, [0.0, 5.0 - long, 0.0], Vec3::Y, 30.0, 10.0);
    c
}

/// The ball, on a tongue from under the rover's tail, from the middle of its body.
pub(super) fn ball(half: Vec3) -> Casting {
    let mut c = Casting::default();
    let at = Vec3::new(0.0, BALL.y, half.z + BALL.x) * 1000.0;
    c.case(IRON, [0.0, at.y - 36.0, half.z * 1000.0 + 36.0], [54.0, 12.0, 112.0], 3.0);
    c.boss(IRON, [0.0, at.y - 36.0, at.z], Vec3::Y, 27.0, 12.0);
    c.boss(STEEL, [0.0, at.y - 22.0, at.z], Vec3::Y, 10.0, 20.0);
    let ring: Vec<(f32, f32)> = (0..=10).map(|k| (std::f32::consts::PI * k as f32 / 10.0).sin_cos()).map(|(s, y)| (22.0 * s, -22.0 * y)).collect();
    c.set(Casting::round(STEEL, &ring), Quat::IDENTITY, at);
    c
}

#[derive(Component)]
pub(super) struct Whole;

pub(super) fn build(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>) {
    let paint = materials.add(StandardMaterial { perceptual_roughness: 0.68, metallic: 0.04, ..default() });
    let whole = commands.spawn((Whole, Transform::IDENTITY, Visibility::Hidden)).id();
    let mut add = |casting: Casting, piece: Piece| {
        commands.spawn((Mesh3d(meshes.add(casting.mesh())), MeshMaterial3d(paint.clone()), Transform::IDENTITY, piece, ChildOf(whole)));
    };
    add(body(), Piece::Box);
    for (i, side) in [-1.0, 1.0].into_iter().enumerate() {
        add(fittings::wheel(ItemKind::RoadTyres, RADIUS * 1000.0, TYRE * 1000.0, side), Piece::Wheel(i));
        add(leg(i), Piece::Leg(i));
    }
}

pub(super) fn sync(play: Res<crate::Play>, whole: Single<(&mut Transform, &mut Visibility), With<Whole>>, mut pieces: Query<(&mut Transform, &Piece), Without<Whole>>) {
    let (mut at, mut seen) = whole.into_inner();
    let Some(cart) = &play.game.cart else {
        seen.set_if_neq(Visibility::Hidden);
        return;
    };
    seen.set_if_neq(Visibility::Inherited);
    let (pos, rot) = play.game.shown_pose(cart.pos, cart.rot, cart.vel, cart.ang);
    at.settle(Transform::from_translation(pos).with_rotation(rot));
    for (mut at, piece) in &mut pieces {
        at.settle(piece.pose(cart));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_is_drawn_the_size_it_is_and_its_feet_reach_the_ground() {
        let mesh = body().mesh();
        let points = mesh.attribute(Mesh::ATTRIBUTE_POSITION).unwrap().as_float3().unwrap();
        let far = |axis: usize, sign: f32| points.iter().map(|p| p[axis] * sign).fold(f32::MIN, f32::max);
        assert!((far(1, 1.0) - HALF.y).abs() < 0.01, "up to {}", far(1, 1.0));
        assert!((far(2, 1.0) - HALF.z).abs() < 0.02, "back to {}", far(2, 1.0));
        assert!((far(2, -1.0) + CUP.z).abs() < 0.05, "out to {}", far(2, -1.0));
        for k in 0..2 {
            let mesh = leg(k).mesh();
            let low = mesh.attribute(Mesh::ATTRIBUTE_POSITION).unwrap().as_float3().unwrap().iter().map(|p| p[1]).fold(f32::MAX, f32::min);
            assert!((HUNG + low - FEET[k].y).abs() < 0.002);
        }
    }
}
