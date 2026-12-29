// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The session at the player's desk: the game, which view and panel are up,
//! and what the hands are holding. Keys, playtest commands and the interface
//! all work through this, so they cannot disagree about what a press does.

use crate::settings::Settings;
use crate::{assist, chase, hud, mount, spray, storage};
use bevy::prelude::*;
use std::sync::Arc;
use tango_core::game::{Driver, Game};
use tango_core::island::{START, START_HEADING};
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
    /// Behind the helper drone, flying it (`piloting.rs`).
    Drone,
    /// Cinema Tango: a director's camera on whatever the islanders are up to.
    Cinema,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Panel {
    None,
    Map,
    Menu,
}

/// What the menu is open at.
#[derive(Default)]
pub enum Page {
    #[default]
    Top,
    Wait(u32),
    Games(Vec<storage::Saved>),
    /// Asked to delete this one: is the player sure?
    Deleting(storage::Saved),
    Settings,
    /// Places and situations to try without it counting (`trial.rs`).
    Playtest,
    /// And the control waiting to be shown which key it goes on, if one is.
    Controls(Option<KeyCode>),
    /// On the way out of a game with something unsaved.
    Leaving(Exit),
}

/// Ways out of the game that is up.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Exit {
    Quit,
    Title,
    /// Into this saved game, or a new one.
    Game(Option<u32>),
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
    pub flight: crate::piloting::Flight,
    /// Outside pointer assist, route mouse motion to the boom instead of the view.
    pub mouse_arm: bool,
    pub supply: hud::Supply,
    /// The controller, if the player has one in their hands.
    pub pad: crate::pad::Pad,
    /// The operating menu on the rover's display.
    pub osd: crate::osd::Osd,
    /// What the player's hands (or a harness) are holding.
    pub held: Controls,
    pub cruise: Option<crate::input::Cruise>,
    pub last_speed: Option<f32>,
    /// A stand-in driver working the controls, for playtests.
    pub driver: Option<Driver>,
    /// A playtest's hands part-way through a gesture, and how many seconds in.
    pub acting: Option<(tango_core::gesture::Gesture, f32)>,
    /// Simulation steps per frame: 1 normally.
    pub rate: u32,
    pub wait_until: Option<f64>,
    pub banner: Option<(String, f32)>,
    /// A pin dropped on the map to steer by.
    pub pin: Option<Vec2>,
    /// Which part of the map is open.
    pub chart: hud::Chart,
    pub minimap: bool,
    pub gps: bool,
    /// Frame time to use instead of the real clock (windowless runs).
    pub fixed_dt: Option<f32>,
    /// Frame duration shared by the controls, simulation and camera.
    pub frame_dt: f32,
    storage_frames: u8,
    pub slot: Option<storage::Slot>,
    /// Something from the Playtest page is being tried out, and the player's
    /// journey is put aside until it is over.
    pub trial: Option<crate::trial::Trial>,
    pub page: Page,
    /// The title screen: the island goes about its day behind the menu. What
    /// it shows is only watched. Going on with a game reads its save again.
    pub title: bool,
    pub settings: Settings,
    /// The island's clock when this game was last saved or loaded.
    pub saved: Option<f64>,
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
    /// What Chompy is being pointed at, when nobody is working the arm.
    pub chomp: crate::chomp::Chomp,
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
            game,
            paused: false,
            panel: Panel::None,
            cam: CamMode::Chase,
            mount: Default::default(),
            chase: Default::default(),
            flight: Default::default(),
            mouse_arm: false,
            supply: Default::default(),
            pad: Default::default(),
            osd: Default::default(),
            held: Controls::default(),
            cruise: None,
            last_speed: None,
            driver: None,
            acting: None,
            rate: 1,
            wait_until: None,
            banner: None,
            pin: None,
            chart: Default::default(),
            minimap: false,
            gps: false,
            frame_dt: 1.0 / 60.0,
            storage_frames: 0,
            fixed_dt: windowless.then_some(1.0 / 60.0),
            slot,
            trial: None,
            page: Page::Top,
            title: false,
            settings: Settings::default(),
            saved: None,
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
            chomp: Default::default(),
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

    /// The map fills the screen, so a rover on the move stops where it is,
    /// and the island with it, until its driver can see the road again.
    /// Parked, there is nothing to miss and life goes on.
    pub fn unseen(&self) -> bool {
        self.panel == Panel::Map && !self.game.parked()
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
        if self.assist.is_none() && self.game.arm.foot.is_none() {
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

    // Snapshot capture or synchronous storage can cost several physics steps. Don't drive
    // through them unseen with the next frame's input. With pipelined rendering
    // the delay can enter the clock on either of the next two frames.
    pub fn start_frame(&mut self, dt: f32) {
        self.finish_save(false);
        if self.storage_frames > 0 {
            self.storage_frames -= 1;
            self.frame_dt = dt.min(self.frame_dt.clamp(1.0 / 240.0, 1.0 / 30.0));
        } else {
            self.frame_dt = dt;
        }
    }

    /// Answer something the player just asked for, never report an event. A `<Q>` in it is printed as the key that control is on.
    pub fn say(&mut self, text: impl AsRef<str>) {
        self.banner = Some((self.settings.keys.print(text.as_ref()), 6.0));
    }

    /// Put up `game` in place of this one, in the same hands.
    pub fn replace(&mut self, game: Game, slot: Option<storage::Slot>) {
        let mut next = Self::new(game, slot, self.fixed_dt.is_some());
        next.game.connect_terrain(&self.game);
        next.frame_dt = self.frame_dt;
        next.storage_frames = 2;
        next.pad = std::mem::take(&mut self.pad);
        next.settings = self.settings;
        *self = next;
    }

    /// The title screen, over the island as the current save has it.
    pub fn open_title(&mut self) {
        self.drop_trial();
        self.finish_save(true);
        let mut game = Game::in_world(self.game.world.clone(), START, START_HEADING);
        let (mut error, mut saved) = (None, None);
        let slot = self.slot.take().and_then(|old| {
            let mut slot = old.current().map_err(|e| error = Some(format!("COULD NOT FIND THE CURRENT GAME: {e}"))).ok()
                .or_else(|| Some(storage::Slot::new(old.root().to_owned())))?;
            match slot.load(&mut game) {
                Ok(found) => saved = found.then_some(game.clock),
                Err(e) => error = Some(format!("SAVE PROTECTED · GAME {} WOULD NOT LOAD: {e}", slot.number)),
            }
            Some(slot)
        });
        if slot.is_none() {
            error = Some("NO SAVE FOLDER · Set TANGO_SAVE_DIR".into());
        }
        self.replace(game, slot);
        self.storage_error = error;
        self.saved = saved;
        self.title = true;
        self.panel = Panel::Menu;
        self.toggle_cinema();
    }

    /// Whether leaving now would lose anything.
    pub fn unsaved(&self) -> bool {
        !self.title && self.saved != Some(self.game.clock)
    }

    /// Whether this way out goes back to the save of the very game that is up.
    pub fn reverting(&self, to: Exit) -> bool {
        self.slot.as_ref().is_some_and(|slot| to == Exit::Game(Some(slot.number)))
    }

    /// Leave the game that is up, asking first if that would lose anything.
    pub fn depart(&mut self, to: Exit) {
        // It is the journey that might need saving, not the playtest.
        self.end_trial();
        if self.trial.is_some() {
            return;
        }
        self.finish_save(true);
        if !self.unsaved() || (self.settings.autosave && !self.reverting(to) && self.save()) {
            return self.go(to);
        }
        self.paused = true;
        self.panel = Panel::Menu;
        self.page = Page::Leaving(to);
    }

    /// Leave with things as they are, saved or not.
    pub fn go(&mut self, to: Exit) {
        match to {
            Exit::Quit => self.quit = true,
            Exit::Title => self.open_title(),
            Exit::Game(number) => self.begin(number),
        }
    }

    /// Going straight to another game from a playtest: only the save folder
    /// is wanted back.
    fn drop_trial(&mut self) {
        if let Some(trial) = self.trial.take() {
            self.slot = trial.slot;
        }
    }

    /// Take the wheel in a saved game, or a new one.
    fn begin(&mut self, number: Option<u32>) {
        self.drop_trial();
        let mut game = Game::in_world(self.game.world.clone(), START, START_HEADING);
        let slot = match (&self.slot, number) {
            (None, _) => Ok(None),
            (Some(slot), Some(n)) => slot.open(n, &mut game).map(Some),
            (Some(slot), None) => slot.another().map(Some).map_err(|e| e.to_string()),
        };
        let slot = match slot {
            Ok(slot) => slot,
            Err(e) => {
                self.storage_error = Some(match number {
                    Some(n) => format!("COULD NOT LOAD GAME {n}: {e}"),
                    None => format!("COULD NOT START A GAME: {e}"),
                });
                self.page = Page::Top;
                return;
            }
        };
        self.replace(game, slot);
        if let Some(n) = number {
            self.saved = Some(self.game.clock);
            self.say(format!("GAME {n}  ·  WELCOME BACK"));
        } else {
            crate::workbench::opening(self);
        }
    }

    /// Continue driving the same island, directing subsequent saves to a fresh slot.
    pub fn save_as_new(&mut self) {
        self.finish_save(true);
        let Some(current) = &self.slot else { return };
        let next = match current.another() {
            Ok(next) => next,
            Err(e) => {
                self.storage_error = Some(format!("COULD NOT CREATE A NEW GAME SLOT: {e}"));
                return;
            }
        };
        let n = next.number;
        let previous = self.slot.replace(next);
        if self.save() {
            self.say(format!("SAVED  ·  NOW PLAYING GAME {n}"));
        } else {
            self.slot = previous;
        }
    }

    pub fn list_games(&mut self) {
        self.finish_save(true);
        let Some(slot) = &self.slot else { return };
        match slot.games() {
            Ok(games) => self.page = Page::Games(games),
            Err(e) => self.storage_error = Some(format!("COULD NOT LIST GAMES: {e}")),
        }
    }

    pub fn delete_game(&mut self, number: u32) {
        self.finish_save(true);
        let Some(slot) = &self.slot else { return };
        let behind = self.title && slot.number == number;
        if let Err(e) = slot.delete(number) {
            self.storage_error = Some(format!("COULD NOT DELETE GAME {number}: {e}"));
        } else if behind {
            // Its island should not go on behind the menu.
            self.open_title();
        }
        self.list_games();
    }

    /// Change how things are set, and keep it so.
    pub fn set(&mut self, settings: Settings) {
        self.settings = settings;
        let slot = self.slot.as_ref().or(self.trial.as_ref().and_then(|t| t.slot.as_ref()));
        if let Some(Err(e)) = slot.map(|slot| settings.write(slot)) {
            self.storage_error = Some(format!("COULD NOT KEEP THE SETTINGS: {e}"));
        }
    }

    pub fn can_wait(&self) -> bool {
        self.game.parked() && self.driver.is_none() && self.acting.is_none()
            && self.reach.is_none() && self.assist.is_none() && self.bench.is_none()
    }

    /// Back a page, or out of the menu. The title has nothing behind it.
    pub fn back(&mut self) {
        match std::mem::take(&mut self.page) {
            Page::Deleting(_) => self.list_games(),
            Page::Top if !self.title => {
                self.panel = Panel::None;
                self.paused = false;
            }
            _ => {}
        }
    }

    pub fn save(&mut self) -> bool {
        if self.trial.is_some() {
            self.say("A PLAYTEST IS NOT SAVED\nYour journey is kept as it was.");
            return false;
        }
        self.finish_save(true);
        let Some(slot) = &mut self.slot else {
            self.storage_error = Some("NO SAVE FOLDER · Set TANGO_SAVE_DIR".into());
            return false;
        };
        self.storage_frames = 2;
        let result = slot.save(&self.game);
        self.saved_at(self.game.clock, result)
    }

    pub fn quicksave(&mut self) {
        if self.trial.is_some() {
            self.save();
            return;
        }
        self.finish_save(true);
        let Some(slot) = &mut self.slot else {
            self.storage_error = Some("NO SAVE FOLDER · Set TANGO_SAVE_DIR".into());
            return;
        };
        self.storage_frames = 2;
        if let Err(e) = slot.quicksave(&self.game) {
            self.storage_error = Some(format!("COULD NOT SAVE: {e}"));
        }
    }

    pub fn finish_save(&mut self, wait: bool) {
        if let Some((clock, result)) = self.slot.as_mut().and_then(|slot| slot.finish(wait)) {
            if wait { self.storage_frames = 2; }
            self.saved_at(clock, result);
        }
    }

    fn saved_at(&mut self, clock: f64, result: Result<(), String>) -> bool {
        match result {
            Ok(()) => {
                self.storage_error = None;
                self.saved = Some(clock);
                self.say("SAVED");
                true
            }
            Err(e) => {
                self.storage_error = Some(format!("COULD NOT SAVE: {e}"));
                false
            }
        }
    }

    pub fn load(&mut self) {
        if self.trial.is_some() {
            return self.try_again();
        }
        self.finish_save(true);
        let Some(slot) = &mut self.slot else { return };
        self.storage_frames = 2;
        match slot.load(&mut self.game) {
            Ok(true) => {
                self.saved = Some(self.game.clock);
                self.storage_error = None;
                self.cruise = None;
                self.last_speed = None;
                self.say("LOADED");
            }
            Ok(false) => self.say("NO SAVE YET"),
            Err(e) => self.storage_error = Some(format!("SAVE PROTECTED · LOAD FAILED: {e}")),
        }
    }
}

pub fn plugin(app: &mut App) {
    use crate::Stage;
    app.add_systems(Update, (simulate.in_set(Stage::Simulate), fill_the_screen.in_set(Stage::Show), leave.after(crate::harness::capture).in_set(Stage::Report)));
}

fn simulate(mut play: ResMut<Play>, mut spray: ResMut<spray::Spray>) {
    let dt = play.fixed_dt.unwrap_or(play.frame_dt);
    play.age += dt;
    if play.panel != Panel::Menu { play.page = Page::Top; }
    if let Some((_, left)) = &mut play.banner {
        *left -= dt;
        if *left <= 0.0 {
            play.banner = None;
        }
    }
    if play.wait_until.is_some() && (play.panel != Panel::None || play.paused || !play.can_wait()
        || play.held.throttle != 0.0 || play.held.steer != 0.0
        || play.held.reach != 0.0 || play.held.wrist != 0.0) {
        play.wait_until = None;
    }
    if play.paused || play.waiting || play.unseen() {
        return;
    }
    // The spanners stay on the post.
    if play.bench.is_some() && !play.game.at_post() {
        play.hang_up();
    }
    if play.bench.is_some() {
        play.game.true_wheels(dt);
    }
    if let Some(end) = play.wait_until {
        wait(&mut play, &mut spray, end);
    } else {
        drive(&mut play, &mut spray, dt);
    }
    {
        let play = &mut *play;
        play.supply.step(&play.game, dt);
    }
    // What happens is there to be seen, and the ledger has kept it already.
    play.game.events.clear();
}

// Spend a bounded slice of wall time on the island, independent of
// display refresh. Cap each slice at one island minute. Scripted runs
// use the cap alone so that their inputs land on reproducible steps.
fn wait(play: &mut Play, spray: &mut spray::Spray, end: f64) {
    use std::time::{Duration, Instant};
    use tango_core::{game::TIME_RATE, rover::STEP};

    let deadline = play.fixed_dt.is_none().then(|| Instant::now() + Duration::from_millis(24));
    let mut steps = (60.0 / (TIME_RATE * STEP as f64)).round() as u32;
    play.wait_until = play.game.wait_parked(&play.held, end, |rover| {
        spray.step(rover);
        play.mount.step(rover.rot);
        steps -= 1;
        steps == 0 || deadline.is_some_and(|at| Instant::now() >= at)
    });
}

fn drive(play: &mut Play, spray: &mut spray::Spray, dt: f32) {
    for _ in 0..play.rate {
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
            play.mount.step(rover.rot);
        });
    }
}

fn fill_the_screen(play: Res<Play>, mut window: Query<&mut Window, With<bevy::window::PrimaryWindow>>) {
    use bevy::window::{MonitorSelection, WindowMode};
    let Ok(mut window) = window.single_mut() else { return };
    let mode = if play.settings.fullscreen { WindowMode::BorderlessFullscreen(MonitorSelection::Current) } else { WindowMode::Windowed };
    if window.mode != mode {
        window.mode = mode;
    }
}

/// Closing the window is one more way out: it asks, or saves and goes, and
/// stays open if the save fails.
pub fn leave(mut play: ResMut<Play>, mut close: MessageReader<bevy::window::WindowCloseRequested>, mut exit: MessageWriter<AppExit>) {
    if close.read().count() > 0 && !play.quit {
        play.depart(Exit::Quit);
    }
    if play.quit {
        exit.write(AppExit::Success);
    }
}
