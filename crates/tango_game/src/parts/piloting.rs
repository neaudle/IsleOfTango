// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The driver's hands on the helper drone (`tango_core/src/drone.rs`). The
//! rover stands on its handbrake meanwhile. Going back to the rover's view
//! leaves the drone hanging where it is; calling it in lands it.

use crate::{CamMode, Panel, Play};
use bevy::prelude::*;
use tango_core::drone::{Phase, Stick};
use tango_core::rover::Controls;

/// How the view hangs about the drone.
pub struct Flight {
    pub yaw: f32,
    /// Looking level at 0, straight down at a quarter turn.
    pub pitch: f32,
    pub distance: f32,
    /// Where a stand-in pilot is taking it (playtests).
    pub to: Option<Vec3>,
}

impl Default for Flight {
    fn default() -> Self {
        Flight { yaw: 0.0, pitch: 0.6, distance: 1.5, to: None }
    }
}

pub fn plugin(app: &mut App) {
    app.add_systems(Update, stand_in.in_set(crate::Stage::Input).after(crate::input::hands));
}

impl Play {
    /// Send it up, take it over again, or call it in.
    pub fn drone_key(&mut self) {
        if self.cam == CamMode::Drone {
            self.game.drone.recall();
            self.leave_drone();
            return;
        }
        if !self.game.drone.out() {
            if let Err(why) = self.game.launch_drone() {
                self.say(why);
                return;
            }
            self.flight = Flight { yaw: self.game.drone.yaw, ..Flight::default() };
        } else {
            self.game.drone.resume();
        }
        self.assist = None;
        self.mouse_arm = false;
        self.reach = None;
        self.cruise = None;
        self.mount.release();
        self.held = Controls { handbrake: true, ..Controls::default() };
        self.cam = CamMode::Drone;
    }

    /// Hands off it: it stays where it is, or goes on home.
    pub fn leave_drone(&mut self) {
        self.game.drone.stick = None;
        self.flight.to = None;
        if self.cam == CamMode::Drone {
            self.cam = CamMode::Chase;
        }
    }

    /// Close its claw or let go, and say so if a part would not go on.
    pub fn drone_claw(&mut self) -> Option<usize> {
        self.game.drone_claw().unwrap_or_else(|why| {
            self.say(why);
            None
        })
    }

    /// One frame of flying. `go` is right and ahead, `turn` how far the view
    /// has been swung, radians.
    pub fn pilot(&mut self, go: Vec2, lift: f32, turn: Vec2, zoom: f32) {
        if !self.game.drone.out() {
            return self.leave_drone();
        }
        self.cruise = None;
        self.recover_hold = 0.0;
        self.rate = 1;
        self.held = Controls { handbrake: true, ..Controls::default() };
        let live = self.panel == Panel::None && !self.paused;
        let f = &mut self.flight;
        if live {
            f.yaw = crate::camera::wrap(f.yaw + turn.x);
            f.pitch = (f.pitch + turn.y).clamp(-0.1, 1.5);
            f.distance = (f.distance * (-zoom * 0.1).exp()).clamp(0.7, 4.0);
        }
        let hands = if live { (go.clamp_length_max(1.0), lift.clamp(-1.0, 1.0)) } else { (Vec2::ZERO, 0.0) };
        self.game.drone.stick = Some(Stick { go: hands.0, lift: hands.1, yaw: f.yaw });
    }
}

/// A playtest says where to fly, and this works the sticks.
fn stand_in(mut play: ResMut<Play>) {
    let play = &mut *play;
    if play.cam != CamMode::Drone {
        return;
    }
    if !play.game.drone.out() {
        return play.leave_drone();
    }
    let Some(to) = play.flight.to else { return };
    let d = &play.game.drone;
    if d.phase != Phase::Out {
        return;
    }
    let off = ((to - d.pos) * 1.4 - d.vel * 0.25).clamp_length_max(6.0) / 6.5;
    let off_view = Quat::from_rotation_y(play.flight.yaw) * off;
    play.pilot(Vec2::new(off_view.x, -off_view.z), off.y * 2.5, Vec2::ZERO, 0.0);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input::tests::{driving_desk, hold, play, tap};
    use tango_core::kit::Fitting;

    #[test]
    fn the_key_sends_it_up_and_calls_it_in_and_the_view_key_leaves_it_out() {
        let mut app = driving_desk();
        tap(&mut app, &[KeyCode::KeyO]);
        assert_eq!(play(&app).cam, CamMode::Chase, "there is none to send");
        app.world_mut().resource_mut::<Play>().game.fit(Fitting::Drone);
        tap(&mut app, &[KeyCode::KeyO]);
        assert_eq!(play(&app).cam, CamMode::Drone);
        assert!(play(&app).held.handbrake, "the rover waits where it is");
        hold(&mut app, &[KeyCode::KeyW]);
        assert!(play(&app).game.drone.stick.is_some_and(|s| s.go.y > 0.9) && play(&app).held.throttle == 0.0);
        app.world_mut().resource_mut::<ButtonInput<KeyCode>>().release_all();
        tap(&mut app, &[KeyCode::KeyV]);
        assert!(play(&app).cam == CamMode::Chase && play(&app).game.drone.phase == Phase::Out && play(&app).game.drone.stick.is_none());
        tap(&mut app, &[KeyCode::KeyO]);
        assert_eq!(play(&app).cam, CamMode::Drone);
        tap(&mut app, &[KeyCode::KeyO]);
        assert!(play(&app).cam == CamMode::Chase && play(&app).game.drone.phase == Phase::Homing);
    }
}
