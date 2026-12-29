// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The trailing axle on its own: two wheels on a beam in what is left of its
//! red paint, the ends of its rails bent where they tore off, and its boards
//! strapped across. Fitted, it is drawn as part of the rover
//! (`chassis_view.rs`).

use super::*;
use std::f32::consts::{FRAC_PI_2, TAU};

pub struct View;

const LUGS: usize = 14;

impl Drawn for View {
    fn build(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, root: Entity, thing: &Thing) {
        let r = thing.half.y;
        let red = materials.add(StandardMaterial { base_color: srgb(crate::rover_view::AXLE_RED), perceptual_roughness: 0.8, metallic: 0.2, ..default() });
        let steel = materials.add(StandardMaterial { base_color: srgb(0x2b2d30), perceptual_roughness: 0.5, metallic: 0.6, ..default() });
        let rubber = paint(materials, 0x1b1b1d, 0.95);
        let cream = paint(materials, 0xcfc5ab, 0.75);
        let strap = paint(materials, 0xc9622f, 0.9);
        let boards = [paint(materials, 0x9a8a6c, 0.95), paint(materials, 0x7f7058, 0.95)];
        let across = Quat::from_rotation_z(FRAC_PI_2);
        let tyre = crate::tyre_view::casing(r, 0.0);
        for sx in [-1.0, 1.0] {
            let hub = Transform::from_xyz(sx * 0.25, 0.0, 0.0);
            part(commands, meshes, root, tyre.clone(), rubber.clone(), hub);
            for k in 0..LUGS {
                let lug = crate::tyre_view::tread(TAU * k as f32 / LUGS as f32, r, 0.0);
                part(commands, meshes, root, block(0.074, 0.012, 0.024), rubber.clone(), hub * lug);
            }
            part(commands, meshes, root, Mesh::from(Cylinder::new(r * 0.5, 0.076)), cream.clone(), hub.with_rotation(across));
            for k in 0..3 {
                let a = TAU * k as f32 / 3.0 + 0.4;
                part(commands, meshes, root, block(0.012, 0.03, 0.03), steel.clone(), Transform::from_xyz(sx * 0.286, a.cos() * r * 0.3, a.sin() * r * 0.3).with_rotation(Quat::from_rotation_x(a)));
            }
            // The rail it hung on, and where it bent.
            let x = sx * 0.07;
            part(commands, meshes, root, block(0.022, 0.036, 0.17), red.clone(), Transform::from_xyz(x, -0.01, 0.02));
            part(commands, meshes, root, block(0.022, 0.034, 0.05), red.clone(), Transform::from_xyz(x + sx * 0.007, -0.002, -0.08).with_rotation(Quat::from_rotation_y(-sx * 0.35) * Quat::from_rotation_x(0.3)));
        }
        part(commands, meshes, root, Mesh::from(Cylinder::new(0.016, 0.42)), steel.clone(), Transform::from_rotation(across));
        part(commands, meshes, root, block(0.2, 0.03, 0.03), red, Transform::from_xyz(0.0, -0.01, 0.09));
        // The boards, stacked over the beam and lashed there.
        for k in 0..4 {
            let at = Transform::from_xyz(0.004 * k as f32 - 0.006, 0.018 + 0.016 * (k / 2) as f32, if k % 2 == 0 { -0.05 } else { 0.05 }).with_rotation(Quat::from_rotation_y([0.03, -0.02, -0.05, 0.02][k]));
            part(commands, meshes, root, block(0.29, 0.015, 0.093), boards[k % 2].clone(), at);
        }
        for x in [-0.09, 0.1] {
            part(commands, meshes, root, block(0.02, 0.004, 0.2), strap.clone(), Transform::from_xyz(x, 0.045, 0.0));
            for z in [-0.1, 0.1] {
                part(commands, meshes, root, block(0.02, 0.06, 0.004), strap.clone(), Transform::from_xyz(x, 0.017, z));
            }
        }
    }
}
