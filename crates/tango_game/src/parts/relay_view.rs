// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The relay box on the rover's tail, up where it can be seen from behind. A
//! lamp burns over each relay that has pulled in.

use crate::Play;
use crate::rover_view::{RoverBody, set_glow};
use bevy::prelude::*;
use tango_core::kit::Fitting;

pub fn plugin(app: &mut App) {
    app.add_systems(Update, (hang, burn).chain().in_set(crate::Stage::Show));
}

/// Where it hangs, and the glass of its lamps.
#[derive(Component)]
struct RelayBox {
    at: Vec3,
    lamps: [Handle<StandardMaterial>; 2],
}

fn hang(
    mut commands: Commands,
    play: Res<Play>,
    body: Query<Entity, With<RoverBody>>,
    there: Query<(Entity, &RelayBox)>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let spec = &play.game.rover.spec;
    let at = spec.relays.then(|| Fitting::Relays.room(spec).0);
    if there.iter().map(|(_, b)| b.at).next() == at {
        return;
    }
    for (old, _) in &there {
        commands.entity(old).despawn();
    }
    let (Some(at), Ok(body)) = (at, body.single()) else { return };
    // Its back to the tail, and its lamps up.
    let facing = Transform::from_translation(at).with_rotation(Quat::from_rotation_x(std::f32::consts::FRAC_PI_2));
    let root = commands.spawn((ChildOf(body), facing, Visibility::Inherited)).id();
    let lamps = crate::things::relay_case(&mut commands, &mut meshes, &mut materials, root);
    commands.entity(root).insert(RelayBox { at, lamps });
}

fn burn(play: Res<Play>, there: Query<&RelayBox>, mut materials: ResMut<Assets<StandardMaterial>>) {
    for hung in &there {
        for (lamp, relay) in hung.lamps.iter().zip(&play.game.panel.relays) {
            set_glow(&mut materials, lamp, relay.shut, LinearRgba::rgb(4.5, 1.5, 0.15));
        }
    }
}
