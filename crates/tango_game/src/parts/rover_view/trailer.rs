// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The trailer follows a second rover chassis. Its drawbar slides from
//! the cup, with the loose end of the power cable hooked over it.

use super::Behind;
use super::body::{Lamp, Piece, between, lamp, running_gear};
use super::casting::Casting;
use super::fittings;
use crate::models::model;
use crate::rest::Settle;
use bevy::prelude::*;
use tango_core::cargo::ItemKind;
use tango_core::rover::Rover;
use tango_core::trailer::{CUP, Trailer, spec};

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

fn chassis() -> Casting {
    Casting::read(model!("trailer.glb"))
}

fn bar() -> Casting {
    Casting::read(model!("drawbar.glb"))
}

#[derive(Component)]
pub(super) struct Whole;

pub(super) fn build(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>, mut coats: ResMut<Assets<super::coat::Coated>>) {
    let paint = materials.add(StandardMaterial { perceptual_roughness: 0.66, metallic: 0.04, ..default() });
    let whole = commands.spawn((Whole, Transform::IDENTITY, Visibility::Hidden)).id();
    let spec = spec();
    let gear = running_gear(&spec, |i| fittings::wheel(ItemKind::RoadWheel, spec.wheels[i].radius(), spec.wheels[i].half(), spec.wheels[i].attach.x.signum()));
    for (casting, piece) in std::iter::once((chassis(), Piece::Body)).chain(gear) {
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
    use tango_core::trailer::OUT;

    fn far(c: &Casting, axis: usize, sign: f32) -> f32 {
        c.points.iter().map(|p| p[axis] * sign).fold(f32::MIN, f32::max)
    }

    #[test]
    fn it_is_drawn_the_size_it_is() {
        let spec = spec();
        let half = spec.body_half;
        let tub = chassis();
        // Check the surface a load rests on independently of the rail tops.
        let deck = tub.points.iter().filter(|p| p[0].abs() < 0.18 && p[2].abs() < 0.32).map(|p| p[1]).fold(f32::MIN, f32::max);
        assert!((deck - half.y).abs() < 0.002, "deck at {deck}");
        let up = far(&tub, 1, 1.0);
        assert!((up - half.y - spec.rails).abs() < 0.005, "the rails come up to {up}");
        for (axis, sign) in [(0, 1.0), (0, -1.0), (2, 1.0), (2, -1.0)] {
            let out = far(&tub, axis, sign);
            assert!((out - half[axis]).abs() < 0.02, "out to {out} along {axis}");
        }
        // The far end of the bar never comes out of its sleeve, or out behind.
        let end = far(&bar(), 2, 1.0);
        assert!(end > OUT + 0.1 && end - tango_core::trailer::IN < half.z * 2.0);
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
