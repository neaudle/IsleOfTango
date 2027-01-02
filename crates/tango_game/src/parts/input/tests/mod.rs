// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Real keys and buttons through the real systems. Each file is one thing the
//! hands do, and what they share is here.

mod air;
mod arm;
mod keeping;
mod wheel;

use super::*;
pub(crate) use crate::pad::Raw;

/// The real systems with nobody's window: keys in, rover out.
pub(crate) fn desk() -> App {
    desk_with(Play::fresh())
}

pub(crate) fn desk_with(mut play: Play) -> App {
    let mut app = App::new();
    play.fixed_dt = Some(1.0 / 60.0);
    let rig = Rig::behind(&play.game.rover);
    app.init_resource::<Time>()
        .init_resource::<ButtonInput<KeyCode>>()
        .init_resource::<ButtonInput<MouseButton>>()
        .init_resource::<AccumulatedMouseMotion>()
        .init_resource::<AccumulatedMouseScroll>()
        .init_resource::<Pad>()
        .init_resource::<Fingers>()
        .init_resource::<crate::spray::Spray>()
        .insert_resource(play)
        .insert_resource(rig)
        .add_systems(Update, (press, hands, crate::play::simulate).chain());
    app
}

pub(crate) fn hold(app: &mut App, words: &str, seconds: f32) {
    let held = words.split_whitespace().map(|w| Finger::named(w).unwrap()).collect();
    app.world_mut().resource_mut::<Fingers>().queue.push_back((held, seconds));
    frames(app, (seconds * 60.0).ceil() as usize + 1);
}

pub(crate) fn frames(app: &mut App, n: usize) {
    for _ in 0..n {
        app.update();
        app.world_mut().resource_mut::<ButtonInput<KeyCode>>().clear();
        app.world_mut().resource_mut::<ButtonInput<MouseButton>>().clear();
        app.world_mut().resource_mut::<AccumulatedMouseMotion>().delta = Vec2::ZERO;
    }
}

pub(crate) fn play(app: &App) -> &Play {
    app.world().resource::<Play>()
}

pub(crate) fn pad_with(app: &mut App, change: impl Fn(&mut Raw), n: usize) {
    for k in 0..=n {
        let mut raw = Raw::default();
        if k < n {
            change(&mut raw);
        }
        app.world_mut().resource_mut::<Pad>().turn(Some(raw));
        frames(app, 1);
    }
}

pub(crate) fn follow_rover(app: &mut App) {
    // Give the hands the same view as the chase camera, without a window.
    app.add_systems(PostUpdate, |mut state: ResMut<Play>| {
        let state = &mut *state;
        state.chase.follow(&state.game, state.frame_dt);
        let (eye, target) = state.chase.view(&state.game, state.frame_dt);
        state.view = (eye, (target - eye).normalize());
    });
}

