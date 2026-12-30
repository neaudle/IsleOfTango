// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The posts of the garden fences (`tango_core::fences`). The boards between
//! them are loose things that happen to be nailed up, and draw themselves.

use crate::village::{Bag, Kit};
use bevy::prelude::*;
use std::collections::BTreeMap;
use tango_core::world::Look;

/// Cut from whatever was longest.
const TIMBER: [u32; 3] = [0x8d8271, 0x7f7565, 0x9a8e79];

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, setup);
}

fn setup(mut commands: Commands, play: Res<crate::Play>, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>) {
    let world = &play.game.world;
    let mut kit = Kit::default();
    let wood = TIMBER.map(|hex| kit.flat(&mut materials, hex));
    // One mesh to a neighbourhood, so that those far off can be left out.
    let mut bags: BTreeMap<(i32, i32), (Vec3, Bag)> = BTreeMap::new();
    for ob in world.obstacles.iter().filter(|o| o.look == Look::Paling) {
        let square = ((ob.centre.x / 24.0) as i32, (ob.centre.z / 24.0) as i32);
        let (origin, bag) = bags.entry(square).or_insert_with(|| (ob.centre, Bag::default()));
        let r = |salt: u32| world.scatter((ob.centre.x * 10.0) as i32, (ob.centre.z * 10.0) as i32, 1510 + salt) - 0.5;
        // Not one of them was ever quite plumb, or cut to the same length.
        let lie = Transform::from_translation(ob.centre - *origin + Vec3::Y * 0.04 * r(1))
            .with_rotation(Quat::from_rotation_y(ob.yaw + 0.3 * r(2)) * Quat::from_rotation_z(0.05 * r(3)) * Quat::from_rotation_x(0.05 * r(4)));
        bag.turned(&wood[ob.tint as usize % 3], ob.half * 2.0, lie);
    }
    for (origin, bag) in bags.into_values() {
        let root = commands.spawn((Transform::from_translation(origin), Visibility::Visible)).id();
        bag.spawn(&mut commands, &mut meshes, root);
    }
}
