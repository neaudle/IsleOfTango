// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Isle of Tango: the window on the game. All rules live in `tango_core`;
//! this crate takes the player's hands to the rover's controls, draws the
//! island, and offers the same game to capture and playtest tools.

mod storage;
mod assist;
mod mount;
mod chase;
mod ferry_view;
mod flock_view;
mod harness;
mod hud;
mod people_view;
mod roadside;
mod wild;
mod bot_view;
mod burn_view;
mod rover_view;
mod scene;
mod sky;
mod terrain;
mod village;
mod spray;
mod wear_view;
mod walls_view;

use bevy::input::mouse::{AccumulatedMouseMotion, AccumulatedMouseScroll};
use bevy::prelude::*;
use bevy_egui::{EguiPlugin, EguiPrimaryContextPass};
use std::sync::Arc;
use tango_core::game::{Driver, Event, Game};
use tango_core::rover::Controls;
use tango_core::world::World;

pub const HELP: &str = "Isle of Tango: drive a small rover around a living island.

usage: sim_preview [SEED] [FLAGS...]

Driving:
  W / S or Up / Down     throttle forward / brake and reverse
  A / D or Left / Right  steer
  Space                  handbrake
  H                      switch headlights until dawn or dusk
  O                      cycle dash: drive / trail / quiet
  B                      switch tyre pressure (road / soft ground)
  E / G                  click the dial under the screen on the nose: eyes, hello,
                         thanks, \"?\" (whose is this thing I am carrying?)
  I                      look closely at whatever is in the middle of the view (or under
                         the assist pointer): what it is, how it stands, what has happened
                         to it. Again for the next nearest thing; Escape puts the card away
  T (hold)               lever the rover back onto its wheels
  Backspace (hold)       call for recovery to the last safe ground (costs half an hour)
  Tab (hold)             while parked, let the time go by (waiting for the ferry, or riding it)

The arm:
  Q                      toggle pointer assist / manual crane
  Mouse                  swing the arm left and right, raise and lower it
  R / F                  run the boom out / draw it in
  Z / X                  turn the claw left / right
  Left click             close the claw on whatever it is around
  Right click            open the claw

Looking:
  V                      chase camera / mounted camera
  J                      mounted damping: soft / steady / rigid
  K                      wipe the mounted camera
  C                      free camera (W A S D, Space up, Ctrl down, Shift faster,
                         hold right mouse to look)
  N                      Tango TV: a live camera on whatever the islanders are up to
                         (A / D pick somebody, W let the island choose, Tab faster,
                         N or V back to the rover, C fly on from there)
  Alt (hold) + mouse     look around the rover; mouse wheel zooms
  M                      map (pin, GPS) / Shift+M minimap
  L                      logbook of places found
  P                      pause; Escape closes a panel or opens the menu
  F6 / F9                save / load

Flags:
  -h, --help                 print this help and exit
  --new                      start afresh instead of continuing the save
  --minute M                 start at island minute M (default 5060: day 3, 12:20)
  --at X Z [HEADING]         start with the rover at X,Z facing HEADING degrees
  --window-size W H          window or capture size (default 1440 900)

Capture (render one or more PNGs under target/ without a window, then exit):
  --windowless-capture SHA   required last; SHA is echoed in the report
  --capture-harbor           the game as it opens, rover in the depot yard (target/harbor.png)
  --capture-town X Z SPAN    look down at X,Z from the south, SPAN metres across (target/town.png)
  --capture-pose EX EY EZ at TX TY TZ FOV
                             camera at E looking at T (target/pose.png)
  --capture-views JSON       several of the above: [[x,z,span], null, ...] where null is
                             the harbor view (target/view-N.png)

Playtest (drive the real game from files in a mailbox folder):
  --isolated-playtester-v1 MAILBOX SHA [--windowless]
                             see HOWTORUN.md for the request format
";

#[derive(Resource)]
pub struct Island(pub Arc<World>);

#[derive(Component)]
pub struct MainCam;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CamMode {
    Chase,
    Mount,
    Free,
    /// Tango TV: a director's camera on whatever the islanders are up to.
    Tv,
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
    mount: mount::Mount,
    chase: chase::Chase,
    dash: hud::Dash,
    traction: hud::Traction,
    /// What the player's hands (or a harness) are holding.
    pub held: Controls,
    /// A stand-in driver working the controls, for playtests.
    pub driver: Option<Driver>,
    /// Simulation steps per frame: 1 normally.
    pub rate: u32,
    pub banner: Option<(String, f32)>,
    /// A pin dropped on the map to steer by.
    pub pin: Option<Vec2>,
    pub minimap: bool,
    pub gps: bool,
    /// Frame time to use instead of the real clock (windowless runs).
    pub fixed_dt: Option<f32>,
    slot: Option<storage::Slot>,
    storage_error: Option<String>,
    pub recover_hold: f32,
    pub quit: bool,
    pub shot: Option<Shot>,
    pub hide_hud: bool,
    /// A playtest is between requests: the island waits for the next one.
    pub waiting: bool,
    /// Held still for a picture: paused without saying so.
    pub still: bool,
    /// Seconds since the game opened, for the opening hint.
    pub age: f32,
    /// A point a stand-in operator is working the claw towards.
    pub reach: Option<Vec3>,
    assist: Option<assist::Assist>,
    /// Tango TV's director. It keeps its subject while the set is off.
    pub tv: Option<tango_core::tv::Director>,
    /// The spanners are out at a charging post: which setting they are on.
    pub bench: Option<usize>,
    /// Whoever or whatever is being looked at closely.
    pub look: Option<tango_core::inspect::Subject>,
    /// Where the camera stood and which way it faced on the last frame.
    pub view: (Vec3, Vec3),
}

impl Play {
    fn new(game: Game, slot: Option<storage::Slot>, windowless: bool) -> Self {
        Self {
            game,
            paused: false,
            panel: Panel::None,
            cam: CamMode::Chase,
            mount: Default::default(),
            chase: Default::default(),
            dash: Default::default(),
            traction: Default::default(),
            held: Controls::default(),
            driver: None,
            rate: 1,
            banner: None,
            pin: None,
            minimap: false,
            gps: false,
            fixed_dt: windowless.then_some(1.0 / 60.0),
            slot,
            storage_error: None,
            recover_hold: 0.0,
            quit: false,
            shot: None,
            hide_hud: false,
            waiting: false,
            still: false,
            age: 0.0,
            reach: None,
            assist: None,
            tv: None,
            bench: None,
            look: None,
            view: (Vec3::ZERO, Vec3::NEG_Z),
        }
    }

    fn toggle_pin(&mut self, p: Vec2) {
        self.pin = if self.pin.is_some_and(|old| old.distance(p) < 60.0) { None } else { Some(p) };
    }

    fn toggle_minimap(&mut self) {
        self.minimap = !self.minimap;
        if self.panel == Panel::Map {
            self.panel = Panel::None;
        }
    }

    fn cycle_mount(&mut self) {
        let label = self.mount.cycle();
        self.banner = Some((label.into(), 1.6));
    }

    /// Take the spanners off the post, or hang them back.
    pub fn toggle_bench(&mut self) {
        if self.bench.take().is_some() {
            return;
        }
        if self.game.at_post() {
            self.assist = None;
            self.reach = None;
            self.driver = None;
            self.held = Controls::default();
            self.bench = Some(0);
        } else {
            self.say("NO SPANNERS HERE  park beside a charging post");
        }
    }

    /// Move the setting the spanners are on by a hole.
    pub fn bench_turn(&mut self, by: i8) -> bool {
        let Some(dial) = self.bench.map(|k| tango_core::setup::Dial::ALL[k]) else {
            return false;
        };
        self.game.turn_dial(dial, by)
    }

    fn toggle_assist(&mut self) {
        self.reach = None;
        self.held.reach = 0.0;
        self.assist = self.assist.is_none().then(assist::Assist::default);
    }

    fn claw(&mut self, close: bool) -> Option<usize> {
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
    fn look_range(&self) -> f32 {
        if matches!(self.cam, CamMode::Free | CamMode::Tv) || self.shot.is_some() { 160.0 } else { 45.0 }
    }

    /// Look closely at whatever is in the middle of the view (or under the
    /// pointer); again for the next nearest thing, and off after the last.
    pub fn look_closer(&mut self) {
        let (eye, forward) = match &self.assist {
            Some(a) => a.ray(&self.game),
            None => self.view,
        };
        let seen = tango_core::inspect::rank(&self.game, eye, forward, self.look_range());
        self.look = match self.look.and_then(|now| seen.iter().position(|s| *s == now)) {
            Some(k) => seen.get(k + 1).copied(),
            None => seen.first().copied(),
        };
    }

    /// Switch Tango TV on or off. The rover stays where it is, hands off.
    pub fn toggle_tv(&mut self) {
        if self.cam == CamMode::Tv {
            self.cam = CamMode::Chase;
            return;
        }
        self.cam = CamMode::Tv;
        self.assist = None;
        self.mount.release();
        self.held = Controls::default();
        match &mut self.tv {
            // Somebody the viewer chose is still theirs; otherwise look afresh.
            Some(tv) if tv.pinned => {}
            _ => self.tv = Some(tango_core::tv::Director::new(&self.game)),
        }
    }

    pub fn say(&mut self, text: impl Into<String>) {
        self.banner = Some((text.into(), 6.0));
    }

    fn save(&mut self) -> bool {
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

    fn load(&mut self, opening: bool) {
        let Some(slot) = &mut self.slot else { return };
        match slot.load(&mut self.game) {
            Ok(true) => {
                self.storage_error = None;
                self.say(if opening { "WELCOME BACK" } else { "LOADED" });
            }
            Ok(false) if !opening => self.say("NO SAVE YET"),
            Ok(false) => {}
            Err(e) => self.storage_error = Some(format!("SAVE PROTECTED · LOAD FAILED: {e}")),
        }
    }
}

#[derive(Resource)]
pub struct Rig {
    yaw: f32,
    /// How far the view has turned to take in an islander at the rover.
    company: f32,
    turn: f32,
    guest: usize,
    linger: f32,
    focus: Vec3,
    free_eye: Vec3,
    free_yaw: f32,
    free_pitch: f32,
}

fn arg_after<'a>(args: &'a [String], flag: &str) -> Option<&'a [String]> {
    args.iter().position(|a| a == flag).map(|i| &args[i + 1..])
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "--help" || a == "-h") {
        print!("{HELP}");
        return;
    }
    let seed = args.first().and_then(|a| a.parse::<u32>().ok()).unwrap_or(42);
    let launch = match harness::parse(&args) {
        Ok(launch) => launch,
        Err(why) => {
            eprintln!("{why}\nsee --help");
            std::process::exit(2);
        }
    };
    let windowless = launch.windowless();
    let size = arg_after(&args, "--window-size")
        .and_then(|rest| Some((rest.first()?.parse::<u32>().ok()?, rest.get(1)?.parse::<u32>().ok()?)))
        .filter(|(w, h)| (640..=4096).contains(w) && (480..=4096).contains(h))
        .unwrap_or((1440, 900));

    let world = Arc::new(World::new(seed));
    let mut game = Game::in_world(world.clone(), tango_core::island::START, tango_core::island::START_HEADING);
    let ordinary = matches!(launch, harness::Launch::Play);
    let slot = match &launch {
        harness::Launch::Play => storage::Slot::player(),
        harness::Launch::Mailbox { root, .. } => Some(storage::Slot::new(root.join("session"))),
        harness::Launch::Capture { .. } => None,
    };
    if let Some(m) = arg_after(&args, "--minute").and_then(|r| r.first()?.parse::<f64>().ok()) {
        game.clock = m * 60.0;
    }
    if let Some(rest) = arg_after(&args, "--at")
        && let (Some(x), Some(z)) = (rest.first().and_then(|v| v.parse().ok()), rest.get(1).and_then(|v| v.parse().ok()))
    {
        let heading = rest.get(2).and_then(|v| v.parse::<f32>().ok()).unwrap_or(0.0).to_radians();
        game.place_rover(Vec2::new(x, z), heading);
    }
    let still = matches!(launch, harness::Launch::Capture { .. });
    if still {
        // A still is one paused moment: let the rover settle on its springs,
        // then hold the island at the requested minute for every view.
        let minute = game.clock;
        for _ in 0..120 {
            game.tick(&Controls::default(), 1.0 / 60.0);
        }
        game.clock = minute;
        game.events.clear();
    }
    let mut play = Play::new(game, slot, windowless);
    play.paused = still;
    play.still = still;
    if ordinary && play.slot.is_none() {
        play.storage_error = Some("NO SAVE FOLDER · Set TANGO_SAVE_DIR".into());
    } else if ordinary && !args.iter().any(|a| a == "--new") {
        play.load(true);
    }
    println!("Isle of Tango seed {seed}, minute {:.0}", play.game.clock / 60.0);

    let mut plugins = DefaultPlugins.set(WindowPlugin {
        primary_window: (!windowless).then(|| Window {
            title: "Isle of Tango".into(),
            resolution: size.into(),
            ..default()
        }),
        close_when_requested: !ordinary,
        exit_condition: if windowless { bevy::window::ExitCondition::DontExit } else { bevy::window::ExitCondition::OnAllClosed },
        ..default()
    });
    if windowless {
        // No display server: a paced loop ticks the app and cameras draw to an image.
        plugins = plugins
            .disable::<bevy::winit::WinitPlugin>()
            .set(bevy::render::RenderPlugin { synchronous_pipeline_compilation: true, ..default() })
            .disable::<bevy::render::pipelined_rendering::PipelinedRenderingPlugin>();
    }
    let focus = Vec2::new(play.game.rover.pos.x, play.game.rover.pos.z);
    let rig = Rig {
        yaw: play.game.rover.heading(),
        company: 0.0,
        turn: 0.0,
        guest: 0,
        linger: 0.0,
        focus: play.game.rover.pos,
        free_eye: play.game.rover.pos + Vec3::new(0.0, 3.0, 6.0),
        free_yaw: 0.0,
        free_pitch: -0.3,
    };
    let mut app = App::new();
    app.insert_resource(ClearColor(Color::srgb(0.7, 0.8, 0.9)))
        .insert_resource(bevy_egui::EguiGlobalSettings { auto_create_primary_context: false, ..default() })
        .add_plugins(plugins)
        .add_plugins(EguiPlugin::default())
        // New letters are drawn into the font sheet in the same frame as the
        // words that need them; unordered, that frame shows blanks instead.
        .configure_sets(PostUpdate, bevy_egui::EguiPostUpdateSet::PostProcessOutput.before(bevy::asset::AssetEventSystems))
        .insert_resource(Island(world))
        .init_resource::<spray::Spray>()
        .insert_resource(play)
        .insert_resource(rig)
        .insert_resource(terrain::Focus(focus))
        .insert_resource(harness::Target { windowless, size })
        .add_systems(Startup, (setup_camera, terrain::setup, scene::setup, wild::setup, spray::setup, rover_view::setup, bot_view::setup, people_view::setup, ferry_view::setup, flock_view::setup, burn_view::setup, sky::setup))
        .add_systems(
            Update,
            (hands, harness::drive, simulate, spray::draw, (rover_view::sync, wear_view::sync, walls_view::sync).chain(), rover_view::face, rover_view::lights, bot_view::sync, people_view::sync, (flock_view::sync, burn_view::sync), (ferry_view::sync, scene::cargo, scene::tins, scene::works, scene::engine, scene::lamp).chain(), (camera_rig, look_fades).chain(), terrain::follow, wild::follow, (sky::sync, scene::light).chain(), scene::jetty_power, village::lights, village::breeze, harness::capture, leave).chain(),
        )
        .add_systems(EguiPrimaryContextPass, hud::draw);
    if windowless {
        app.add_plugins(bevy::app::ScheduleRunnerPlugin::run_loop(std::time::Duration::from_secs_f64(1.0 / 60.0)));
        harness::install(&mut app, size);
    }
    app.insert_resource(harness::Session::new(launch));
    if let AppExit::Error(code) = app.run()
        && windowless
    {
        std::process::exit(i32::from(code.get()));
    }
}

fn setup_camera(mut commands: Commands, target: Res<harness::Target>) {
    commands.spawn((
        Camera3d::default(),
        harness::camera_target(target.windowless),
        MainCam,
        bevy_egui::PrimaryEguiContext,
        Projection::Perspective(PerspectiveProjection { fov: 1.05, near: 0.05, far: 30000.0, ..default() }),
        Transform::from_xyz(0.0, 100.0, 0.0),
        scene::fog(),
    ));
}

/// The player's hands on the keyboard and mouse.
fn hands(
    window: Option<Single<&Window, With<bevy::window::PrimaryWindow>>>,
    mut cursor: Option<Single<&mut bevy::window::CursorOptions, With<bevy::window::PrimaryWindow>>>,
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    motion: Res<AccumulatedMouseMotion>,
    scroll: Res<AccumulatedMouseScroll>,
    time: Res<Time>,
    target: Res<harness::Target>,
    mut play: ResMut<Play>,
    mut rig: ResMut<Rig>,
) {
    if target.windowless {
        return;
    }
    let dt = time.delta_secs();
    let down = |a: KeyCode, b: KeyCode| keys.pressed(a) || keys.pressed(b);
    let axis = |plus: bool, minus: bool| (plus as i32 - minus as i32) as f32;
    if keys.just_pressed(KeyCode::Escape) {
        if play.bench.is_some() && play.panel == Panel::None {
            play.bench = None;
        } else if play.look.is_some() && play.panel == Panel::None {
            // Put the card away first.
            play.look = None;
        } else {
            play.panel = if play.panel == Panel::None { Panel::Menu } else { Panel::None };
            play.paused = play.panel == Panel::Menu;
        }
    }
    if keys.just_pressed(KeyCode::KeyI) && play.panel == Panel::None {
        play.look_closer();
    }
    if keys.just_pressed(KeyCode::KeyP) {
        play.paused = !play.paused;
    }
    if keys.just_pressed(KeyCode::KeyM) {
        if down(KeyCode::ShiftLeft, KeyCode::ShiftRight) {
            play.toggle_minimap();
        } else {
            play.panel = if play.panel == Panel::Map { Panel::None } else { Panel::Map };
        }
    }
    if keys.just_pressed(KeyCode::KeyL) {
        play.panel = if play.panel == Panel::Log { Panel::None } else { Panel::Log };
    }
    if keys.just_pressed(KeyCode::KeyV) {
        play.cam = if play.cam == CamMode::Chase { CamMode::Mount } else { CamMode::Chase };
    }
    if keys.just_pressed(KeyCode::KeyN) {
        play.toggle_tv();
    }
    if play.cam == CamMode::Tv {
        let working = play.panel == Panel::None && !play.paused;
        if let Some(cursor) = &mut cursor {
            let grab = if working { bevy::window::CursorGrabMode::Locked } else { bevy::window::CursorGrabMode::None };
            if cursor.grab_mode != grab {
                cursor.grab_mode = grab;
                cursor.visible = !working;
            }
        }
        play.held = Controls::default();
        play.recover_hold = 0.0;
        play.rate = 1;
        if working {
            // V goes straight back to the rover; C flies on from where the set was looking.
            if keys.just_pressed(KeyCode::KeyV) {
                play.cam = CamMode::Chase;
            } else if keys.just_pressed(KeyCode::KeyC) {
                play.cam = CamMode::Free;
            }
            let play = &mut *play;
            if let Some(tv) = &mut play.tv {
                if keys.just_pressed(KeyCode::KeyD) || keys.just_pressed(KeyCode::ArrowRight) {
                    tv.step_channel(&play.game, 1);
                }
                if keys.just_pressed(KeyCode::KeyA) || keys.just_pressed(KeyCode::ArrowLeft) {
                    tv.step_channel(&play.game, -1);
                }
                if keys.just_pressed(KeyCode::KeyW) || keys.just_pressed(KeyCode::ArrowUp) {
                    tv.release();
                }
            }
            // Nobody is driving: the island can be let run on.
            if keys.pressed(KeyCode::Tab) && play.game.parked() && play.driver.is_none() {
                play.rate = 10;
            }
        }
        return;
    }
    if keys.just_pressed(KeyCode::KeyC) {
        play.cam = if play.cam == CamMode::Free { CamMode::Chase } else { CamMode::Free };
        if play.cam == CamMode::Free {
            let back = Quat::from_rotation_y(-rig.yaw) * Vec3::new(0.0, 1.2, 3.5);
            rig.free_eye = play.game.rover.pos + back;
            rig.free_yaw = rig.yaw;
            rig.free_pitch = -0.25;
        }
    }
    if keys.just_pressed(KeyCode::F6) {
        play.save();
    }
    if keys.just_pressed(KeyCode::F9) {
        play.load(false);
    }
    if play.cam == CamMode::Free || keys.just_pressed(KeyCode::KeyV) || keys.just_pressed(KeyCode::F9) {
        play.assist = None;
    } else if keys.just_pressed(KeyCode::KeyQ) && play.panel == Panel::None && !play.paused {
        play.toggle_assist();
    }
    // The mouse belongs to the arm while driving, and to the pointer
    // whenever a panel is open.
    let working = play.panel == Panel::None && !play.paused;
    if let Some(cursor) = &mut cursor {
        let grab = if working { bevy::window::CursorGrabMode::Locked } else { bevy::window::CursorGrabMode::None };
        if cursor.grab_mode != grab {
            cursor.grab_mode = grab;
            cursor.visible = !working;
        }
    }
    let free = play.cam == CamMode::Free;
    let looking = if free { mouse.pressed(MouseButton::Right) || working } else { keys.pressed(KeyCode::AltLeft) || keys.pressed(KeyCode::AltRight) };
    let mounted = play.cam == CamMode::Mount && play.assist.is_none();
    if mounted && working && keys.just_pressed(KeyCode::KeyK) {
        play.game.rover.glass.wipe();
    }
    if mounted && working && keys.just_pressed(KeyCode::KeyJ) {
        play.cycle_mount();
    }
    if !mounted || !working || !looking {
        play.mount.release();
    }
    if play.cam == CamMode::Free {
        if looking {
            rig.free_yaw += motion.delta.x * 0.004;
            rig.free_pitch = (rig.free_pitch - motion.delta.y * 0.004).clamp(-1.5, 1.5);
        }
        let speed = if keys.pressed(KeyCode::ShiftLeft) { 60.0 } else { 8.0 };
        let turn = Quat::from_rotation_y(-rig.free_yaw) * Quat::from_rotation_x(rig.free_pitch);
        let step = turn * Vec3::new(axis(down(KeyCode::KeyD, KeyCode::ArrowRight), down(KeyCode::KeyA, KeyCode::ArrowLeft)), 0.0, -axis(down(KeyCode::KeyW, KeyCode::ArrowUp), down(KeyCode::KeyS, KeyCode::ArrowDown)))
            + Vec3::Y * axis(keys.pressed(KeyCode::Space), keys.pressed(KeyCode::ControlLeft));
        rig.free_eye += step * speed * dt;
        play.held = Controls::default();
        return;
    }
    if working && keys.just_pressed(KeyCode::KeyU) {
        play.toggle_bench();
    }
    // Spanners out: the driving keys choose a setting and move it a hole.
    if let Some(row) = play.bench.filter(|_| working) {
        let n = tango_core::setup::Dial::ALL.len();
        if keys.just_pressed(KeyCode::KeyS) || keys.just_pressed(KeyCode::ArrowDown) {
            play.bench = Some((row + 1) % n);
        }
        if keys.just_pressed(KeyCode::KeyW) || keys.just_pressed(KeyCode::ArrowUp) {
            play.bench = Some((row + n - 1) % n);
        }
        if keys.just_pressed(KeyCode::KeyD) || keys.just_pressed(KeyCode::ArrowRight) {
            play.bench_turn(1);
        }
        if keys.just_pressed(KeyCode::KeyA) || keys.just_pressed(KeyCode::ArrowLeft) {
            play.bench_turn(-1);
        }
        if play.assist.is_none() && !mounted {
            play.chase.adjust(looking, motion.delta, scroll.delta.y);
        }
        play.held = Controls::default();
        play.rate = 1;
        play.recover_hold = 0.0;
        return;
    }
    if working && keys.just_pressed(KeyCode::KeyO) {
        play.dash.cycle();
    }
    if working && keys.just_pressed(KeyCode::KeyH) {
        play.game.toggle_lights();
    }
    if working && keys.just_pressed(KeyCode::KeyY) {
        play.game.rover.drive.cycle();
    }
    if working && keys.just_pressed(KeyCode::KeyB) {
        play.game.rover.tyres.toggle();
    }
    // The dial under the screen on the nose: one click each way.
    if working && keys.just_pressed(KeyCode::KeyE) {
        play.game.face.turn(1);
    }
    if working && keys.just_pressed(KeyCode::KeyG) {
        play.game.face.turn(-1);
    }
    if let Some(a) = &mut play.assist {
        if !working || looking {
            a.active = false;
            if working {
                a.orbit += motion.delta * Vec2::new(0.005, 0.004);
                a.orbit.y = a.orbit.y.clamp(-0.53, 0.36);
            }
        } else if motion.delta != Vec2::ZERO && let Some(window) = window {
            let size = window.physical_size().as_vec2().max(Vec2::ONE);
            let bounds = size * 0.48 / size.y;
            a.cursor = (a.cursor + motion.delta / size.y).clamp(-bounds, bounds);
            a.active = true;
        }
    } else if mounted {
        if working && looking {
            play.mount.look(motion.delta, scroll.delta.y);
        }
    } else {
        play.chase.adjust(working && looking, motion.delta, if working { scroll.delta.y } else { 0.0 });
    }
    play.held = Controls {
        throttle: axis(down(KeyCode::KeyW, KeyCode::ArrowUp), down(KeyCode::KeyS, KeyCode::ArrowDown)),
        steer: axis(down(KeyCode::KeyD, KeyCode::ArrowRight), down(KeyCode::KeyA, KeyCode::ArrowLeft)),
        handbrake: keys.pressed(KeyCode::Space),
        right: keys.pressed(KeyCode::KeyT),
        wrist: axis(keys.pressed(KeyCode::KeyX), keys.pressed(KeyCode::KeyZ)),
        reach: if play.assist.is_some() { 0.0 } else { axis(keys.pressed(KeyCode::KeyR), keys.pressed(KeyCode::KeyF)) },
    };
    if working {
        if !looking && play.assist.is_none() {
            play.game.arm.nudge(motion.delta.x * 0.004, -motion.delta.y * 0.004);
        }
        if mouse.just_pressed(MouseButton::Left) {
            play.claw(true);
        }
        if mouse.just_pressed(MouseButton::Right) {
            play.claw(false);
        }
    }
    // Parked with nothing to do but wait: let the island get on with it.
    play.rate = if working && keys.pressed(KeyCode::Tab) && play.game.parked() && play.driver.is_none() { 10 } else { 1 };
    // Recovery is a deliberate, held request.
    if keys.pressed(KeyCode::Backspace) && !play.paused {
        play.recover_hold += dt;
        if play.recover_hold > 1.5 {
            play.recover_hold = 0.0;
            play.game.recover();
        }
    } else {
        play.recover_hold = 0.0;
    }
}

fn simulate(time: Res<Time>, mut play: ResMut<Play>, mut spray: ResMut<spray::Spray>) {
    let dt = play.fixed_dt.unwrap_or(time.delta_secs());
    play.age += dt;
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
        play.bench = None;
    }
    for _ in 0..play.rate {
        let play = &mut *play;
        let mut input = match &mut play.driver {
            Some(driver) => driver.controls(&play.game.rover),
            None => play.held,
        };
        if let Some(a) = &play.assist {
            input.reach = a.control(&mut play.game);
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
    let events: Vec<Event> = play.game.events.drain(..).collect();
    for event in events {
        match event {
            Event::Found(i) => {
                let name = play.game.world.places[i].name;
                play.say(format!("LOGGED  \u{00b7}  {name}"));
            }
            Event::Signpost(i) => {
                let world = play.game.world.clone();
                let boards: Vec<&str> = world.signs[i].fingers.iter().map(|f| world.places[f.place].name).collect();
                play.say(format!("SIGNPOST  \u{00b7}  {}  \u{00b7}  now on the map", boards.join(", ")));
            }
            Event::Flooded => play.say("WATER IN THE ELECTRICS  \u{00b7}  hold BACKSPACE to call for recovery"),
            Event::Recovered => play.say("CARRIED BACK TO DRY GROUND  \u{00b7}  half an hour gone"),
            Event::ChargerOn if play.banner.is_none() => play.say("CHARGING"),
            Event::Slipped(i) => {
                let name = play.game.items[i].kind.name();
                play.say(format!("LOST GRIP  \u{00b7}  {name}"));
            }
            Event::FishedOut(i) => {
                let name = play.game.items[i].kind.name();
                play.say(format!("{name} FISHED OUT OF THE WATER  \u{00b7}  put back where it came from"));
            }
            Event::JettyPower(true) => play.say("SALTGRASS JETTY  \u{00b7}  charger back online"),
            Event::JettyPower(false) => play.say("SALTGRASS JETTY  \u{00b7}  charger dark"),
            Event::Met(i) => {
                let line = format!("{}  \u{00b7}  {}", play.game.people[i].name.to_uppercase(), play.game.people[i].role);
                play.say(line);
            }
            Event::Handed(who, item) => {
                let name = play.game.people[who].name.to_uppercase();
                let what = play.game.errands.iter().find(|e| e.item == item).map_or("it", |e| e.what);
                if let Some(full) = play.game.tins.iter().find(|t| t.item == item).map(|t| t.full) {
                    play.say(if full { format!("{name} HAS THE DINNER TIN") } else { format!("{name} HAS THE EMPTY TIN") });
                } else if play.game.errands.iter().any(|e| e.item == item && e.find) {
                    play.say(format!("{name} KNOWS IT  \u{00b7}  {what}"));
                } else {
                    play.say(format!("{name} HAS THE PARCEL  \u{00b7}  {what}"));
                }
            }
            Event::Bumped(i) => {
                let name = play.game.people[i].name.to_uppercase();
                play.say(format!("RAN INTO {name}"));
            }
            Event::Righted(i) => {
                let name = play.game.people[i].name.to_uppercase();
                play.say(format!("{name} SET YOU BACK ON YOUR WHEELS"));
            }
            Event::PickedUp(e) => {
                let what = play.game.errands[e].what.to_uppercase();
                if play.game.errands[e].find {
                    play.say(format!("FOUND  \u{00b7}  {what}"));
                } else {
                    let name = play.game.people[play.game.errands[e].who].name.to_uppercase();
                    play.say(format!("ABOARD  \u{00b7}  {what} for {name}"));
                }
            }
            Event::Boarded => {
                let ferry = play.game.ferry;
                if ferry.berth.is_some() {
                    play.say(format!("ABOARD THE FERRY  \u{00b7}  sails {}  \u{00b7}  TAB passes the time", tango_core::ferry::hhmm(ferry.next.1)));
                }
            }
            Event::Sailed(east) => {
                let to = if east { tango_core::island::EAST_SLIP } else { tango_core::island::WEST_SLIP };
                play.say(format!("UNDER WAY  \u{00b7}  for {to}"));
            }
            Event::Landed(east) => {
                let at = if east { tango_core::island::EAST_SLIP } else { tango_core::island::WEST_SLIP };
                play.say(format!("RAMP DOWN  \u{00b7}  {at}"));
            }
            Event::MetBot => play.say(format!("{}  \u{00b7}  a cooler with a round of its own", tango_core::bot::NAME.to_uppercase())),
            Event::MetFlock => play.say("SORREL'S FLOCK  \u{00b7}  eight ewes and two lambs"),
            Event::Followed => play.say("THE DARK EWE IS FOLLOWING YOU"),
            Event::Herded(_) => play.say("BACK WITH THE FLOCK"),
            // What the islanders and the other cooler do with each other is there to be seen.
            Event::Loaded(..) | Event::SetUp(_) | Event::BotAnswered => {}
            // Finished work is something to come back and find.
            Event::Finished(_) => {}
            // An answer is a wave, a nod, an arm or a shrug: something to see, not to read.
            Event::Answered(i, tango_core::people::Answer::Directions(j)) => {
                let who = play.game.people[i].name;
                let place = play.game.world.places[j].name;
                play.say(format!("{who}  ·  {place}  ·  M for map"));
            }
            Event::Answered(..) => {}
            Event::Gifted(i) => {
                let name = play.game.people[i].name.to_uppercase();
                match tango_core::wear::Keepsake::of(i) {
                    Some(k) => play.say(format!("{name}  \u{00b7}  {}", k.deed())),
                    None => play.say(format!("{name} PUT SOMETHING ON YOUR ROVER")),
                }
            }
            // A scrape is there to be seen on the paint.
            Event::Scuffed => {}
            Event::Broke(h) => {
                let hole = play.game.holes[h];
                if !hole.by_bot {
                    let what = tango_core::walls::name(&play.game, hole.ob).to_uppercase();
                    play.say(format!("THROUGH THE BOARDS  \u{00b7}  {what}"));
                }
            }
            // Who found out and who mended it are there to be seen, and on the wall's card.
            Event::Noticed(_) | Event::Mended(_) => {}
            // The rover rising on its struts and the card say it.
            Event::Tuned(_) | Event::Refitted => {}
            Event::ChargerOn | Event::ChargerOff | Event::Knock(_) | Event::Took(_) | Event::Released(_) => {}
        }
    }
}

fn wrap(a: f32) -> f32 {
    (a + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI
}

/// Places the camera for whichever way the player is looking at the world.
fn camera_rig(
    time: Res<Time>,
    mut play: ResMut<Play>,
    mut rig: ResMut<Rig>,
    mut focus: ResMut<terrain::Focus>,
    mut cam: Single<(&mut Transform, &mut Projection), With<MainCam>>,
) {
    let play = &mut *play;
    let dt = play.fixed_dt.unwrap_or(time.delta_secs()).min(0.1);
    let rover = &play.game.rover;
    let world = &play.game.world;
    let mut fov = 1.05;
    // Keep the rig following even when another view is showing.
    let moving = rover.vel.length() > 0.8;
    let ease = 1.0 - (-3.2 * dt).exp();
    rig.yaw += wrap(rover.heading() - rig.yaw) * ease;
    if play.cam != CamMode::Chase || play.assist.is_some() {
        play.chase.held = false;
    }
    play.chase.follow(moving, dt);
    let want = rover.pos + Vec3::Y * 0.28;
    let snap = 1.0 - (-14.0 * dt).exp();
    rig.focus = if rig.focus.distance(want) > 5.0 { want } else { rig.focus.lerp(want, snap) };

    let (eye, look) = if let Some(shot) = play.shot {
        fov = shot.fov;
        focus.0 = Vec2::new(shot.target.x, shot.target.z);
        (shot.eye, shot.target)
    } else if let Some(a) = &play.assist {
        focus.0 = rover.pos.xz();
        *cam.0 = a.camera(&play.game);
        set_lens(&mut cam.1, assist::FOV, 0.05);
        return;
    } else {
        match play.cam {
            CamMode::Chase => {
                // Someone handling the rover or its load is worth turning to see.
                let busy = play.game.people.iter().position(|p| {
                    use tango_core::people::Doing::*;
                    matches!(p.doing, Fetching | Lifting(_) | Carrying | Setting(_) | Thanking(_) | ToRover | Righting(_) | Answering(_))
                });
                // Stay with them a moment after they are done.
                rig.linger = (rig.linger - dt).max(0.0);
                if let Some(i) = busy {
                    rig.guest = i;
                    rig.linger = 2.5;
                }
                let caller = play.game.people.get(rig.guest).filter(|p| rig.linger > 0.0 && !play.chase.held && !moving && p.pos.distance(rover.pos) < 9.0);
                let slow = 1.0 - (-2.2 * dt).exp();
                rig.company += (if caller.is_some() { 1.0 } else { 0.0 } - rig.company) * slow;
                let mut toward = rig.focus;
                if let Some(p) = caller {
                    let to = p.pos - rover.pos;
                    // Stand off to one side so the rover does not hide them.
                    let want = wrap(to.x.atan2(-to.z) - 0.35 - rig.yaw);
                    rig.turn += wrap(want - rig.turn) * slow;
                    toward = rover.pos.lerp(p.pos + Vec3::Y * (p.build.height * 0.55), 0.6);
                }
                let k = rig.company;
                let yaw = rig.yaw + play.chase.orbit.x * (1.0 - k) + rig.turn * k;
                let pitch = (0.3 + play.chase.orbit.y).clamp(0.05, 1.45);
                let back = Vec3::new(-yaw.sin(), 0.0, yaw.cos());
                let dist = play.chase.distance * (1.0 + 0.5 * k);
                let mut eye = play.chase.eye(world, rig.focus, back, pitch, dist, dt);
                // Never inside somebody: look over their head instead.
                for p in &play.game.people {
                    if p.pos.xz().distance(eye.xz()) < 0.9 && !matches!(p.doing, tango_core::people::Doing::Indoors) {
                        eye.y = eye.y.max(p.pos.y + p.build.height + 0.45);
                    }
                }
                // Never under the ground.
                eye.y = eye.y.max(world.height(eye.x, eye.z).max(world.water_level(eye.x, eye.z)) + 0.25);
                focus.0 = Vec2::new(rover.pos.x, rover.pos.z);
                // Look a little past the rover so the way ahead is in frame.
                let room = ((eye.xz().distance(rig.focus.xz()) - 0.8) / 1.4).clamp(0.0, 1.0);
                let road = rig.focus + (-back * 0.9 + Vec3::Y * 0.1) * room;
                (eye, road.lerp(toward, k * room))
            }
            CamMode::Mount => {
                let (aim, fov) = play.mount.view(rover.rot, dt);
                let eye = rover.pos + rover.rot * mount::lens(&rover.spec);
                focus.0 = Vec2::new(rover.pos.x, rover.pos.z);
                cam.0.translation = eye;
                cam.0.rotation = aim;
                set_lens(&mut cam.1, fov, 0.009);
                return;
            }
            CamMode::Tv => {
                // The director's clock stops with the island's.
                let held = play.paused || play.waiting || play.still;
                let tv = play.tv.get_or_insert_with(|| tango_core::tv::Director::new(&play.game));
                let view = tv.step(&play.game, if held { 0.0 } else { dt });
                fov = view.fov;
                focus.0 = view.look.xz();
                // Leaving the set, free flight starts from where it was looking.
                rig.free_eye = view.eye;
                let to = view.look - view.eye;
                rig.free_yaw = to.x.atan2(-to.z);
                rig.free_pitch = to.y.atan2(to.xz().length());
                (view.eye, view.look)
            }
            CamMode::Free => {
                let mut eye = rig.free_eye;
                eye.y = eye.y.max(world.height(eye.x, eye.z) + 0.2);
                rig.free_eye = eye;
                focus.0 = Vec2::new(eye.x, eye.z);
                let turn = Quat::from_rotation_y(-rig.free_yaw) * Quat::from_rotation_x(rig.free_pitch);
                (eye, eye + turn * Vec3::NEG_Z)
            }
        }
    };
    *cam.0 = Transform::from_translation(eye).looking_at(look, Vec3::Y);
    set_lens(&mut cam.1, fov, 0.05);
}

/// Remember where the camera is for the next look, and put the card away
/// once whatever it is about has been left well behind.
fn look_fades(mut play: ResMut<Play>, cam: Single<&Transform, With<MainCam>>) {
    play.view = (cam.translation, cam.forward().as_vec3());
    if let Some(s) = play.look
        && let Some((at, size)) = tango_core::inspect::place_of(&play.game, s)
        && at.distance(cam.translation) - size > play.look_range() * 1.6
    {
        play.look = None;
    }
}

fn set_lens(projection: &mut Projection, fov: f32, near: f32) {
    if let Projection::Perspective(lens) = projection
        && (lens.fov != fov || lens.near != near)
    {
        lens.fov = fov;
        lens.near = near;
    }
}

fn leave(mut play: ResMut<Play>, mut close: MessageReader<bevy::window::WindowCloseRequested>, mut exit: MessageWriter<AppExit>) {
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
