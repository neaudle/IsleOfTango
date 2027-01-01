// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The engine for a small boat: a square green cowl somebody has painted to match, a long
//! leg with the screw at the bottom of it, and a tiller out over the front. The screw
//! only turns while it is in the water on the back of one.

use super::*;

pub struct View;

/// Each part turns about its own Blender origin.
#[derive(Clone, Copy)]
enum Motion {
    Level,
    Spin,
}

#[derive(Component)]
struct Moving(usize, Motion);

/// Turns a second, flat out.
const TURNS: f32 = 7.0;

impl Drawn for View {
    fn build(commands: &mut Commands, _: &mut Assets<Mesh>, _: &mut Assets<StandardMaterial>, root: Entity, thing: &Thing) {
        commands.entity(root).insert(crate::models::model!("outboard.glb"));
        for (model, pivot, motion) in [
            (crate::models::model!("clamps.glb"), tango_core::boats::ENGINE_PIVOT, Motion::Level),
            (crate::models::model!("tiller.glb"), tango_core::boats::TILLER_PIVOT, Motion::Level),
            (crate::models::model!("propeller.glb"), Vec3::new(0.0, -0.125, 0.42), Motion::Spin),
        ] {
            commands.spawn((model, Moving(thing.index, motion), Transform::from_translation(pivot), Visibility::Inherited, ChildOf(root)));
        }
    }

    fn plugin(app: &mut App) {
        app.add_systems(Update, turn.in_set(crate::Stage::Show));
    }
}

fn turn(play: Res<crate::Play>, mut parts: Query<(&Moving, &mut Transform)>) {
    for (part, mut at) in &mut parts {
        let boat = play.game.boats.all.iter().find(|b| b.engine == Some(part.0));
        let rotation = match part.1 {
            // Local X points across the stern, opposite the boat's X.
            // Keep the jaws on the wood and the grip pointing into the boat.
            Motion::Level => boat.map_or(Quat::IDENTITY, |b| Quat::from_rotation_x(-b.engine_tilt())),
            Motion::Spin => {
                let Some(b) = boat.filter(|b| b.dipped > 0.5) else { continue };
                let t = (play.game.clock / tango_core::game::TIME_RATE % 600.0) as f32;
                Quat::from_rotation_y(t * TURNS * std::f32::consts::TAU * if b.dipped >= 1.0 { 1.0 } else { 0.5 })
            }
        };
        if at.rotation != rotation {
            at.rotation = rotation;
        }
    }
}
