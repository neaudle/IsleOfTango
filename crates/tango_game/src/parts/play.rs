// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use crate::{chase, mount, spray};
use bevy::prelude::*;
use std::sync::Arc;
use tango_core::game::Game;
use tango_core::rover::Controls;
use tango_core::world::World;

#[derive(Resource)]
pub struct Island(pub Arc<World>);

#[derive(Component)]
pub struct MainCam;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CamMode {
    Chase,
    Mount,
    Free,
    /// Cinema Tango: a director's camera on whatever the islanders are up to.
    Cinema,
}

/// A fixed camera for a capture: eye, target, vertical field of view.
#[derive(Clone, Copy)]
pub struct Shot {
    pub eye: Vec3,
    pub target: Vec3,
    pub fov: f32,
}

#[derive(Resource)]
pub struct Play {
    pub game: Game,
    pub paused: bool,
    pub cam: CamMode,
    pub mount: mount::Mount,
    pub chase: chase::Chase,
    /// Simulation steps per frame: 1 normally.
    pub rate: u32,
    /// Frame time to use instead of the real clock (windowless runs).
    pub fixed_dt: Option<f32>,
    /// What the driver's hands are asking of the rover this frame.
    pub controls: Controls,
    /// Frame duration shared by the controls, simulation and camera.
    pub frame_dt: f32,
    pub shot: Option<Shot>,
    /// A playtest is between requests: the island waits for the next one.
    pub waiting: bool,
    /// Letting the time go by.
    pub hurry: crate::hurry::Hurry,
    /// Held still for a picture: paused without saying so.
    pub still: bool,
    /// What Chompy is being pointed at.
    pub chomp: crate::chomp::Chomp,
    /// Cinema Tango's director. It keeps its subject while the set is off.
    pub cinema: Option<tango_core::cinema::Director>,
    /// Where the camera stood and which way it faced on the last frame.
    pub view: (Vec3, Vec3),
    /// The map, spread out or folded away.
    pub chart: crate::chart::Chart,
}

impl Play {
    /// Run on a fixed step.
    #[cfg(test)]
    pub fn fresh(seed: u32) -> Self {
        Self::new(Game::new(seed), true)
    }

    pub fn new(game: Game, windowless: bool) -> Self {
        Self {
            game,
            paused: false,
            cam: CamMode::Chase,
            mount: Default::default(),
            chase: Default::default(),
            rate: 1,
            controls: Controls::default(),
            frame_dt: 1.0 / 60.0,
            fixed_dt: windowless.then_some(1.0 / 60.0),
            shot: None,
            waiting: false,
            hurry: Default::default(),
            still: false,
            chomp: Default::default(),
            cinema: None,
            view: (Vec3::ZERO, Vec3::NEG_Z),
            chart: Default::default(),
        }
    }

    /// Keep momentum, but give the driver time to take the controls.
    pub fn loaded(game: Game, mode: CamMode, windowless: bool) -> Self {
        let mut play = Self::new(game, windowless);
        if mode == CamMode::Cinema {
            play.toggle_cinema();
        } else {
            play.cam = mode;
        }
        play.paused = true;
        play
    }

    pub fn at_the_wheel(&self) -> bool {
        !self.paused && !self.chart.open && matches!(self.cam, CamMode::Chase | CamMode::Mount)
    }

    /// Switch Cinema Tango on or off. The rover stays where it is, hands off.
    pub fn toggle_cinema(&mut self) {
        if self.cam == CamMode::Cinema {
            self.cam = CamMode::Chase;
            return;
        }
        self.cam = CamMode::Cinema;
        self.mount.release();
        match &mut self.cinema {
            // Somebody the viewer chose is still theirs; otherwise look afresh.
            Some(cinema) if cinema.pinned => {}
            _ => self.cinema = Some(tango_core::cinema::Director::new(&self.game)),
        }
    }
}

pub fn plugin(app: &mut App) {
    use crate::Stage;
    app.add_systems(Update, simulate.in_set(Stage::Simulate));
}

pub(crate) fn simulate(mut play: ResMut<Play>, mut spray: ResMut<spray::Spray>) {
    let dt = play.fixed_dt.unwrap_or(play.frame_dt);
    if play.paused || play.waiting || play.chart.open {
        return;
    }
    if !crate::hurry::run(&mut play, dt) {
        drive(&mut play, &mut spray, dt);
    }
}

fn drive(play: &mut Play, spray: &mut spray::Spray, dt: f32) {
    for _ in 0..play.rate {
        let input = play.controls;
        play.game.tick_with(&input, dt, |game| {
            spray.step(game);
            play.mount.step(game.rover.rot);
        });
    }
}
