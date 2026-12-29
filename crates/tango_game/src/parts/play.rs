// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The session at the player's desk: the game, which view and panel are up,
//! and what the hands are holding. Keys, playtest commands and the interface
//! all work through this, so they cannot disagree about what a press does.

use crate::{assist, chase, hud, mount, notices, spray, storage};
use bevy::prelude::*;
use std::sync::Arc;
use tango_core::game::{Driver, Game};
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

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Panel {
    None,
    Map,
    Log,
    Menu,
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
    pub panel: Panel,
    pub cam: CamMode,
    pub mount: mount::Mount,
    pub chase: chase::Chase,
    /// Outside pointer assist, route mouse motion to the boom instead of the view.
    pub mouse_arm: bool,
    pub dash: hud::Dash,
    pub traction: hud::Traction,
    pub switches: hud::Switches,
    pub dashboard: Option<crate::switchbox::Hand>,
    /// The key labels taped along the bottom of the view.
    pub tape: hud::Tape,
    /// The controller, if the player has one in their hands.
    pub pad: crate::pad::Pad,
    /// What the player's hands (or a harness) are holding.
    pub held: Controls,
    pub cruise: Option<crate::input::Cruise>,
    /// A stand-in driver working the controls, for playtests.
    pub driver: Option<Driver>,
    /// A playtest's hands part-way through a gesture, and how many seconds in.
    pub acting: Option<(tango_core::gesture::Gesture, f32)>,
    /// Simulation steps per frame: 1 normally.
    pub rate: u32,
    pub banner: Option<(String, f32)>,
    /// A pin dropped on the map to steer by.
    pub pin: Option<Vec2>,
    pub minimap: bool,
    pub gps: bool,
    /// Frame time to use instead of the real clock (windowless runs).
    pub fixed_dt: Option<f32>,
    pub slot: Option<storage::Slot>,
    pub games: Option<Vec<(u32, String)>>,
    pub storage_error: Option<String>,
    pub recover_hold: f32,
    pub quit: bool,
    pub shot: Option<Shot>,
    /// A tool: everybody wears this whatever they feel (see `lineup`).
    pub posed: Option<crate::faces::Mood>,
    pub hide_hud: bool,
    /// A playtest is between requests: the island waits for the next one.
    pub waiting: bool,
    /// Held still for a picture: paused without saying so.
    pub still: bool,
    /// Seconds since the game opened, for the opening hint.
    pub age: f32,
    /// A point a stand-in operator is working the claw towards.
    pub reach: Option<Vec3>,
    pub assist: Option<assist::Assist>,
    /// Cinema Tango's director. It keeps its subject while the set is off.
    pub cinema: Option<tango_core::cinema::Director>,
    /// The spanners are out at a charging post: which row of the list they
    /// are on, the settings first and then the parts (`workbench.rs`).
    pub bench: Option<usize>,
    pub hand: crate::workbench::Hand,
    /// Whoever or whatever is being looked at closely.
    pub look: Option<tango_core::inspect::Subject>,
    /// While Inspect is held, offset from centre in viewport heights
    /// and the subject marked in the last displayed frame.
    pub aim: Option<Vec2>,
    pub preview: Option<tango_core::inspect::Subject>,
    /// Where the camera stood and which way it faced on the last frame.
    pub view: (Vec3, Vec3),
}

impl Play {
    /// A new game with no save folder, run on a fixed step.
    #[cfg(test)]
    pub fn fresh(seed: u32) -> Self {
        Self::new(Game::new(seed), None, true)
    }

    pub fn new(game: Game, slot: Option<storage::Slot>, windowless: bool) -> Self {
        Self {
            switches: hud::Switches::found(&game),
            dashboard: None,
            game,
            paused: false,
            panel: Panel::None,
            cam: CamMode::Chase,
            mount: Default::default(),
            chase: Default::default(),
            mouse_arm: false,
            dash: Default::default(),
            traction: Default::default(),
            tape: Default::default(),
            pad: Default::default(),
            held: Controls::default(),
            cruise: None,
            driver: None,
            acting: None,
            rate: 1,
            banner: None,
            pin: None,
            minimap: false,
            gps: false,
            fixed_dt: windowless.then_some(1.0 / 60.0),
            slot,
            games: None,
            storage_error: None,
            recover_hold: 0.0,
            quit: false,
            shot: None,
            posed: None,
            hide_hud: false,
            waiting: false,
            still: false,
            age: 0.0,
            reach: None,
            assist: None,
            cinema: None,
            bench: None,
            hand: Default::default(),
            look: None,
            aim: None,
            preview: None,
            view: (Vec3::ZERO, Vec3::NEG_Z),
        }
    }

    pub fn toggle_pin(&mut self, p: Vec2) {
        self.pin = if self.pin.is_some_and(|old| old.distance(p) < 60.0) { None } else { Some(p) };
    }

    pub fn toggle_minimap(&mut self) {
        self.minimap = !self.minimap;
        if self.panel == Panel::Map {
            self.panel = Panel::None;
        }
    }

    pub fn cycle_mount(&mut self) {
        let label = self.mount.cycle();
        self.banner = Some((label.into(), 1.6));
    }

    pub fn toggle_assist(&mut self) {
        self.reach = None;
        self.held.reach = 0.0;
        if self.assist.is_none() && self.game.arm.end.is_none() {
            self.say("NO CRANE ON  bolt it back on at a charging post");
            return;
        }
        self.assist = self.assist.is_none().then(assist::Assist::default);
    }

    pub fn claw(&mut self, close: bool) -> Option<usize> {
        if let Some(a) = &mut self.assist {
            a.active = false;
        }
        if close {
            self.game.claw_close()
        } else {
            self.game.claw_open()
        }
    }

    /// How far off something can be looked at closely, m.
    pub fn look_range(&self) -> f32 {
        if matches!(self.cam, CamMode::Free | CamMode::Cinema) || self.shot.is_some() { 160.0 } else { 45.0 }
    }

    pub fn pick(&self, eye: Vec3, ray: Vec3) -> Option<tango_core::inspect::Subject> {
        tango_core::inspect::rank(&self.game, eye, ray, self.look_range()).into_iter()
            .find(|s| self.cam != CamMode::Mount || self.assist.is_some() || *s != tango_core::inspect::Subject::Rover)
    }

    /// A tap opens the card under the sight or puts the current card away.
    pub fn look_closer(&mut self) {
        let (eye, forward) = self.assist.as_ref().map_or(self.view, |a| a.ray(&self.game));
        if self.look.is_none() {
            self.look = self.pick(eye, forward);
        } else {
            self.look = None;
        }
    }

    /// Switch Cinema Tango on or off. The rover stays where it is, hands off.
    pub fn toggle_cinema(&mut self) {
        if self.cam == CamMode::Cinema {
            self.cam = CamMode::Chase;
            return;
        }
        self.cam = CamMode::Cinema;
        self.assist = None;
        self.mount.release();
        self.held = Controls::default();
        match &mut self.cinema {
            // Somebody the viewer chose is still theirs; otherwise look afresh.
            Some(cinema) if cinema.pinned => {}
            _ => self.cinema = Some(tango_core::cinema::Director::new(&self.game)),
        }
    }

    pub fn say(&mut self, text: impl Into<String>) {
        self.banner = Some((text.into(), 6.0));
    }

    pub fn start_kit(&mut self) {
        self.game.strip_kit();
        self.kit_intro();
    }

    fn kit_intro(&mut self) {
        self.say("YOUR COOLER  ·  its rack, screen, lamps and a pennant lie on the tarp just ahead: set each on the lid");
    }

    pub fn change_game(&mut self, number: Option<u32>) {
        use tango_core::island::{START, START_HEADING};
        let Some(slot) = &self.slot else { return };
        let mut game = Game::in_world(self.game.world.clone(), START, START_HEADING);
        if number.is_none() {
            game.strip_kit();
        }
        match slot.switch(&self.game, number, &mut game) {
            Err(e) => self.storage_error = Some(format!("COULD NOT SWITCH: {e}")),
            Ok(slot) => {
                let mut next = Self::new(game, Some(slot), self.fixed_dt.is_some());
                next.game.connect_terrain(&self.game);
                next.pad = std::mem::take(&mut self.pad);
                if let Some(n) = number {
                    next.tape.resume(&next.game);
                    next.say(format!("GAME {n}  ·  WELCOME BACK"));
                } else {
                    next.kit_intro();
                }
                *self = next;
            }
        }
    }

    pub fn save(&mut self) -> bool {
        let Some(slot) = &self.slot else {
            self.storage_error = Some("NO SAVE FOLDER · Set TANGO_SAVE_DIR".into());
            return false;
        };
        match slot.save(&self.game) {
            Ok(()) => {
                self.storage_error = None;
                self.say("SAVED");
                true
            }
            Err(e) => {
                self.storage_error = Some(format!("COULD NOT SAVE: {e}"));
                false
            }
        }
    }

    /// Whether there was no save to read: a first visit.
    pub fn load(&mut self, opening: bool) -> bool {
        let Some(slot) = &mut self.slot else { return false };
        match slot.load(&mut self.game) {
            Ok(true) => {
                self.tape.resume(&self.game);
                self.storage_error = None;
                self.say(if opening { "WELCOME BACK" } else { "LOADED" });
            }
            Ok(false) if !opening => self.say("NO SAVE YET"),
            Ok(false) => return true,
            Err(e) => self.storage_error = Some(format!("SAVE PROTECTED · LOAD FAILED: {e}")),
        }
        false
    }
}

pub fn plugin(app: &mut App) {
    use crate::Stage;
    app.add_systems(Update, (simulate.in_set(Stage::Simulate), leave.after(crate::harness::capture).in_set(Stage::Report)));
}

fn simulate(time: Res<Time>, mut play: ResMut<Play>, mut spray: ResMut<spray::Spray>) {
    let dt = play.fixed_dt.unwrap_or(time.delta_secs());
    play.age += dt;
    if play.panel != Panel::Menu { play.games = None; }
    if let Some((_, left)) = &mut play.banner {
        *left -= dt;
        if *left <= 0.0 {
            play.banner = None;
        }
    }
    if play.paused || play.waiting {
        return;
    }
    // The spanners stay on the post.
    if play.bench.is_some() && !play.game.at_post() {
        play.hang_up();
    }
    for _ in 0..play.rate {
        let play = &mut *play;
        let mut input = match &mut play.driver {
            Some(driver) => driver.controls(&play.game.rover),
            None => play.held,
        };
        if let Some((gesture, t)) = play.acting {
            use tango_core::gesture::Gesture;
            // The lamp switch, flicked and flicked back a quarter of a second on.
            if gesture == Gesture::Flash && (t == 0.0 || (t < 0.25 && t + dt >= 0.25)) {
                play.game.toggle_lights();
            }
            let hands = gesture.hands(t);
            input = hands.unwrap_or(input);
            play.acting = (hands.is_some() || (gesture == Gesture::Flash && t < 0.25)).then_some((gesture, t + dt));
        }
        if let Some(a) = &play.assist {
            // Once anchored the driver works the boom directly with F/R.
            if play.game.arm.bite.is_none() {
                input.reach = a.control(&mut play.game);
            }
        } else if let Some(target) = play.reach {
            match play.game.arm.steer_to(&play.game.rover, target) {
                Some(boom) if !play.game.arm.at(&play.game.rover, target, 0.012) => input.reach = boom,
                _ => play.reach = None,
            }
        }
        if play.driver.as_ref().is_some_and(|d| d.arrived()) {
            play.driver = None;
        }
        play.game.tick_with(&input, dt, |rover| {
            spray.step(rover);
            play.traction.sample(rover);
            play.mount.step(rover.rot);
        });
    }
    {
        let play = &mut *play;
        play.switches.step(&play.game, dt);
        // Quiet keeps the box out of sight until something on it is moving.
        let up = play.bench.is_none() && (play.dash != hud::Dash::Quiet || play.dashboard.is_some() || play.switches.busy());
        play.switches.raise(up, dt);
        let hands = hud::Hands {
            hidden: !hud::tape_visible(play),
            throttle: play.driver.is_none() && play.held.throttle.abs() > 0.1,
            looking: play.look.is_some(),
            map: play.panel == Panel::Map,
        };
        play.tape.step(&mut play.game, hands, dt);
    }
    for event in std::mem::take(&mut play.game.events) {
        notices::announce(&mut play, event);
    }
}

/// Closing the window saves first, and stays open if that fails.
pub fn leave(mut play: ResMut<Play>, mut close: MessageReader<bevy::window::WindowCloseRequested>, mut exit: MessageWriter<AppExit>) {
    if play.quit {
        exit.write(AppExit::Success);
    } else if close.read().count() > 0 {
        if play.save() {
            exit.write(AppExit::Success);
        } else {
            play.paused = true;
            play.panel = Panel::Menu;
        }
    }
}
