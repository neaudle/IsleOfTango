// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Where there is a board off a house (`tango_core::siding`): the tarred paper that
//! was behind it, the laths it was nailed to and what is left of it round the nails.
//! The board itself is a loose thing like any other, and draws itself wherever it
//! is, down in the grass or up in the hole.

use crate::scene::srgb;
use crate::village::Bag;
use bevy::prelude::*;
use std::collections::HashMap;
use tango_core::siding::BOARD;

pub fn plugin(app: &mut App) {
    app.init_resource::<Holes>().add_systems(Startup, setup).add_systems(Update, holes.in_set(crate::Stage::Surroundings));
}

/// What is drawn, by which bay it is.
#[derive(Resource, Default)]
struct Holes {
    paints: Vec<Handle<StandardMaterial>>,
    drawn: HashMap<usize, Entity>,
}

const TAR: usize = 0;
const LATH: usize = 1;
const RAW: usize = 2;
const NAIL: usize = 3;

fn setup(mut holes: ResMut<Holes>, mut materials: ResMut<Assets<StandardMaterial>>) {
    let mut flat = |hex: u32| materials.add(StandardMaterial { base_color: srgb(hex), perceptual_roughness: 1.0, reflectance: 0.1, ..default() });
    holes.paints = vec![flat(0x1f1d1c), flat(0x6e5b45), flat(0xc9a878), flat(0x4b3a30)];
}

fn holes(mut commands: Commands, play: Res<crate::Play>, mut holes: ResMut<Holes>, mut meshes: ResMut<Assets<Mesh>>) {
    let siding = &play.game.siding;
    let Holes { paints, drawn } = &mut *holes;
    drawn.retain(|bay, root| {
        let there = siding.gaps.iter().any(|g| g.bay == *bay);
        if !there {
            commands.entity(*root).despawn();
        }
        there
    });
    // It is still there behind whatever has been nailed over it.
    for gap in &siding.gaps {
        if drawn.contains_key(&gap.bay) {
            continue;
        }
        let bay = &siding.bays[gap.bay];
        let r = |salt: u32| play.game.world.scatter((bay.put.at.x * 10.0) as i32, (bay.put.at.z * 10.0) as i32, 1620 + salt);
        // Up out of the wall, along the board and across it: the board's own frame, down on the wall.
        let on_wall = bay.put.at - bay.out * (BOARD.y + 0.006);
        let root = commands.spawn((Transform::from_translation(on_wall).with_rotation(bay.put.lie), Visibility::Visible)).id();
        let mut bag = Bag::default();
        let v = Vec3::new;
        bag.block(&paints[TAR], v(BOARD.x * 2.0 - 0.01, 0.007, BOARD.z * 2.0), Vec3::ZERO);
        for (k, z) in [-0.38, 0.02, 0.4].into_iter().enumerate() {
            bag.block(&paints[LATH], v(BOARD.x * 2.0 - 0.01, 0.0095, 0.05), v(0.0, 0.0, z + 0.05 * (r(k as u32) - 0.5)));
        }
        for (k, (x, end)) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)].into_iter().enumerate() {
            // It did not come away clean.
            let (long, wide) = (0.03 + 0.12 * r(10 + k as u32), 0.03 + 0.06 * r(20 + k as u32));
            let at = v(x * (BOARD.x - wide * 0.5 - 0.004), 0.0, end * (BOARD.z - long * 0.5));
            bag.turned(&paints[RAW], v(wide, 0.0105, long), Transform::from_translation(at).with_rotation(Quat::from_rotation_y(0.25 * (r(30 + k as u32) - 0.5))));
            bag.block(&paints[NAIL], v(0.014, 0.012, 0.014), v(x * BOARD.x * 0.55, 0.0, end * (BOARD.z - 0.05)));
        }
        bag.spawn(&mut commands, &mut meshes, root);
        drawn.insert(gap.bay, root);
    }
}
