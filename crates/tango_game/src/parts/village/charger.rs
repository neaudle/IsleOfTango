// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Yard rectifier. The station can be approached from any side.
use super::{Bag, Kit, Shape};
use crate::scene::srgb;
use bevy::prelude::*;
use std::f32::consts::FRAC_PI_2;
use tango_core::world::{Look, Obstacle};

#[derive(Component)]
pub(crate) struct Beacon {
    at: Vec2,
    jetty: bool,
}

pub(crate) fn signals(
    play: Res<crate::Play>,
    lamps: Query<(&Beacon, &MeshMaterial3d<StandardMaterial>)>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let game = &play.game;
    for (lamp, handle) in &lamps {
        let live = !lamp.jetty || game.jetty_powered();
        // Charging includes the workshop inside the shed. Only the local
        // station should show current flowing.
        let busy = game.charging_from(lamp.at);
        let (glass, glow) = if !live {
            (0x493732, LinearRgba::BLACK)
        } else if busy {
            (0x36e9ff, LinearRgba::rgb(0.05, 2.6, 5.0))
        } else {
            (0xc8ff5a, LinearRgba::rgb(1.6, 3.2, 0.5))
        };
        if materials.get(&handle.0).is_some_and(|m| m.emissive != glow) {
            let m = materials.get_mut(&handle.0).unwrap();
            m.base_color = srgb(glass);
            m.emissive = glow;
        }
    }
}

// Folded corners and rolled shoulders of the enamel casing. Profiles
// measured from the foot, as (height, half width, corner cut).
fn shell(profile: &[(f32, f32, f32)]) -> Mesh {
    let mut shape = Shape::default();
    let ring = |(y, w, cut): (f32, f32, f32)| {
        let a = w - cut;
        [(a, w), (w, a), (w, -a), (a, -w), (-a, -w), (-w, -a), (-w, a), (-a, w)]
            .map(|(x, z)| Vec3::new(x, y, z))
    };
    let mut prev = ring(profile[0]);
    let mut bottom = prev;
    bottom.reverse();
    shape.face(&bottom, Vec3::X, Vec3::Z, Vec2::ONE);
    for &level in &profile[1..] {
        let next = ring(level);
        for i in 0..8 {
            let j = (i + 1) % 8;
            shape.face(&[prev[i], prev[j], next[j], next[i]], Vec3::X, Vec3::Y, Vec2::ONE);
        }
        prev = next;
    }
    shape.face(&prev, Vec3::X, Vec3::Z, Vec2::ONE);
    shape.mesh()
}

pub(super) fn build(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, kit: &mut Kit, root: Entity, ob: &Obstacle) {
    // The collision box extends below the ground, so measure down
    // from its top to find the mounting surface.
    let root = commands.spawn((
        Transform::from_xyz(0.0, ob.half.y - 1.2, 0.0),
        Visibility::Inherited,
        ChildOf(root),
    )).id();
    let boot = kit.flat(materials, 0x253338);
    let yellow = kit.flat(materials, 0xeda42c);
    let ivory = kit.flat(materials, 0xffedc5);
    let steel = kit.flat(materials, 0x85918a);
    let rust = kit.flat(materials, 0x99552f);
    let mut bag = Bag::default();
    let mut section = |paint, profile: &[_]| bag.add(paint, shell(profile), Transform::IDENTITY);
    section(&steel, &[(-0.16, 0.22, 0.03), (0.052, 0.22, 0.03), (0.068, 0.21, 0.03)]);
    section(&boot, &[(0.067, 0.188, 0.03), (0.19, 0.188, 0.03), (0.22, 0.166, 0.03), (0.62, 0.166, 0.03)]);
    section(&rust, &[(0.158, 0.19, 0.03), (0.177, 0.19, 0.03)]);
    section(&steel, &[(0.518, 0.176, 0.03), (0.544, 0.18, 0.03)]);
    section(&yellow, &[(0.55, 0.181, 0.035), (0.585, 0.21, 0.048), (0.937, 0.21, 0.048), (0.956, 0.196, 0.044)]);
    section(&boot, &[(0.955, 0.201, 0.046), (0.988, 0.201, 0.046)]);
    section(&yellow, &[(1.105, 0.22, 0.05), (1.14, 0.22, 0.05), (1.175, 0.19, 0.04), (1.2, 0.10, 0.02)]);
    let v = Vec3::new;
    for side in 0..4 {
        let turn = Quat::from_rotation_y(side as f32 * FRAC_PI_2);
        let at = |x, y, z| Transform::from_translation(turn * v(x, y, z)).with_rotation(turn);
        // Lamp guard and two screws in the access cover.
        bag.turned(&boot, v(0.016, 0.13, 0.025), at(0.14, 1.045, 0.168));
        for x in [-0.143, 0.143] {
            bag.round(&steel, 0.009, 0.009, at(x, 0.614, 0.211) * Transform::from_rotation(Quat::from_rotation_x(FRAC_PI_2)));
        }
        // Enamel medallion with a heavy lightning flash.
        let disc = at(0.0, 0.762, 0.209) * Transform::from_rotation(Quat::from_rotation_x(FRAC_PI_2));
        bag.add(&boot, Cylinder::new(0.144, 0.009).mesh().resolution(32).build(), disc);
        let mut flash = Shape::default();
        let p = |x, y| v(x, y, 0.216);
        let left = p(-0.088, -0.011);
        let right = p(0.088, 0.018);
        let joint = p(0.02, 0.018);
        flash.face(&[left, joint, p(0.066, 0.111), p(-0.008, 0.111)], Vec3::X, Vec3::Y, Vec2::ONE);
        flash.face(&[left, p(-0.026, -0.011), right, joint], Vec3::X, Vec3::Y, Vec2::ONE);
        flash.face(&[p(-0.067, -0.121), right, p(-0.026, -0.011)], Vec3::X, Vec3::Y, Vec2::ONE);
        bag.add(&ivory, flash.mesh(), at(0.0, 0.762, 0.0));
        if side % 2 == 0 {
            for i in 0..5 {
                bag.turned(&steel, v(0.218, 0.012, 0.035), at(0.0, 0.284 + i as f32 * 0.046, 0.17) * Transform::from_rotation(Quat::from_rotation_x(0.55)));
            }
        } else if side == 3 {
            // Canvas tool roll with four graduated ring spanners.
            bag.turned(&rust, v(0.244, 0.238, 0.017), at(0.0, 0.362, 0.172));
            bag.turned(&yellow, v(0.242, 0.09, 0.026), at(0.0, 0.302, 0.191));
            for i in 0..4 {
                let x = (i as f32 - 1.5) * 0.058;
                let h = 0.115 - i as f32 * 0.017;
                bag.turned(&steel, v(0.015, h, 0.012), at(x, 0.326 + h * 0.5, 0.19));
                let head = at(x, 0.337 + h, 0.19) * Transform::from_rotation(Quat::from_rotation_x(FRAC_PI_2));
                bag.round(&steel, 0.024 - i as f32 * 0.002, 0.014, head);
                bag.round(&boot, 0.013 - i as f32 * 0.001, 0.016, head);
                bag.round(&boot, 0.006, 0.01, at(x, 0.273, 0.204) * Transform::from_rotation(Quat::from_rotation_x(FRAC_PI_2)));
            }
        } else {
            // A heavy insulated lead doubled over a side cleat.
            bag.turned(&yellow, v(0.154, 0.039, 0.052), at(0.0, 0.458, 0.185));
            for layer in 0..2 {
                let point = |i: usize| {
                    let (s, c) = (i as f32 * std::f32::consts::TAU / 24.0).sin_cos();
                    at(0.099 * s, 0.325 + 0.169 * c, 0.18 + 0.024 * layer as f32).translation
                };
                for i in 0..24 {
                    let (a, b) = (point(i), point(i + 1));
                    bag.round(&boot, 0.012, a.distance(b) + 0.005, Transform::from_translation((a + b) * 0.5).with_rotation(Quat::from_rotation_arc(Vec3::Y, (b - a).normalize())));
                }
            }
            bag.turned(&rust, v(0.05, 0.052, 0.025), at(0.0, 0.48, 0.207));
        }
    }
    bag.spawn(commands, meshes, root);
    commands.spawn((
        Beacon { at: ob.centre.xz(), jetty: ob.look == Look::JettyCharger },
        Mesh3d(meshes.add(shell(&[(0.987, 0.183, 0.053), (1.106, 0.183, 0.053)]))),
        MeshMaterial3d(materials.add(StandardMaterial { base_color: srgb(0x493732), ..default() })),
        Transform::IDENTITY, ChildOf(root),
    ));
}
