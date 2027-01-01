// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The player's hands: keyboard, mouse and controller, all at once and with
//! nothing to set up. Which key does what is in `binds`. Looking about never steers, and steering never takes
//! the view out of the player's hand.
//!
//! Whichever camera is up decides what the hands are doing: driving, flying
//! or changing channel. A playtest presses these same keys (`Fingers`).

use crate::binds::{self, Act, Held};
use crate::camera::Rig;
use crate::pad::{Btn, Pad};
use crate::{CamMode, Play, Stage, chart, chomp, look, menu};
use bevy::input::mouse::{AccumulatedMouseMotion, AccumulatedMouseScroll, MouseScrollUnit};
use bevy::prelude::*;
use bevy::window::{CursorGrabMode, CursorOptions, PrimaryWindow};
use tango_core::chase::wrap;
use tango_core::rover::Controls;

/// How far a stick held right over turns the view, in mouse pixels a second.
const STICK: f32 = 620.0;
/// A glance aside is held this long before the view follows the road again, s.
const GLANCE: f32 = 1.4;
/// Held this long, the tow button sends for a tow, s.
const TOW: f32 = 0.7;
/// Held this long, the controller's map button folds the map into the corner, s.
const FOLD: f32 = 0.35;
/// The free camera: how fast it flies, m/s, and how much faster in a hurry.
const FLIES: f32 = 9.0;
const HURRY: f32 = 6.0;

/// What the hands remember from one frame to the next.
#[derive(Default)]
pub struct Habit {
    /// How long the tow button has been down.
    tow: f32,
    was_paused: bool,
    /// How long the controller's map button has been down.
    map: Option<f32>,
}

/// Keys a playtest is holding, one handful after another, and for how long, s.
#[derive(Resource, Default)]
pub struct Fingers {
    pub queue: std::collections::VecDeque<(Vec<Finger>, f32)>,
    held: Vec<Finger>,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Finger {
    Key(KeyCode),
    Click,
    /// The mouse moving, in pixels a second.
    Move(Vec2),
}

impl Finger {
    /// As typed in a playtest: `W`, `SPACE`, `UP`, `CLICK`, `LOOK300x-40`.
    pub fn named(word: &str) -> Option<Finger> {
        let word = word.to_uppercase();
        if let Some(by) = word.strip_prefix("LOOK") {
            let (x, y) = by.split_once('X')?;
            let by = Vec2::new(x.parse().ok()?, y.parse().ok()?);
            return by.is_finite().then_some(Finger::Move(by));
        }
        match word.as_str() {
            "CLICK" => Some(Finger::Click),
            "ESC" => Some(Finger::Key(KeyCode::Escape)),
            word => binds::key(word).map(Finger::Key),
        }
    }
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Fingers>()
        .add_systems(Update, (press.before(hands), hands).in_set(Stage::Input))
        .add_systems(PostUpdate, hold_mouse);
}

/// A playtest's keys go down and come up like anybody's.
fn press(mut fingers: ResMut<Fingers>, play: Res<Play>, mut keys: ResMut<ButtonInput<KeyCode>>, mut mouse: ResMut<ButtonInput<MouseButton>>, mut motion: ResMut<AccumulatedMouseMotion>) {
    if play.waiting || (fingers.queue.is_empty() && fingers.held.is_empty()) {
        return;
    }
    let dt = play.fixed_dt.unwrap_or(play.frame_dt);
    let now = fingers.queue.front().map(|(held, _)| held.clone()).unwrap_or_default();
    for f in fingers.held.iter().filter(|f| !now.contains(f)) {
        match f {
            Finger::Key(k) => keys.release(*k),
            Finger::Click => mouse.release(MouseButton::Left),
            Finger::Move(_) => {}
        }
    }
    for f in &now {
        match f {
            Finger::Key(k) => keys.press(*k),
            Finger::Click => mouse.press(MouseButton::Left),
            Finger::Move(by) => motion.delta += *by * dt,
        }
    }
    fingers.held = now;
    if let Some((_, left)) = fingers.queue.front_mut() {
        *left -= dt;
        if *left <= 0.0 {
            fingers.queue.pop_front();
        }
    }
}

/// The mouse belongs to the view while there is one to turn. The system can
/// refuse, so what it shows is set by itself.
fn hold_mouse(window: Option<Single<(&Window, &mut CursorOptions), With<PrimaryWindow>>>, play: Res<Play>) {
    let Some(window) = window else { return };
    let (window, mut cursor) = window.into_inner();
    let hold = window.focused && play.workshop.is_none() && !play.menu_up() && !play.chart.open && play.cam != CamMode::Cinema;
    let grab = if hold { CursorGrabMode::Locked } else { CursorGrabMode::None };
    if cursor.grab_mode != grab {
        cursor.grab_mode = grab;
    }
    if cursor.visible == hold {
        cursor.visible = !hold;
    }
}

#[allow(clippy::too_many_arguments)]
pub fn hands(
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    motion: Res<AccumulatedMouseMotion>,
    wheel: Res<AccumulatedMouseScroll>,
    pad: Res<Pad>,
    time: Res<Time>,
    window: Option<Single<&Window, With<PrimaryWindow>>>,
    mut play: ResMut<Play>,
    mut rig: ResMut<Rig>,
    mut habit: Local<Habit>,
) {
    let play = &mut *play;
    play.frame_dt = time.delta_secs();
    let dt = play.fixed_dt.unwrap_or(play.frame_dt).min(0.1);
    play.controls = Controls::default();
    play.game.talk.attended = play.at_the_wheel();
    if play.waiting || play.still.is_some() {
        if play.paused {
            habit.was_paused = true;
        } else {
            chomp::look(play);
        }
        return;
    }
    // A map shortcut must not cover the recovery menu during a save.
    if play.menu.leave.is_some() {
        habit.was_paused = true;
        habit.map = None;
        habit.tow = 0.0;
        crate::hurry::cancel(play);
        return;
    }
    play.menu.family = pad.family();
    if pad.look() != Vec2::ZERO || pad.walk() != Vec2::ZERO || Btn::ALL.iter().any(|b| pad.tapped(*b)) {
        play.by_pad = true;
    } else if motion.delta != Vec2::ZERO || keys.get_just_pressed().next().is_some() || mouse.get_just_pressed().next().is_some() {
        play.by_pad = false;
    }
    let binds = play.menu.binds;
    let held = |play: &Play| {
        let place = match play.cam {
            _ if play.chart.open => binds::MAP,
            CamMode::Cinema => binds::CINEMA,
            CamMode::Free => binds::FREE,
            CamMode::Chase | CamMode::Mount => binds::WHEEL,
        };
        Held { binds: &binds, keys: &keys, mouse: &mouse, pad: &pad, place }
    };
    let on = held(play);
    let esc = keys.just_pressed(KeyCode::Escape) || pad.tapped(Btn::Menu);
    let turn = motion.delta + pad.look() * STICK * dt;
    let scroll = match wheel.unit {
        MouseScrollUnit::Line => wheel.delta.y,
        MouseScrollUnit::Pixel => wheel.delta.y / 40.0,
    };
    if let Some(mut bench) = play.workshop.take() {
        let click = mouse.just_pressed(MouseButton::Left);
        let release = mouse.just_released(MouseButton::Left);
        if esc || pad.tapped(Btn::B) || mouse.just_pressed(MouseButton::Right) || on.tapped(Act::Hitch) {
            if !bench.cancel() { return; }
        } else if keys.just_pressed(KeyCode::KeyF) || pad.tapped(Btn::R3) {
            bench.toggle_builds(&play.game);
        } else if keys.just_pressed(KeyCode::KeyM) || pad.tapped(Btn::Rt) {
            bench.toggle_moves(&play.game);
        } else if keys.just_pressed(KeyCode::KeyP) || pad.tapped(Btn::L3) {
            bench.toggle_pack(&play.game);
        } else if keys.just_pressed(KeyCode::KeyC) || pad.tapped(Btn::Lt) {
            bench.toggle_arm(&play.game);
        } else if keys.just_pressed(KeyCode::KeyQ) || pad.tapped(Btn::Lb) {
            bench.turn(-1);
        } else if keys.just_pressed(KeyCode::KeyE) || pad.tapped(Btn::Rb) {
            bench.turn(1);
        } else if keys.just_pressed(KeyCode::Backspace) || pad.tapped(Btn::X) {
            bench.undo(&mut play.game);
        } else if keys.just_pressed(KeyCode::Tab) || pad.tapped(Btn::Y) {
            bench.store(&mut play.game);
        } else if keys.just_pressed(KeyCode::ArrowLeft) || pad.tapped(Btn::Left) {
            bench.navigate(&play.game,-1,0);
        } else if keys.just_pressed(KeyCode::ArrowRight) || pad.tapped(Btn::Right) {
            bench.navigate(&play.game,1,0);
        } else if keys.just_pressed(KeyCode::ArrowUp) || pad.tapped(Btn::Up) {
            bench.navigate(&play.game,0,-1);
        } else if keys.just_pressed(KeyCode::ArrowDown) || pad.tapped(Btn::Down) {
            bench.navigate(&play.game,0,1);
        } else if scroll != 0.0 || mouse.just_pressed(MouseButton::Middle) {
            bench.cycle(&play.game, if scroll > 0.0 { -1 } else { 1 });
        } else if keys.just_pressed(KeyCode::Enter) || pad.tapped(Btn::A) {
            bench.apply(&mut play.game);
        } else if (click || release || motion.delta != Vec2::ZERO) && let Some(w) = window
            && bench.pointer(&play.game, &w, click, release) {
            bench.apply(&mut play.game);
        }
        play.workshop = Some(bench);
        return;
    }
    if !esc && play.at_the_wheel() && on.tapped(Act::Hitch) && play.game.at_workshop() {
        habit.was_paused = true;
        (habit.tow, habit.map) = (0.0, None);
        crate::hurry::cancel(play);
        play.workshop = Some(crate::hints::Workshop::open(&play.game));
        return;
    }
    // The map can be spread out at any time, and the island waits for it.
    if play.chart.open {
        let fold = on.tapped(Act::Corner) || pad.tapped(Btn::Y);
        if fold || on.tapped(Act::Chart) || esc || pad.tapped(Btn::B) {
            play.chart.folded |= fold;
            play.chart.put_away();
        } else {
            let cursor = window.and_then(|w| Some((w.cursor_position()? / w.size() * 2.0 - 1.0) * Vec2::new(1.0, -1.0)));
            chart::hands(play, chart::Hands { on, turn: motion.delta, scroll, cursor, dt });
        }
        return;
    }
    // The next press is for the menu to give out, and does nothing itself.
    let free = !play.menu.listening();
    let was = habit.map.filter(|_| free);
    habit.map = match was {
        _ if free && on.pad_tapped(Act::Chart) => Some(0.0),
        Some(t) if on.pad_down(Act::Chart) => Some(t + dt),
        _ => None,
    };
    let kept = was.zip(habit.map).is_some_and(|(a, b)| a < FOLD && b >= FOLD);
    if kept || free && on.tapped(Act::Corner) {
        play.chart.folded = !play.chart.folded;
    }
    if free && on.key_tapped(Act::Chart) || was.is_some_and(|t| t < FOLD) && habit.map.is_none() {
        // Hands off everything, as for a pause.
        habit.was_paused = true;
        (habit.tow, habit.map) = (0.0, None);
        play.mount.release();
        crate::hurry::cancel(play);
        return play.chart.unfold(&play.game);
    }
    // A click to focus the window must never set a moving rover loose.
    let up = play.menu_up();
    let debug = !up && on.tapped(Act::DebugMenu);
    if up || esc || debug {
        habit.was_paused = true;
        habit.tow = 0.0;
        crate::hurry::cancel(play);
        if !up {
            play.paused = true;
            play.menu.unfold();
            if debug { play.menu.debug(&play.game); }
            return;
        }
        let cursor = window.and_then(|w| w.cursor_position());
        let moved = motion.delta != Vec2::ZERO;
        if !menu::hands(play, &mut rig, menu::Hands { esc, keys: &keys, mouse: &mouse, pad: &pad, moved, scroll, cursor }) {
            return;
        }
    }
    // Releasing the button while away cancels a wind-up without throwing.
    if std::mem::take(&mut habit.was_paused) {
        chomp::let_go(play);
    }
    if on.tapped(Act::Watch) {
        play.toggle_cinema();
    } else if on.tapped(Act::Fly) && play.cam != CamMode::Cinema {
        play.cam = if play.cam == CamMode::Free { CamMode::Chase } else { take_off(play, &mut rig) };
    } else if on.tapped(Act::Seat) {
        play.mount.release();
        play.cam = if play.cam == CamMode::Chase { CamMode::Mount } else { CamMode::Chase };
    }
    // From here on by the camera that is up now.
    let on = held(play);
    chomp::look(play);
    look::hands(play, on.down(Act::Closer) || on.down(Act::Study), dt);
    // Drawn in, the same hand turns the view as much less.
    let turn = turn * play.look.closer();
    crate::hurry::ask(play, on.down(Act::Time), dt);
    match play.cam {
        CamMode::Cinema => {
            let Some(cinema) = &mut play.cinema else { return };
            let (next, last) = (on.tapped(Act::Next), on.tapped(Act::Last));
            if next != last {
                cinema.step_channel(&play.game, if next { 1 } else { -1 });
            }
            if on.tapped(Act::Any) {
                cinema.release();
            }
        }
        CamMode::Free => {
            rig.free_yaw = wrap(rig.free_yaw + turn.x * 0.003);
            rig.free_pitch = (rig.free_pitch - turn.y * 0.003).clamp(-1.5, 1.5);
            let stick = pad.walk();
            let way = Vec3::new(on.axis(Act::Right, Act::Left) + stick.x, 0.0, stick.y - on.axis(Act::Ahead, Act::Back));
            let rise = on.axis(Act::Rise, Act::Sink);
            let hurry = on.down(Act::Hurry);
            let facing = Quat::from_rotation_y(-rig.free_yaw) * Quat::from_rotation_x(rig.free_pitch);
            let go = facing * way.clamp_length_max(1.0) + Vec3::Y * rise;
            rig.free_eye += go * FLIES * dt * if hurry { HURRY } else { 1.0 };
        }
        CamMode::Chase | CamMode::Mount if play.hurry.asked() => {
            // Brakes on, and nothing to do but look round.
            play.controls.handbrake = true;
            habit.tow = 0.0;
            glance(play, turn, scroll, dt);
            chomp::hands(play, false, false, dt);
        }
        CamMode::Chase | CamMode::Mount => {
            play.controls = Controls {
                throttle: on.axis(Act::Ahead, Act::Back),
                steer: (on.axis(Act::Right, Act::Left) + pad.steer()).clamp(-1.0, 1.0),
                handbrake: on.down(Act::Handbrake),
                jets: on.down(Act::Jets),
                legs: on.down(Act::Legs) || (on.down(Act::Jets) && play.game.rover.spec.legs_on_lever()),
            };
            // Seen enough of whatever was thrown. Chompy does nothing about that press: nobody could
            // see what he would do it to.
            let mut tapped = on.tapped(Act::Chompy);
            if (play.controls.throttle != 0.0 || play.controls.steer != 0.0 || tapped) && play.game.fling.watched.take().is_some() {
                tapped = false;
            }
            glance(play, turn, scroll, dt);
            if on.tapped(Act::Handbrake) {
                chomp::next_mount(play);
            }
            if on.tapped(Act::Lamps) {
                play.game.toggle_lights();
            }
            if on.tapped(Act::Hitch) && !play.game.take_picker() {
                play.game.hitch();
            }
            let was = habit.tow;
            habit.tow = if on.down(Act::Tow) { was + dt } else { 0.0 };
            if was < TOW && habit.tow >= TOW {
                play.game.recover();
            }
            chomp::hands(play, tapped, on.down(Act::Chompy), dt);
        }
    }
}

/// Turn the driver's view. It stays where it is put while the rover stands,
/// and comes back to the road a moment after the hand is off it on the move.
fn glance(play: &mut Play, turn: Vec2, scroll: f32, dt: f32) {
    let looking = turn != Vec2::ZERO || scroll != 0.0;
    let parked = play.game.rover.vel.length() < 0.8;
    // Keep the view off to the side while the driver lines up a throw.
    let aiming = matches!(play.game.arm.chompy.task, tango_core::chompy::Task::Swing(_) | tango_core::chompy::Task::Tug(_));
    play.glance = if looking { GLANCE } else if parked || aiming { play.glance } else { (play.glance - dt).max(0.0) };
    if play.cam == CamMode::Chase {
        play.chase.adjust(play.glance > 0.0, turn, scroll);
    } else if looking {
        play.mount.look(turn, scroll);
    } else if play.glance <= 0.0 {
        play.mount.release();
    }
}

/// The free camera leaves from where the player was looking.
fn take_off(play: &Play, rig: &mut Rig) -> CamMode {
    let (eye, to) = play.view;
    rig.free_eye = eye;
    rig.free_yaw = to.x.atan2(-to.z);
    rig.free_pitch = to.y.atan2(to.xz().length());
    CamMode::Free
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::pad::Raw;

    /// The real systems with nobody's window: keys in, rover out.
    pub(crate) fn desk() -> App {
        desk_with(Play::fresh())
    }

    fn desk_with(mut play: Play) -> App {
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

    fn play(app: &App) -> &Play {
        app.world().resource::<Play>()
    }

    #[test]
    fn debug_jump_drive_and_restore() {
        let mut app = desk();
        hold(&mut app, "W", 0.5);
        hold(&mut app, "F2", 0.05);
        assert!(play(&app).paused);
        let original = &play(&app).game;
        let here = original.rover.pos;
        let time = original.clock;
        let ground = original.world.clone();
        let snapshot = tango_core::game::save::snapshot(original).unwrap();
        hold(&mut app, "ENTER", 0.05);
        hold(&mut app, "ENTER", 0.05);
        assert!(!play(&app).menu_up());
        let start = play(&app).game.rover.pos;
        assert!(start.distance(here) > 5.);
        hold(&mut app, "W", 2.5);
        assert!(start.distance(play(&app).game.rover.pos) > 8.);
        hold(&mut app, "F2", 0.05);
        for key in ["UP", "UP", "UP", "ENTER", "ENTER"] {
            hold(&mut app, key, 0.05);
        }
        assert!(play(&app).game.clock > time + 60.);
        let path = format!("../../target/debug-{}.save", std::process::id());
        crate::save::now(play(&app), app.world().resource::<Rig>(), &path).unwrap();
        let saved = crate::save::open(std::path::Path::new(&path)).unwrap().unwrap().0;
        std::fs::remove_file(path).unwrap();
        assert_eq!((saved.clock, saved.rover.pos), (time, here));
        for key in ["F2", "UP", "UP", "ENTER"] {
            hold(&mut app, key, 0.05);
        }
        let restored = play(&app);
        assert!(restored.paused && restored.menu.original.is_none());
        assert!(std::sync::Arc::ptr_eq(&ground, &restored.game.world));
        assert!(snapshot == tango_core::game::save::snapshot(&restored.game).unwrap());
    }

    #[test]
    fn keys_drive_steer_stop_and_reverse() {
        let mut app = desk();
        let from = play(&app).game.rover.pos;
        hold(&mut app, "W", 1.0);
        assert!(play(&app).game.rover.speed() > 3.0, "{} m/s", play(&app).game.rover.speed());
        let heading = play(&app).game.rover.forward();
        hold(&mut app, "UP RIGHT", 0.4);
        assert!(heading.cross(play(&app).game.rover.forward()).y < -0.1, "D is not right");
        hold(&mut app, "SPACE", 2.5);
        assert!(play(&app).game.rover.vel.length() < 0.2 && play(&app).game.rover.pos.distance(from) > 2.0);
        hold(&mut app, "S", 1.0);
        assert!(play(&app).game.rover.speed() < -1.0);
    }

    fn protected_window(app: &mut App) -> Entity {
        let mut windows = WindowPlugin::default();
        crate::save::protect_window(app, &mut windows);
        app.add_plugins(windows);
        app.world_mut().query_filtered::<Entity, With<PrimaryWindow>>().single(app.world()).unwrap()
    }

    fn close_window(app: &mut App, window: Entity) {
        app.world_mut().write_message(bevy::window::WindowCloseRequested { window });
        frames(app, 1);
        assert!(play(app).paused && app.should_exit().is_none());
        await_departure(app);
    }

    fn await_departure(app: &mut App) {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while play(app).menu.leave.is_some() && app.should_exit().is_none() {
            assert!(std::time::Instant::now() < deadline);
            std::thread::sleep(std::time::Duration::from_millis(2));
            frames(app, 1);
        }
    }

    #[test]
    fn window_close_keeps_the_drive_until_storage_returns() {
        let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../target/close-{}", std::process::id()));
        let path = folder.join("drive.save");
        let mut app = desk();
        let window = protected_window(&mut app);
        crate::save::install(&mut app, path.to_str().unwrap().to_owned(), true);
        hold(&mut app, "W", 1.0);
        let here = play(&app).game.rover.pos;
        let clock = play(&app).game.clock;
        assert!(play(&app).game.rover.speed() > 3.0);
        hold(&mut app, "M", 0.1);
        assert!(play(&app).chart.open);
        close_window(&mut app, window);
        assert!(play(&app).paused && play(&app).menu.save_failed && !play(&app).chart.open);
        close_window(&mut app, window);
        assert!(app.should_exit().is_none() && app.world().get::<Window>(window).is_some());
        assert_eq!(play(&app).game.clock, clock);
        std::fs::create_dir(&folder).unwrap();
        hold(&mut app, "ENTER", 0.05);
        await_departure(&mut app);
        assert_eq!(app.should_exit(), Some(AppExit::Success));
        let (saved, _) = crate::save::open(&path).unwrap().unwrap();
        assert_eq!((saved.clock, saved.rover.pos), (clock, here));
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn quit_waits_for_the_drive_to_be_saved() {
        let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../target/quit-{}", std::process::id()));
        let path = folder.join("drive.save");
        let mut app = desk();
        crate::save::install(&mut app, path.to_str().unwrap().to_owned(), true);
        hold(&mut app, "W", 0.5);
        hold(&mut app, "ESC", 0.1);
        let here = play(&app).game.rover.pos;
        hold(&mut app, "UP", 0.05);
        hold(&mut app, "ENTER", 0.05);
        await_departure(&mut app);
        assert!(app.should_exit().is_none());
        assert!(play(&app).paused && play(&app).menu.save_failed && play(&app).menu.leave.is_none());

        // The same selection works again immediately, before the timed retry.
        std::fs::create_dir(&folder).unwrap();
        hold(&mut app, "ENTER", 0.05);
        await_departure(&mut app);
        assert_eq!(app.should_exit(), Some(AppExit::Success));
        assert_eq!(crate::save::open(&path).unwrap().unwrap().0.rover.pos, here);
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn quit_without_saving_requires_a_separate_choice() {
        let mut app = desk();
        let unavailable = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml/drive.save");
        crate::save::install(&mut app, unavailable.to_str().unwrap().into(), false);
        hold(&mut app, "W", 0.5);
        hold(&mut app, "ESC", 0.1);
        hold(&mut app, "UP", 0.05);
        hold(&mut app, "ENTER", 0.05);
        await_departure(&mut app);
        hold(&mut app, "ENTER", 0.05);
        await_departure(&mut app);
        assert!(app.should_exit().is_none());
        hold(&mut app, "DOWN", 0.05);
        hold(&mut app, "ENTER", 0.05);
        await_departure(&mut app);
        assert_eq!(app.should_exit(), Some(AppExit::Success));
    }

    #[test]
    fn a_paused_drive_retries_when_storage_returns() {
        use std::time::{Duration, Instant};

        let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../target/retry-{}", std::process::id()));
        let path = folder.join("Eider.save");
        let shelf = crate::shelf::Shelf::at(folder.clone()).unwrap();
        let mut app = desk();
        let name = path.to_str().unwrap();
        app.world_mut().resource_mut::<Play>().menu.set_up(shelf, name, false, false, None);
        crate::save::install(&mut app, name.into(), true);
        hold(&mut app, "W", 0.5);
        std::fs::remove_dir(&folder).unwrap();
        hold(&mut app, "ESC", 0.1);
        let paused = play(&app).game.clock;
        let wait_for_warning = |app: &mut App, visible| {
            let deadline = Instant::now() + Duration::from_secs(5);
            while play(app).menu.save_failed != visible {
                assert!(Instant::now() < deadline);
                std::thread::sleep(Duration::from_millis(5));
                frames(app, 1);
            }
        };
        wait_for_warning(&mut app, true);
        // New Island must also wait for storage. Recovery should leave the
        // driver in control instead of switching islands unexpectedly.
        hold(&mut app, "DOWN", 0.05);
        hold(&mut app, "ENTER", 0.05);
        await_departure(&mut app);
        assert!(app.should_exit().is_none() && play(&app).menu.leave.is_none());
        std::fs::create_dir(&folder).unwrap();
        app.world_mut().resource_mut::<Time>().advance_by(Duration::from_secs(5));
        wait_for_warning(&mut app, false);
        assert!(play(&app).paused);
        hold(&mut app, "ENTER", 0.05);
        assert!(!play(&app).paused && app.should_exit().is_none());
        assert_eq!(crate::save::open(&path).unwrap().unwrap().0.clock, paused);
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn recover_a_drive_without_closing() {
        use std::time::{Duration, Instant};

        let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../target/checkpoint-{}", std::process::id()));
        let shelf = crate::shelf::Shelf::at(folder.clone()).unwrap();
        let slot = shelf.open(None, true).unwrap().slot;
        let path = std::path::PathBuf::from(&slot.path);
        let mut app = desk();
        crate::save::checkpoints(&mut app, slot.path.clone(), 3.0, true);
        let recover = |before: Option<&[u8]>| {
            let deadline = Instant::now() + Duration::from_secs(5);
            while std::fs::read(&path).ok().as_deref() == before {
                assert!(Instant::now() < deadline, "no checkpoint");
                std::thread::sleep(Duration::from_millis(5));
            }
            crate::save::open(&path).unwrap().unwrap()
        };

        hold(&mut app, "W", 0.8);
        assert!(!path.exists());
        hold(&mut app, "ESC", 0.1);
        assert!(play(&app).paused);
        let (paused, session) = recover(None);
        let first = std::fs::read(&path).unwrap();
        assert_eq!(session.mode, CamMode::Chase);
        assert_eq!(paused.clock, play(&app).game.clock);
        assert_eq!(paused.rover.pos, play(&app).game.rover.pos);
        frames(&mut app, 2); // Release Escape before tapping it again.

        hold(&mut app, "ESC", 0.1);
        hold(&mut app, "C", 0.1);
        assert!(!play(&app).paused);
        hold(&mut app, "SPACE", 3.0);
        let (later, session) = recover(Some(&first));
        assert_eq!(session.mode, CamMode::Mount);
        let elapsed = (later.clock - paused.clock) / tango_core::game::TIME_RATE;
        assert!((3.0..3.02).contains(&elapsed));
        assert!(later.rover.vel.length() < 0.2);
        drop((app, slot));

        let mut bytes = std::fs::read(&path).unwrap();
        let view_end = bytes.iter().position(|&b| b == b'\n').unwrap();
        // A broken island label still leaves both payloads intact.
        let mut broken = bytes.clone();
        broken[view_end + 1] = 0xff;
        std::fs::write(&path, &broken).unwrap();
        assert_eq!(shelf.kept()[0].clock, Some(later.clock));
        let opened = shelf.open(None, false).unwrap();
        let (game, view) = opened.island.unwrap();
        assert_eq!(view.mode, CamMode::Mount);
        assert_eq!((game.clock, game.rover.pos), (later.clock, later.rover.pos));
        drop(opened.slot);

        // A good camera timestamp cannot vouch for the drive beneath it.
        for cut in [view_end + 1, bytes.len() - 1] {
            std::fs::write(&path, &bytes[..cut]).unwrap();
            assert_eq!(shelf.kept()[0].clock, Some(paused.clock));
        }
        // Lose the camera separator. Recover the latest drive behind the rover.
        bytes[view_end] = 0xff;
        std::fs::write(&path, &bytes).unwrap();
        assert_eq!(shelf.kept()[0].clock, Some(later.clock));
        let recovered = shelf.open(None, false).unwrap();
        let (game, session) = recovered.island.unwrap();
        assert_eq!((game.clock, game.rover.pos), (later.clock, later.rover.pos));
        assert_eq!(session.mode, CamMode::Chase);
        let (driver, rig) = session.load(game, true);
        let mut resumed = desk_with(driver);
        resumed.insert_resource(rig);
        hold(&mut resumed, "ESC", 0.1);
        hold(&mut resumed, "W", 0.5);
        assert_ne!(play(&resumed).game.rover.pos, later.rover.pos);
        drop((resumed, recovered.slot));
        assert_eq!(std::fs::read(&path).unwrap(), bytes);

        bytes[view_end] = b'\n';
        bytes.truncate(view_end + 1);
        std::fs::write(&path, bytes).unwrap();
        let restored = shelf.open(None, false).unwrap();
        assert!(restored.trouble.is_some());
        let (game, session) = restored.island.unwrap();
        assert_eq!(game.clock, paused.clock);
        assert_eq!(game.rover.pos, paused.rover.pos);
        assert_eq!(session.mode, CamMode::Chase);

        // Continue playing. The next save repairs the primary without
        // rotating the broken file over the only working checkpoint.
        let (driver, rig) = session.load(game, true);
        let mut next = desk_with(driver);
        next.insert_resource(rig);
        crate::save::install(&mut next, restored.slot.path.clone(), true);
        hold(&mut next, "ESC", 0.1);
        hold(&mut next, "W D", 0.5);
        // An unfamiliar file arriving during play must not replace either
        // checkpoint. Once it is moved aside a retry can safely save.
        let previous = crate::save::previous(&path);
        let interrupted = std::fs::read(&path).unwrap();
        std::fs::write(&path, b"View 2 future").unwrap();
        next.world_mut().write_message(AppExit::Success);
        frames(&mut next, 1);
        assert!(play(&next).menu.save_failed);
        assert_eq!(std::fs::read(&path).unwrap(), b"View 2 future");
        assert_eq!(std::fs::read(&previous).unwrap(), first);
        std::fs::write(&path, interrupted).unwrap();
        next.world_mut().write_message(AppExit::Success);
        frames(&mut next, 1);
        let (continued, _) = crate::save::open(&path).unwrap().unwrap();
        assert_ne!(continued.rover.pos, paused.rover.pos);
        assert_eq!(continued.rover.pos, play(&next).game.rover.pos);
        drop((next, restored.slot));

        // A truncated header must still be discoverable on the shelf.
        std::fs::write(&path, b"").unwrap();
        assert_eq!(shelf.kept()[0].clock, Some(paused.clock));
        assert_eq!(std::fs::read(&previous).unwrap(), first);
        std::fs::write(&path, b"drive\nTango island 1\n").unwrap();
        assert!(shelf.open(None, false).unwrap().island.is_none());
        shelf.delete(&shelf.kept()[0].name).unwrap();
        assert!(!path.exists() && !previous.exists());
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn resume_the_picture_and_continue_the_shot() {
        use crate::focus::Focus;

        fn with_camera(mut app: App) -> App {
            app.init_resource::<Focus>().add_systems(Update, crate::camera::place.after(crate::play::simulate));
            app.world_mut().spawn((crate::MainCam, Transform::default(), Projection::default()));
            app
        }

        fn same_picture(a: &App, b: &App) {
            assert_eq!(play(a).cam, play(b).cam);
            let (eye, direction) = play(a).view;
            let (other, facing) = play(b).view;
            assert!(eye.distance(other) < 0.001, "{eye:?} vs {other:?}");
            assert!(direction.distance(facing) < 0.001, "{direction:?} vs {facing:?}");
            assert_eq!(a.world().resource::<Focus>().now().fov, b.world().resource::<Focus>().now().fov);
        }

        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../target/view-{}.save", std::process::id()));
        let mut app = with_camera(desk());
        hold(&mut app, "TAB", 0.1);
        for (mode, keys) in [
            (CamMode::Chase, "W LOOK250x100"),
            (CamMode::Mount, "C LOOK200x-70"),
            (CamMode::Free, "V E W LOOK300x100"),
            (CamMode::Cinema, "N D"),
        ] {
            crate::save::install(&mut app, path.to_str().unwrap().to_owned(), false);
            hold(&mut app, keys, 0.7);
            app.world_mut().write_message(AppExit::Success);
            frames(&mut app, 1);
            assert_eq!(play(&app).cam, mode);
            let (game, session) = crate::save::open(&path).unwrap().unwrap();
            std::fs::remove_file(&path).unwrap();
            let (loaded, rig) = session.load(game, true);
            let mut next = with_camera(desk_with(loaded));
            next.insert_resource(rig);
            frames(&mut next, 1);
            assert!(play(&next).paused && play(&next).chart.folded);
            same_picture(&app, &next);
            if mode == CamMode::Cinema {
                let director = play(&next).cinema.as_ref().unwrap();
                assert!(director.pinned);
                assert_eq!(director.subject, play(&app).cinema.as_ref().unwrap().subject);
            }
            hold(&mut next, "ESC", 0.1);
            frames(&mut app, 7);
            same_picture(&app, &next);
            app = next;
        }
    }

    #[test]
    fn try_another_route_from_a_live_checkpoint() {
        use crate::slots::start;
        use std::fs;

        let dir = format!("{}/../../target/routes-{}", env!("CARGO_MANIFEST_DIR"), std::process::id());
        fs::create_dir(&dir).unwrap();
        let original = format!("{dir}/home.save");
        let copy = format!("{dir}/detour.save");
        let home = ["--save".into(), original.clone()];
        let detour = ["--from".into(), original.clone(), "--save".into(), copy.clone()];
        let (owner, initial) = start(&home, false).unwrap();
        assert!(initial.is_none());
        assert!(start(&home, false).is_err());
        assert!(start(&detour, false).is_err()); // Nothing saved yet.

        let mut app = desk();
        crate::save::install(&mut app, owner.as_ref().unwrap().path.clone(), false);
        hold(&mut app, "C", 0.1);
        hold(&mut app, "W", 1.0);
        app.world_mut().write_message(AppExit::Success);
        frames(&mut app, 1);
        let checkpoint = fs::read(&original).unwrap();
        assert!(start(&home, false).is_err()); // The rename didn't release ownership.
        assert!(start(&detour, true).is_err());
        assert!(start(&home, true).is_err());
        // Photograph the live drive from the side, then through the
        // saved lens. Neither the rover nor the owner should be disturbed.
        use crate::{focus::Focus, harness};
        let (temporary, preview) = start(&detour[..2], true).unwrap();
        assert!(temporary.is_none());
        let (game, session) = preview.unwrap();
        let (still, rig) = crate::start_view(game, Some(session), true, true);
        let mut photo = desk_with(still);
        photo.insert_resource(rig)
            .init_resource::<Focus>()
            .insert_resource(harness::Target { windowless: true, size: (800, 600) })
            .add_systems(Update, harness::drive.after(hands).before(crate::play::simulate))
            .add_systems(Update, crate::camera::place.after(crate::play::simulate));
        photo.world_mut().spawn((crate::MainCam, Transform::default(), Projection::default()));
        let capture = |views: &str| {
            let args = ["--capture-views".into(), views.into(), "--windowless-capture".into(), "test".into()];
            harness::Session::new(harness::parse(&args).unwrap())
        };
        photo.insert_resource(capture(r#"[{"rover":[4,2,0],"fov":35},null,[1,2,3]]"#));
        frames(&mut photo, 46);
        let rover = &play(&app).game.rover;
        let right = rover.forward().cross(Vec3::Y).normalize();
        let (eye, direction) = play(&photo).view;
        let at = play(&app).game.shown_rover().0;
        assert!(eye.distance(at + right * 4.0 + Vec3::Y * 2.0) < 0.001);
        assert!(direction.dot((at - eye).normalize()) > 0.999);
        photo.insert_resource(capture("[null]"));
        frames(&mut photo, 46);
        assert!(play(&photo).paused && !play(&photo).menu_up());
        assert_eq!(play(&photo).cam, CamMode::Mount);
        assert_eq!(play(&photo).game.clock, play(&app).game.clock);
        assert_eq!(play(&photo).game.rover.pos, rover.pos);
        assert!(play(&photo).shot.is_none());
        drop(photo);

        let (branch, saved) = start(&detour, false).unwrap();
        let (game, view) = saved.unwrap();
        let (driver, rig) = view.load(game, true);
        assert!(driver.paused && driver.cam == CamMode::Mount);
        assert_eq!(driver.game.rover.vel, play(&app).game.rover.vel);
        let mut next = desk_with(driver);
        next.insert_resource(rig);
        crate::save::install(&mut next, branch.as_ref().unwrap().path.clone(), false);
        hold(&mut next, "ESC", 0.1);
        hold(&mut next, "W D", 1.0);
        next.world_mut().write_message(AppExit::Success);
        frames(&mut next, 1);
        drop((next, branch, app, owner));

        assert!(start(&detour, false).is_err()); // Never overwrite an existing branch.
        let (_, resumed) = start(&detour[2..], false).unwrap();
        let (_, source) = start(&home, false).unwrap();
        assert_ne!(resumed.unwrap().0.rover.pos, source.unwrap().0.rover.pos);
        assert_eq!(fs::read(&original).unwrap(), checkpoint);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn close_and_resume_a_drive() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../target/drive-{}.save", std::process::id()));
        let mut app = desk();
        let window = protected_window(&mut app);
        crate::save::install(&mut app, path.to_str().unwrap().to_owned(), false);
        hold(&mut app, "C", 0.1);
        hold(&mut app, "F", 0.1);
        hold(&mut app, "W", 1.0);
        close_window(&mut app, window);
        assert_eq!(app.should_exit(), Some(AppExit::Success));

        let (game, session) = crate::save::open(&path).unwrap().unwrap();
        std::fs::remove_file(path).unwrap();
        let before = &play(&app).game;
        assert_eq!(session.mode, CamMode::Mount);
        assert_eq!(game.lights_asked(), before.lights_asked());
        assert_eq!(game.clock, before.clock);
        assert_eq!(game.rover.pos, before.rover.pos);
        assert!(game.rover.speed() > 3.0);
        let (loaded, rig) = session.load(game, true);
        let mut next = desk_with(loaded);
        next.insert_resource(rig);
        hold(&mut next, "CLICK W F", 1.0);
        let waiting = play(&next);
        assert!(waiting.paused);
        assert_eq!(waiting.cam, CamMode::Mount);
        assert_eq!(waiting.game.clock, before.clock);
        use tango_core::game::save::snapshot;
        assert!(snapshot(&waiting.game).unwrap() == snapshot(before).unwrap(), "paused input changed the island");
        assert_eq!(waiting.game.rover.pos, before.rover.pos);
        assert_eq!(waiting.game.rover.vel, before.rover.vel);
        assert_eq!(waiting.game.lights_asked(), before.lights_asked());
        hold(&mut next, "ESC SPACE", 0.1);
        assert!(!play(&next).paused && play(&next).game.clock > before.clock);
        hold(&mut next, "SPACE", 2.5);
        assert!(play(&next).game.rover.vel.length() < 0.2);
    }

    #[test]
    fn a_controller_does_the_same() {
        let mut app = desk();
        let mut raw = Raw { rt: 1.0, ..Raw::default() };
        raw.left.x = -1.0;
        app.world_mut().resource_mut::<Pad>().turn(Some(raw));
        frames(&mut app, 1);
        let c = play(&app).controls;
        assert!(c.throttle == 1.0 && c.steer == -1.0 && !c.handbrake);
        raw.set(Btn::A, true);
        raw.set(Btn::Up, true);
        let lit = play(&app).game.lights_asked();
        app.world_mut().resource_mut::<Pad>().turn(Some(raw));
        frames(&mut app, 1);
        assert!(play(&app).controls.handbrake && play(&app).game.lights_asked() != lit);
        app.world_mut().resource_mut::<Pad>().turn(None);
        frames(&mut app, 1);
        assert_eq!(play(&app).controls.throttle, 0.0, "unplugged, it lets go");
        raw.set(Btn::Menu, true);
        app.world_mut().resource_mut::<Pad>().turn(Some(raw));
        frames(&mut app, 1);
        assert!(play(&app).paused);
        raw.set(Btn::Menu, false);
        app.world_mut().resource_mut::<Pad>().turn(Some(raw));
        frames(&mut app, 1);
        raw.set(Btn::Menu, true);
        app.world_mut().resource_mut::<Pad>().turn(Some(raw));
        frames(&mut app, 1);
        assert!(!play(&app).paused && play(&app).controls.handbrake);
    }

    fn pad_with(app: &mut App, change: impl Fn(&mut Raw), n: usize) {
        for k in 0..=n {
            let mut raw = Raw::default();
            if k < n {
                change(&mut raw);
            }
            app.world_mut().resource_mut::<Pad>().turn(Some(raw));
            frames(app, 1);
        }
    }

    #[test]
    fn the_triggers_lift_and_lower_the_free_camera() {
        let mut app = desk();
        pad_with(&mut app, |raw| raw.set(Btn::Left, true), 1);
        assert_eq!(play(&app).cam, CamMode::Free);
        let height = |app: &App| app.world().resource::<Rig>().free_eye.y;
        let from = height(&app);
        pad_with(&mut app, |raw| raw.rt = 1.0, 30);
        let top = height(&app);
        pad_with(&mut app, |raw| raw.lt = 1.0, 15);
        assert!(top > from + 3.0 && height(&app) < top - 1.5, "{from} {top} {}", height(&app));
        assert!(play(&app).game.rover.vel.length() < 0.1);
    }

    #[test]
    fn the_players_own_keys_drive_and_move_the_map() {
        use crate::binds::Press;
        let mut app = desk();
        {
            let menu = &mut app.world_mut().resource_mut::<Play>().menu;
            for (act, key) in [(Act::Ahead, "I"), (Act::Handbrake, "B"), (Act::Chart, "G")] {
                menu.binds.give(act, Press::Key(binds::key(key).unwrap()));
            }
            menu.binds.give(Act::Ahead, Press::Pad(Btn::A));
        }
        hold(&mut app, "W", 0.5);
        assert_eq!(play(&app).controls.throttle, 0.0);
        hold(&mut app, "I", 1.0);
        assert!(play(&app).game.rover.speed() > 3.0);
        // The arrow still does, and the brake is where it was put.
        app.world_mut().resource_mut::<Fingers>().queue.push_back((vec![Finger::named("UP").unwrap(), Finger::named("B").unwrap()], 2.0));
        frames(&mut app, 3);
        assert!(play(&app).controls.throttle == 1.0 && play(&app).controls.handbrake);
        frames(&mut app, 120);
        pad_with(&mut app, |raw| raw.set(Btn::A, true), 60);
        assert!(play(&app).game.rover.speed() > 3.0, "a button does for a trigger");
        hold(&mut app, "M", 0.1);
        assert!(!play(&app).chart.open);
        hold(&mut app, "G", 0.1);
        assert!(play(&app).chart.open);
        frames(&mut app, 1);
        hold(&mut app, "G", 0.1);
        assert!(!play(&app).chart.open);
    }

    #[test]
    fn giving_out_a_button_does_not_press_it() {
        let mut app = desk();
        hold(&mut app, "ESC", 0.1);
        // A passing visit has Controls just below Continue.
        hold(&mut app, "DOWN", 0.05);
        hold(&mut app, "ENTER", 0.05);
        hold(&mut app, "ENTER", 0.05);
        assert!(play(&app).menu.listening());
        // The map's own button, which goes by coming up again.
        pad_with(&mut app, |raw| raw.set(Btn::Right, true), 4);
        frames(&mut app, 2);
        let now = play(&app);
        assert!(!now.menu.listening() && !now.chart.open && now.paused);
        assert_eq!(now.menu.binds.first(Act::Ahead, true, now.menu.family), "RIGHT");
        hold(&mut app, "ENTER", 0.05);
        hold(&mut app, "M", 0.1);
        assert!(!play(&app).chart.open && play(&app).menu.binds.first(Act::Chart, false, play(&app).menu.family) == "W");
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

    #[test]
    fn offer_the_picker_a_lift_from_the_drivers_seat() {
        let mut app = desk();
        frames(&mut app, 570);
        {
            let mut state = app.world_mut().resource_mut::<Play>();
            let g = &mut state.game;
            let t = g.berries.trips[0];
            let at = g.people[t.who].at();
            let way = (g.berries.thickets[t.thicket].at - at).normalize();
            g.place_rover(at + way * 5.0 + way.perp() * 1.6, tango_core::people::heading_to(way));
        }
        follow_rover(&mut app);
        frames(&mut app, 60);
        let hints = crate::hints::wanted(play(&app), false);
        assert!(hints.iter().any(|h| h.key == "H" && h.does.contains("salmonberries")), "{hints:?}");
        hold(&mut app, "H", 0.1);
        assert!(play(&app).game.berry_ride().is_some());
        frames(&mut app, 480);
        let hints = crate::hints::wanted(play(&app), false);
        assert!(hints.iter().any(|h| h.does.contains("orange X")), "{hints:?}");
        let start = play(&app).game.rover.pos;
        hold(&mut app, "W", 4.0);
        let g = &play(&app).game;
        assert!(g.rover.pos.distance(start) > 6.0 && g.berry_ride().is_some());
    }

    #[test]
    fn pick_salmonberries_from_the_drivers_seat() {
        use tango_core::berries::inside;
        use tango_core::game::save::{reopen_with, snapshot};
        let mut state = Play::fresh();
        let g = &mut state.game;
        let t = &g.berries.thickets[0];
        // Approach the near edge. Starting behind an arbitrary bush can
        // put the claw in reach of another one before we even drive.
        let bush = t.bushes.iter().map(|&i| g.world.obstacles[i].centre.xz())
            .max_by(|a, b| a.y.total_cmp(&b.y)).unwrap();
        let from = bush + Vec2::new(0.38, 2.8);
        g.place_rover(from, 0.0);
        let ripe = g.berries.ripe[0];
        let mut app = desk_with(state);
        follow_rover(&mut app);
        frames(&mut app, 90);
        let hints = crate::hints::wanted(play(&app), false);
        assert!(hints.iter().any(|h| h.does.contains("nose up")), "{hints:?}");
        hold(&mut app, "W", 1.9);
        hold(&mut app, "SPACE", 0.7);
        // Look up into the leaves, clear of the bed on the slope.
        hold(&mut app, "LOOK0x-180", 0.3);
        let hints = crate::hints::wanted(play(&app), false);
        let g = &play(&app).game;
        assert!(hints.iter().any(|h| h.does.contains("pick salmonberries")), "{hints:?} {bush} {}", g.rover.pos);
        let basket = g.picking_basket().unwrap();
        hold(&mut app, "CLICK", 0.1);
        // Pause while the berries are in the jaws. They must land exactly once.
        for _ in 0..60 {
            if matches!(play(&app).game.arm.chompy.task, tango_core::chompy::Task::Pour { .. }) { break; }
            frames(&mut app, 1);
        }
        let g = &play(&app).game;
        assert!(g.berries.ripe[0] < ripe && inside(&g.items[basket]) == 0.0);
        let (restored, exact) = reopen_with(&snapshot(g).unwrap(), |_| crate::test_island::new_world()).unwrap();
        assert!(exact);
        let mut app = desk_with(Play::new(restored, true));
        follow_rover(&mut app);
        frames(&mut app, 90);
        let g = &play(&app).game;
        assert!(g.on_rover(basket) && g.berries.ripe[0] < ripe);
        assert!((0.4..0.46).contains(&inside(&g.items[basket])));
        pad_with(&mut app, |raw| raw.set(Btn::X, true), 900);
        let g = &play(&app).game;
        assert!(inside(&g.items[basket]) > 3.5, "{} kg {:?}", inside(&g.items[basket]), g.arm.chompy.task);
        let hints = crate::hints::wanted(play(&app), false);
        assert!(hints.iter().any(|h| h.does.contains("door")), "{hints:?} {:?}", g.arm.chompy.task);
        hold(&mut app, "S", 0.7);
        assert!(play(&app).game.on_rover(basket));
    }

    fn fit_selected(app: &mut App) {
        hold(app, "ENTER", 0.1);
        frames(app, 2);
        hold(app, "ENTER", 0.1);
    }

    #[test]
    fn workshop_click_the_visible_motor_to_store_it_and_undo() {
        use tango_core::{cargo::ItemKind, rover::parts::Slot};
        for kind in [ItemKind::StockMotor, ItemKind::RallyMotor, ItemKind::Clockwork] {
            let mut app = desk();
            let game = &mut app.world_mut().resource_mut::<Play>().game;
            let bush = game.items[game.item_of(ItemKind::BushWheel).unwrap()].pos.xz();
            game.place_rover(bush - Vec2::X * 2.0, 0.0);
            let motor = game.item_of(kind).unwrap();
            if kind != ItemKind::StockMotor {
                game.fit(motor);
            }
            frames(&mut app, 90);
            let window = app.world_mut().spawn((Window { resolution: (960, 600).into(), ..default() }, PrimaryWindow)).id();
            hold(&mut app, "H", 0.1);
            let p = play(&app);
            let view = p.workshop.as_ref().unwrap().view(&p.game);
            let pixel = (30..202).flat_map(|y| (8..180).map(move |x| IVec2::new(x,y)))
                .find(|&p| view.pick(p) == Some(Slot::Motor) && (p - view.point(Slot::Motor)).length_squared() > 81)
                .expect("motor hidden outside the socket");
            app.world_mut().get_mut::<Window>(window).unwrap()
                .set_physical_cursor_position(Some((pixel.x as f64*2.+16., pixel.y as f64*2.+14.).into()));
            for _ in 0..2 {
                hold(&mut app, "CLICK", 0.1);
                frames(&mut app, 2);
            }
            assert!(play(&app).game.stored_parts().any(|i| i == motor), "{kind:?}");
            hold(&mut app, "BACKSPACE", 0.1);
            assert_eq!(play(&app).game.items[motor].fitted, Some(Slot::Motor));
        }
    }

    #[test]
    fn workshop_clicks_snap_to_the_visible_hub() {
        use tango_core::{cargo::ItemKind, rover::parts::Slot};
        let mut app = desk();
        app.init_resource::<crate::focus::Focus>().add_systems(Update, crate::camera::place.after(crate::play::simulate));
        let camera = app.world_mut().spawn((crate::MainCam, Transform::default(), Projection::default())).id();
        let game = &mut app.world_mut().resource_mut::<Play>().game;
        let bush = game.items[game.item_of(ItemKind::BushWheel).unwrap()].pos.xz();
        game.place_rover(bush - Vec2::X * 2.0, 0.0);
        frames(&mut app, 90);
        let window = app.world_mut().spawn((Window { resolution: (960, 600).into(), ..default() }, PrimaryWindow)).id();
        hold(&mut app, "H", 0.1);
        let click = |app: &mut App, x: f64, y: f64| {
            app.world_mut().get_mut::<Window>(window).unwrap()
                .set_physical_cursor_position(Some((x*2.+16., y*2.+14.).into()));
            hold(app, "CLICK", 0.1);
            frames(app, 2);
        };
        click(&mut app, 230., 54.);
        let picture = |app: &App| {
            let p = play(app);
            p.workshop.as_ref().unwrap().draw(p)
        };
        let preview = picture(&app);
        assert_eq!(preview.dots[10*preview.wide+32], crate::overlay::AMBER);
        // The actual camera must put the hub under its clickable socket.
        let p = play(&app);
        let view = p.workshop.as_ref().unwrap().view(&p.game);
        let (at, rot) = p.game.shown_rover();
        let hub = at + rot * view.spec.place(Slot::Wheel(2), ItemKind::BushWheel).0;
        let local = app.world().get::<Transform>(camera).unwrap().compute_affine().inverse().transform_point3(hub);
        let Projection::Perspective(lens) = app.world().get::<Projection>(camera).unwrap() else { panic!() };
        assert!(-local.z > lens.near);
        let xy = Vec2::new(232.,143.) + local.truncate()*Vec2::new(150.,-150.)/(-local.z*(lens.fov*0.5).tan());
        assert!(xy.distance(view.point(Slot::Wheel(2)).as_vec2()) < 1.5);
        click(&mut app, 10., 10.);
        assert_eq!(play(&app).game.nearby_parts().count(), 4);
        // Hit the rear left tread away from its socket marker.
        click(&mut app, 64., 161.);
        let game = &play(&app).game;
        assert_eq!(game.nearby_parts().count(), 3);
        assert!(game.items.iter().any(|it| it.kind == ItemKind::BushWheel && it.fitted == Some(Slot::Wheel(2))));
        let fitted = picture(&app);
        click(&mut app, 64., 161.);
        let selected = picture(&app);
        let tread = 161*selected.wide+64;
        assert!(selected.dots[tread][0] > fitted.dots[tread][0]);
        assert_eq!(play(&app).game.stored_parts().count(), 1);
        pad_with(&mut app, |r| r.set(Btn::Rb, true), 2);
        let silhouette = |s: &crate::overlay::Sheet| s.dots.chunks_exact(s.wide).skip(30).take(172)
            .flat_map(|line| &line[8..180]).copied().collect::<Vec<_>>();
        assert!(silhouette(&picture(&app)) != silhouette(&selected));
        hold(&mut app, "Q", 0.1);
        assert!(silhouette(&picture(&app)) == silhouette(&selected));
        click(&mut app, 64., 161.);
        let game = &play(&app).game;
        assert!(game.stored_parts().any(|i| game.items[i].kind == ItemKind::BushWheel));
        hold(&mut app, "BACKSPACE", 0.1);
        assert!(play(&app).game.items.iter().any(|it| it.kind == ItemKind::BushWheel && it.fitted == Some(Slot::Wheel(2))));
    }

    #[test]
    fn workshop_drag_and_part_first_swap_only_touch_one_hub() {
        use tango_core::{cargo::ItemKind, rover::parts::Slot};
        let mut app = desk();
        let game = &mut app.world_mut().resource_mut::<Play>().game;
        let bush = game.items[game.item_of(ItemKind::BushWheel).unwrap()].pos.xz();
        game.place_rover(bush - Vec2::X * 2., 0.);
        frames(&mut app, 90);
        let window = app.world_mut().spawn((Window { resolution: (1280, 720).into(), ..default() }, PrimaryWindow)).id();
        hold(&mut app, "H", 0.1);
        let aim = |app: &mut App, x: f64, y: f64| {
            app.world_mut().get_mut::<Window>(window).unwrap()
                .set_physical_cursor_position(Some(((x-231.5)*2.4+640., (y-142.5)*2.4+360.).into()));
        };
        let single = |app: &App| {
            let game = &play(app).game;
            assert_eq!(game.nearby_parts().count(), 3);
            assert!(game.items.iter().any(|it| it.kind == ItemKind::BushWheel && it.fitted == Some(Slot::Wheel(2))));
        };
        aim(&mut app, 230., 54.);
        app.world_mut().resource_mut::<ButtonInput<MouseButton>>().press(MouseButton::Left);
        frames(&mut app, 2);
        aim(&mut app, 64., 161.);
        app.world_mut().resource_mut::<AccumulatedMouseMotion>().delta = Vec2::ONE;
        frames(&mut app, 2);
        assert_eq!(play(&app).game.nearby_parts().count(), 4);
        app.world_mut().resource_mut::<ButtonInput<MouseButton>>().release(MouseButton::Left);
        frames(&mut app, 2);
        single(&app);
        hold(&mut app, "BACKSPACE", 0.1);
        hold(&mut app, "CLICK", 0.1);
        frames(&mut app, 2);
        aim(&mut app, 230., 54.);
        hold(&mut app, "CLICK", 0.1);
        frames(&mut app, 2);
        hold(&mut app, "ENTER", 0.1);
        single(&app);
    }

    #[test]
    fn workshop_previews_and_swaps_just_one_axle() {
        use tango_core::cargo::ItemKind;
        let mut app = desk();
        let game = &mut app.world_mut().resource_mut::<Play>().game;
        let bush = game.items[game.item_of(ItemKind::BushWheel).unwrap()].pos.xz();
        game.place_rover(bush - Vec2::X * 2., 0.);
        frames(&mut app, 90);
        let window = app.world_mut().spawn((Window { resolution: (960, 600).into(), ..default() }, PrimaryWindow)).id();
        for key in ["H", "ENTER"] { hold(&mut app, key, 0.1); }
        let tap = |app: &mut App, btn| pad_with(app, |raw| raw.set(btn, true), 2);
        let wide = |spec: &tango_core::rover::RoverSpec| spec.wheels.iter().map(|w| w.radius() > 0.16).collect::<Vec<_>>();
        tap(&mut app, Btn::Right);
        let p = play(&app);
        let bench = p.workshop.as_ref().unwrap();
        assert_eq!(wide(&bench.view(&p.game).spec), [true, true, false, false]);
        assert_eq!(wide(&p.game.rover.spec), [false; 4]);
        bench.draw(p);
        tap(&mut app, Btn::Right);
        tap(&mut app, Btn::A);
        assert_eq!(wide(&play(&app).game.rover.spec), [false, false, true, true]);
        assert_eq!(play(&app).game.nearby_parts().count(), 2);
        tap(&mut app, Btn::X);
        assert_eq!(play(&app).game.nearby_parts().count(), 4);
        hold(&mut app, "ENTER", 0.1);
        app.world_mut().get_mut::<Window>(window).unwrap()
            .set_physical_cursor_position(Some((204., 48.).into()));
        hold(&mut app, "CLICK", 0.1);
        assert_eq!(wide(&play(&app).game.rover.spec), [true, true, false, false]);
        hold(&mut app, "ESC", 0.1);
        hold(&mut app, "W", 1.);
        assert!(play(&app).game.rover.speed() > 1.);
    }

    #[test]
    fn workshop_turns_the_same_four_tyres_into_duals_or_all_round_bush_wheels() {
        use tango_core::{cargo::ItemKind, game::save::{snapshot, reopen_with}, rover::parts::Slot};
        let mut app = desk();
        let game = &mut app.world_mut().resource_mut::<Play>().game;
        let bush = game.items[game.item_of(ItemKind::BushWheel).unwrap()].pos.xz();
        game.place_rover(bush - Vec2::X * 2., 0.);
        frames(&mut app, 90);
        for key in ["H", "RIGHT", "ENTER"] { hold(&mut app, key, 0.1); }
        let p = play(&app);
        let bench = p.workshop.as_ref().unwrap();
        let view = bench.view(&p.game);
        assert!(view.spec.wheels[2..].iter().all(|w| w.twin));
        assert_ne!(view.point(Slot::Twin(2)), view.point(Slot::Wheel(2)));
        assert!(!p.game.rover.spec.wheels[2].twin);
        bench.draw(p);
        let tap = |app: &mut App, btn| pad_with(app, |raw| raw.set(btn, true), 2);
        tap(&mut app, Btn::A);
        let game = &play(&app).game;
        let wide = game.current_build();
        assert!(wide.contains(&(Slot::Twin(3), ItemKind::BushWheel)));
        assert_eq!(game.stored_parts().count(), 2);
        assert_eq!(game.nearby_parts().count(), 0);
        for key in ["F", "ENTER", "ESC", "BACKSPACE", "LEFT"] { hold(&mut app, key, 0.1); }
        fit_selected(&mut app);
        assert!(play(&app).game.rover.spec.wheels.iter().all(|w| !w.twin && w.radius() > 0.16));
        for key in ["F", "ENTER", "ESC"] { hold(&mut app, key, 0.1); }
        hold(&mut app, "W", 1.);
        let game = &play(&app).game;
        assert!(game.rover.speed() > 1.);
        assert!(wide.iter().all(|part| game.current_build().contains(part)));
        let (resumed, exact) = reopen_with(&snapshot(game).unwrap(), |_| crate::test_island::new_world()).unwrap();
        assert!(exact && resumed.rover.spec.wheels[2..].iter().all(|w| w.twin));
    }

    #[test]
    fn field_workshop_exchanges_real_sets_and_drives_away() {
        use tango_core::{cargo::ItemKind, rover::parts::fitted};
        let mut app = desk();
        let game = &mut app.world_mut().resource_mut::<Play>().game;
        let bush = game.items[game.item_of(ItemKind::BushWheel).unwrap()].pos.xz();
        game.place_rover(bush - Vec2::X * 2.0, 0.0);
        frames(&mut app, 90);
        let hints = crate::hints::wanted(play(&app), false);
        assert!(hints.iter().any(|h| h.does.contains("workshop")), "{hints:?}");
        hold(&mut app, "H", 0.1);
        let clock = play(&app).game.clock;
        hold(&mut app, "DOWN", 0.1);
        hold(&mut app, "UP", 0.1);
        fit_selected(&mut app);
        let count = |app: &App, kind| fitted(&play(app).game.items).filter(|(_, _, k)| *k == kind).count();
        assert_eq!(count(&app, ItemKind::BushWheel), 4);
        assert_eq!(play(&app).game.clock, clock);
        pad_with(&mut app, |r| r.set(Btn::A, true), 2);
        pad_with(&mut app, |r| r.set(Btn::A, true), 2);
        assert_eq!(count(&app, ItemKind::RoadWheel), 4);
        // Browse past the set to just one front wheel.
        pad_with(&mut app, |r| r.set(Btn::A, true), 2);
        pad_with(&mut app, |r| r.set(Btn::Down, true), 2);
        pad_with(&mut app, |r| r.set(Btn::B, true), 2);
        assert_eq!(count(&app, ItemKind::BushWheel), 0);
        assert!(play(&app).workshop.is_some());
        pad_with(&mut app, |r| r.set(Btn::A, true), 2);
        pad_with(&mut app, |r| r.set(Btn::Down, true), 2);
        pad_with(&mut app, |r| r.set(Btn::A, true), 2);
        assert_eq!(count(&app, ItemKind::BushWheel), 1);
        pad_with(&mut app, |r| r.set(Btn::B, true), 2);
        frames(&mut app, 60);
        pad_with(&mut app, |r| r.set(Btn::B, true), 2);
        fit_selected(&mut app);
        assert_eq!(count(&app, ItemKind::BushWheel), 4);
        hold(&mut app, "ESC", 0.1);
        hold(&mut app, "W", 1.0);
        assert!(play(&app).game.rover.speed() > 1.0);
    }

    fn ready_at_the_mantel() -> App {
        use tango_core::cargo::ItemKind;
        let mut app = desk();
        let game = &mut app.world_mut().resource_mut::<Play>().game;
        let frame = game.items[game.item_of(ItemKind::LadderFrame).unwrap()].pos.xz();
        game.place_rover(frame - Vec2::Y * 1.9, 0.0);
        frames(&mut app, 60);
        for key in ["H", "DOWN", "RIGHT"] {
            hold(&mut app, key, 0.1);
        }
        fit_selected(&mut app);
        let game = &play(&app).game;
        assert!(game.rover.paired_wings());
        play(&app).workshop.as_ref().unwrap().view(game);
        hold(&mut app, "ESC", 0.1);
        app.world_mut().resource_mut::<Play>().game.place_rover(Vec2::new(2745., 2060.), std::f32::consts::PI);
        app
    }

    #[test]
    fn spring_launch_into_a_glide() {
        use tango_core::{island, weather::Sky};
        let mut app = ready_at_the_mantel();
        let game = &mut app.world_mut().resource_mut::<Play>().game;
        for tag in ["leg-a", "leg-b", "jet-a"] {
            let i = island::tagged(&game.items, tag).unwrap();
            assert!(game.fit(i).is_none());
        }
        game.weather.forced = Some(Sky { wind: Vec2::ZERO, ..Sky::FAIR });
        hold(&mut app, "W", 1.8);
        let start = play(&app).game.rover.pos;
        for frame in 0..125 {
            let mut raw = Raw::default();
            raw.rt = if frame < 80 { 1. } else { 0. };
            raw.set(Btn::Rb, frame < 45);
            raw.set(Btn::L3, frame >= 30);
            app.world_mut().resource_mut::<Pad>().turn(Some(raw));
            frames(&mut app, 1);
            let r = &play(&app).game.rover;
            match frame {
                25 => assert!(r.coiled() > 0.5 && r.spread == 0. && r.alight() == 0.),
                43 => assert!(r.coiled() == 1. && r.spread > 0.5 && r.alight() > 0.9),
                55 => assert!(r.coiled() == 0. && r.vel.y > 2. && r.alight() > 0.9),
                100 => assert!(r.pos.y > start.y + 0.9 && r.spread == 1. && r.alight() == 0. && r.coiled() == 0.),
                _ => {}
            }
        }
    }

    #[test]
    fn spring_shortcut_yields_to_crab_steering() {
        use tango_core::{cargo::ItemKind::*, game::Game, world::{Surface, World}};
        for (kit, key) in [(vec![SpringLeg, SpringLeg], "SHIFT"),
                           (vec![SwivelWheel, SpringLeg, SpringLeg], "E")] {
            let mut game = Game::in_world(World::bench(Surface::Grass, 0., 0.).into(), Vec2::splat(1000.), 0.);
            game.outfit(&kit);
            let mut app = desk_with(Play::new(game, true));
            frames(&mut app, 60);
            let start = play(&app).game.rover.pos;
            if key == "E" {
                hold(&mut app, "W D SHIFT", 0.8);
                frames(&mut app, 12);
                let r = &play(&app).game.rover;
                assert!(r.pos.x > start.x + 0.3 && r.heading().abs() < 0.1 && r.pos.y < start.y + 0.1);
            }
            hold(&mut app, key, 0.8);
            frames(&mut app, 12);
            let r = &play(&app).game.rover;
            assert!(r.pos.y > start.y + 0.4, "{key} {:?}", r.pos - start);
        }
    }

    #[test]
    fn twin_jets_under_the_mantel_wings() {
        use tango_core::{island, weather::Sky};
        let mut app = ready_at_the_mantel();
        let game = &mut app.world_mut().resource_mut::<Play>().game;
        for tag in ["jet-a", "jet-b"] {
            let i = island::tagged(&game.items, tag).unwrap();
            assert!(game.fit(i).is_none());
        }
        game.weather.forced = Some(Sky { wind: Vec2::ZERO, ..Sky::FAIR });
        let launch = game.rover.pos.y;
        hold(&mut app, "W", 2.5);
        pad_with(&mut app, |raw| {
            raw.set(Btn::L3, true);
            raw.rt = 1.;
        }, 150);
        let r = &play(&app).game.rover;
        assert!(r.pos.y > launch && r.vel.y > 1. && r.up().y > 0.6, "{:?} {:?}", r.pos, r.vel);
        hold(&mut app, "SHIFT", 0.5);
        let r = &play(&app).game.rover;
        assert!(r.alight() == 0. && r.spread > 0.9);
    }

    #[test]
    fn workshop_can_choose_high_jets_even_with_both_sides_free() {
        use tango_core::island::tagged;
        let mut app = desk();
        let game = &mut app.world_mut().resource_mut::<Play>().game;
        for tag in ["ladder-frame", "frame-wheel-a", "frame-wheel-b"] {
            let i = tagged(&game.items, tag).unwrap();
            assert!(game.fit(i).is_none());
        }
        let jets = game.items[tagged(&game.items, "jet-a").unwrap()].pos.xz();
        game.place_rover(jets + Vec2::new(1.9, -1.4), 0.);
        frames(&mut app, 120);
        for key in ["H", "ENTER"] { hold(&mut app, key, 0.1); }
        let p = play(&app);
        let spec = &p.workshop.as_ref().unwrap().view(&p.game).spec;
        assert!(spec.bolted[..2].iter().all(Option::is_some));
        assert_eq!(spec.pylons, [false; 2]);
        for key in ["RIGHT", "ENTER"] { hold(&mut app, key, 0.1); }
        let spec = &play(&app).game.rover.spec;
        assert_eq!(spec.pylons, [true; 2]);
        assert_eq!(spec.bolted, [None; 3]);
        // Lower the same pair to the flanks, then put them back overhead.
        for raised in [false, true] {
            for key in ["M", "ENTER"] { hold(&mut app, key, 0.1); }
            let game = &play(&app).game;
            assert_eq!(game.rover.spec.pylons, [raised; 2]);
            assert!(game.rover.spec.bolted[..2].iter().all(|k| k.is_some() != raised));
            assert_eq!(game.stored_parts().count(), 0);
        }
    }

    #[test]
    fn workshop_keeps_both_floats_and_launches_with_high_jets() {
        use tango_core::{island::tagged, rover::parts::Slot, game::save::{snapshot, reopen_with}};
        let mut app = desk();
        let game = &mut app.world_mut().resource_mut::<Play>().game;
        for tag in ["ladder-frame", "frame-wheel-a", "frame-wheel-b", "float-a", "float-b"] {
            let i = tagged(&game.items, tag).unwrap();
            assert!(game.fit(i).is_none());
        }
        let jets = game.items[tagged(&game.items, "jet-a").unwrap()].pos.xz();
        game.place_rover(jets + Vec2::new(1.9, -1.4), 0.);
        frames(&mut app, 120);
        assert!(play(&app).game.at_workshop());
        for key in ["H", "ENTER"] { hold(&mut app, key, 0.1); }
        let p = play(&app);
        let bench = p.workshop.as_ref().unwrap();
        let view = bench.view(&p.game);
        assert_eq!(view.spec.pylons, [true; 2]);
        assert_ne!(view.point(Slot::HighLeft), view.point(Slot::Left));
        bench.draw(p);
        pad_with(&mut app, |raw| raw.set(Btn::A, true), 2);
        assert_eq!(play(&app).game.rover.spec.pylons, [true; 2]);
        let built = play(&app).game.current_build();
        for key in ["F", "ENTER", "ESC"] { hold(&mut app, key, 0.1); }
        // Remove the extension as a unit, then recall the saved build.
        fit_selected(&mut app);
        assert_eq!(play(&app).game.stored_parts().count(), 5);
        assert_eq!(play(&app).game.rover.spec.links, 0);
        for key in ["F", "ENTER"] { hold(&mut app, key, 0.1); }
        assert_eq!(play(&app).game.current_build(), built);
        hold(&mut app, "ESC", 0.1);

        let game = &mut app.world_mut().resource_mut::<Play>().game;
        game.place_rover(Vec2::new(2620., 2800.), 0.);
        game.rover.pos.y = game.world.tide() + 0.15;
        game.rover.rot = Quat::IDENTITY;
        frames(&mut app, 120);
        hold(&mut app, "W SHIFT", 3.);
        let game = &play(&app).game;
        let r = &game.rover;
        assert!(r.speed() > 8. && r.up().y > 0.9 && r.heat() > 0.3);
        let (back, exact) = reopen_with(&snapshot(game).unwrap(), |_| crate::test_island::new_world()).unwrap();
        assert!(exact && back.rover.heat() == r.heat());
        hold(&mut app, "W SHIFT D", 0.8);
        let r = &play(&app).game.rover;
        assert!(r.forward().x > 0.1 && r.up().y > 0.8);
    }

    #[test]
    fn take_off_from_the_sound_and_splash_down() {
        use tango_core::{island, weather::Sky};
        let mut app = ready_at_the_mantel();
        let game = &mut app.world_mut().resource_mut::<Play>().game;
        for tag in ["float-a", "float-b", "jet-a"] {
            let i = island::tagged(&game.items, tag).unwrap();
            assert!(game.fit(i).is_none());
        }
        // Aim southwest to leave room to land clear of the first skerry.
        let heading = -2.6;
        game.place_rover(island::sound::FROM[2], heading);
        game.rover.pos.y = game.world.tide() + 0.15;
        game.rover.rot = Quat::from_rotation_y(-heading);
        game.weather.forced = Some(Sky { wind: Vec2::ZERO, ..Sky::FAIR });
        hold(&mut app, "W", 2.5);
        assert!(play(&app).game.rover.afloat > 0.1);
        hold(&mut app, "W SHIFT", 8.);
        let game = &play(&app).game;
        let r = &game.rover;
        assert!(r.pos.y > game.world.tide() + 0.5 && r.vel.y > 0.,
            "pos {:?} speed {:?} heat {}", r.pos, r.vel, r.heat());
        let heat = r.heat();
        pad_with(&mut app, |raw| raw.set(Btn::L3, true), 180);
        frames(&mut app, 240);
        let r = &play(&app).game.rover;
        assert!(r.afloat > 0.1 && r.up().y > 0.95 && r.alight() == 0. && r.heat() < heat,
            "pos {:?} speed {:?} wet {} up {}", r.pos, r.vel, r.afloat, r.up().y);
    }

    #[test]
    fn a_tail_jet_over_the_falls() {
        use tango_core::{cargo::ItemKind, rover::parts::Slot, weather::Sky};
        let mut app = ready_at_the_mantel();
        let game = &mut app.world_mut().resource_mut::<Play>().game;
        let jet = game.item_of(ItemKind::PulseJet).unwrap();
        game.fit_at(jet, Slot::Tail);
        game.weather.forced = Some(Sky { wind: Vec2::ZERO, ..Sky::FAIR });
        let launch = game.rover.pos.y;
        hold(&mut app, "W", 3.5);
        hold(&mut app, "W SHIFT", 2.);
        let r = &play(&app).game.rover;
        assert!(r.vel.y > 2. && r.heat() > 0.4);
        let heat = r.heat();
        hold(&mut app, "SHIFT", 1.);
        let r = &play(&app).game.rover;
        assert!(r.pos.y > launch && r.spread > 0.9 && r.alight() == 0. && r.heat() < heat);
        assert!(crate::hints::wanted(play(&app), false).is_empty(), "leave room for the instruments");

        hold(&mut app, "SHIFT D", 1.);
        let r = &play(&app).game.rover;
        assert!(r.forward().x < -0.3 && r.vel.y < 0.);
        pad_with(&mut app, |raw| {
            raw.set(Btn::L3, true);
            raw.rt = 1.;
        }, 90);
        let r = &play(&app).game.rover;
        assert!(r.vel.y > 0. && r.alight() > 0.5);
        pad_with(&mut app, |raw| raw.set(Btn::L3, true), 30);
        let r = &play(&app).game.rover;
        assert!(r.spread > 0.9 && r.alight() == 0.);
    }

    #[test]
    fn a_headwind_over_the_falls_carries_the_rover_above_the_launch() {
        use tango_core::weather::Sky;
        let mut app = ready_at_the_mantel();
        let game = &mut app.world_mut().resource_mut::<Play>().game;
        let launch = game.rover.pos.y;
        game.weather.forced = Some(Sky { wind: Vec2::new(0., -9.), ..Sky::FAIR });
        hold(&mut app, "W", 3.5);
        hold(&mut app, "W SHIFT", 3.5);
        let play = play(&app);
        let r = &play.game.rover;
        assert!(r.pos.y > launch + 3. && r.vel.y > 0., "{launch} {:?} {:?}", r.pos, r.vel);
        assert!(tango_core::rover::wings::airflow(&play.game.world, r.pos, play.game.sky.wind).y > 0.);
    }

    #[test]
    fn spread_the_mantel_wings_and_bank_over_the_natter() {
        let mut app = ready_at_the_mantel();
        hold(&mut app, "W", 3.5);
        hold(&mut app, "W SHIFT", 3.1);
        let game = &play(&app).game;
        let r = &game.rover;
        let before = r.forward().x;
        let clearance = r.pos.y - game.world.height(r.pos.x, r.pos.z);
        assert!(clearance > 7. && r.spread > 0.9, "{clearance} {:?}", r.pos);
        hold(&mut app, "SHIFT D", 1.25);
        let r = &play(&app).game.rover;
        assert!(r.forward().x < before - 0.2 && r.up().y > 0.75);
        frames(&mut app, 20);
        assert_eq!(play(&app).game.rover.spread, 0.);
    }

    #[test]
    fn workshop_drag_between_tyres_previews_a_single_swap() {
        use tango_core::{cargo::ItemKind, rover::parts::{in_slot,Slot::Wheel}};
        let mut app = desk();
        let game = &mut app.world_mut().resource_mut::<Play>().game;
        let bush = game.items[game.item_of(ItemKind::BushWheel).unwrap()].pos.xz();
        game.place_rover(bush - Vec2::X * 2., 0.);
        frames(&mut app, 90);
        let window = app.world_mut().spawn((Window { resolution: (960, 600).into(), ..default() }, PrimaryWindow)).id();
        for key in ["H","ENTER","RIGHT","ENTER"] { hold(&mut app,key,0.1); }
        let p = play(&app);
        let view = p.workshop.as_ref().unwrap().view(&p.game);
        let [a,b] = [0,2].map(|n| view.point(Wheel(n)));
        let hubs = |app: &App| [0,1,2,3].map(|n| in_slot(&play(app).game.items,Wheel(n)).unwrap());
        let original = hubs(&app);
        let cursor = |app: &mut App, pos: IVec2| {
            app.world_mut().get_mut::<Window>(window).unwrap()
                .set_physical_cursor_position(Some((pos.x as f64*2.+16.,pos.y as f64*2.+14.).into()));
        };
        cursor(&mut app,a);
        app.world_mut().resource_mut::<ButtonInput<MouseButton>>().press(MouseButton::Left);
        frames(&mut app,1);
        cursor(&mut app,b);
        app.world_mut().resource_mut::<ButtonInput<MouseButton>>().release(MouseButton::Left);
        frames(&mut app,1);
        assert_eq!(hubs(&app),original);
        let p = play(&app);
        let bench = p.workshop.as_ref().unwrap();
        bench.draw(p);
        assert_ne!(bench.view(&p.game).spec.wheels[0].tyre.unwrap().radius,p.game.rover.spec.wheels[0].tyre.unwrap().radius);
        cursor(&mut app, IVec2::new(400,211));
        hold(&mut app,"CLICK",0.1);
        let [fl,fr,rl,rr] = original;
        assert_eq!(hubs(&app),[rl,fr,fl,rr]);
    }

    #[test]
    fn workshop_trades_steering_axles_and_drives_with_the_new_pivot() {
        use tango_core::{cargo::ItemKind, rover::parts::{in_slot,Slot::Wheel}};
        let mut app = desk();
        let game = &mut app.world_mut().resource_mut::<Play>().game;
        let frame = game.items[game.item_of(ItemKind::LadderFrame).unwrap()].pos.xz();
        game.place_rover(frame - Vec2::Y * 1.9, 0.);
        frames(&mut app, 60);
        for key in ["H","RIGHT"] { hold(&mut app,key,0.1); }
        fit_selected(&mut app);
        let hubs = |app: &App| [2,3,4,5].map(|n| in_slot(&play(app).game.items,Wheel(n)).unwrap());
        let original = hubs(&app);
        let [a,b,c,d] = original;
        pad_with(&mut app, |r| r.rt = 1., 2);
        let p = play(&app);
        let bench = p.workshop.as_ref().unwrap();
        assert!(bench.view(&p.game).spec.wheels[2..4].iter().all(|w| w.swivel));
        assert_eq!(hubs(&app),original);
        pad_with(&mut app, |r| r.set(Btn::A,true), 2);
        assert_eq!(hubs(&app),[c,d,a,b]);
        pad_with(&mut app, |r| r.set(Btn::X,true), 2);
        assert_eq!(hubs(&app),original);
        for key in ["M","ENTER","ESC"] { hold(&mut app,key,0.1); }
        assert_eq!(hubs(&app),[c,d,a,b]);
        hold(&mut app,"W D",0.45);
        let r = &play(&app).game.rover;
        assert!(r.speed() > 0.5);
        assert!(r.wheels[0].steer*r.wheels[2].steer > 0.001);
        assert_eq!(r.wheels[4].steer,0.);
    }

    #[test]
    fn crab_walk_from_the_mantel_workbench() {
        use tango_core::cargo::ItemKind;
        let mut app = desk();
        let game = &mut app.world_mut().resource_mut::<Play>().game;
        let frame = game.items[game.item_of(ItemKind::LadderFrame).unwrap()].pos.xz();
        game.place_rover(frame - Vec2::Y * 1.9, 0.);
        frames(&mut app, 60);
        for key in ["H", "DOWN", "ENTER"] { hold(&mut app, key, 0.1); }
        let p = play(&app);
        let bench = p.workshop.as_ref().unwrap();
        bench.draw(p);
        assert!(bench.view(&p.game).spec.can_crab());
        assert!(!p.game.rover.spec.can_crab());
        frames(&mut app, 2);
        hold(&mut app, "ENTER", 0.1);
        assert!(play(&app).game.rover.spec.can_crab());
        hold(&mut app, "ESC", 0.1);
        assert!(play(&app).at_the_wheel());
        let hints = crate::hints::wanted(play(&app), false);
        assert!(hints.iter().any(|h| h.does.contains("crab") && h.key.contains("SHIFT")), "{hints:?}");
        let start = play(&app).game.rover.pos;
        hold(&mut app, "W D SHIFT", 1.);
        let r = &play(&app).game.rover;
        println!("Mantel {:?} heading {}", r.pos - start, r.heading());
        assert!(r.pos.x > start.x + 0.3 && r.heading().abs() < 0.15);
    }

    #[test]
    fn crab_walk_sidestep() {
        use tango_core::{cargo::ItemKind, game::Game, world::{Surface, World}};
        let mut game = Game::in_world(World::bench(Surface::Asphalt, 0., 0.).into(), Vec2::splat(1000.), 0.);
        game.outfit(&[ItemKind::SwivelWheel]);
        let mut app = desk_with(Play::new(game, true));
        frames(&mut app, 90);
        let start = play(&app).game.rover.pos;
        hold(&mut app, "W D SHIFT", 0.65);
        let r = &play(&app).game.rover;
        assert!(r.pos.x > start.x + 0.3 && r.heading().abs() < 0.02);
        pad_with(&mut app, |raw| {
            raw.set(Btn::L3, true);
            raw.left.x = -1.;
            raw.lt = 1.;
        }, 39);
        let r = &play(&app).game.rover;
        let lift = r.pos;
        pad_with(&mut app, |raw| raw.set(Btn::L3, true), 30);
        let r = &play(&app).game.rover;
        let step = r.pos - start;
        println!("sidestep {step} heading {} runout {}", r.heading(), r.pos.distance(lift));
        assert!(r.vel.length() < 0.05 && r.pos.distance(lift) < 0.25);
        assert!(step.x > 0.55 && step.z.abs() < 0.3 && r.heading().abs() < 0.05);
    }

    #[test]
    fn field_workshop_tries_both_rear_axles_and_drives_away() {
        use tango_core::cargo::ItemKind;
        let mut app = desk();
        let game = &mut app.world_mut().resource_mut::<Play>().game;
        let frame = game.items[game.item_of(ItemKind::LadderFrame).unwrap()].pos.xz();
        game.place_rover(frame - Vec2::Y * 1.9, 0.0);
        frames(&mut app, 60);
        hold(&mut app, "H", 0.1);
        fit_selected(&mut app);
        let spec = &play(&app).game.rover.spec;
        assert_eq!(spec.tyres().count(), 6);
        assert!(spec.wheels[4..].iter().all(|w| !w.swivel));
        hold(&mut app, "BACKSPACE", 0.1);
        assert_eq!(play(&app).game.rover.spec.wheels.len(), 4);
        hold(&mut app, "RIGHT", 0.1);
        fit_selected(&mut app);
        let spec = &play(&app).game.rover.spec;
        assert_eq!(spec.tyres().count(), 6);
        assert!(spec.wheels[4..].iter().all(|w| w.swivel));
        let installed = |app: &App| tango_core::rover::parts::fitted(&play(app).game.items).collect::<Vec<_>>();
        let long = installed(&app);
        pad_with(&mut app, |r| r.set(Btn::Left, true), 2);
        pad_with(&mut app, |r| r.set(Btn::A, true), 2);
        pad_with(&mut app, |r| r.set(Btn::A, true), 2);
        assert_eq!(play(&app).game.rover.spec.wheels.len(), 4);
        let game = &play(&app).game;
        let loose: Vec<_> = game.workshop_parts().collect();
        for &(i, _, kind) in &long {
            if matches!(kind, ItemKind::LadderFrame | ItemKind::SwivelWheel) {
                assert!(loose.contains(&i));
            }
        }
        pad_with(&mut app, |r| r.set(Btn::X, true), 2);
        assert_eq!(installed(&app), long);
        hold(&mut app, "BACKSPACE", 0.1);
        assert_eq!(play(&app).game.rover.spec.wheels.len(), 4);
        fit_selected(&mut app);
        assert_eq!(installed(&app), long);
        hold(&mut app, "ESC", 0.1);
        hold(&mut app, "W", 0.8);
        assert!(play(&app).game.rover.speed() > 1.0);
    }

    #[test]
    fn workshop_moves_chompy_to_reach_across_the_verge() {
        use tango_core::{arm::Socket, cargo::{Item, ItemKind}, game::save::{snapshot, reopen_with}};
        let mut app = desk();
        let game = &mut app.world_mut().resource_mut::<Play>().game;
        game.place_rover(game.world.plots.halls[0].centre, 0.);
        frames(&mut app, 60);
        for key in ["H", "C", "LEFT"] { hold(&mut app,key,0.1); }
        let p = play(&app);
        let bench = p.workshop.as_ref().unwrap();
        bench.draw(p);
        assert!(bench.view(&p.game).arm.spec.base.x < -0.13);
        assert_eq!(p.game.rover.socket, Socket::Centre);
        for key in ["ENTER","F","ENTER","ESC","C","RIGHT","ENTER"] { hold(&mut app,key,0.1); }
        assert_eq!(play(&app).game.rover.socket, Socket::Centre);
        for btn in [Btn::R3, Btn::A] { pad_with(&mut app, |raw| raw.set(btn,true), 2); }
        assert_eq!(play(&app).game.rover.socket, Socket::Left);
        pad_with(&mut app, |raw| raw.set(Btn::X,true), 2);
        assert_eq!(play(&app).game.arm.spec.base.x,0.);
        pad_with(&mut app, |raw| raw.lt = 1., 2);
        for btn in [Btn::Right, Btn::A, Btn::B] { pad_with(&mut app, |raw| raw.set(btn,true), 2); }
        let (mut game, exact) = reopen_with(&snapshot(&play(&app).game).unwrap(), |_| crate::test_island::new_world()).unwrap();
        assert!(exact);
        assert_eq!(game.rover.socket, Socket::Right);
        assert_eq!(game.build_sockets[0], Socket::Left);
        let at = game.rover.pos + game.rover.rot * Vec3::new(1.02,0.,game.arm.spec.base.z);
        let ball = game.items.len();
        game.items.push(Item::on_ground(ItemKind::Ball,&game.world,at.x,at.z,0.));
        let mut app = desk_with(Play::new(game,true));
        follow_rover(&mut app);
        frames(&mut app,30);
        hold(&mut app,"LOOK300x0",0.1);
        frames(&mut app,30);
        // Try the same shot from the opposite socket, without moving the rover.
        for key in ["H", "F", "ENTER", "ESC"] { hold(&mut app,key,0.1); }
        frames(&mut app,10);
        assert_eq!(play(&app).game.rover.socket, Socket::Left);
        assert_eq!(play(&app).chomp.item, Some((ball, Some(tango_core::chompy::Balk::Far))));
        hold(&mut app,"CLICK",0.1);
        frames(&mut app,120);
        assert!(play(&app).game.arm.held.is_none());
        hold(&mut app,"H",0.1);
        let window = app.world_mut().spawn((Window { resolution: (960, 600).into(), ..default() }, PrimaryWindow)).id();
        assert!(play(&app).workshop.is_some(), "{:?}", play(&app).game.arm.chompy.task);
        for (x,y) in [(62.,15.), (404.,101.)] {
            app.world_mut().get_mut::<Window>(window).unwrap()
                .set_physical_cursor_position(Some((x*2.+16., y*2.+14.).into()));
            hold(&mut app,"CLICK",0.1);
            frames(&mut app,2);
        }
        hold(&mut app,"ESC",0.1);
        frames(&mut app,10);
        assert_eq!(play(&app).game.rover.socket, Socket::Right);
        hold(&mut app,"CLICK",0.1);
        frames(&mut app,120);
        let p = play(&app);
        assert_eq!(p.game.arm.held.map(|h| h.item),Some(ball),"{:?} {:?} {:?}",p.chomp.item,p.view,p.game.arm.chompy.task);
    }

    #[test]
    fn workshop_builds_preview_restore_and_drive_after_reopening() {
        use tango_core::{cargo::ItemKind, game::save::{snapshot, reopen_with}};
        let mut app = desk();
        let game = &mut app.world_mut().resource_mut::<Play>().game;
        let frame = game.items[game.item_of(ItemKind::LadderFrame).unwrap()].pos.xz();
        game.place_rover(frame - Vec2::Y * 1.9, 0.0);
        frames(&mut app, 60);
        let window = app.world_mut().spawn((Window { resolution: (960, 600).into(), ..default() }, PrimaryWindow)).id();
        let click = |app: &mut App, x: f64, y: f64| {
            app.world_mut().get_mut::<Window>(window).unwrap()
                .set_physical_cursor_position(Some((x*2.+16., y*2.+14.).into()));
            hold(app, "CLICK", 0.1);
            frames(app, 2);
        };
        hold(&mut app, "H", 0.1);
        let short = play(&app).game.current_build();
        click(&mut app, 400., 15.);
        click(&mut app, 420., 50.);
        assert_eq!(play(&app).game.builds[0].as_ref(), Some(&short));
        click(&mut app, 400., 15.);
        hold(&mut app, "RIGHT", 0.1);
        fit_selected(&mut app);
        let long = play(&app).game.current_build();
        assert_eq!(long.len(), short.len()+3);
        let tap = |app: &mut App, btn| pad_with(app, |raw| raw.set(btn, true), 2);
        for btn in [Btn::R3, Btn::Right, Btn::A, Btn::B, Btn::Down, Btn::A, Btn::Up] {
            tap(&mut app, btn);
        }
        let p = play(&app);
        assert_eq!(p.game.builds[0].as_ref(), Some(&short));
        assert_eq!(p.game.builds[1].as_ref(), Some(&long));
        assert_eq!(p.workshop.as_ref().unwrap().view(&p.game).spec.links, 0);
        assert_eq!(p.game.rover.spec.links, 1);
        tap(&mut app, Btn::A);
        assert_eq!(play(&app).game.current_build(), short);
        hold(&mut app, "ESC", 0.1);
        frames(&mut app, 30);
        let (mut game, exact) = reopen_with(&snapshot(&play(&app).game).unwrap(), |_| crate::test_island::new_world()).unwrap();
        assert!(exact);
        game.place_rover(game.world.plots.halls[0].centre, 0.0);
        let mut app = desk_with(Play::new(game, true));
        frames(&mut app, 60);
        for key in ["H", "F", "DOWN", "E"] { hold(&mut app, key, 0.1); }
        let p = play(&app);
        let bench = p.workshop.as_ref().unwrap();
        assert_eq!(bench.view(&p.game).spec.links, 1);
        let sheet = bench.draw(p);
        // The proposed extension is outlined over the parked rover.
        assert!(sheet.dots.chunks_exact(sheet.wide).skip(30).take(172)
            .any(|line| line[8..180].contains(&crate::overlay::AMBER)));
        hold(&mut app, "ENTER", 0.1);
        assert_eq!(play(&app).game.current_build(), long);
        hold(&mut app, "BACKSPACE", 0.1);
        assert_eq!(play(&app).game.current_build(), short);
        for key in ["F", "DOWN", "ENTER", "ESC"] { hold(&mut app, key, 0.1); }
        hold(&mut app, "W", 0.8);
        assert_eq!(play(&app).game.current_build(), long);
        assert!(play(&app).game.rover.speed() > 1.0);
    }

    #[test]
    fn workshop_builds_trade_hubs_and_leave_missing_tyres_in_the_field() {
        use tango_core::{cargo::ItemKind, rover::parts::fitted};
        let mut app = desk();
        let game = &mut app.world_mut().resource_mut::<Play>().game;
        let bush = game.items[game.item_of(ItemKind::BushWheel).unwrap()].pos.xz();
        game.place_rover(bush - Vec2::X * 2., 0.);
        frames(&mut app, 90);
        let installed = |app: &App| fitted(&play(app).game.items).collect::<Vec<_>>();
        let keys = |app: &mut App, words: &str| {
            for word in words.split_whitespace() {
                hold(app, word, 0.1);
                frames(app, 2);
            }
        };
        keys(&mut app, "H ENTER DOWN ENTER");
        let one = installed(&app);
        keys(&mut app, "F ENTER ESC BACKSPACE ENTER DOWN RIGHT ENTER");
        let other = installed(&app);
        assert_ne!(one, other);
        keys(&mut app, "F ENTER");
        // The two fitted wheels trade hubs even with spare tyres nearby.
        let swapped = installed(&app);
        assert_eq!(swapped.iter().map(|(i,_,_)| i).collect::<Vec<_>>(), other.iter().map(|(i,_,_)| i).collect::<Vec<_>>());
        assert!(one.iter().all(|(_,s,k)| swapped.iter().any(|(_,t,l)| (s,k)==(t,l))));
        keys(&mut app, "BACKSPACE");
        assert_eq!(installed(&app), other);
        keys(&mut app, "BACKSPACE ESC");
        let game = &mut app.world_mut().resource_mut::<Play>().game;
        game.place_rover(game.world.plots.halls[0].centre, 0.);
        frames(&mut app, 60);
        let road = installed(&app);
        keys(&mut app, "H F ENTER");
        let game = &play(&app).game;
        assert!(game.build_order(game.builds[0].as_ref().unwrap()).unwrap_err().contains(ItemKind::BushWheel.name()));
        assert_eq!(installed(&app), road);
        assert_eq!(game.stored_parts().count(), 0);
    }

    #[test]
    fn workshop_packs_a_real_spare_and_drives_it_away() {
        use tango_core::cargo::ItemKind;
        let mut app = desk();
        let game = &mut app.world_mut().resource_mut::<Play>().game;
        let bush = game.items[game.item_of(ItemKind::BushWheel).unwrap()].pos.xz();
        game.place_rover(bush - Vec2::X * 2., 0.);
        frames(&mut app, 90);
        hold(&mut app, "H", 0.1);
        hold(&mut app, "TAB", 0.1);
        let i = play(&app).game.stored_parts().next().unwrap();
        hold(&mut app, "P", 0.1);
        hold(&mut app, "RIGHT", 0.1);
        hold(&mut app, "ENTER", 0.1);
        assert!(play(&app).game.on_rover(i));
        frames(&mut app, 3);
        hold(&mut app, "ENTER", 0.1);
        assert_eq!(play(&app).game.stored_parts().count(), 3);
        pad_with(&mut app, |r| r.set(Btn::X,true), 2);
        assert_eq!(play(&app).game.stored_parts().count(), 4);
        pad_with(&mut app, |r| r.set(Btn::A,true), 2);
        pad_with(&mut app, |r| r.set(Btn::Down,true), 2);
        pad_with(&mut app, |r| r.set(Btn::A,true), 2);
        assert_eq!(play(&app).game.stored_parts().count(), 4);
        pad_with(&mut app, |r| r.set(Btn::A,true), 2);
        hold(&mut app,"ESC",0.1);
        frames(&mut app, 3);
        hold(&mut app,"ESC",0.1);
        frames(&mut app, 3);
        assert!(play(&app).workshop.is_none());
        let start = play(&app).game.rover.pos;
        hold(&mut app,"W",1.5);
        let game = &play(&app).game;
        assert!(game.rover.pos.distance(start) > 1., "{start:?} {:?} {:?}",game.rover.pos,game.rover.vel);
        assert!(game.on_rover(i));
        follow_rover(&mut app);
        hold(&mut app, "SPACE", 1.5);
        frames(&mut app, 40);
        assert_eq!(play(&app).chomp.item, Some((i,None)));
        hold(&mut app, "CLICK", 0.1);
        frames(&mut app, 150);
        assert_eq!(play(&app).game.arm.held.map(|h| h.item), Some(i));
        hold(&mut app, "SPACE", 0.1);
        hold(&mut app, "CLICK", 0.1);
        frames(&mut app, 150);
        assert!(play(&app).game.items[i].fitted.is_some());
    }

    #[test]
    fn workshop_loads_two_floats_side_by_side() {
        use tango_core::cargo::{Item, ItemKind};
        let mut app = desk();
        let game = &mut app.world_mut().resource_mut::<Play>().game;
        game.place_rover(game.world.plots.halls[0].centre, 0.);
        let floats = ["float-a", "float-b"].map(|tag| tango_core::island::tagged(&game.items, tag).unwrap());
        for (i, side) in floats.into_iter().zip([-1., 1.]) {
            let p = game.rover.pos + Vec3::X * side;
            let it = Item::on_ground(ItemKind::Float, &game.world, p.x, p.z, 0.);
            game.items[i].stand(it.pos, it.rot);
        }
        frames(&mut app, 60);
        let window = app.world_mut().spawn((Window { resolution: (960, 600).into(), ..default() }, PrimaryWindow)).id();
        hold(&mut app, "H", 0.1);
        for (x,y) in [(140.,14.),(390.,213.),(390.,213.)] {
            app.world_mut().get_mut::<Window>(window).unwrap()
                .set_physical_cursor_position(Some((x*2.+16., y*2.+14.).into()));
            hold(&mut app, "CLICK", 0.1);
            frames(&mut app, 2);
        }
        let game = &play(&app).game;
        assert!(floats.iter().all(|&i| game.on_rover(i)));
        assert!(game.rack_bounds(floats[0]).0.x * game.rack_bounds(floats[1]).0.x < 0.);
        pad_with(&mut app, |r| r.set(Btn::L3, true), 2);
        hold(&mut app, "ESC", 0.1);
        assert!(play(&app).workshop.is_none());
        frames(&mut app, 120);
        let game = &play(&app).game;
        assert!(floats.iter().all(|&i| game.on_rover(i)), "{:?}", floats.map(|i| game.rack_bounds(i)));
    }

    #[test]
    fn workshop_spares_travel_to_the_depot_through_a_save() {
        use tango_core::{cargo::ItemKind, game::save::{snapshot, reopen_with}, rover::parts::fitted};
        let mut app = desk();
        let game = &mut app.world_mut().resource_mut::<Play>().game;
        let bush = game.items[game.item_of(ItemKind::BushWheel).unwrap()].pos.xz();
        game.place_rover(bush - Vec2::X * 2.0, 0.0);
        frames(&mut app, 90);
        hold(&mut app, "H", 0.1);
        let game = &play(&app).game;
        let spares: Vec<_> = game.nearby_parts().map(|i| (i, game.items[i].pos)).collect();
        assert_eq!(spares.len(), 4);
        hold(&mut app, "TAB", 0.1);
        assert_eq!(play(&app).game.nearby_parts().count(), 0);
        pad_with(&mut app, |r| r.set(Btn::X, true), 2);
        let game = &play(&app).game;
        assert_eq!(game.nearby_parts().map(|i| (i, game.items[i].pos)).collect::<Vec<_>>(), spares);
        pad_with(&mut app, |r| r.set(Btn::Y, true), 2);
        hold(&mut app, "ESC", 0.1);
        frames(&mut app, 30);
        let (mut game, exact) = reopen_with(&snapshot(&play(&app).game).unwrap(), |_| crate::test_island::new_world()).unwrap();
        assert!(exact);
        assert!(game.stored_parts().eq(spares.iter().map(|&(i, _)| i)));
        game.place_rover(game.world.plots.halls[0].centre, 0.0);
        let mut app = desk_with(Play::new(game, true));
        frames(&mut app, 60);
        hold(&mut app, "H", 0.1);
        hold(&mut app, "ENTER", 0.1);
        // Enter the rear pair from the rightmost button, then its right socket.
        hold(&mut app, "LEFT", 0.1);
        hold(&mut app, "DOWN", 0.1);
        hold(&mut app, "RIGHT", 0.1);
        hold(&mut app, "ENTER", 0.1);
        assert!(spares.iter().any(|&(i, _)| play(&app).game.items[i].fitted == Some(tango_core::rover::parts::Slot::Wheel(3))));
        hold(&mut app, "BACKSPACE", 0.1);
        fit_selected(&mut app);
        let game = &play(&app).game;
        assert!(spares.iter().all(|&(i, _)| game.items[i].fitted.is_some()));
        assert_eq!(game.stored_parts().count(), 4);
        assert!(game.stored_parts().all(|i| game.items[i].kind == ItemKind::RoadWheel));
        hold(&mut app, "ESC", 0.1);
        hold(&mut app, "W", 0.8);
        assert_eq!(fitted(&play(&app).game.items).filter(|(_, _, k)| *k == ItemKind::BushWheel).count(), 4);
        assert!(play(&app).game.rover.speed() > 1.0);
    }

    #[test]
    fn depot_workshop_stores_a_part_and_refits_the_same_one() {
        use tango_core::rover::parts::fitted;
        let mut app = desk();
        let game = &mut app.world_mut().resource_mut::<Play>().game;
        game.place_rover(game.world.plots.halls[0].centre, 0.0);
        frames(&mut app, 60);
        let before: Vec<_> = fitted(&play(&app).game.items).collect();
        hold(&mut app, "H", 0.1);
        hold(&mut app, "UP", 0.1);
        fit_selected(&mut app);
        assert_eq!(fitted(&play(&app).game.items).count(), before.len() - 1);
        frames(&mut app, 2);
        fit_selected(&mut app);
        assert_eq!(fitted(&play(&app).game.items).collect::<Vec<_>>(), before);
    }

    fn pick_up_part(kind: tango_core::cargo::ItemKind) -> (App, usize) {
        use tango_core::cargo::Item;
        let mut app = desk();
        follow_rover(&mut app);
        frames(&mut app, 60);
        let game = &mut app.world_mut().resource_mut::<Play>().game;
        let i = game.items.iter().position(|it| it.kind == kind && !it.carried).unwrap();
        let at = game.rover.pos + game.rover.forward() * 0.9;
        let it = Item::on_ground(kind, &game.world, at.x, at.z, 0.0);
        game.items[i].stand(it.pos, it.rot);
        frames(&mut app, 20);
        hold(&mut app, "CLICK", 0.1);
        frames(&mut app, 150);
        assert_eq!(play(&app).game.arm.held.unwrap().item, i);
        (app, i)
    }

    #[test]
    fn chompy_pairs_a_spare_with_one_wheel_and_leaves_the_other_side_free() {
        use tango_core::{cargo::ItemKind, rover::parts::{Slot, in_slot}};
        let (mut app, spare) = pick_up_part(ItemKind::RoadWheel);
        assert_eq!(play(&app).chomp.slot, Some(Slot::Twin(2)));
        hold(&mut app, "SPACE", 0.1);
        assert_eq!(play(&app).chomp.slot, Some(Slot::Twin(3)));
        hold(&mut app, "CLICK", 0.1);
        frames(&mut app, 150);
        let game = &play(&app).game;
        assert_eq!(game.items[spare].fitted, Some(Slot::Twin(3)));
        let inner = in_slot(&game.items, Slot::Wheel(3)).unwrap();
        assert!(!game.could_strip().any(|(i, _)| i == inner));
        assert!(game.could_strip().any(|(i, _)| i == spare));
        let jet = game.item_of(ItemKind::PulseJet).unwrap();
        assert_eq!(game.slots_for(jet).collect::<Vec<_>>(), [Slot::Left, Slot::Tail]);
    }

    #[test]
    fn swap_the_motor_back_or_look_away_to_keep_it_loose() {
        use tango_core::{cargo::ItemKind, rover::parts::Slot};
        let (mut app, i) = pick_up_part(ItemKind::RallyMotor);
        hold(&mut app, "CLICK", 0.1);
        frames(&mut app, 120);
        assert_eq!(play(&app).game.items[i].fitted, Some(Slot::Motor));
        assert!(crate::hints::wanted(play(&app), false).iter().any(|h| h.does == "swap back"));
        hold(&mut app, "SPACE", 0.1);
        assert_eq!(play(&app).chomp.slot, Some(Slot::Motor));
        hold(&mut app, "LOOK400x0", 0.3);
        frames(&mut app, 25);
        assert!(play(&app).chomp.slot.is_none());
        hold(&mut app, "SPACE", 0.1);
        hold(&mut app, "CLICK", 0.1);
        frames(&mut app, 120);
        assert_eq!(play(&app).game.arm.held.unwrap().item, i);
    }

    #[test]
    fn choose_a_hub_and_swap_again_without_putting_the_wheel_down() {
        use tango_core::{cargo::ItemKind, rover::parts::Slot};
        let (mut app, i) = pick_up_part(ItemKind::BushWheel);
        let check = |app: &App, hub| {
            let p = play(app);
            let hints = crate::hints::wanted(p, false);
            assert_eq!(hints[1].key, if p.by_pad { "A" } else { "SPACE" });
            assert_eq!(hints[1].does, "next mount");
            assert_eq!(p.chomp.slot, Some(Slot::Wheel(hub)));
        };
        check(&app, 0);
        hold(&mut app, "SPACE", 0.1);
        check(&app, 1);
        pad_with(&mut app, |raw| raw.set(Btn::A, true), 6);
        frames(&mut app, 20);
        check(&app, 2);
        pad_with(&mut app, |raw| raw.set(Btn::X, true), 6);
        frames(&mut app, 150);
        assert_eq!(play(&app).game.items[i].fitted, Some(Slot::Wheel(2)));
        assert!(play(&app).chomp.slot.is_none());
        hold(&mut app, "SPACE", 0.1);
        check(&app, 2);
        hold(&mut app, "CLICK", 0.1);
        frames(&mut app, 150);
        assert_eq!(play(&app).game.arm.held.unwrap().item, i);
        assert!(play(&app).game.items[i].fitted.is_none());
    }

    #[test]
    fn finish_fitting_after_the_stock_list_changes() {
        use tango_core::{cargo::Item, game::save::{snapshot, reopen}, island::tagged};
        let mut app = desk();
        // A save from before another part arrived on the island.
        app.world_mut().resource_mut::<Play>().game.items.retain(|it| it.tag != "rally-motor");
        follow_rover(&mut app);
        frames(&mut app, 60);
        let game = &mut app.world_mut().resource_mut::<Play>().game;
        let hat = tagged(&game.items, "hard-hat").unwrap();
        let at = game.rover.pos + game.rover.forward() * 0.9;
        let it = Item::on_ground(game.items[hat].kind, &game.world, at.x, at.z, 0.0);
        game.items[hat].stand(it.pos, it.rot);
        frames(&mut app, 20);
        hold(&mut app, "CLICK", 0.1);
        // Reload while Chompy is reaching. No second click.
        let game = &play(&app).game;
        assert!(game.arm.held.is_none());
        let (game, exact) = reopen(&snapshot(game).unwrap()).unwrap();
        assert!(exact && tagged(&game.items, "rally-motor").is_some());
        let mut app = desk_with(Play::new(game, true));
        follow_rover(&mut app);
        frames(&mut app, 120);
        let game = &mut app.world_mut().resource_mut::<Play>().game;
        assert_eq!(game.arm.held.map(|h| h.item), Some(hat));

        // A later build replaces an object and the hat changes number.
        let other = tagged(&game.items, "duck").unwrap();
        game.items.swap(hat, other);
        game.items[hat].tag = "retired-duck".into();
        game.arm.held.as_mut().unwrap().item = other;
        let (game, exact) = reopen(&snapshot(game).unwrap()).unwrap();
        assert!(!exact);
        let mut next = desk_with(Play::new(game, true));
        follow_rover(&mut next);
        hold(&mut next, "W", 0.45);
        hold(&mut next, "SPACE", 1.5);
        assert!(play(&next).game.parked());
        assert!(play(&next).game.arm.chompy.eager);
        assert_eq!(play(&next).game.arm.held.map(|h| h.item), Some(hat));
        hold(&mut next, "CLICK", 0.1);
        frames(&mut next, 120);
        assert!(play(&next).game.items[hat].fitted.is_some());
    }

    #[test]
    fn aim_mid_swing() {
        use tango_core::{cargo::{Item, ItemKind}, chompy::Task, game::Game, world::{Surface, World}};

        let world = World::bench(Surface::Asphalt, 0.0, 0.0);
        let mut app = desk_with(Play::new(Game::in_world(world.into(), Vec2::splat(1000.0), 0.0), true));
        follow_rover(&mut app);
        frames(&mut app, 60);
        let (ball, at) = {
            let game = &mut app.world_mut().resource_mut::<Play>().game;
            let at = game.rover.pos + game.rover.rot * game.arm.spec.base;
            game.items.push(Item::on_ground(ItemKind::Ball, &game.world, at.x, at.z - 0.65, 0.0));
            (game.items.len() - 1, at)
        };
        hold(&mut app, "CLICK", 0.1);
        frames(&mut app, 180);
        assert_eq!(play(&app).game.arm.chompy.task, Task::Carry);

        // Start straight ahead, pan right a quarter turn and let go on the outward stroke.
        app.world_mut().resource_mut::<Fingers>().queue.extend([
            (vec![Finger::Click], 0.35),
            (vec![Finger::Click, Finger::Move(Vec2::new(628.0, 0.0))], 0.5),
            (vec![Finger::Click], 2.0),
        ]);
        frames(&mut app, 52);
        for _ in 0..100 {
            if play(&app).game.arm.len > 0.55 {
                break;
            }
            frames(&mut app, 1);
        }
        app.world_mut().resource_mut::<Fingers>().queue.clear();
        frames(&mut app, 60);
        let game = &play(&app).game;
        assert!(game.arm.held.is_none());
        let travel = game.items[ball].pos - at;
        assert!(travel.x > 1.4 && travel.z.abs() < 0.6, "{travel}");
    }

    /// The rover on a bank of this or that, or in the pond, and the button.
    #[test]
    fn holding_the_button_hauls_and_letting_go_stops() {
        use tango_core::{chompy::Task, game::Game, world::{Surface, World}};

        let desk_on = |world: World, at: Vec2, heading: f32| {
            let mut app = desk_with(Play::new(Game::in_world(world.into(), at, heading), true));
            app.add_systems(PostUpdate, |mut state: ResMut<Play>| {
                let state = &mut *state;
                state.chase.follow(&state.game, state.frame_dt);
                let (eye, target) = state.chase.view(&state.game, state.frame_dt);
                state.view = (eye, (target - eye).normalize());
            });
            frames(&mut app, 60);
            app
        };
        let bank = || desk_on(World::bench(Surface::Mud, 0.0, -0.3), Vec2::splat(1000.0), 0.0);
        let up = |app: &App| 1000.0 - play(app).game.rover.pos.z;

        // A tap with nothing the matter is only a snap at the air.
        let mut app = bank();
        let from = up(&app);
        hold(&mut app, "CLICK", 0.1);
        assert!(matches!(play(&app).game.arm.chompy.task, Task::Miss(_)));
        frames(&mut app, 90);
        assert!((up(&app) - from).abs() < 0.1);

        // Held, he hauls until it is let go of.
        hold(&mut app, "W CLICK", 5.0);
        let there = up(&app);
        assert!(there - from > 2.0, "{}", there - from);
        frames(&mut app, 240);
        assert!(play(&app).game.arm.chompy.task == Task::Rest && up(&app) - there < 1.0);

        // With the wheels digging he says so, and then a tap will do for one bite.
        let mut app = bank();
        let from = up(&app);
        hold(&mut app, "W", 2.0);
        assert!(play(&app).game.arm.chompy.itches.is_some() && up(&app) - from < 0.3);
        hold(&mut app, "W CLICK", 0.1);
        hold(&mut app, "W", 2.0);
        assert!(up(&app) - from > 0.4, "{}", up(&app) - from);

        // Out of the pond without touching a pedal.
        let world = crate::test_island::new_world();
        let middle = Vec2::new(3293.0, 2522.0);
        let deep = |far: f32| world.water_level(middle.x + far, middle.y) - world.height(middle.x + far, middle.y);
        let far = (0..400).map(|k| k as f32 * 0.1).find(|&far| deep(far) < 0.6).unwrap();
        let mut app = desk_on(world, middle + Vec2::X * far, 90f32.to_radians());
        assert!(play(&app).game.rover.swimming());
        hold(&mut app, "CLICK", 6.0);
        let r = &play(&app).game.rover;
        assert!(!r.swimming() && r.pos.x > middle.x + far + 0.8, "{} m out, {} under", r.pos.x - middle.x - far, r.afloat);
    }

    #[test]
    fn looking_about_does_not_steer_and_comes_back_to_the_road() {
        let mut app = desk();
        hold(&mut app, "LOOK300x0", 1.0);
        let orbit = play(&app).chase.orbit.x;
        assert!(orbit > 1.0 && play(&app).game.rover.vel.length() < 0.1);
        frames(&mut app, 200);
        assert_eq!(play(&app).chase.orbit.x, orbit, "parked, it stays");
        hold(&mut app, "W", 1.0);
        assert!(play(&app).chase.held && play(&app).controls.steer == 0.0);
        hold(&mut app, "W", 1.0);
        assert!(!play(&app).chase.held, "on the move it is let go of after a moment");
    }

    #[test]
    fn each_camera_has_its_own_use_for_the_keys() {
        let mut app = desk();
        hold(&mut app, "C", 0.1);
        assert_eq!(play(&app).cam, CamMode::Mount);
        hold(&mut app, "V", 0.1);
        assert_eq!(play(&app).cam, CamMode::Free);
        let (rover, eye) = (play(&app).game.rover.pos, app.world().resource::<Rig>().free_eye);
        hold(&mut app, "W SPACE", 0.5);
        assert!(app.world().resource::<Rig>().free_eye.distance(eye) > 3.0);
        assert!(play(&app).game.rover.pos.distance(rover) < 0.05, "the rover stays put");
        hold(&mut app, "V", 0.1);
        hold(&mut app, "N", 0.1);
        assert_eq!(play(&app).cam, CamMode::Cinema);
        hold(&mut app, "W D", 0.3);
        assert_eq!(play(&app).controls.throttle, 0.0);
        hold(&mut app, "N", 0.1);
        assert_eq!(play(&app).cam, CamMode::Chase);
        hold(&mut app, "ESC", 0.1);
        hold(&mut app, "W", 0.3);
        assert!(play(&app).paused && play(&app).controls.throttle == 0.0);
    }

    #[test]
    fn the_island_waits_while_the_map_is_read() {
        let mut app = desk();
        hold(&mut app, "W", 1.5);
        hold(&mut app, "M", 0.1);
        let (clock, vel) = (play(&app).game.clock, play(&app).game.rover.vel);
        assert!(play(&app).chart.open && !play(&app).paused && vel.length() > 3.0);
        hold(&mut app, "D", 0.5);
        hold(&mut app, "SPACE", 0.1);
        hold(&mut app, "W", 0.3);
        // It counts when the button comes up.
        hold(&mut app, "CLICK", 0.1);
        frames(&mut app, 1);
        assert_eq!(play(&app).game.atlas.stops.len(), 2);
        hold(&mut app, "X", 0.1);
        assert_eq!(play(&app).game.atlas.stops.len(), 1);
        assert!(play(&app).game.clock == clock && play(&app).game.rover.vel == vel);
        hold(&mut app, "ESC W", 0.4);
        assert!(!play(&app).chart.open && !play(&app).paused, "Escape only puts the map away");
        assert!(play(&app).game.clock > clock && play(&app).game.rover.speed() > 3.0, "and the drive goes on");
        hold(&mut app, "M", 0.1);
        hold(&mut app, "TAB", 0.1);
        assert!(play(&app).chart.folded && !play(&app).chart.open);
        // The key has to come up in between.
        frames(&mut app, 1);
        hold(&mut app, "TAB", 0.1);
        assert!(!play(&app).chart.folded);
    }

    #[test]
    fn a_controller_reads_the_map_too() {
        let mut app = desk();
        let press = |app: &mut App, raw: Raw, n: usize| {
            for k in 0..n + 1 {
                app.world_mut().resource_mut::<Pad>().turn(Some(if k < n { raw } else { Raw::default() }));
                frames(app, 1);
            }
        };
        let button = |b| {
            let mut raw = Raw::default();
            raw.set(b, true);
            raw
        };
        press(&mut app, button(Btn::Right), 40);
        assert!(play(&app).chart.folded && !play(&app).chart.open, "held, it is the little one");
        press(&mut app, button(Btn::Right), 4);
        assert!(play(&app).chart.open);
        let mut across = Raw::default();
        across.left.x = 1.0;
        press(&mut app, across, 20);
        let eye = play(&app).chart.now().eye();
        press(&mut app, button(Btn::A), 1);
        let at = play(&app).game.atlas.stops[0];
        let point = chart::on_the_map(&play(&app).game.world, at);
        let error = (eye.rotation.inverse() * (point - eye.translation)).truncate().length();
        assert!(error < 1.0, "stop missed the line of sight by {error} m");
        assert!(play(&app).chart.by_pad && play(&app).game.atlas.stops.len() == 1);
        press(&mut app, button(Btn::B), 1);
        frames(&mut app, 3);
        assert!(!play(&app).chart.open);
    }

    #[test]
    fn the_trailer_is_backed_up_to_and_let_go_of_by_hand() {
        let mut app = desk();
        {
            let game = &mut app.world_mut().resource_mut::<Play>().game;
            let (at, heading) = tango_core::island::TRAILER;
            game.place_rover(at + Vec2::new(heading.sin(), -heading.cos()) * 2.6, heading);
        }
        let trailer = |app: &App| play(app).game.trailer.clone().unwrap();
        hold(&mut app, "S", 1.2);
        hold(&mut app, "SPACE", 0.8);
        assert!(trailer(&app).hitched, "S does not get it on the ball");
        let from = trailer(&app).body.pos;
        hold(&mut app, "W", 1.5);
        assert!(trailer(&app).body.pos.distance(from) > 2.0);
        hold(&mut app, "SPACE", 1.5);
        hold(&mut app, "H", 0.1);
        assert!(!trailer(&app).hitched);
        frames(&mut app, 2);
        hold(&mut app, "H", 0.1);
        assert!(trailer(&app).hitched, "and on again, where it stands");
    }

    #[test]
    fn a_tow_has_to_be_meant() {
        let mut app = desk();
        hold(&mut app, "W", 2.0);
        let out = play(&app).game.rover.pos;
        hold(&mut app, "R", 0.3);
        assert!(play(&app).game.rover.pos.distance(out) < 8.0);
        let clock = play(&app).game.clock;
        hold(&mut app, "R", 1.0);
        assert!(play(&app).game.clock > clock + 1500.0);
    }

    #[test]
    fn time_goes_by_while_the_button_is_held() {
        let mut app = desk();
        frames(&mut app, 240);
        let (clock, at) = (play(&app).game.clock, play(&app).game.rover.pos);
        let hours = |app: &App| (play(app).game.clock - clock) / 3600.0;
        hold(&mut app, "T", 0.2);
        assert!(play(&app).hurry.shows > 0.0 && hours(&app) < 0.01, "a tap is only a look at the time");
        frames(&mut app, 2);
        let queue = &mut app.world_mut().resource_mut::<Fingers>().queue;
        queue.push_back((vec![Finger::Key(KeyCode::KeyT)], 0.5));
        queue.push_back((vec![Finger::Key(KeyCode::KeyT), Finger::Key(KeyCode::KeyW)], 3.0));
        frames(&mut app, 210);
        assert!(hours(&app) > 1.0, "{} h", hours(&app));
        assert!(play(&app).game.rover.pos.distance(at) < 0.02, "it drove off in its sleep");
        frames(&mut app, 40);
        let up = hours(&app);
        frames(&mut app, 60);
        assert!(!play(&app).hurry.on() && hours(&app) - up < 0.01);
        hold(&mut app, "W", 0.6);
        assert!(play(&app).game.rover.speed() > 1.0);
    }

    #[test]
    fn tap_through_the_forecast_then_hold_until_the_sand_is_out() {
        use tango_core::game::wait::Event::*;
        let mut app = desk();
        frames(&mut app, 240);
        let tap = |app: &mut App| pad_with(app, |raw| raw.set(Btn::View, true), 4);
        tap(&mut app);
        assert!(play(&app).hurry.stop.is_none());
        tap(&mut app);
        let stop = play(&app).hurry.stop.unwrap();
        assert_eq!(stop.event, StrandDry);
        app.world_mut().resource_mut::<Fingers>().queue.push_back((vec![Finger::Key(KeyCode::KeyT)], 3.0));
        for _ in 0..150 {
            frames(&mut app, 1);
            if play(&app).hurry.woken {
                break;
            }
        }
        let p = play(&app);
        assert!(matches!(p.hurry.wake, Some(crate::hurry::Wake::Reached(StrandDry))));
        assert!((0.0..0.51).contains(&(p.game.clock - stop.clock)));
        assert!(p.game.ahead(p.game.clock).strand);
        frames(&mut app, 185);
        assert!(!play(&app).hurry.on() && play(&app).game.clock < stop.clock + 100.0);
        hold(&mut app, "T", 0.1);
        frames(&mut app, 2);
        hold(&mut app, "T", 0.1);
        frames(&mut app, 2);
        assert_eq!(play(&app).hurry.stop.unwrap().event, LowWater);
        tap(&mut app);
        assert_eq!(play(&app).hurry.stop.unwrap().event, Sunset);
        frames(&mut app, 400);
        assert!(play(&app).hurry.stop.is_none());
    }

    #[test]
    fn water_at_the_wheels_wakes_the_driver() {
        let mut app = desk();
        {
            let game = &mut app.world_mut().resource_mut::<Play>().game;
            let road = game.world.roads.iter().find(|r| r.name == tango_core::island::lamp::STRAND).unwrap();
            let low = road.pts.iter().min_by(|a, b| a.y.total_cmp(&b.y)).map(|p| Vec2::new(p.x, p.z)).unwrap();
            game.clock = tango_core::tide::high(0) - 0.4 * tango_core::tide::TURN;
            game.place_rover(low, 0.0);
        }
        frames(&mut app, 60);
        for _ in 0..2 {
            hold(&mut app, "T", 0.1);
            frames(&mut app, 2);
        }
        let planned = play(&app).hurry.stop.unwrap();
        app.world_mut().resource_mut::<Fingers>().queue.push_back((vec![Finger::Key(KeyCode::KeyT)], 9.0));
        frames(&mut app, 480);
        let play = play(&app);
        assert!(play.hurry.woken && !play.hurry.on(), "still asleep");
        assert!(play.game.clock < planned.clock && play.hurry.stop.is_none());
        assert!(matches!(play.hurry.wake, Some(crate::hurry::Wake::Call(tango_core::game::wait::Call::Water))));
        assert!(play.game.call().is_some() && !play.game.rover.swimming());
    }
}
