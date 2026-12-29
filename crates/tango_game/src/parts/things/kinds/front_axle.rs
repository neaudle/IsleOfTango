// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! An axle off the rover, front or back: its two wheels drawn in close on a
//! cross member, with the wishbones and springs folded over it. The front one
//! has the steering rod across behind. On the frame it is drawn as part of
//! the rover (`chassis_view.rs`).

use super::*;
use std::f32::consts::{FRAC_PI_2, TAU};

pub struct View;

const LUGS: usize = 14;

impl Drawn for View {
    fn build(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, root: Entity, thing: &Thing) {
        pair(commands, meshes, materials, root, thing, true);
    }
}

pub fn pair(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, root: Entity, thing: &Thing, steers: bool) {
    let r = thing.half.y;
    let mut metal = |hex: u32, rough: f32, metallic: f32| materials.add(StandardMaterial { base_color: srgb(hex), perceptual_roughness: rough, metallic, ..default() });
    let (frame, steel, spring) = (metal(0x4b5340, 0.75, 0.3), metal(0x2b2d30, 0.5, 0.6), metal(0xd9a520, 0.5, 0.2));
    let rubber = paint(materials, 0x1b1b1d, 0.95);
    let cream = paint(materials, 0xcfc5ab, 0.75);
    let across = Quat::from_rotation_z(FRAC_PI_2);
    let tyre = crate::tyre_view::casing(r, 0.0);
    for sx in [-1.0, 1.0] {
        let hub = Transform::from_xyz(sx * (thing.half.x - 0.041), 0.0, 0.0);
        part(commands, meshes, root, tyre.clone(), rubber.clone(), hub);
        for k in 0..LUGS {
            let lug = crate::tyre_view::tread(TAU * k as f32 / LUGS as f32, r, 0.0);
            part(commands, meshes, root, block(0.074, 0.012, 0.024), rubber.clone(), hub * lug);
        }
        part(commands, meshes, root, Mesh::from(Cylinder::new(r * 0.5, 0.076)), cream.clone(), hub.with_rotation(across));
        for k in 0..3 {
            let a = TAU * k as f32 / 3.0 + 0.2;
            part(commands, meshes, root, block(0.012, 0.03, 0.03), frame.clone(), Transform::from_xyz(hub.translation.x + sx * 0.036, a.cos() * r * 0.3, a.sin() * r * 0.3).with_rotation(Quat::from_rotation_x(a)));
        }
        // The spring stands up inside the wheel.
        let x = sx * 0.062;
        let lean = Quat::from_rotation_z(sx * 0.35);
        part(commands, meshes, root, Mesh::from(Cylinder::new(0.006, 0.1)), steel.clone(), Transform::from_xyz(x, 0.035, 0.03).with_rotation(lean));
        for k in 0..5 {
            let along = lean * Vec3::Y * (k as f32 - 2.0) * 0.015;
            part(commands, meshes, root, Mesh::from(Cylinder::new(0.017, 0.006)), spring.clone(), Transform::from_translation(Vec3::new(x, 0.035, 0.03) + along).with_rotation(lean));
        }
        for z in [-0.034, 0.034] {
            part(commands, meshes, root, block(0.09, 0.014, 0.016), frame.clone(), Transform::from_xyz(sx * 0.05, -0.024, z));
        }
    }
    part(commands, meshes, root, block(0.09, 0.05, 0.09), frame, Transform::from_xyz(0.0, -0.012, 0.0));
    if steers {
        part(commands, meshes, root, Mesh::from(Cylinder::new(0.0055, 0.17)), steel.clone(), Transform::from_xyz(0.0, 0.004, 0.062).with_rotation(across));
        part(commands, meshes, root, block(0.06, 0.012, 0.012), steel, Transform::from_xyz(0.0, 0.004, 0.062));
    }
}
