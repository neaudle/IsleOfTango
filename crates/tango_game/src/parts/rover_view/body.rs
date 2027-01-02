// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The rover under Chompy: a ladder frame in work-van teal with a nose on it, a cream bed
//! laid over it, and little wheels tucked under cream mudguards.
//!
//! The base frame has a fixed size. Wheel wells follow the tyres and the
//! rear lights move out to the last frame extension.

use super::casting::Casting;
use super::{Behind, ItemKind, Slot, coat, fittings};
use crate::rest::Settle;
use crate::scene::srgb;
use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use std::f32::consts::{FRAC_PI_2, PI};
use crate::models::model;
use std::sync::LazyLock;
use tango_core::rover::{Rover, RoverSpec};

pub(super) const CREAM: u32 = 0xf1e3c0;
pub(super) const IRON: u32 = 0x343c40;
pub(super) const DARK: u32 = 0x1b2023;
pub(super) const STEEL: u32 = 0x9aa5a3;
pub(super) const OAK: u32 = 0xa9794a;
pub(super) const AMBER: u32 = 0xf39a1f;
pub(super) const BRASS: u32 = 0xc99a4b;

/// How far a headlamp throws, m, and how bright it is.
const THROW: f32 = 42.0;
const LUMENS: f32 = 1_500_000.0;

/// What moves on it.
#[derive(Component)]
pub(super) enum Piece {
    Body,
    Wheel(usize),
    Twin(usize),
    /// The arm a wheel swings on, from the body out to the hub.
    Link(usize),
    /// The spring over it.
    Coil(usize),
    /// The key of a wind-up motor.
    Key,
}

/// What lights up on it.
#[derive(Component, Clone, Copy, PartialEq)]
pub(super) enum Lamp {
    Head,
    Stop,
    Back,
}

#[derive(Component)]
pub(super) struct Throw;

/// The frame it starts with, from the face to the end of the bed, and any linked on behind.
fn chassis(spec: &RoverSpec) -> Casting {
    let mut c = bare(spec);
    for (slot, kind, fitted) in [
        (Slot::Bed, ItemKind::Flatbed, spec.has_bed()),
        (Slot::Frame, ItemKind::LadderFrame, spec.links > 0),
    ] {
        if fitted {
            let (at, turn) = spec.place(slot, kind);
            c.set(fittings::deck(kind, Some(spec)), turn, at * 1000.0);
        }
    }

    if let Some(kind) = spec.rear_bed {
        let (at, turn) = spec.place(Slot::RearBed, kind);
        c.set(fittings::deck(kind, Some(spec)), turn, at * 1000.0);
    }
    c
}

/// The hitch projects beyond the chassis to meet the trailer drawbar.
pub(super) fn hitch(spec: &RoverSpec) -> Casting {
    static HITCH: LazyLock<Casting> = LazyLock::new(|| Casting::read(model!("towball.glb")));
    HITCH.clone().moved(Mat4::from_translation(Vec3::Z * spec.tail()))
}

pub(super) fn bare(spec: &RoverSpec) -> Casting {
    static FRAME: LazyLock<Casting> = LazyLock::new(|| Casting::read(model!("runabout.glb")));
    static LIGHTS: LazyLock<Casting> = LazyLock::new(|| Casting::read(model!("tail-lamps.glb")));
    let mut c = FRAME.clone();
    c.set(LIGHTS.clone(), Quat::IDENTITY, Vec3::Z * spec.tail() * 1000.0);
    let (w, h) = (spec.body_half.x * 1000.0, spec.body_half.y * 1000.0);

    // Dark wells behind the wheels, with a lip, so that they have somewhere to go.
    for (ws, hub) in spec.wheels.iter().zip([0, 1, 2, 3]) {
        let s = ws.attach.x.signum();
        let well = ws.tyre.map_or(0.14, |t| t.radius) * 1000.0 + 20.0;
        let y = -(tango_core::rover::Ride::Stock.strut() - spec.mass * 9.81 / spec.wheels.len() as f32 / spec.spring) * 1000.0;
        let arch = |r: f32| std::array::from_fn::<[f32; 2], 11, _>(|k| {
            let a = PI * k as f32 / 10.0;
            [r * a.cos(), (y + r * a.sin()).min(h * 0.44)]
        });
        let z = ws.attach.z * 1000.0;
        for (rgb, r, out) in [(CREAM, well + 9.0, 0.0), (DARK, well, 2.0)] {
            c.prism(rgb, [s * (w - 6.0 + out), 0.0, z], Quat::from_rotation_y(FRAC_PI_2), 8.0, &arch(r));
        }
        // A shallow folded guard over each inset casing. Leave the side
        // open so the front wheels can swing out past it at full lock.
        if ws.attach.x.abs() - ws.half() < spec.body_half.x {
            let guard = [[-117., 51.], [-86., 72.], [86., 72.], [117., 51.],
                         [117., 64.], [88., 86.], [-88., 86.], [-117., 64.]];
            let turn = Quat::from_rotation_y(FRAC_PI_2);
            for i in 0..3 {
                let section = [guard[i], guard[i + 1], guard[6 - i], guard[7 - i]];
                c.prism(CREAM, [s * 220., 0., z], turn, 60., &section);
            }
            c.boss(AMBER, [s * 251., 79., z - 66.], Vec3::X, 6., 3.);
        }
        // What each arm hangs on.
        let back = if hub < 2 { 1.0 } else { -1.0 };
        c.boss(STEEL, [s * (w - 4.0), pivot(spec, hub).y * 1000.0, z + back * 118.0], Vec3::X, 17.0, 34.0);
    }

    c
}

/// Where a wheel's arm is hung on the body.
pub(super) fn pivot(spec: &RoverSpec, i: usize) -> Vec3 {
    let at = spec.wheels[i].attach;
    let back = if i < 2 { 0.118 } else { -0.118 };
    Vec3::new(at.x.signum() * (spec.body_half.x + 0.004), -spec.body_half.y * 0.45, at.z + back)
}

/// From `a` to `b`, for something a metre long made to stretch down its -Z.
pub(super) fn between(a: Vec3, b: Vec3) -> Transform {
    let to = b - a;
    Transform::from_translation(a).with_rotation(Quat::from_rotation_arc(Vec3::NEG_Z, to.normalize_or(Vec3::NEG_Z))).with_scale(Vec3::new(1.0, 1.0, to.length()))
}

impl Piece {
    /// Where it is, in the rover's own frame.
    pub(super) fn pose(&self, r: &Rover) -> Transform {
        let spec = &r.spec;
        let hub = |i: usize| {
            // Up against the stop, the tyre has gone as far as it can.
            let mut at = r.hub_local(i);
            at.y = at.y.min(spec.wheels[i].attach.y);
            at
        };
        let mut pose = self.assembled(spec, hub, r.tightness());
        if let Piece::Wheel(i) | Piece::Twin(i) = *self {
            let w = &r.wheels[i];
            pose.rotation = Quat::from_rotation_y(-w.steer) * Quat::from_rotation_x(-w.angle);
        }
        pose
    }

    pub(super) fn service(&self, spec: &RoverSpec) -> Transform {
        self.assembled(spec, |i| spec.wheels[i].attach - Vec3::Y * (spec.ride.strut() - 0.04), 0.)
    }

    fn assembled(&self, spec: &RoverSpec, hub: impl Fn(usize) -> Vec3, tightness: f32) -> Transform {
        let inside = |i: usize| hub(i) - Vec3::X * spec.wheels[i].attach.x.signum() * (spec.wheels[i].half() + 0.006);
        match *self {
            Piece::Body => Transform::IDENTITY,
            Piece::Wheel(i) | Piece::Twin(i) => {
                let offset = spec.wheels[i].casing_offset(matches!(self, Piece::Twin(_)));
                Transform::from_translation(hub(i) + Vec3::X * offset)
            }
            Piece::Link(i) => between(pivot(spec, i), inside(i)),
            Piece::Coil(i) => {
                let at = spec.wheels[i].attach;
                between(Vec3::new(at.x.signum() * (spec.body_half.x + 0.006), spec.body_half.y * 0.36, at.z), inside(i))
            }
            Piece::Key => fittings::turned(spec, tightness),
        }
    }
}

pub(super) fn fitted_gear(spec: &RoverSpec, there: impl Fn(Slot) -> Option<ItemKind>) -> Vec<(Casting, Piece)> {
    let mut gear = running_gear(spec, |i| {
        let (fit, side) = (&spec.wheels[i], spec.wheels[i].attach.x.signum());
        there(Slot::Wheel(i as u8)).map_or_else(|| fittings::hub(side), |kind| fittings::wheel(kind, fit.radius(), fit.casing_half(), side))
    });
    for (i, fit) in spec.wheels.iter().enumerate() {
        if fit.twin && let Some(kind) = there(Slot::Twin(i as u8)) {
            gear.push((fittings::wheel(kind, fit.radius(), fit.casing_half(), fit.attach.x.signum()), Piece::Twin(i)));
        }
    }
    gear
}

/// Its wheels, with the arm each is on and the spring over that.
pub(super) fn running_gear(spec: &RoverSpec, wheel: impl Fn(usize) -> Casting) -> Vec<(Casting, Piece)> {
    let one = |i: usize| {
        // Both of these are a metre long, to be drawn as long as they are.
        let mut link = Casting::default();
        link.case(IRON, [0.0, 0.0, -500.0], [20.0, 26.0, 1000.0], 5.0);
        let mut coil = Casting::default();
        coil.case(STEEL, [0.0, 0.0, -500.0], [9.0, 9.0, 1000.0], 2.0);
        for k in 0..7 {
            coil.boss(AMBER, [0.0, 0.0, -150.0 - 110.0 * k as f32], Vec3::Z, 15.0, 48.0);
        }
        [(wheel(i), Piece::Wheel(i)), (link, Piece::Link(i)), (coil, Piece::Coil(i))]
    };
    (0..spec.wheels.len()).flat_map(one).collect()
}

/// A glass with a light behind it.
#[allow(clippy::too_many_arguments)]
pub(super) fn lamp(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, root: Entity, colour: u32, lamp: Lamp, mesh: Mesh, at: Vec3) -> Entity {
    let glass = materials.add(StandardMaterial { base_color: srgb(colour), perceptual_roughness: 0.25, ..default() });
    commands.spawn((Mesh3d(meshes.add(mesh)), MeshMaterial3d(glass), Transform::from_translation(at), lamp, NotShadowCaster, ChildOf(root))).id()
}

pub(super) fn build(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, coats: &mut Assets<coat::Coated>, root: Entity, spec: &RoverSpec, on: &[(Slot, ItemKind)]) {
    let there = |slot: Slot| on.iter().find(|(s, _)| *s == slot).map(|(_, kind)| *kind);
    let motor = there(Slot::Motor);
    let mut whole = chassis(spec);
    whole.join(hitch(spec));
    if let Some(kind) = motor {
        let (at, turn) = spec.place(Slot::Motor, kind);
        whole.set(fittings::motor(kind), turn, at * 1000.0);
    }
    whole.set(fittings::bolted(spec), Quat::IDENTITY, Vec3::ZERO);
    let gear = fitted_gear(spec, there);
    let key = (motor == Some(ItemKind::Clockwork)).then(|| (fittings::key(), Piece::Key));
    for (casting, piece) in std::iter::once((whole, Piece::Body)).chain(gear).chain(key) {
        let chassis = matches!(piece, Piece::Body);
        let part = commands.spawn((Mesh3d(meshes.add(casting.mesh())), coat::finish(coats, 0.62, 0.05), coat::Takes(0), Transform::IDENTITY, piece, ChildOf(root))).id();
        if chassis {
            commands.spawn((crate::models::model!("gull.glb"), Transform::from_xyz(0.0, 0.016, spec.tail()), ChildOf(part)));
        }
    }

    super::jets::build(commands, meshes, materials, root, spec);
    super::legs::build(commands, meshes, coats, root, spec);

    let mut lamp = |colour: u32, kind: Lamp, mesh: Mesh, at: Vec3| _ = lamp(commands, meshes, materials, root, colour, kind, mesh, at);
    let (l, tail) = (spec.tail_of(0), spec.tail());
    let disc = |r: f32| Mesh::from(Cylinder::new(r, 0.006)).rotated_by(Quat::from_rotation_x(FRAC_PI_2));
    let block = |x: f32, y: f32| Mesh::from(Cuboid::new(x, y, 0.006));
    for s in [-1.0, 1.0] {
        lamp(0xfff3d2, Lamp::Head, disc(0.033), Vec3::new(s * 0.122, 0.008, -l - 0.019));
        lamp(0xb3241a, Lamp::Stop, block(0.040, 0.026), Vec3::new(s * 0.148, 0.018, tail + 0.009));
        lamp(0xe9e6da, Lamp::Back, block(0.040, 0.014), Vec3::new(s * 0.148, -0.008, tail + 0.009));
    }
    // Toed out a little and dipped, to light the verges as well as the road.
    // One of them throws shadows of what is in the way; two would cost twice.
    for s in [-1.0, 1.0] {
        commands.spawn((
            Throw,
            SpotLight { color: Color::srgb(1.0, 0.9, 0.72), intensity: 0.0, range: THROW, inner_angle: 0.16, outer_angle: 0.55, shadows_enabled: s > 0.0, ..default() },
            Transform::from_xyz(s * 0.122, 0.008, -l - 0.04).looking_to(Vec3::new(s * 0.07, -0.10, -1.0), Vec3::Y),
            ChildOf(root),
        ));
    }
}

pub(super) fn shine(
    play: Res<crate::Play>,
    lamps: Query<(&Lamp, &MeshMaterial3d<StandardMaterial>, Has<Behind>)>,
    mut throws: Query<&mut SpotLight, With<Throw>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let game = &play.game;
    let (head, back) = game.rover.lamps(game.light());
    // The trailer's are the rover's, down the cable.
    let plugged = game.trailer.as_ref().is_some_and(|t| t.hitched);
    for (lamp, handle, behind) in &lamps {
        let glow = match lamp {
            _ if behind && !plugged => LinearRgba::BLACK,
            Lamp::Head if head => LinearRgba::rgb(9.0, 7.6, 5.0),
            Lamp::Stop if game.rover.braking => LinearRgba::rgb(7.0, 0.25, 0.1),
            Lamp::Stop if head => LinearRgba::rgb(1.3, 0.05, 0.02),
            Lamp::Back if back => LinearRgba::rgb(4.0, 3.9, 3.5),
            _ => LinearRgba::BLACK,
        };
        if materials.get(&handle.0).is_some_and(|m| m.emissive != glow)
            && let Some(m) = materials.get_mut(&handle.0)
        {
            m.emissive = glow;
        }
    }
    let lumens = if head { LUMENS } else { 0.0 };
    for mut light in &mut throws {
        if light.intensity != lumens {
            light.intensity = lumens;
        }
    }
}

pub(super) fn sync(play: Res<crate::Play>, mut pieces: Query<(&mut Transform, &Piece), Without<Behind>>) {
    for (mut at, piece) in &mut pieces {
        let pose = match &play.workshop {
            Some(bench) => piece.service(&bench.view.spec),
            None => piece.pose(&play.game.rover),
        };
        at.settle(pose);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tango_core::world::{Surface, World as Island};

    #[test]
    fn the_wheels_drawn_stand_on_the_road_and_the_arms_reach_them() {
        let island = Island::bench(Surface::Asphalt, 0.0, 0.0);
        let mut game = tango_core::game::Game::in_world(island.into(), Vec2::splat(1000.0), 0.0);
        game.items.push(tango_core::cargo::Item::on_ground(ItemKind::LadderFrame, &game.world, 990.0, 990.0, 0.0));
        game.fit(game.items.len() - 1);
        for _ in 0..2 {
            game.items.push(tango_core::cargo::Item::on_ground(ItemKind::BushWheel, &game.world, 990.0, 990.0, 0.0));
            assert_eq!(game.fit(game.items.len() - 1), None);
        }
        for _ in 0..90 {
            game.tick(&Default::default(), 1.0 / 60.0);
        }
        let r = &game.rover;
        assert_eq!(r.wheels.len(), 6);
        for i in 0..6 {
            let hub = r.pos + r.rot * Piece::Wheel(i).pose(r).translation;
            let road = game.world.height(hub.x, hub.z);
            assert!((hub.y - road - r.spec.wheels[i].radius()).abs() < 0.01, "wheel {i} is {} off", hub.y - road);
            let link = Piece::Link(i).pose(r);
            let end = link.transform_point(Vec3::NEG_Z);
            assert!(end.distance(Piece::Wheel(i).pose(r).translation) < r.spec.wheels[i].half() + 0.02);
        }
    }

    #[test]
    fn frame_export_keeps_the_camera_clear_and_the_loop_at_contact_height() {
        let spec = RoverSpec::runabout();
        let frame = Casting::read(model!("runabout.glb"));
        assert!(frame.colors.iter().any(|c| *c != frame.colors[0]), "lost the material colours");
        let lens = spec.lens();
        let front = frame.points.iter().map(|p| p[2]).fold(f32::MAX, f32::min);
        assert!((0.0..0.005).contains(&(front - lens.z)), "lens at {lens}, nose at {front}");
        for side in [-1.0, 1.0] {
            let end = Vec3::new(side * spec.body_half.x * 0.83, -spec.body_half.y - tango_core::cargo::LOOP, -spec.tail_of(0));
            assert!(frame.points.iter().any(|p| Vec3::from(*p).distance(end) < 0.01), "missing bumper loop near {end}");
        }
    }

    #[test]
    fn nothing_of_the_body_hangs_below_what_the_physics_knows() {
        for spec in [RoverSpec::runabout(), RoverSpec::fitted([]), RoverSpec::with([ItemKind::LadderFrame])] {
            let mesh = chassis(&spec).mesh();
            let points = mesh.attribute(Mesh::ATTRIBUTE_POSITION).unwrap().as_float3().unwrap();
            let low = points.iter().map(|p| p[1]).fold(f32::MAX, f32::min);
            let most = |axis: usize| points.iter().map(|p| p[axis]).fold(f32::MIN, f32::max);
            let (high, back) = (most(1), most(2));
            assert!(low > -spec.body_half.y - tango_core::cargo::LOOP - 0.03, "down to {low}");
            assert!((high - spec.body_half.y - spec.rails).abs() < 0.005, "the rails come up to {high}");
            assert!((0.0..0.06).contains(&(back - spec.tail())), "the back is at {back}");
        }
    }
}
