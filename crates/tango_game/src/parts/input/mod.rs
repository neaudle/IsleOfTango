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
use crate::{CamMode, Play, Stage, chart, chomp, harness, look, menu, workshop};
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
    captured: Vec<binds::Press>,
    was_paused: bool,
    /// How long the controller's map button has been down.
    map: Option<f32>,
}

/// Keys a playtest is holding, one handful after another, and for how long, s.
#[derive(Resource, Default)]
pub struct Fingers {
    pub queue: std::collections::VecDeque<(Vec<Finger>, f32)>,
    held: Vec<Finger>,
    /// Where the pointer was put, from the top left corner of the picture, 0 to 1.
    pointer: Option<Vec2>,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Finger {
    Key(KeyCode),
    Click,
    /// The mouse moving, in pixels a second.
    Move(Vec2),
    /// The pointer put there, where there is one.
    Point(Vec2),
}

impl Finger {
    /// As typed in a playtest: `W`, `SPACE`, `UP`, `CLICK`, `LOOK300x-40`, `AT50x25`.
    pub fn named(word: &str) -> Option<Finger> {
        let word = word.to_uppercase();
        if let Some(by) = word.strip_prefix("LOOK") {
            let (x, y) = by.split_once('X')?;
            let by = Vec2::new(x.parse().ok()?, y.parse().ok()?);
            return by.is_finite().then_some(Finger::Move(by));
        }
        if let Some((x, y)) = word.strip_prefix("AT").and_then(|at| at.split_once('X')) {
            let at = Vec2::new(x.parse().ok()?, y.parse().ok()?) / 100.0;
            return (at.cmpge(Vec2::ZERO) & at.cmple(Vec2::ONE)).all().then_some(Finger::Point(at));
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
            Finger::Move(_) | Finger::Point(_) => {}
        }
    }
    for f in &now {
        match f {
            Finger::Key(k) => keys.press(*k),
            Finger::Click => mouse.press(MouseButton::Left),
            Finger::Move(by) => motion.delta += *by * dt,
            Finger::Point(at) if fingers.pointer == Some(*at) => {}
            Finger::Point(at) => {
                // The hand gets there in a frame, but it does go there.
                motion.delta += (*at - fingers.pointer.unwrap_or(Vec2::splat(0.5))) * Vec2::new(1440.0, 900.0);
                fingers.pointer = Some(*at);
            }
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
    (window, fingers, target): (Option<Single<&Window, With<PrimaryWindow>>>, Res<Fingers>, Option<Res<harness::Target>>),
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
    let inspect = Held { binds: &play.menu.binds, keys: &keys, mouse: &mouse, pad: &pad, place: binds::INSPECT };
    let inspecting = play.at_the_wheel() && inspect.down(Act::Closer);
    let ask = inspecting && inspect.tapped(Act::Help);
    let couple = inspecting && inspect.tapped(Act::Couple);
    let binds = inspect.inspection(inspecting, &mut habit.captured);
    let held = |play: &Play| {
        let place = match play.cam {
            _ if play.workshop.is_some() => binds::BENCH,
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
    let glass = window.as_ref().map(|w| w.physical_size().as_vec2()).or(target.map(|t| UVec2::from(t.size).as_vec2())).unwrap_or(Vec2::new(1440.0, 900.0));
    if let Some(mut bench) = play.workshop.take() {
        let cursor = window.as_ref().and_then(|w| Some(w.physical_cursor_position()? / glass)).or(fingers.pointer);
        let hands = workshop::Hands { on, esc, moved: motion.delta, scroll, cursor, glass, dt };
        if bench.hands(&mut play.game, hands) {
            play.workshop = Some(bench);
        }
        return;
    }
    if !esc && play.at_the_wheel() && on.tapped(Act::Hitch) && (play.game.at_workshop() || play.game.roadside_builds()) {
        habit.was_paused = true;
        (habit.tow, habit.map) = (0.0, None);
        crate::hurry::cancel(play);
        play.workshop = Some(workshop::Workshop::open(&mut play.game, glass));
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
                legs: on.down(Act::Legs),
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
            if on.tapped(Act::Hitch) {
                play.game.take_picker();
            }
            match play.look.on {
                Some(look::Seen::Person(who)) if ask => play.game.ask_to_help(who),
                Some(look::Seen::Trailer) if couple => { play.game.hitch(); }
                _ => {}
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
    let looking = turn != Vec2::ZERO || (play.cam == CamMode::Mount && scroll != 0.0);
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
pub(crate) mod tests;
