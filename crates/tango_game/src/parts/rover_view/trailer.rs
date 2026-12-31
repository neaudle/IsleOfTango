// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The trailer (`tango_core/src/trailer.rs`): the rover's own tub, boards and
//! wheels over again, lower and with higher sides, and a bar out in front
//! that slides. The cable that makes one machine of the two is orange, and is
//! only on the rover while the bar is.

use super::Behind;
use super::body::{AMBER, CREAM, DARK, DEEP, IRON, Lamp, OAK, PINE, Piece, RUBBER, RUST, STEEL, TEAL, WORN, between, lamp, pivot, running_gear, slab};
use super::crane::Casting;
use super::fittings;
use crate::rest::Settle;
use bevy::prelude::*;
use std::f32::consts::{FRAC_PI_2, PI};
use tango_core::cargo::{ItemKind, RAIL_T};
use tango_core::rover::{Rover, RoverSpec};
use tango_core::trailer::{BALL, CUP, OUT, Trailer, spec};

const ORANGE: u32 = 0xe8641b;
/// How long the cable is, how low it may hang, and where it is plugged in on
/// the tail of the one and the nose of the other, m.
const CABLE: f32 = 0.52;
const HANGS: f32 = 0.11;
const PLUG: Vec2 = Vec2::new(-0.13, -0.035);
const LINKS: usize = 9;

/// What moves on it that a rover has none of.
#[derive(Component)]
pub(super) enum Extra {
    Bar,
    /// A length of the cable, from this far along it.
    Cable(usize),
}

/// How far along the cable, 0 to 1, from the trailer's nose, in its own frame.
fn along(t: &Trailer, rover: &Rover, k: f32) -> Vec3 {
    let nose = Vec3::new(PLUG.x, PLUG.y, -t.body.spec.body_half.z - 0.016);
    let other = if t.hitched {
        let plug = Vec3::new(PLUG.x, PLUG.y, rover.spec.tail() + 0.03);
        t.body.rot.inverse() * (rover.pos + rover.rot * plug - t.body.pos)
    } else {
        // Hung up on a hook on the bar.
        Vec3::new(-0.024, CUP + 0.03, nose.z - t.bar + 0.09)
    };
    let slack = (CABLE * (CABLE - nose.distance(other))).max(0.0);
    nose.lerp(other, k) - Vec3::Y * (slack * 0.375).sqrt().min(HANGS) * 4.0 * k * (1.0 - k)
}

impl Extra {
    fn pose(&self, t: &Trailer, rover: &Rover) -> Transform {
        match *self {
            Extra::Bar => Transform::from_translation(t.body.rot.inverse() * (t.cup() - t.body.pos)),
            Extra::Cable(i) => {
                let at = |i: usize| along(t, rover, i as f32 / LINKS as f32);
                between(at(i), at(i + 1))
            }
        }
    }
}

fn chassis(spec: &RoverSpec) -> Casting {
    let mut c = Casting::default();
    let (w, h, l) = (spec.body_half * 1000.0).into();
    let tuck = l * 0.72;

    // The tub, with the cream band and the worn line under it.
    slab(&mut c, IRON, 0.0, w * 1.5, &[[-tuck, -h], [tuck, -h], [l * 0.94, -h * 0.3], [-l * 0.94, -h * 0.3]]);
    slab(&mut c, TEAL, 0.0, w * 2.0 - 10.0, &[[-tuck - 18.0, -h * 0.55], [tuck + 18.0, -h * 0.55], [l, h * 0.05], [l, h * 0.5], [-l, h * 0.5], [-l, h * 0.05]]);
    slab(&mut c, CREAM, 0.0, w * 2.0, &[[-l, h * 0.46], [l, h * 0.46], [l, h - 6.0], [-l, h - 6.0]]);
    slab(&mut c, WORN, 0.0, w * 2.0 + 3.0, &[[-l - 1.0, h * 0.42], [l + 1.0, h * 0.42], [l + 1.0, h * 0.5], [-l - 1.0, h * 0.5]]);

    let t = RAIL_T * 1000.0;
    let boards = 7;
    let each = (w * 2.0 - t * 2.0) / boards as f32;
    for k in 0..boards {
        let x = (k as f32 + 0.5 - boards as f32 * 0.5) * each;
        c.case(if k % 3 == 1 { PINE } else { OAK }, [x, h - 5.0, 0.0], [each - 3.0, 10.0, l * 2.0 - 8.0], 1.5);
        for z in [-l + 40.0, l - 40.0] {
            c.boss(DARK, [x, h, z], Vec3::Y, 3.0, 1.4);
        }
    }

    // Sides of two slats with daylight between, on iron posts, under a tube.
    let high = spec.rails * 1000.0;
    let slats = [(TEAL, 0.24, 0.34), (CREAM, 0.65, 0.28)];
    for s in [-1.0, 1.0] {
        let x = s * (w - t * 0.5);
        c.case(STEEL, [x, h + high - t * 0.5, 0.0], [t, t, l * 2.0], 4.0);
        for (paint, at, tall) in slats {
            c.case(paint, [x, h + high * at, 0.0], [t * 0.6, high * tall, l * 2.0 - 10.0], 1.5);
        }
        for k in 0..5 {
            let z = (l - t * 0.5) * (k as f32 * 0.5 - 1.0);
            c.case(IRON, [x, h + high * 0.46, z], [t + 3.0, high * 0.9, t + 4.0], 3.0);
            c.boss(STEEL, [x + s * (t * 0.5 + 2.0), h + high * 0.24, z], Vec3::X, 4.0, 3.0);
        }
        // Eyes along the band, to lash things down to.
        for z in [-l * 0.5, l * 0.5] {
            c.boss(DARK, [s * (w + 2.0), h * 0.74, z], Vec3::X, 10.0, 6.0);
            c.boss(AMBER, [s * (w + 5.0), h * 0.74, z], Vec3::X, 5.0, 4.0);
        }
    }
    for s in [-1.0, 1.0] {
        let z = s * (l - t * 0.5);
        c.case(STEEL, [0.0, h + high - t * 0.5, z], [w * 2.0, t, t], 4.0);
        for (paint, at, tall) in slats {
            c.case(paint, [0.0, h + high * at, z], [w * 2.0 - 26.0, high * tall, t * 0.6], 1.5);
        }
    }

    // Dark wells behind the wheels, as on the rover, and what the arms hang on.
    let well = spec.wheel_radius() * 1000.0 + 14.0;
    for (i, ws) in spec.wheels.iter().enumerate() {
        let (s, z) = (ws.attach.x.signum(), ws.attach.z * 1000.0);
        let y = -(spec.strut - spec.mass * 9.81 / 4.0 / spec.spring) * 1000.0;
        let arch = |r: f32| std::array::from_fn::<[f32; 2], 11, _>(|k| {
            let a = PI * k as f32 / 10.0;
            // The back pair is close to the tail, and the arch stops there.
            [(r * a.cos()).clamp(z - l, z + l), (y + r * a.sin()).min(h * 0.4)]
        });
        for (rgb, r, out) in [(CREAM, well + 8.0, 0.0), (DARK, well, 2.0)] {
            c.prism(rgb, [s * (w - 6.0 + out), 0.0, z], Quat::from_rotation_y(FRAC_PI_2), 8.0, &arch(r));
        }
        let hung = pivot(spec, i) * 1000.0;
        c.boss(STEEL, [s * (w - 4.0), hung.y, hung.z], Vec3::X, 16.0, 30.0);
    }

    // The sleeve the bar slides in, hung from the keel, and its scraper.
    let (y, mouth) = (CUP * 1000.0, -l - 2.0);
    c.case(IRON, [0.0, y, mouth + 190.0], [58.0, 50.0, 380.0], 5.0);
    c.case(AMBER, [0.0, y, mouth + 6.0], [66.0, 58.0, 14.0], 5.0);
    for z in [mouth + 60.0, mouth + 330.0] {
        c.case(DEEP, [0.0, -h - 14.0, z], [96.0, 40.0, 30.0], 4.0);
    }
    // Where the cable goes in, and a little battery hatch by it.
    c.boss(DARK, [PLUG.x * 1000.0, PLUG.y * 1000.0, -l - 8.0], Vec3::Z, 19.0, 18.0);
    c.case(DEEP, [70.0, -8.0, -l - 2.0], [120.0, 48.0, 8.0], 3.0);
    c.case(STEEL, [70.0, 8.0, -l - 7.0], [30.0, 8.0, 6.0], 2.0);

    // The tail: a board across it, housings for the lamps, and bump stops.
    c.case(DEEP, [0.0, -4.0, l + 1.0], [w * 1.0, 50.0, 6.0], 3.0);
    for k in 0..5 {
        c.prism(if k % 2 == 0 { AMBER } else { CREAM }, [(k as f32 - 2.0) * 38.0, -4.0, l + 4.0], Quat::IDENTITY, 3.0, &[[-26.0, -15.0], [4.0, -15.0], [26.0, 15.0], [-4.0, 15.0]]);
    }
    for s in [-1.0, 1.0] {
        c.case(IRON, [s * 172.0, -4.0, l + 2.0], [52.0, 58.0, 10.0], 3.0);
        c.boss(RUBBER, [s * 150.0, -h * 0.82, l - 4.0], Vec3::Z, 13.0, 20.0);
        // Amber at the front corners, to be seen by from the side.
        c.boss(AMBER, [s * (w + 1.0), h * 0.12, -l + 26.0], Vec3::X, 11.0, 8.0);
    }

    // What it has been backed into.
    for (x, y, z, long, tall) in [(1.0, 58.0, 290.0, 54.0, 7.0), (-1.0, 52.0, -170.0, 38.0, 8.0), (1.0, 118.0, -60.0, 40.0, 6.0), (-1.0, 186.0, 120.0, 46.0, 9.0), (-1.0, 60.0, 330.0, 26.0, 10.0)] {
        let out = if y > h { w - t * 0.2 + 0.5 } else { w + 1.0 };
        c.case(RUST, [x * out, y, z], [1.6, tall, long], 0.5);
    }
    c
}

/// The bar, from the middle of the cup backwards.
fn bar() -> Casting {
    let mut c = Casting::default();
    let long = (OUT + 0.16) * 1000.0;
    c.case(STEEL, [0.0, 0.0, long * 0.5 + 20.0], [38.0, 32.0, long], 5.0);
    c.case(IRON, [0.0, 0.0, 38.0], [50.0, 42.0, 50.0], 6.0);
    c.case(AMBER, [0.0, 24.0, 44.0], [16.0, 12.0, 62.0], 3.0);
    // The hook the cable hangs on.
    c.case(DARK, [-24.0, 22.0, 90.0], [10.0, 26.0, 10.0], 2.0);
    // The cup: open underneath, over the ball.
    c.set(Casting::round(STEEL, &[(33.0, -8.0), (33.0, 10.0), (24.0, 25.0), (10.0, 31.0), (0.0, 32.0)]), Quat::IDENTITY, Vec3::ZERO);
    c
}

/// The ball, on a tongue from under the rover's tail, and the socket the
/// cable goes in, from the middle of its body.
pub(super) fn ball(half: Vec3) -> Casting {
    let mut c = Casting::default();
    let at = Vec3::new(0.0, BALL.y, half.z + BALL.x) * 1000.0;
    c.case(IRON, [0.0, at.y - 36.0, half.z * 1000.0 + 36.0], [54.0, 12.0, 112.0], 3.0);
    c.boss(IRON, [0.0, at.y - 36.0, at.z], Vec3::Y, 27.0, 12.0);
    c.boss(STEEL, [0.0, at.y - 22.0, at.z], Vec3::Y, 10.0, 20.0);
    let ring: Vec<(f32, f32)> = (0..=10).map(|k| (PI * k as f32 / 10.0).sin_cos()).map(|(s, y)| (22.0 * s, -22.0 * y)).collect();
    c.set(Casting::round(STEEL, &ring), Quat::IDENTITY, at);
    let socket = [PLUG.x * 1000.0, PLUG.y * 1000.0, half.z * 1000.0 + 8.0];
    c.boss(DARK, socket, Vec3::Z, 19.0, 22.0);
    c.boss(ORANGE, socket, Vec3::Z, 14.0, 26.0);
    c
}

#[derive(Component)]
pub(super) struct Whole;

pub(super) fn build(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>, mut coats: ResMut<Assets<super::coat::Coated>>) {
    let paint = materials.add(StandardMaterial { perceptual_roughness: 0.66, metallic: 0.04, ..default() });
    let whole = commands.spawn((Whole, Transform::IDENTITY, Visibility::Hidden)).id();
    let spec = spec();
    let gear = running_gear(&spec, |i| fittings::wheel(ItemKind::RoadWheel, spec.wheels[i].radius() * 1000.0, spec.wheels[i].half() * 1000.0, spec.wheels[i].attach.x.signum()));
    for (casting, piece) in std::iter::once((chassis(&spec), Piece::Body)).chain(gear) {
        commands.spawn((Behind, piece, Mesh3d(meshes.add(casting.mesh())), super::coat::finish(&mut coats, 0.66, 0.04), super::coat::Takes(1), Transform::IDENTITY, ChildOf(whole)));
    }
    let mut link = Casting::default();
    link.boss(ORANGE, [0.0, 0.0, -500.0], Vec3::Z, 7.5, 1040.0);
    let link = meshes.add(link.mesh());
    commands.spawn((Extra::Bar, Mesh3d(meshes.add(bar().mesh())), MeshMaterial3d(paint.clone()), Transform::IDENTITY, ChildOf(whole)));
    for i in 0..LINKS {
        commands.spawn((Extra::Cable(i), Mesh3d(link.clone()), MeshMaterial3d(paint.clone()), Transform::IDENTITY, ChildOf(whole)));
    }
    let l = spec.body_half.z;
    for s in [-1.0, 1.0] {
        for (colour, kind, tall, y) in [(0xb3241a, Lamp::Stop, 0.026, 0.008), (0xe9e6da, Lamp::Back, 0.014, -0.018)] {
            let glass = lamp(&mut commands, &mut meshes, &mut materials, whole, colour, kind, Cuboid::new(0.040, tall, 0.006).into(), Vec3::new(s * 0.172, y, l + 0.009));
            commands.entity(glass).insert(Behind);
        }
    }
}

pub(super) fn sync(
    play: Res<crate::Play>,
    whole: Single<(&mut Transform, &mut Visibility), With<Whole>>,
    mut pieces: Query<(&mut Transform, &Piece), (With<Behind>, Without<Whole>, Without<Extra>)>,
    mut extras: Query<(&mut Transform, &Extra), Without<Whole>>,
) {
    let (mut at, mut seen) = whole.into_inner();
    let Some(t) = &play.game.trailer else {
        seen.set_if_neq(Visibility::Hidden);
        return;
    };
    seen.set_if_neq(Visibility::Inherited);
    let b = &t.body;
    let (pos, rot) = play.game.shown_pose(b.pos, b.rot, b.vel, b.ang);
    at.settle(Transform::from_translation(pos).with_rotation(rot));
    for (mut at, piece) in &mut pieces {
        at.settle(piece.pose(b, 1.0));
    }
    for (mut at, extra) in &mut extras {
        at.settle(extra.pose(t, &play.game.rover));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn far(c: Casting, axis: usize, sign: f32) -> f32 {
        let mesh = c.mesh();
        mesh.attribute(Mesh::ATTRIBUTE_POSITION).unwrap().as_float3().unwrap().iter().map(|p| p[axis] * sign).fold(f32::MIN, f32::max)
    }

    #[test]
    fn it_is_drawn_the_size_it_is() {
        let spec = spec();
        let half = spec.body_half;
        let up = far(chassis(&spec), 1, 1.0);
        assert!((up - half.y - spec.rails).abs() < 0.005, "the rails come up to {up}");
        for (axis, sign) in [(0, 1.0), (0, -1.0), (2, 1.0), (2, -1.0)] {
            let out = far(chassis(&spec), axis, sign);
            assert!((out - half[axis]).abs() < 0.02, "out to {out} along {axis}");
        }
        // The far end of the bar never comes out of its sleeve, or out behind.
        assert!(far(bar(), 2, 1.0) > OUT + 0.1 && far(bar(), 2, 1.0) - tango_core::trailer::IN < half.z * 2.0);
    }

    #[test]
    fn the_cable_goes_from_the_one_to_the_other_and_clears_the_road() {
        let island = tango_core::world::World::bench(tango_core::world::Surface::Asphalt, 0.0, 0.0);
        let mut game = tango_core::game::Game::in_world(island.into(), Vec2::splat(1000.0), 0.0);
        game.trailer = Some(Trailer::behind(&game.world, &game.rover));
        for seconds in [0.4, 3.0] {
            for _ in 0..(seconds * 60.0) as usize {
                game.tick(&Default::default(), 1.0 / 60.0);
            }
            let (t, r) = (game.trailer.as_ref().unwrap(), &game.rover);
            let world = |p: Vec3| t.body.pos + t.body.rot * p;
            let tail = r.pos + r.rot * Vec3::new(PLUG.x, PLUG.y, r.spec.tail());
            assert!(world(along(t, r, 1.0)).distance(tail) < 0.04);
            for k in 0..=LINKS {
                let p = world(along(t, r, k as f32 / LINKS as f32));
                assert!(p.y > game.world.height(p.x, p.z) + 0.04, "{k} drags, with the bar at {}", t.bar);
            }
        }
    }
}
