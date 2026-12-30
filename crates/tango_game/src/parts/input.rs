// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use crate::{CamMode, Play, Stage, chomp, harness};
use bevy::prelude::*;

pub fn plugin(app: &mut App) {
    app.add_systems(Update, hands.in_set(Stage::Input));
}

pub fn hands(
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    time: Res<Time>,
    target: Res<harness::Target>,
    mut play: ResMut<Play>,
) {
    let play = &mut *play;
    play.frame_dt = time.delta_secs();
    if !target.windowless {
        if keys.just_pressed(KeyCode::Escape) {
            play.paused = !play.paused;
        }
        if keys.just_pressed(KeyCode::KeyN) {
            play.toggle_cinema();
        }
        if play.cam == CamMode::Cinema && let Some(cinema) = &mut play.cinema {
            let way = i32::from(keys.just_pressed(KeyCode::KeyD)) - i32::from(keys.just_pressed(KeyCode::KeyA));
            if way != 0 {
                cinema.step_channel(&play.game, way);
            }
            if keys.just_pressed(KeyCode::KeyW) {
                cinema.release();
            }
        }
    }
    chomp::look(play);
    if play.at_the_wheel() && play.chomping() {
        chomp::hands(play, mouse.just_pressed(MouseButton::Left), mouse.pressed(MouseButton::Left), play.frame_dt);
    }
}
