// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! An old six-wheeled carrier where it stopped (`tango_core/src/island/hulks.rs`):
//! sunk to its axles on tyres gone flat, paint bleached and coming off, and the
//! hatch down on the side its cells came out of.

use crate::scene::{paint, part};
use bevy::prelude::*;
use std::f32::consts::{FRAC_PI_2, PI};
use tango_core::world::{Obstacle, World};

/// What is left of the orange, by which one it is.
const FADED: [u32; 3] = [0xc9713f, 0xbd7d55, 0xb8623a];
const PRIMER: u32 = 0xb9ab8e;
const RUST: u32 = 0x74402a;
const DARK: u32 = 0x24282a;
const RUBBER: u32 = 0x33342f;
const MOSS: u32 = 0x66753c;

pub fn build(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, world: &World, root: Entity, ob: &Obstacle) {
    let v = Vec3::new;
    let h = ob.half;
    let which = ob.tint as usize;
    // Its deck is level with the top of the box the rover meets. It lies along
    // the ground there, and has settled at one corner.
    let at = |x: f32, z: f32| {
        let p = ob.centre + ob.dir_to_world(v(x, 0.0, z));
        world.height(p.x, p.z) - ob.centre.y
    };
    let pitch = ((at(0.0, -h.z) - at(0.0, h.z)) / (h.z * 2.0)).atan();
    let roll = ((at(h.x, 0.0) - at(-h.x, 0.0)) / (h.x * 2.0)).atan();
    let settled = Quat::from_rotation_x(pitch) * Quat::from_rotation_z(roll + [0.05, -0.04, 0.03][which % 3]);
    let body = commands.spawn((Transform::from_xyz(0.0, at(0.0, 0.0), 0.0).with_rotation(settled), Visibility::Inherited, ChildOf(root))).id();
    let [orange, primer, rust, dark, rubber, moss] = [FADED[which % 3], PRIMER, RUST, DARK, RUBBER, MOSS].map(|hex| paint(materials, hex, 0.92));
    let mut block = |paint: &Handle<StandardMaterial>, size: Vec3, at: Vec3, turn: Quat| {
        part(commands, meshes, body, Mesh::from(Cuboid::new(size.x, size.y, size.z)), paint.clone(), Transform::from_translation(at).with_rotation(turn));
    };
    let flat = Quat::IDENTITY;
    // The frame, and a slab-sided hull on it, cut away under the nose.
    block(&dark, v(0.62, 0.14, 2.2), v(0.0, 0.2, 0.0), flat);
    block(&orange, v(0.8, 0.34, 1.5), v(0.0, 0.42, 0.34), flat);
    block(&primer, v(0.82, 0.07, 1.52), v(0.0, 0.62, 0.34), flat);
    block(&orange, v(0.78, 0.36, 0.5), v(0.0, 0.40, -0.68), Quat::from_rotation_x(0.16));
    // A flat eye of a window, blind now, and one lamp left of the two.
    block(&dark, v(0.58, 0.13, 0.03), v(0.0, 0.47, -0.95), Quat::from_rotation_x(0.16));
    block(&primer, v(0.1, 0.1, 0.05), v(-0.28, 0.29, -0.96), flat);
    block(&rust, v(0.1, 0.1, 0.02), v(0.28, 0.29, -0.94), flat);
    // The bay the cells were in, two empty cradles in it, and its hatch let down.
    block(&dark, v(0.03, 0.25, 0.62), v(0.395, 0.42, 0.2), flat);
    for z in [0.05, 0.35] {
        block(&rust, v(0.05, 0.03, 0.2), v(0.41, 0.33, z), flat);
        block(&primer, v(0.02, 0.18, 0.02), v(0.415, 0.42, z + 0.12), flat);
    }
    block(&orange, v(0.34, 0.025, 0.6), v(0.55, 0.24, 0.2), Quat::from_rotation_z(-0.45));
    block(&rust, v(0.2, 0.028, 0.18), v(0.56, 0.243, 0.34), Quat::from_rotation_z(-0.45));
    // Where the paint has let go, and what has moved in on the lid.
    for (k, (size, at)) in [(v(0.012, 0.2, 0.34), v(-0.402, 0.38, 0.7)), (v(0.012, 0.12, 0.5), v(-0.402, 0.3, 0.05)), (v(0.012, 0.16, 0.24), v(0.402, 0.36, 0.86)), (v(0.4, 0.1, 0.012), v(0.1, 0.36, 1.094))].into_iter().enumerate() {
        block(if k % 2 == 0 { &rust } else { &primer }, size, at, flat);
    }
    for (x, z, long) in [(-0.2, 0.8, 0.42), (0.12, 0.6, 0.3), (-0.1, 0.1, 0.24)] {
        block(&moss, v(long, 0.035, long * 0.8), v(x, 0.665, z), Quat::from_rotation_y(x * 7.0));
    }
    // The bed's rails, one stove in.
    for (x, lean) in [(-0.38, 0.0), (0.38, -0.35)] {
        for z in [-0.3, 0.3, 0.95] {
            block(&rust, v(0.03, 0.16, 0.03), v(x, 0.72, z), Quat::from_rotation_z(lean));
        }
        block(&rust, v(0.03, 0.03, 1.3), v(x + lean * -0.08, 0.8, 0.33), Quat::from_rotation_z(lean));
    }
    // Six fat tyres, flat, and one of them gone.
    for (k, z) in [-0.8, -0.34, 0.82].into_iter().enumerate() {
        for side in [-1.0, 1.0] {
            let gone = k == which % 3 && side < 0.0;
            let turn = Quat::from_rotation_z(FRAC_PI_2);
            if !gone {
                let tyre = Transform::from_xyz(side * 0.44, 0.15, z).with_rotation(turn).with_scale(v(0.84, 1.0, 1.08));
                part(commands, meshes, body, Mesh::from(Cylinder::new(0.23, 0.2)), rubber.clone(), tyre);
            }
            let hub = Transform::from_xyz(side * if gone { 0.4 } else { 0.545 }, 0.18, z).with_rotation(turn * Quat::from_rotation_y(PI * 0.2));
            part(commands, meshes, body, Mesh::from(Cylinder::new(0.1, 0.03)), rust.clone(), hub);
        }
    }
}
