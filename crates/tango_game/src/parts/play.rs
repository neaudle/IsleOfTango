// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use crate::{mount, spray};
use bevy::prelude::*;
use std::sync::Arc;
use tango_core::game::Game;
use tango_core::rover::Controls;
use tango_core::world::World;

#[derive(Resource)]
pub struct Island(pub Arc<World>);

#[derive(Component)]
pub struct MainCam;

#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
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

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Still {
    Fresh,
    Restored,
}

#[derive(Resource)]
pub struct Play {
    pub game: Game,
    pub paused: bool,
    pub cam: CamMode,
    pub mount: mount::Mount,
    /// Remaining time before a moving rover recentres the view.
    pub glance: f32,
    pub chase: tango_core::chase::Chase,
    /// Where the camera has got to, going after something thrown.
    pub after: Option<Vec3>,
    /// Simulation steps per frame: 1 normally.
    pub rate: u32,
    /// Frame time to use instead of the real clock (windowless runs).
    pub fixed_dt: Option<f32>,
    /// What the driver's hands are asking of the rover this frame.
    pub controls: Controls,
    /// Frame duration shared by the controls, simulation and camera.
    pub frame_dt: f32,
    /// The hands were last on a controller.
    pub by_pad: bool,
    pub shot: Option<Shot>,
    /// A playtest is between requests: the island waits for the next one.
    pub waiting: bool,
    /// Letting the time go by.
    pub hurry: crate::hurry::Hurry,
    /// Held still for a picture: paused without saying so.
    pub still: Option<Still>,
    /// What Chompy is being pointed at.
    pub chomp: crate::chomp::Chomp,
    /// Cinema Tango's director. It keeps its subject while the set is off.
    pub cinema: Option<tango_core::cinema::Director>,
    /// Where the camera stood and which way it faced on the last frame.
    pub view: (Vec3, Vec3),
    pub lift: f32,
    pub workshop: Option<crate::workshop::Workshop>,
    /// The map, spread out or folded away.
    pub chart: crate::chart::Chart,
    /// The main menu, up or not.
    pub menu: crate::menu::Menu,
    /// What the player is taking a closer look at.
    pub look: crate::look::Look,
}

impl Play {
    /// Service lift travels with the displayed chassis. Leave physics at the parking spot.
    pub fn hoist(&self) -> Vec3 {
        // Keep the eye above ground as the player looks up under the frame.
        let height = self.workshop.as_ref().map_or(0.52, |bench| {
            let (_, facing) = self.game.shown_rover();
            (0.28 - (facing * bench.lens().eye().translation).y).max(0.52)
        });
        Vec3::Y * (height * self.lift * self.lift * (3. - 2. * self.lift))
    }

    /// Run on a fixed step.
    #[cfg(test)]
    pub fn fresh() -> Self {
        Self::new(crate::test_island::new_game(), true)
    }

    pub fn new(game: Game, windowless: bool) -> Self {
        Self {
            game,
            paused: false,
            cam: CamMode::Chase,
            mount: Default::default(),
            glance: 0.0,
            chase: Default::default(),
            after: None,
            rate: 1,
            controls: Controls::default(),
            frame_dt: 1.0 / 60.0,
            by_pad: false,
            fixed_dt: windowless.then_some(1.0 / 60.0),
            shot: None,
            waiting: false,
            hurry: Default::default(),
            still: None,
            chomp: Default::default(),
            cinema: None,
            view: (Vec3::ZERO, Vec3::NEG_Z),
            lift: 0.,
            workshop: None,
            chart: Default::default(),
            menu: Default::default(),
            look: Default::default(),
        }
    }

    /// The menu is over the picture and has the player's hands. A new island
    /// goes on behind the title. Any other waits.
    pub fn menu_up(&self) -> bool {
        (self.paused || self.menu.title) && self.still.is_none()
    }

    pub fn at_the_wheel(&self) -> bool {
        !self.paused && !self.menu.title && self.workshop.is_none() && !self.chart.open && matches!(self.cam, CamMode::Chase | CamMode::Mount)
    }

    /// What the player presses for it, on whatever they have in hand.
    pub fn key(&self, act: crate::binds::Act) -> String {
        self.menu.binds.first(act, self.by_pad, self.menu.family)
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
    let step = dt.min(0.1) / 0.38;
    play.lift = if play.workshop.is_some() {
        (play.lift + step * 0.7).min(1.)
    } else {
        (play.lift - step * 1.6).max(0.)
    };
    if play.chart.open {
        play.chart.settle(dt.min(0.1));
        return;
    }
    if play.paused || play.waiting || play.workshop.is_some() {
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
