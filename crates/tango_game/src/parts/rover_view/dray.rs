// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The drays (`tango_core/src/dray.rs`): an army's idea of a flatbed, long
//! after the army. A plank deck on an iron ladder, a bench and a wheel at the front
//! of it with no cab round them, and paint that a different neighbour has seen to
//! each time. Every size comes from the spec, so where somebody sits is where
//! there is something to sit on.

use super::body::{AMBER, CREAM, DARK, IRON, OAK, PINE, RUBBER, RUST, STEEL, WORN, between, slab};
use super::crane::Casting;
use super::fittings;
use crate::rest::Settle;
use crate::scene::srgb;
use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use std::f32::consts::{FRAC_PI_2, TAU};
use tango_core::cargo::ItemKind;
use tango_core::dray::spec;
use tango_core::people::drays::{BENCH, GEARED, RIM, TILT, WHEEL};
use tango_core::rover::{Rover, RoverSpec};

/// What each is painted, and the band round it.
const PAINTS: [(u32, u32); 5] = [(0x2f7f86, CREAM), (0xb4502f, CREAM), (0xd29a35, 0x46504a), (0x647f45, CREAM), (0x4b6788, 0xe3d7b8)];
const HIDE: u32 = 0x6a4630;
/// How far a headlamp throws, m, and how bright it is.
const THROW: f32 = 34.0;
const LUMENS: f32 = 1_300_000.0;

#[derive(Component)]
pub(super) struct Whole(usize);

/// What moves on one.
#[derive(Component)]
pub(super) enum Part {
    Body,
    Wheel(usize),
    /// From the ladder out to a hub.
    Axle(usize),
    Steering,
}

#[derive(Component)]
pub(super) enum Lamp {
    Head,
    Tail,
}

#[derive(Component)]
pub(super) struct Throw;

/// Where an axle is hung from the frame.
fn hung(spec: &RoverSpec, i: usize) -> Vec3 {
    let at = spec.wheels[i].attach;
    Vec3::new(at.x.signum() * 0.2, -0.15, at.z + if i < 2 { 0.34 } else { -0.34 })
}

impl Part {
    /// Where it is, in the dray's own frame.
    fn pose(&self, r: &Rover) -> Transform {
        let hub = |i: usize| r.hub_local(i).min(Vec3::new(f32::MAX, r.spec.wheels[i].attach.y, f32::MAX));
        match *self {
            Part::Body => Transform::from_translation(r.spec.body_offset),
            Part::Wheel(i) => Transform::from_translation(hub(i)).with_rotation(Quat::from_rotation_y(-r.wheels[i].steer) * Quat::from_rotation_x(-r.wheels[i].angle)),
            Part::Axle(i) => between(hung(&r.spec, i), hub(i) - Vec3::X * r.spec.wheels[i].attach.x.signum() * (r.spec.tyre_half + 0.01)),
            Part::Steering => Transform::from_translation(WHEEL).with_rotation(Quat::from_rotation_x(TILT) * Quat::from_rotation_z(-r.steer * GEARED)),
        }
    }
}

/// All of it that does not move, from the middle of the body.
fn chassis(spec: &RoverSpec, (paint, band): (u32, u32)) -> Casting {
    let mut c = Casting::default();
    let (w, h, l) = (spec.body_half * 1000.0).into();
    let front = spec.rack().0 * 1000.0;

    // Two long irons with rungs between them, and lockers slung outside those.
    for s in [-1.0, 1.0] {
        c.case(IRON, [s * 210.0, h - 170.0, 0.0], [80.0, 130.0, l * 2.0 - 120.0], 8.0);
        let side = [[-430.0, -h * 0.5], [430.0, -h * 0.5], [520.0, h - 96.0], [-520.0, h - 96.0]];
        slab(&mut c, paint, s * (w - 150.0), 270.0, &side);
        c.case(band, [s * (w - 13.0), h - 135.0, 0.0], [10.0, 26.0, 960.0], 2.0);
        for (z, long) in [(-215.0, 380.0), (215.0, 380.0)] {
            c.case(IRON, [s * (w - 14.0), 0.0, z], [6.0, 128.0, long], 3.0);
            c.case(paint, [s * (w - 11.0), 0.0, z], [6.0, 112.0, long - 16.0], 3.0);
            c.case(STEEL, [s * (w - 5.0), 34.0, z], [8.0, 14.0, 46.0], 3.0);
        }
        // Mudguards, open to the outside.
        for ws in spec.wheels.iter().filter(|ws| ws.attach.x * s > 0.0) {
            c.case(DARK, [s * (w - 105.0), h - 72.0, ws.attach.z * 1000.0], [200.0, 8.0, 640.0], 2.0);
        }
    }
    for k in 0..5 {
        c.case(IRON, [0.0, h - 160.0, (k as f32 - 2.0) * 560.0], [400.0, 70.0, 70.0], 6.0);
    }
    // The motors, one over each axle, with fins on.
    for ws in [spec.wheels[0], spec.wheels[2]] {
        let z = ws.attach.z * 1000.0;
        c.boss(DARK, [0.0, -70.0, z], Vec3::X, 105.0, 300.0);
        for k in 0..5 {
            c.boss(STEEL, [(k as f32 - 2.0) * 50.0, -70.0, z], Vec3::X, 116.0, 8.0);
        }
    }

    // The deck: a painted frame with planks across it, and a lip that keeps a
    // crate from walking off.
    let lip = spec.rails * 1000.0;
    for s in [-1.0, 1.0] {
        c.case(paint, [s * (w - 20.0), h - 42.0, 0.0], [40.0, 78.0, l * 2.0], 5.0);
        c.case(STEEL, [s * (w - 14.0), h + lip * 0.5 - 2.0, (front + l) * 0.5], [22.0, lip + 4.0, l - front], 5.0);
        c.case(band, [s * (w + 0.5), h - 46.0, 0.0], [3.0, 24.0, l * 2.0 - 60.0], 1.0);
        c.case(paint, [0.0, h - 42.0, s * (l - 20.0)], [w * 2.0 - 60.0, 78.0, 40.0], 5.0);
        // Rings along the edge, to tie down to.
        for k in 0..4 {
            c.boss(DARK, [s * (w + 4.0), h - 46.0, front + 180.0 + k as f32 * 560.0], Vec3::X, 21.0, 8.0);
        }
    }
    let planks = 13;
    let each = (l - 20.0 - front) / planks as f32;
    for k in 0..planks {
        // One or two have been put in since.
        let wood = if k % 5 == 3 { PINE } else if k == 7 { WORN } else { OAK };
        let z = front + (k as f32 + 0.5) * each;
        c.case(wood, [0.0, h - 14.0, z], [w * 2.0 - 48.0, 28.0, each - 5.0], 3.0);
        for x in [-430.0, -205.0, 205.0, 430.0] {
            c.boss(DARK, [x, h, z], Vec3::Y, 8.0, 3.0);
        }
    }

    // The floor in front of the bench, with a tread on it.
    c.case(IRON, [0.0, h - 12.0, (front - l) * 0.5], [w * 2.0 - 48.0, 24.0, front + l - 30.0], 3.0);
    for k in 0..7 {
        c.case(STEEL, [0.0, h + 1.0, -l + 130.0 + k as f32 * 88.0], [w * 1.5, 5.0, 14.0], 1.5);
    }

    // The bench: a box, a hide pad gone at one corner, and a hoop behind to
    // lean on and to hold a load off their backs.
    let seat = BENCH * 1000.0;
    let at = -600.0;
    c.case(paint, [0.0, h + seat * 0.42, at], [w * 1.42, seat * 0.84, 330.0], 10.0);
    c.case(IRON, [0.0, h + 22.0, at], [w * 1.46, 44.0, 344.0], 4.0);
    c.case(HIDE, [0.0, h + seat - 28.0, at], [w * 1.5, 56.0, 372.0], 20.0);
    c.case(band, [w * 0.52, h + seat - 1.0, at + 90.0], [130.0, 5.0, 100.0], 2.0);
    let (post, up) = (w - 95.0, 760.0);
    for s in [-1.0, 1.0] {
        c.case(STEEL, [s * post, h + up * 0.5, at + 220.0], [46.0, up, 46.0], 10.0);
        c.case(IRON, [s * post, h + 14.0, at + 220.0], [92.0, 28.0, 92.0], 5.0);
    }
    c.case(STEEL, [0.0, h + up - 20.0, at + 220.0], [post * 2.0, 46.0, 46.0], 12.0);
    c.case(HIDE, [0.0, h + seat + 205.0, at + 208.0], [post * 2.0 - 50.0, 150.0, 50.0], 16.0);
    c.boss(AMBER, [-post, h + up + 26.0, at + 220.0], Vec3::Y, 30.0, 52.0);

    // The face of it: a low scuttle to keep the road off their shins, with
    // the lamps stood out in front.
    let high = 400.0;
    let scuttle = [[l - 88.0, h - 6.0], [l - 4.0, h - 6.0], [l - 28.0, h + high - 34.0], [l - 60.0, h + high]];
    slab(&mut c, paint, 0.0, w * 1.72, &scuttle);
    let stripe = [[l - 60.0, h + 236.0], [l - 14.0, h + 236.0], [l - 20.0, h + 296.0], [l - 60.0, h + 296.0]];
    slab(&mut c, band, 0.0, w * 1.72 + 4.0, &stripe);
    c.case(RUBBER, [0.0, h + high + 2.0, -l + 48.0], [w * 1.72, 20.0, 40.0], 8.0);
    for k in 0..5 {
        c.case(DARK, [0.0, h + 72.0 + 27.0 * k as f32, -l + 7.0], [360.0, 11.0, 12.0], 3.0);
    }
    for s in [-1.0, 1.0] {
        c.boss(STEEL, [s * 388.0, h + 132.0, -l - 6.0], Vec3::Z, 92.0, 60.0);
        c.boss(DARK, [s * 388.0, h + 132.0, -l - 34.0], Vec3::Z, 80.0, 8.0);
    }
    // The bumper has met more than the scuttle has.
    c.case(IRON, [0.0, -40.0, -l + 10.0], [w * 1.94, 120.0, 60.0], 14.0);
    for s in [-1.0, 1.0] {
        c.boss(RUBBER, [s * 360.0, -40.0, -l - 26.0], Vec3::Z, 46.0, 24.0);
        c.case(IRON, [s * 210.0, 30.0, -l + 60.0], [64.0, 140.0, 80.0], 8.0);
    }
    // The column up to the wheel, off the floor.
    let foot = Vec3::new(0.0, spec.body_half.y, -spec.body_half.z + 0.1);
    let head = WHEEL - spec.body_offset;
    let mut column = Casting::default();
    column.boss(IRON, [0.0, 0.0, 0.0], Vec3::Z, 24.0, foot.distance(head) * 1000.0);
    c.set(column, Quat::from_rotation_arc(Vec3::Z, (head - foot).normalize()), (foot + head) * 500.0);

    // The tail: a board, two lamps, a step up, and a hook.
    c.case(band, [0.0, h - 150.0, l - 8.0], [w * 1.1, 104.0, 16.0], 5.0);
    for k in 0..5 {
        c.prism(if k % 2 == 0 { paint } else { AMBER }, [(k as f32 - 2.0) * 124.0, h - 150.0, l + 1.0], Quat::IDENTITY, 4.0, &[[-78.0, -40.0], [6.0, -40.0], [78.0, 40.0], [-6.0, 40.0]]);
    }
    for s in [-1.0, 1.0] {
        c.case(IRON, [s * (w - 120.0), h - 150.0, l - 6.0], [150.0, 100.0, 24.0], 6.0);
        c.case(IRON, [s * 220.0, -h * 0.55, l - 70.0], [30.0, 300.0, 30.0], 5.0);
    }
    c.case(OAK, [0.0, -h - 8.0, l - 50.0], [560.0, 30.0, 150.0], 5.0);

    // Knocks, scrapes and weather, thickest where people climb on.
    for (s, y, z, long, tall) in [(1.0, h - 30.0, 90.0, 260.0, 13.0), (-1.0, h - 26.0, 760.0, 330.0, 11.0), (-1.0, h - 62.0, -880.0, 120.0, 20.0), (1.0, h - 58.0, 1180.0, 160.0, 18.0), (1.0, h - 24.0, -1240.0, 180.0, 12.0), (-1.0, h - 28.0, -200.0, 140.0, 12.0)] {
        c.case(RUST, [s * (w + 1.0), y, z], [4.0, tall, long], 1.0);
    }
    for (x, y, wide, tall) in [(-420.0, 44.0, 150.0, 26.0), (470.0, 330.0, 90.0, 34.0), (90.0, 26.0, 120.0, 15.0)] {
        c.case(RUST, [x, h + y, -l + 5.0], [wide, tall, 22.0], 4.0);
    }
    c
}

/// The wheel in the driver's hands, facing up along Z.
fn steering() -> Casting {
    let mut c = Casting::default();
    let r = RIM * 1000.0;
    for k in 0..16 {
        let a = TAU * k as f32 / 16.0;
        let mut length = Casting::default();
        length.boss(RUBBER, [0.0; 3], Vec3::X, 13.0, TAU * r / 16.0 + 6.0);
        c.set(length, Quat::from_rotation_z(a + FRAC_PI_2), Vec3::new(a.cos() * r, a.sin() * r, 0.0));
    }
    for a in [0.0, TAU / 3.0, TAU / 1.5] {
        let mut spoke = Casting::default();
        spoke.case(STEEL, [r * 0.5, 0.0, 0.0], [r, 22.0, 8.0], 3.0);
        c.set(spoke, Quat::from_rotation_z(a - FRAC_PI_2), Vec3::ZERO);
    }
    c.boss(DARK, [0.0, 0.0, 6.0], Vec3::Z, 36.0, 26.0);
    c
}

/// A swinging arm a metre long, to be drawn as long as it is.
fn axle() -> Casting {
    let mut c = Casting::default();
    c.case(IRON, [0.0, 0.0, -500.0], [66.0, 58.0, 1000.0], 12.0);
    c.boss(STEEL, [0.0, 0.0, -60.0], Vec3::X, 52.0, 90.0);
    c
}

pub(super) fn build(mut commands: Commands, play: Res<crate::Play>, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>) {
    let finish = materials.add(StandardMaterial { perceptual_roughness: 0.72, metallic: 0.03, ..default() });
    let spec = spec();
    let (l, up) = (spec.body_half.z, spec.body_offset.y + spec.body_half.y);
    let tyres = [-1.0, 1.0].map(|side| meshes.add(fittings::wheel(ItemKind::RoadTyres, spec.wheel_radius * 1000.0, spec.tyre_half * 1000.0, side).mesh()));
    let (axle, steering) = (meshes.add(axle().mesh()), meshes.add(steering().mesh()));
    let glass = meshes.add(Mesh::from(Cylinder::new(0.074, 0.012)).rotated_by(Quat::from_rotation_x(FRAC_PI_2)));
    let red = meshes.add(Cuboid::new(0.11, 0.06, 0.014));
    for k in 0..play.game.drays.len() {
        let whole = commands.spawn((Whole(k), Transform::IDENTITY, Visibility::Inherited)).id();
        let body = meshes.add(chassis(&spec, PAINTS[k % PAINTS.len()]).mesh());
        let wheels = (0..4).flat_map(|i| [(tyres[i % 2].clone(), Part::Wheel(i)), (axle.clone(), Part::Axle(i))]);
        for (mesh, part) in [(body, Part::Body), (steering.clone(), Part::Steering)].into_iter().chain(wheels) {
            commands.spawn((part, Mesh3d(mesh), MeshMaterial3d(finish.clone()), Transform::IDENTITY, ChildOf(whole)));
        }
        for s in [-1.0, 1.0] {
            let head = Vec3::new(s * 0.388, up + 0.132, -l - 0.042);
            for (lamp, colour, mesh, at) in [(Lamp::Head, 0xfff3d2, &glass, head), (Lamp::Tail, 0xa3231a, &red, Vec3::new(s * 0.5, up - 0.15, l + 0.012))] {
                let lens = materials.add(StandardMaterial { base_color: srgb(colour), perceptual_roughness: 0.25, ..default() });
                commands.spawn((lamp, Mesh3d(mesh.clone()), MeshMaterial3d(lens), Transform::from_translation(at), NotShadowCaster, ChildOf(whole)));
            }
        }
        // Both lamps as one beam. From in front of it nobody can tell.
        commands.spawn((
            Throw,
            SpotLight { color: Color::srgb(1.0, 0.9, 0.72), intensity: LUMENS, range: THROW, inner_angle: 0.2, outer_angle: 0.62, shadows_enabled: false, ..default() },
            Transform::from_xyz(0.0, up + 0.13, -l - 0.12).looking_to(Vec3::new(0.0, -0.13, -1.0), Vec3::Y),
            Visibility::Hidden,
            ChildOf(whole),
        ));
    }
}

#[allow(clippy::type_complexity)]
pub(super) fn sync(
    play: Res<crate::Play>,
    mut wholes: Query<(&Whole, &mut Transform)>,
    mut parts: Query<(&Part, &ChildOf, &mut Transform), Without<Whole>>,
    lamps: Query<(&Lamp, &ChildOf, &MeshMaterial3d<StandardMaterial>)>,
    mut throws: Query<(&ChildOf, &mut Visibility), With<Throw>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let game = &play.game;
    for (whole, mut at) in &mut wholes {
        let Some(b) = game.drays.get(whole.0).map(|d| &d.body) else { continue };
        let (pos, rot) = game.shown_pose(b.pos, b.rot, b.vel, b.ang);
        at.settle(Transform::from_translation(pos).with_rotation(rot));
    }
    let of = |on: &ChildOf| wholes.get(on.parent()).ok().and_then(|(w, _)| game.drays.get(w.0));
    for (part, on, mut at) in &mut parts {
        if let Some(d) = of(on) {
            at.settle(part.pose(&d.body));
        }
    }
    let sun = game.light();
    for (lamp, on, lens) in &lamps {
        let Some(d) = of(on) else { continue };
        let lit = d.lamps(sun);
        let glow = match lamp {
            Lamp::Head if lit => LinearRgba::rgb(9.0, 7.6, 5.0),
            Lamp::Tail if d.body.braking => LinearRgba::rgb(7.0, 0.25, 0.1),
            Lamp::Tail if lit => LinearRgba::rgb(1.3, 0.05, 0.02),
            _ => LinearRgba::BLACK,
        };
        if materials.get(&lens.0).is_some_and(|m| m.emissive != glow)
            && let Some(m) = materials.get_mut(&lens.0)
        {
            m.emissive = glow;
        }
    }
    for (on, mut seen) in &mut throws {
        let lit = of(on).is_some_and(|d| d.lamps(sun));
        seen.set_if_neq(if lit { Visibility::Inherited } else { Visibility::Hidden });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_is_drawn_the_size_it_is() {
        let spec = spec();
        let mesh = chassis(&spec, PAINTS[0]).mesh();
        let points = mesh.attribute(Mesh::ATTRIBUTE_POSITION).unwrap().as_float3().unwrap();
        for (axis, slack) in [(0, 0.03), (2, 0.06)] {
            for sign in [-1.0, 1.0] {
                let out = points.iter().map(|p| p[axis] * sign).fold(f32::MIN, f32::max);
                assert!((out - spec.body_half[axis]).abs() < slack, "out to {out} along {axis}");
            }
        }
        let low = points.iter().map(|p| p[1]).fold(f32::MAX, f32::min);
        assert!(low > -spec.body_half.y - 0.12, "down to {low}");
    }
}
