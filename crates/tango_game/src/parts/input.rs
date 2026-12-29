// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The player's hands: which key and which mouse movement does what. A
//! controller's buttons arrive here as keys (`pad`), so both work at once.

use crate::camera::Rig;
use crate::{CamMode, Panel, Play, harness};
use bevy::input::gestures::PinchGesture;
use bevy::input::mouse::{AccumulatedMouseMotion, MouseScrollUnit, MouseWheel};
use bevy::prelude::*;
use bevy::window::{CursorGrabMode, CursorOptions, PrimaryWindow};
use tango_core::rover::Controls;

/// A forward speed governor. Only moves the pedal, leaving traction,
/// motor limits and the actual braking effort to the wheels.
pub struct Cruise {
    target: f32,
    pedal: f32,
    crawl: bool,
    downshifting: bool,
    top_speed: f32,
    repeat: f32,
}

impl Cruise {
    pub fn available(rover: &tango_core::rover::Rover) -> bool {
        let threshold = if rover.drive.mode == tango_core::rover::DriveMode::Crawl { 0.32 } else { 0.45 };
        rover.speed() >= threshold && !rover.tipped() && !rover.flooded
    }

    fn at_speed(rover: &tango_core::rover::Rover, target: f32) -> Self {
        let crawl = rover.drive.mode == tango_core::rover::DriveMode::Crawl;
        let top_speed = rover.spec.free_speed * rover.spec.wheel_radius / if crawl { 13.0 } else { 1.0 };
        let pedal = (target / top_speed).min(1.0);
        Self { target, pedal, crawl, downshifting: false, top_speed, repeat: 0.0 }
    }

    fn follow_gear(&mut self, rover: &tango_core::rover::Rover) {
        // Follow the rover down into Crawl. Passing through it on the way
        // to Boost costs only the speed actually lost during the shift.
        // Once slowed, never accelerate back to a forgotten road setting.
        if self.downshifting {
            self.target = self.target.min(rover.speed().max(self.top_speed));
            self.downshifting = self.target > self.top_speed;
        }
        let crawl = rover.drive.mode == tango_core::rover::DriveMode::Crawl;
        if self.crawl != crawl {
            *self = Self::at_speed(rover, self.target);
            self.downshifting = crawl && self.target > self.top_speed;
        }
    }

    pub fn kmh(&self) -> f32 {
        self.target * 3.6
    }

    pub fn display(&self) -> String {
        let digits = usize::from(self.crawl);
        format!("{:.*}", digits, self.target * 3.6)
    }

    fn adjust(&mut self, direction: f32, pressed: bool, dt: f32) {
        if direction == 0.0 {
            self.repeat = 0.0;
            return;
        }
        let steps = if pressed {
            self.repeat = 0.4;
            1.0
        } else if self.repeat > 0.0 {
            self.repeat -= dt;
            if self.repeat > 0.0 { return; }
            let count = 1.0 + (-self.repeat / 0.15).floor();
            self.repeat += count * 0.15;
            count
        } else {
            return;
        };
        self.turn(direction * steps);
    }

    fn turn(&mut self, clicks: f32) {
        if clicks == 0.0 { return; }
        // Count clicks from the indicated speed, with finer control in low gear.
        let unit = if self.crawl { 0.1 } else { 1.0 };
        let current = self.target * 3.6 / unit;
        let limit = (self.top_speed * 3.6 / unit).round();
        let minimum = (if self.crawl { 1.2 } else { 2.0 }) / unit;
        // On a descent or downshift the setting may be outside this
        // gear's range. One click still moves just one division.
        let next = (current.round() + clicks).clamp(minimum.min(current), limit.max(current));
        if (next - current) * clicks > 0.0 {
            // Move the pedal with the setpoint, keeping the trim for slope and load.
            let target = next * unit / 3.6;
            self.pedal = (self.pedal + (target - self.target) / self.top_speed).clamp(-1.0, 1.0);
            self.target = target;
        }
    }

    fn step(&mut self, speed: f32, dt: f32) -> f32 {
        // Negative pedal brakes a moving rover. Ease it out before the
        // low-speed cutout so the governor can't command a powered reverse.
        let brake = ((speed - 0.2) / 0.35).clamp(0.0, 1.0);
        let error = self.target - speed;
        let demand = self.pedal + 1.65 * error;
        // Stop accumulating trim against either limit. On a slippery
        // descent we want to ease off as soon as the tyres bite again.
        if (error > 0.0 && demand < 1.0) || (error < 0.0 && demand > -brake) {
            self.pedal = (self.pedal + error * dt * 2.6).clamp(-1.0, 1.0);
        }
        demand.clamp(-brake, 1.0)
    }
}

pub fn plugin(app: &mut App) {
    app.add_systems(Update, hands.in_set(crate::Stage::Input))
        .add_systems(PostUpdate, capture_mouse);
}

#[cfg(any(windows, test))]
#[path = "../mouse_clip.rs"]
mod mouse_clip;

// Apply the final panel state once for every camera, including Cinema Tango.
// The OS can reject a grab, so reconcile visibility independently.
fn capture_mouse(
    window: Single<(&Window, &mut CursorOptions), With<PrimaryWindow>>,
    play: Res<Play>,
    #[cfg(windows)] mut clip: Local<mouse_clip::Lock>,
) {
    let (window, mut cursor) = window.into_inner();
    #[cfg(windows)]
    clip.check(window.focused, cursor.grab_mode == CursorGrabMode::Locked);
    let capture = window.focused && play.panel == Panel::None && !play.paused;
    let grab = if capture { CursorGrabMode::Locked } else { CursorGrabMode::None };
    if cursor.grab_mode != grab {
        cursor.grab_mode = grab;
    }
    let visible = !capture;
    if cursor.visible != visible {
        cursor.visible = visible;
    }
}

/// The player's hands on the keyboard and mouse.
pub fn hands(
    window: Option<Single<&Window, With<PrimaryWindow>>>,
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    motion: Res<AccumulatedMouseMotion>,
    mut wheel: MessageReader<MouseWheel>,
    mut pinch: MessageReader<PinchGesture>,
    time: Res<Time>,
    target: Res<harness::Target>,
    mut play: ResMut<Play>,
    mut rig: ResMut<Rig>,
    mut glance: Local<f32>,
    mut shift_pending: Local<bool>,
) {
    // A playtest works the controls itself, unless it has picked up a pad.
    if target.windowless && (play.waiting || play.pad.script.is_none()) {
        return;
    }
    // Count wheel steps, even if different devices report in the same frame.
    // Consume gestures while menus are open too, so closing one can't move the lens.
    let scale = window.as_ref().map_or(1.0, |w| w.scale_factor());
    let scroll = wheel.read().map(|event| match event.unit {
        MouseScrollUnit::Line => event.y,
        MouseScrollUnit::Pixel => event.y / (40.0 * scale),
    }).sum::<f32>() + pinch.read().map(|gesture| gesture.0 * 10.0).sum::<f32>();
    // Only a Shift tap in the driving context counts. Early returns
    // (free camera, Cinema Tango, workbench) discard a pending tap.
    let pending = std::mem::take(&mut *shift_pending);
    let dt = play.fixed_dt.filter(|_| target.windowless).unwrap_or(time.delta_secs());
    let focused = window.as_ref().is_none_or(|w| w.focused);
    if focused && (keys.get_just_pressed().len() + mouse.get_just_pressed().len() > 0 || motion.delta.length() > 8.0) {
        play.pad.active = false;
    }
    crate::pad::step(&mut play, focused, dt);
    let dashboard = play.dashboard.take();
    if !focused {
        // Drain releases without turning a lost key-up into a tap or
        // letting desktop mouse motion steer the camera or crane.
        play.chase.held = false;
        *glance = 0.0;
        play.aim = None;
        play.preview = None;
        play.mount.release();
        if let Some(assist) = &mut play.assist {
            assist.active = false;
        }
        play.held = Controls::default();
        play.cruise = None;
        play.recover_hold = 0.0;
        play.rate = 1;
        return;
    }
    // Steering on a stick can keep pad hints active during a keyboard tap.
    // Credit the hand that actually worked the speed control.
    let keyboard_toggle = keys.just_released(KeyCode::ShiftLeft) || keys.just_released(KeyCode::ShiftRight);
    let keyboard_adjust = keys.any_pressed([KeyCode::Equal, KeyCode::Minus, KeyCode::NumpadAdd, KeyCode::NumpadSubtract])
        || mouse.pressed(MouseButton::Forward) || mouse.pressed(MouseButton::Back);
    // From here on the keyboard, the mouse and the controller are one pair of hands.
    let mouse_delta = motion.delta;
    let keys = play.pad.with_keys(&keys);
    // The title screen is all menu: nothing to drive, fly or open yet.
    if play.title {
        if keys.just_pressed(KeyCode::Escape) {
            play.back();
        }
        play.held = Controls::default();
        play.rate = 1;
        return;
    }
    let size = window.as_ref().map_or(UVec2::from(target.size), |w| w.physical_size()).as_vec2().max(Vec2::ONE);
    let pointing = play.aim.is_some() || keys.just_pressed(KeyCode::KeyI);
    let mut motion = motion.delta + play.pad.look * dt * match (play.cam, &play.assist) {
        _ if pointing => 0.75 * size.y,
        (CamMode::Free, _) => 520.0,
        // The pointer crosses the view in the same time on any screen.
        (_, Some(_)) if !keys.pressed(KeyCode::AltLeft) => 0.75 * size.y,
        _ if play.mouse_arm => 260.0,
        _ => 460.0,
    };
    let scroll = scroll + play.pad.zoom * dt * 9.0;
    let down = |a: KeyCode, b: KeyCode| keys.pressed(a) || keys.pressed(b);
    let axis = |plus: bool, minus: bool| (plus as i32 - minus as i32) as f32;
    if keys.just_pressed(KeyCode::Escape) {
        if play.aim.take().is_some() {
            play.preview = None;
        } else if play.bench.is_some() && play.panel == Panel::None {
            // Put back what is in hand first.
            if play.hand.part.take().is_none() {
                play.hang_up();
            }
        } else if play.look.is_some() && play.panel == Panel::None {
            // Put the card away first.
            play.look = None;
        } else {
            match play.panel {
                Panel::None => (play.panel, play.paused) = (Panel::Menu, true),
                Panel::Menu => play.back(),
                Panel::Map | Panel::Log => (play.panel, play.paused) = (Panel::None, false),
            }
        }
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
        play.toggle_cinema();
    }
    // Borrow only the pointing hand. Leave steering and travel alone,
    // and never swing the camera or the crane to inspect something.
    if play.panel != Panel::None {
        play.aim = None;
        play.preview = None;
    } else if keys.just_pressed(KeyCode::KeyI) && !keys.pressed(KeyCode::KeyI) {
        play.look_closer();
    } else {
        let start = play.assist.as_ref().map_or(Vec2::ZERO, |a| a.cursor);
        if keys.just_pressed(KeyCode::KeyI) {
            play.aim = Some(start);
        }
        if let Some(at) = play.aim {
            if keys.pressed(KeyCode::KeyI) {
                let bounds = size * 0.49 / size.y;
                play.aim = Some((at + motion / size.y).clamp(-bounds, bounds));
                motion = Vec2::ZERO;
            } else {
                // Commit what was actually highlighted, even if it moved.
                play.look = if play.look.is_some() && at.distance(start) < 0.006 { None } else { play.preview };
                play.aim = None;
                play.preview = None;
            }
        }
    }
    if play.cam == CamMode::Cinema {
        play.cruise = None;
        let working = play.panel == Panel::None && !play.paused;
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
            if let Some(cinema) = &mut play.cinema {
                if keys.just_pressed(KeyCode::KeyD) || keys.just_pressed(KeyCode::ArrowRight) {
                    cinema.step_channel(&play.game, 1);
                }
                if keys.just_pressed(KeyCode::KeyA) || keys.just_pressed(KeyCode::ArrowLeft) {
                    cinema.step_channel(&play.game, -1);
                }
                if keys.just_pressed(KeyCode::KeyW) || keys.just_pressed(KeyCode::ArrowUp) {
                    cinema.release();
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
        play.load();
    }
    if play.cam == CamMode::Free || keys.just_pressed(KeyCode::KeyV) || keys.just_pressed(KeyCode::F9) {
        play.assist = None;
    } else if keys.just_pressed(KeyCode::KeyQ) && play.bench.is_none() && play.panel == Panel::None && !play.paused {
        // Q cycles look -> pointer assist -> manual arm -> look.
        if play.mouse_arm {
            play.mouse_arm = false;
        } else {
            play.toggle_assist();
            play.mouse_arm = play.assist.is_none() && play.game.arm.end.is_some();
        }
    }
    // The mouse belongs to the arm while driving, and to the pointer
    // whenever a panel is open.
    let working = play.panel == Panel::None && !play.paused;
    let free = play.cam == CamMode::Free;
    let alt = down(KeyCode::AltLeft, KeyCode::AltRight);
    if working && !free && play.bench.is_none() && play.assist.is_none()
        && play.game.arm.end.is_some() && keys.just_pressed(KeyCode::Digit1)
    {
        play.mouse_arm = !play.mouse_arm;
    }
    let mut dial = crate::switchbox::SpeedInput::default();
    let mut buttons = (*mouse).clone();
    if working && !free && !play.hide_hud && play.bench.is_none() && play.aim.is_none()
        && down(KeyCode::ControlLeft, KeyCode::ControlRight) && !keys.just_pressed(KeyCode::KeyU)
    {
        let mut hand = dashboard.unwrap_or_default();
        let zoom = crate::hud::console_scale(size.x / scale, size.y / scale);
        dial = hand.work(&mut play.game, mouse_delta / (scale * zoom), &mouse);
        buttons.reset(MouseButton::Left);
        buttons.reset(MouseButton::Right);
        play.dashboard = Some(hand);
        motion -= mouse_delta;
    }
    let mouse = play.pad.with_mouse(&buttons);
    // Let a glance linger between mouse strokes. An idle mouse must leave
    // the camera free to frame a visitor and follow the road again.
    let camera_mouse = !play.mouse_arm && play.assist.is_none();
    if !working || free || !camera_mouse || alt || keys.just_pressed(KeyCode::KeyV) {
        *glance = 0.0;
    } else if motion != Vec2::ZERO || scroll != 0.0 {
        *glance = 1.6;
    } else if play.game.rover.vel.length() > 0.8 {
        *glance = (*glance - dt).max(0.0);
    }
    let looking = if free { mouse.pressed(MouseButton::Right) || working } else { alt || *glance > 0.0 };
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
        play.cruise = None;
        if looking {
            let turn = play.settings.look(motion);
            rig.free_yaw += turn.x * 0.004;
            rig.free_pitch = (rig.free_pitch - turn.y * 0.004).clamp(-1.5, 1.5);
        }
        let speed = if keys.pressed(KeyCode::ShiftLeft) { 60.0 } else { 8.0 };
        let turn = Quat::from_rotation_y(-rig.free_yaw) * Quat::from_rotation_x(rig.free_pitch);
        let step = turn * Vec3::new(axis(down(KeyCode::KeyD, KeyCode::ArrowRight), down(KeyCode::KeyA, KeyCode::ArrowLeft)), 0.0, -axis(down(KeyCode::KeyW, KeyCode::ArrowUp), down(KeyCode::KeyS, KeyCode::ArrowDown)))
            + turn * Vec3::new(play.pad.walk.x, 0.0, play.pad.walk.y)
            + Vec3::Y * axis(keys.pressed(KeyCode::Space), keys.pressed(KeyCode::ControlLeft));
        rig.free_eye += step * speed * dt;
        play.held = Controls::default();
        return;
    }
    if working && keys.just_pressed(KeyCode::KeyU) {
        play.toggle_bench();
    }
    // Spanners out: the driving keys choose a setting or a part and move it,
    // and the mouse points at the parts themselves.
    if play.bench.is_some() && working {
        play.cruise = None;
        if keys.just_pressed(KeyCode::KeyS) || keys.just_pressed(KeyCode::ArrowDown) {
            play.bench_step(1);
        }
        if keys.just_pressed(KeyCode::KeyW) || keys.just_pressed(KeyCode::ArrowUp) {
            play.bench_step(-1);
        }
        if keys.just_pressed(KeyCode::Enter) {
            play.bench_cycle();
        }
        let orbiting = play.pad.look != Vec2::ZERO || alt || mouse.pressed(MouseButton::Middle) || (mouse.pressed(MouseButton::Right) && play.hand.part.is_none());
        if !orbiting && motion != Vec2::ZERO {
            let bounds = size * 0.48 / size.y;
            play.hand.cursor = (play.hand.cursor + motion / size.y).clamp(-bounds, bounds);
            play.hand.pointing = true;
        }
        if mouse.just_pressed(MouseButton::Left) {
            play.bench_click();
        } else if mouse.just_pressed(MouseButton::Right) {
            play.hand.part = None;
        }
        if keys.just_pressed(KeyCode::KeyD) || keys.just_pressed(KeyCode::ArrowRight) {
            play.bench_turn(1);
        }
        if keys.just_pressed(KeyCode::KeyA) || keys.just_pressed(KeyCode::ArrowLeft) {
            play.bench_turn(-1);
        }
        let turn = play.settings.look(motion);
        play.chase.adjust(orbiting, turn, scroll);
        play.held = Controls::default();
        play.rate = 1;
        play.recover_hold = 0.0;
        return;
    }
    if working && keys.just_pressed(KeyCode::KeyO) {
        play.dash.cycle();
    }
    if working {
        use crate::switchbox::Control;
        for (key, control) in [(KeyCode::KeyH, Control::Lamps), (KeyCode::KeyY, Control::Drive), (KeyCode::KeyB, Control::Tyres)] {
            if keys.just_pressed(key) {
                control.click(&mut play.game);
            }
        }
    }
    // The dial under the screen on the nose: one click each way.
    if working && keys.just_pressed(KeyCode::KeyE) {
        play.game.face.turn(1);
    }
    if working && keys.just_pressed(KeyCode::KeyG) {
        play.game.face.turn(-1);
    }
    // The tail hook: let go of whatever is on it.
    if working && keys.just_pressed(KeyCode::Enter) {
        play.game.cast_off();
    }
    // The line winch: 2 throws the hook the way the driver is looking,
    // then stands the lever at in; 3 stands it at out. The lever stays
    // where it is put, so nothing has to be held.
    if working && keys.just_pressed(KeyCode::Digit2) {
        if play.game.winch.stowed() {
            let aim = play.view.1.xz();
            let aim = (play.cam != CamMode::Free && aim.length() > 0.2).then_some(aim);
            play.game.cast_winch(aim);
        } else {
            play.game.winch_lever(tango_core::winch::Lever::In);
        }
    }
    if working && keys.just_pressed(KeyCode::Digit3) {
        play.game.winch_lever(tango_core::winch::Lever::Out);
    }
    let turn = play.settings.look(motion);
    if let Some(a) = &mut play.assist {
        if !working || looking {
            a.active = false;
            if working {
                a.orbit += turn * Vec2::new(0.005, 0.004);
                a.orbit.y = a.orbit.y.clamp(-0.53, 0.36);
            }
        } else if motion != Vec2::ZERO {
            let bounds = size * 0.48 / size.y;
            a.cursor = (a.cursor + motion / size.y).clamp(-bounds, bounds);
            a.active = true;
        }
    } else if mounted {
        if working && looking {
            play.mount.look(turn, scroll);
        }
    } else {
        if working && play.game.arm.end.is_some() && mouse.just_pressed(MouseButton::Middle) {
            play.chase.close = !play.chase.close;
        }
        play.chase.adjust(working && looking, turn, if working { scroll } else { 0.0 });
    }
    // In a panel the sticks are busy with the panel.
    let (steer, gas, brake) = if working { (play.pad.steer, play.pad.gas, play.pad.brake) } else { (0.0, 0.0, 0.0) };
    play.held = Controls {
        throttle: (axis(down(KeyCode::KeyW, KeyCode::ArrowUp), down(KeyCode::KeyS, KeyCode::ArrowDown)) + gas - brake).clamp(-1.0, 1.0),
        steer: (axis(down(KeyCode::KeyD, KeyCode::ArrowRight), down(KeyCode::KeyA, KeyCode::ArrowLeft)) + steer).clamp(-1.0, 1.0),
        handbrake: keys.pressed(KeyCode::Space),
        right: keys.pressed(KeyCode::KeyT),
        wrist: axis(keys.pressed(KeyCode::KeyX), keys.pressed(KeyCode::KeyZ)),
        // The pointer runs the boom, except against a hold on the island.
        reach: if play.assist.is_some() && play.game.arm.bite.is_none() { 0.0 } else { axis(keys.pressed(KeyCode::KeyR), keys.pressed(KeyCode::KeyF)) },
    };
    let faster = down(KeyCode::Equal, KeyCode::NumpadAdd) || mouse.pressed(MouseButton::Forward);
    let slower = down(KeyCode::Minus, KeyCode::NumpadSubtract) || mouse.pressed(MouseButton::Back);
    // Shift+M and typing a shifted plus must never toggle cruise.
    let shift = down(KeyCode::ShiftLeft, KeyCode::ShiftRight);
    let tap = working && !keys.just_pressed(KeyCode::KeyM) && !keys.pressed(KeyCode::Equal) && !keys.just_pressed(KeyCode::Equal)
        && (pending || keys.just_pressed(KeyCode::ShiftLeft) || keys.just_pressed(KeyCode::ShiftRight));
    *shift_pending = tap && shift;
    let toggle = tap && !shift && (keys.just_released(KeyCode::ShiftLeft) || keys.just_released(KeyCode::ShiftRight));
    let rover = &play.game.rover;
    if !working
        || keys.just_pressed(KeyCode::F9)
        || down(KeyCode::KeyS, KeyCode::ArrowDown) || brake > 0.1 || play.held.handbrake
        || play.held.right || keys.pressed(KeyCode::Backspace)
        || rover.speed() < 0.2 || rover.tipped() || rover.flooded
    {
        play.cruise = None;
    } else if toggle || dial.toggle {
        play.cruise = (play.cruise.is_none() && Cruise::available(rover)).then(|| Cruise::at_speed(rover, rover.speed()));
        if play.cruise.is_some() {
            play.game.hints.held_speed[usize::from(!keyboard_toggle && !dial.toggle)] = true;
        }
    } else if keys.just_pressed(KeyCode::KeyW) || keys.just_pressed(KeyCode::ArrowUp) || play.pad.stamped {
        play.cruise = None;
    }
    let speed = play.game.rover.speed();
    let play = &mut *play;
    if let Some(cruise) = &mut play.cruise {
        cruise.follow_gear(&play.game.rover);
        let pressed = keys.any_just_pressed([KeyCode::Equal, KeyCode::Minus, KeyCode::NumpadAdd, KeyCode::NumpadSubtract])
            || mouse.any_just_pressed([MouseButton::Forward, MouseButton::Back]);
        let previous = cruise.target;
        cruise.turn(dial.clicks);
        cruise.adjust(axis(faster, slower), pressed, dt);
        let changed = cruise.target != previous;
        play.held.throttle = cruise.step(speed, dt);
        if changed {
            play.game.hints.adjusted_speed[usize::from(!keyboard_adjust && dial.clicks == 0.0)] = true;
        }
    }
    if working {
        if play.mouse_arm && !looking && play.assist.is_none() {
            play.game.arm.nudge(motion.x * 0.004, -motion.y * 0.004);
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
        // Latch at full travel until release. One call costs half an hour.
        if play.recover_hold < 1.0 {
            play.recover_hold = (play.recover_hold + dt / 1.5).min(1.0);
            if play.recover_hold == 1.0 {
                play.game.recover();
            }
        }
    } else {
        play.recover_hold = 0.0;
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// The game at a desk with a keyboard and no window.
    fn desk() -> App {
        let play = Play::fresh(42);
        let rig = Rig::behind(&play.game.rover);
        let mut app = App::new();
        app.insert_resource(play)
            .insert_resource(rig)
            .insert_resource(harness::Target { windowless: false, size: (1440, 900) })
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<ButtonInput<MouseButton>>()
            .init_resource::<AccumulatedMouseMotion>()
            .add_message::<MouseWheel>()
            .add_message::<PinchGesture>()
            .init_resource::<Time>()
            .configure_sets(Update, crate::Stage::Input.before(crate::Stage::Simulate));
        plugin(&mut app);
        app
    }

    /// One frame with these keys newly down, then a frame with them let go.
    pub(crate) fn tap(app: &mut App, keys: &[KeyCode]) {
        hold(app, keys);
        let mut board = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        board.clear();
        board.release_all();
        if keys.iter().any(|k| matches!(k, KeyCode::ShiftLeft | KeyCode::ShiftRight | KeyCode::KeyI)) {
            app.update();
        }
        app.world_mut().resource_mut::<ButtonInput<KeyCode>>().clear();
    }

    pub(crate) fn hold(app: &mut App, keys: &[KeyCode]) {
        let mut board = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        board.clear();
        for key in keys {
            board.press(*key);
        }
        app.update();
    }

    pub(crate) fn play(app: &App) -> &Play {
        app.world().resource::<Play>()
    }

    pub(crate) fn driving_desk() -> App {
        let mut app = desk();
        app.init_resource::<crate::spray::Spray>().add_message::<bevy::window::WindowCloseRequested>();
        crate::play::plugin(&mut app);
        app.world_mut().resource_mut::<Time>().advance_by(std::time::Duration::from_secs_f32(1.0 / 60.0));
        app
    }

    #[test]
    fn switch_windows_in_each_camera_and_return_to_a_menu() {
        let mut app = driving_desk();
        let id = app.world_mut().spawn((Window::default(), PrimaryWindow)).id();
        let focus = |app: &mut App, focused| {
            app.world_mut().get_mut::<Window>(id).unwrap().focused = focused;
        };
        let check = |app: &App, captured| {
            let cursor = app.world().get::<CursorOptions>(id).unwrap();
            assert_eq!(cursor.grab_mode, if captured { CursorGrabMode::Locked } else { CursorGrabMode::None });
            assert_ne!(cursor.visible, captured);
        };

        for (key, camera) in [
            (None, CamMode::Chase),
            (Some(KeyCode::KeyV), CamMode::Mount),
            (Some(KeyCode::KeyC), CamMode::Free),
            (Some(KeyCode::KeyN), CamMode::Cinema),
        ] {
            tap(&mut app, key.as_slice());
            assert_eq!(play(&app).cam, camera);
            check(&app, true);
            let yaw = app.world().resource::<Rig>().free_yaw;
            let distance = play(&app).chase.distance;
            focus(&mut app, false);
            app.world_mut().resource_mut::<AccumulatedMouseMotion>().delta = Vec2::splat(100.);
            app.world_mut().write_message(PinchGesture(0.4));
            tap(&mut app, &[KeyCode::KeyW, KeyCode::Escape]);
            check(&app, false);
            assert_eq!(play(&app).held.throttle, 0.);
            assert_eq!(play(&app).panel, Panel::None);
            assert_eq!(app.world().resource::<Rig>().free_yaw, yaw);
            app.world_mut().resource_mut::<AccumulatedMouseMotion>().delta = Vec2::ZERO;
            focus(&mut app, true);
            app.update();
            check(&app, true);
            assert_eq!(play(&app).chase.distance, distance);
        }
        tap(&mut app, &[KeyCode::Escape]);
        check(&app, false);
        focus(&mut app, false);
        app.update();
        focus(&mut app, true);
        app.update();
        check(&app, false);
        tap(&mut app, &[KeyCode::Escape]);
        check(&app, true);
    }

    #[test]
    fn point_at_rover_without_turning_the_free_camera() {
        let mut app = driving_desk();
        app.init_resource::<crate::terrain::Focus>()
            .configure_sets(Update, crate::Stage::Camera.after(crate::Stage::Simulate));
        crate::camera::plugin(&mut app);
        app.update();
        tap(&mut app, &[KeyCode::KeyC]);
        let rover = play(&app).game.rover.pos + Vec3::Y * 0.2;
        let mut rig = app.world_mut().resource_mut::<Rig>();
        rig.free_eye = rover + Vec3::new(-1.5, 2.0, 4.0);
        rig.free_pitch = -0.5_f32.atan();
        rig.free_yaw = 0.0;
        app.update();
        let before = play(&app).view;
        let dx = 900.0 * 1.5 / (20.0_f32.sqrt() * 2.0 * 0.525_f32.tan());
        app.world_mut().resource_mut::<AccumulatedMouseMotion>().delta = Vec2::X * dx;
        hold(&mut app, &[KeyCode::KeyI]);
        assert_eq!(play(&app).view, before);
        assert_eq!(play(&app).preview, Some(tango_core::inspect::Subject::Rover));
        app.world_mut().resource_mut::<AccumulatedMouseMotion>().delta = Vec2::ZERO;
        tap(&mut app, &[KeyCode::KeyI]);
        assert_eq!(play(&app).look, Some(tango_core::inspect::Subject::Rover));
        tap(&mut app, &[KeyCode::KeyI]);
        assert_eq!(play(&app).look, None);
    }

    #[test]
    fn trackpad_zoom_is_fine_reversible_and_stays_out_of_menus() {
        let mut app = driving_desk();
        app.init_resource::<crate::terrain::Focus>()
            .configure_sets(Update, crate::Stage::Camera.after(crate::Stage::Simulate));
        crate::camera::plugin(&mut app);
        app.update();
        let start = play(&app).chase.distance;
        let eye = play(&app).view.0;
        let pixels = |y| MouseWheel {
            unit: MouseScrollUnit::Pixel, x: 0.0, y, window: Entity::PLACEHOLDER,
        };
        app.world_mut().write_message(pixels(10.0));
        app.update();
        let closer = play(&app).chase.distance;
        assert!((0.04..0.09).contains(&eye.distance(play(&app).view.0)));
        assert!(closer < start && closer > start * 0.96);
        for _ in 0..5 {
            app.world_mut().write_message(pixels(-2.0));
            app.update();
        }
        assert!((play(&app).chase.distance - start).abs() < 1e-5);
        tap(&mut app, &[KeyCode::Escape]);
        app.world_mut().write_message(PinchGesture(0.4));
        app.update();
        tap(&mut app, &[KeyCode::Escape]);
        assert!((play(&app).chase.distance - start).abs() < 1e-5);

        app.world_mut().write_message(PinchGesture(0.2));
        app.update();
        let near = play(&app).chase.distance;
        assert!((start * 0.8..start * 0.85).contains(&near));
        tap(&mut app, &[KeyCode::KeyV]);
        app.world_mut().write_message(PinchGesture(0.2));
        app.update();
        assert_eq!(play(&app).chase.distance, near);
        let world = app.world_mut();
        let lens = world.query::<&Projection>().single(world).unwrap();
        assert!(matches!(lens, Projection::Perspective(p) if (1.0..1.15).contains(&p.fov)));
    }

    pub(crate) fn readouts() -> impl Fn(&App) -> Vec<(String, bevy_egui::egui::Pos2, bevy_egui::egui::Rect)> {
        use bevy_egui::egui;
        let ctx = egui::Context::default();
        move |app: &App| {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280., 720.))),
                ..Default::default()
            };
            let output = ctx.run(input, |ctx| crate::hud::driving_readouts(ctx, play(app)));
            output.shapes.into_iter().filter_map(|s| {
                let egui::Shape::Text(t) = s.shape else { return None };
                Some((t.galley.text().to_owned(), t.pos, s.clip_rect))
            }).collect::<Vec<_>>()
        }
    }

    #[test]
    fn minimap_chord_does_not_change_speed_hold() {
        use KeyCode::*;
        let mut app = driving_desk();
        for _ in 0..60 { hold(&mut app, &[KeyW]); }
        tap(&mut app, &[ControlLeft]);
        assert!(play(&app).cruise.is_none());
        hold(&mut app, &[ShiftLeft]);
        tap(&mut app, &[ShiftLeft, KeyM]);
        assert!(play(&app).minimap);
        assert!(play(&app).cruise.is_none());
        tap(&mut app, &[ShiftRight]);
        assert!(play(&app).cruise.is_some());
        tap(&mut app, &[ShiftRight, KeyM]);
        assert!(!play(&app).minimap);
        assert!(play(&app).cruise.is_some());
    }

    #[test]
    fn crane_key_cycles_from_look_through_both_modes_and_back_while_driving() {
        use KeyCode::*;
        let mut app = driving_desk();
        for (aim, manual) in [(true, false), (false, true), (false, false)] {
            tap(&mut app, &[KeyW, KeyQ]);
            let p = play(&app);
            assert_eq!((p.assist.is_some(), p.mouse_arm), (aim, manual));
            assert_eq!(p.held.throttle, 1.0);
        }
    }

    #[test]
    fn hold_speed_from_the_dash_then_steer_and_brake() {
        use KeyCode::*;
        let mut app = driving_desk();
        let frame = readouts();
        frame(&app);
        for _ in 0..180 {
            hold(&mut app, &[KeyW]);
            if play(&app).game.rover.speed() > 2.5 { break; }
        }
        assert!(frame(&app).iter().any(|(s, ..)| s == "[SHIFT] hold speed"));
        let target = play(&app).game.rover.speed();
        tap(&mut app, &[ShiftLeft]);
        for i in 0..240 {
            tap(&mut app, if i < 12 { &[KeyA] } else { &[] });
            assert!((play(&app).game.rover.speed() - target).abs() < 0.3);
        }
        assert!(frame(&app).iter().any(|(s, ..)| s.contains("-/+")));
        tap(&mut app, &[KeyV]);
        assert!(play(&app).cruise.is_some());
        tap(&mut app, &[KeyS]);
        assert!(play(&app).cruise.is_none());
        assert_eq!(play(&app).held.throttle, -1.0);
    }

    #[test]
    fn hold_then_reduce_speed_on_a_descent_too_steep_to_coast() {
        use KeyCode::*;
        use tango_core::{game::Game, world::{Surface, World}};

        let mut app = driving_desk();
        app.world_mut().resource_mut::<Play>().game = Game::in_world(
            std::sync::Arc::new(World::bench(Surface::Asphalt, 0.0, 0.36)),
            tango_core::glam::Vec2::splat(1000.0), 0.0,
        );
        for _ in 0..120 {
            hold(&mut app, &[KeyW]);
            if play(&app).game.rover.speed() > 1.4 { break; }
        }
        tap(&mut app, &[ShiftLeft]);
        let initial = play(&app).cruise.as_ref().unwrap().kmh();
        for target in [initial, initial.round() - 1.0] {
            if target < initial { tap(&mut app, &[Minus]); }
            for _ in 0..90 { tap(&mut app, &[]); }
            let rover = &play(&app).game.rover;
            assert!((rover.speed() * 3.6 - target).abs() < 0.2);
            assert!(rover.brake_lights());
        }
    }

    #[test]
    fn shift_through_crawl_for_a_climb_then_creep_without_resuming_road_speed() {
        use KeyCode::*;
        use tango_core::{game::Game, world::{Surface, World}};

        let mut app = driving_desk();
        app.world_mut().resource_mut::<Play>().game = Game::in_world(
            std::sync::Arc::new(World::bench(Surface::Asphalt, 0.0, -0.12)),
            tango_core::glam::Vec2::splat(1000.0), 0.0,
        );
        for _ in 0..180 {
            hold(&mut app, &[KeyW]);
            if play(&app).game.rover.speed() > 2.5 { break; }
        }
        tap(&mut app, &[ShiftLeft]);
        let road = play(&app).cruise.as_ref().unwrap().kmh();
        assert!(road > 7.0);
        // Pass through low gear on the way to Boost.
        tap(&mut app, &[KeyY]);
        for _ in 0..9 { tap(&mut app, &[]); }
        tap(&mut app, &[KeyY]);
        let boost = play(&app).cruise.as_ref().unwrap().kmh();
        assert!(boost > road * 0.6, "{boost} from {road}");
        for _ in 0..150 { tap(&mut app, &[]); }
        let speed = |app: &App| play(app).game.rover.speed() * 3.6;
        assert!((speed(&app) - boost).abs() < 0.25, "{} from {boost}", speed(&app));
        tap(&mut app, &[KeyY]);
        tap(&mut app, &[KeyY, Minus]);
        let setting = play(&app).cruise.as_ref().unwrap().kmh();
        assert!((boost - setting - 0.1).abs() < 0.051);
        for _ in 0..150 { tap(&mut app, &[]); }
        assert!((1.2..2.2).contains(&speed(&app)), "{}", speed(&app));
        tap(&mut app, &[Minus]);
        let slow = play(&app).cruise.as_ref().unwrap().kmh();
        assert!((slow - 2.0).abs() < 0.01);
        tap(&mut app, &[KeyY]);
        for _ in 0..150 { tap(&mut app, &[]); }
        assert!((speed(&app) - slow).abs() < 0.25, "{}", speed(&app));
        tap(&mut app, &[Space]);
        assert!(play(&app).cruise.is_none());
    }

    #[test]
    fn adjust_speed_by_mouse_in_crawl() {
        use KeyCode::*;
        let mut app = driving_desk();
        tap(&mut app, &[KeyY]);
        for _ in 0..90 { hold(&mut app, &[KeyW]); }
        tap(&mut app, &[ShiftLeft]);
        let target = |app: &App| play(app).cruise.as_ref().unwrap().target * 3.6;
        let initial = target(&app);
        let frame = readouts();
        frame(&app);
        assert!(frame(&app).iter().any(|(s, ..)| s.contains("-/+")));
        app.world_mut().resource_mut::<ButtonInput<MouseButton>>().press(MouseButton::Back);
        tap(&mut app, &[]);
        app.world_mut().resource_mut::<ButtonInput<MouseButton>>().clear();
        assert_eq!(play(&app).cruise.as_ref().unwrap().display(), format!("{:.1}", initial - 0.1));
        for _ in 0..100 { tap(&mut app, &[]); }
        let dash = frame(&app);
        assert!(dash.iter().any(|(s, ..)| s == "1.2"));
        assert!((play(&app).game.rover.speed() * 3.6 - 1.2).abs() < 0.15);
    }

    #[test]
    fn adjust_speed_while_steering() {
        use KeyCode::*;
        let mut app = driving_desk();
        let frame = readouts();
        frame(&app);
        for _ in 0..180 {
            hold(&mut app, &[KeyW]);
            if play(&app).game.rover.speed() > 2.5 { break; }
        }
        tap(&mut app, &[ShiftLeft]);
        let initial = (play(&app).cruise.as_ref().unwrap().target * 3.6).round() as i32;
        tap(&mut app, &[Minus, KeyA]);
        assert!(frame(&app).iter().any(|(s, ..)| s == &(initial - 1).to_string()));
        assert_eq!(play(&app).game.hints.adjusted_speed, [true, false]);
        for _ in 0..38 { hold(&mut app, &[Minus, KeyD]); }
        tap(&mut app, &[]);
        let low = initial - 4;
        assert_eq!(play(&app).cruise.as_ref().unwrap().display(), low.to_string());
        for _ in 0..150 { tap(&mut app, &[]); }
        assert!((play(&app).game.rover.speed() * 3.6 - low as f32).abs() < 0.5);
        tap(&mut app, &[ShiftLeft, Equal]);
        tap(&mut app, &[NumpadAdd]);
        for _ in 0..150 { tap(&mut app, &[]); }
        assert!((play(&app).game.rover.speed() * 3.6 - (low + 2) as f32).abs() < 0.5);
        tap(&mut app, &[ShiftLeft]);
        assert!(play(&app).cruise.is_none());
        assert!(!frame(&app).iter().any(|(s, ..)| s.contains("hold speed")));
        tap(&mut app, &[ShiftLeft]);
        assert!(play(&app).cruise.is_some());
        assert!(!frame(&app).iter().any(|(s, ..)| s.contains("-/+")));
    }

    #[test]
    fn hold_speed_releases_when_leaving_the_controls() {
        use KeyCode::*;
        let mut app = driving_desk();
        tap(&mut app, &[ShiftRight]);
        assert!(play(&app).cruise.is_none());
        for _ in 0..60 {
            hold(&mut app, &[ArrowUp]);
        }
        for key in [ShiftRight, ArrowUp, KeyM, KeyP, KeyC, KeyN, Space] {
            tap(&mut app, &[ShiftLeft]);
            assert!(play(&app).cruise.is_some());
            tap(&mut app, &[key]);
            assert!(play(&app).cruise.is_none());
            if matches!(key, KeyM | KeyP | KeyC | KeyN) {
                tap(&mut app, &[key]);
                assert_eq!(play(&app).held.throttle, 0.0);
            }
        }
    }

    #[test]
    fn glance_aside_with_speed_held_and_hands_off_the_pedal() {
        use KeyCode::*;
        let mut app = driving_desk();
        for _ in 0..180 {
            hold(&mut app, &[KeyW]);
            if play(&app).game.rover.speed() > 2.5 { break; }
        }
        let target = play(&app).game.rover.speed();
        let arm = play(&app).game.arm.want_swing;
        tap(&mut app, &[ShiftLeft]);
        app.world_mut().resource_mut::<AccumulatedMouseMotion>().delta = Vec2::X * 200.0;
        tap(&mut app, &[]);
        app.world_mut().resource_mut::<AccumulatedMouseMotion>().delta = Vec2::ZERO;
        assert!(play(&app).chase.held);
        for _ in 0..150 { tap(&mut app, &[]); }
        // The view has gone back to the road and the rover is still rolling.
        assert!(!play(&app).chase.held);
        assert!(play(&app).cruise.is_some());
        assert!((play(&app).game.rover.speed() - target).abs() < 0.3);
        assert_eq!(play(&app).game.arm.want_swing, arm);
    }

    #[test]
    fn look_out_while_driving_then_work_the_arm() {
        use KeyCode::*;
        let mut app = driving_desk();
        let frame = readouts();
        let move_by = |app: &mut App, x| {
            app.world_mut().resource_mut::<AccumulatedMouseMotion>().delta = Vec2::X * x;
        };
        let arm = play(&app).game.arm.want_swing;
        for _ in 0..45 { hold(&mut app, &[KeyW]); }
        frame(&app);
        move_by(&mut app, 200.0);
        hold(&mut app, &[KeyW]);
        assert_eq!(play(&app).game.arm.want_swing, arm);
        assert!((play(&app).chase.orbit.x - 1.0).abs() < 0.01);
        move_by(&mut app, 0.0);
        for _ in 0..30 { hold(&mut app, &[KeyW]); }
        assert!(play(&app).chase.held);
        for _ in 0..90 { hold(&mut app, &[KeyW]); }
        assert!(!play(&app).chase.held);
        move_by(&mut app, -100.0);
        tap(&mut app, &[Digit1]);
        let swung = play(&app).game.arm.want_swing;
        assert!((swung - arm + 0.4).abs() < 0.01);
        assert!(frame(&app).iter().any(|(s, pos, clip)| s == "LOOK" && clip.contains(*pos)));
        tap(&mut app, &[AltLeft]);
        assert_eq!(play(&app).game.arm.want_swing, swung);
        tap(&mut app, &[Digit1]);
        tap(&mut app, &[KeyV]);
        tap(&mut app, &[]);
        assert_eq!(play(&app).game.arm.want_swing, swung);
        let mut p = app.world_mut().resource_mut::<Play>();
        let body = p.game.rover.rot;
        let (view, _) = p.mount.view(body, 0.016);
        assert!((body.inverse() * view * Vec3::NEG_Z).x < -0.25);
    }

    #[test]
    fn dashboard_stays_put_when_readings_change() {
        use KeyCode::*;
        let mut app = driving_desk();
        let frame = readouts();
        // egui measures new areas on their first pass.
        tap(&mut app, &[]);
        frame(&app);
        let mut baseline = None;
        for keys in [&[][..], &[KeyO], &[KeyO], &[KeyO], &[Backspace], &[]] {
            tap(&mut app, keys);
            let labels = frame(&app);
            let positions = ["km/h", "20"].map(|word| {
                let (_, pos, clip) = labels.iter().find(|(s, ..)| s == word).unwrap();
                assert!(clip.contains(*pos));
                *pos
            });
            assert_eq!(positions, *baseline.get_or_insert(positions));
            assert_eq!(labels.iter().any(|(s, ..)| s.starts_with("TOW  ")), keys.contains(&Backspace));
        }

        // Accelerate until the sign reminder peels away above the drive keys.
        let mut drive_y = None;
        let mut saw_sign = false;
        for _ in 0..90 {
            hold(&mut app, &[KeyW]);
            let labels = frame(&app);
            let sign = labels.iter().any(|(s, ..)| s == "SHOW A SIGN");
            let (_, pos, _) = labels.iter().find(|(s, ..)| s == "ALL KEYS").unwrap();
            assert_eq!(pos.y, *drive_y.get_or_insert(pos.y));
            if saw_sign && !sign {
                return;
            }
            saw_sign |= sign;
        }
        panic!("sign reminder did not come and go");
    }

    #[test]
    fn point_at_a_road_post_then_haul_and_push_in_assist() {
        use tango_core::world::Look;
        let mut app = driving_desk();
        let world = play(&app).game.world.clone();
        let post = world.obstacles.iter().find(|o| o.look == Look::Post && world.normal(o.centre.x, o.centre.z - 0.8).y > 0.97).unwrap();
        let foot = post.centre.xz() + Vec2::Y * (0.62 + play(&app).game.rover.spec.body_half.z);
        app.world_mut().resource_mut::<Play>().game.place_rover(foot, 0.0);
        for _ in 0..60 { app.update(); }
        tap(&mut app, &[KeyCode::KeyQ]);
        let p = play(&app);
        let camera = p.assist.as_ref().unwrap().camera(&p.game);
        let target = Vec3::new(post.centre.x, p.game.rover.pos.y + 0.12, post.centre.z + post.half.z);
        let local = camera.rotation.inverse() * (target - camera.translation);
        let cursor = Vec2::new(local.x, -local.y) / (-local.z * 2.0 * (crate::assist::FOV * 0.5).tan());
        let window = Window::default();
        app.world_mut().resource_mut::<AccumulatedMouseMotion>().delta = cursor * window.physical_height() as f32;
        app.world_mut().spawn((window, bevy::window::PrimaryWindow));
        app.update();
        app.world_mut().resource_mut::<AccumulatedMouseMotion>().delta = Vec2::ZERO;
        for _ in 0..180 { app.update(); }
        let frame = readouts();
        let labels = frame(&app);
        assert!(labels.iter().any(|(s, ..)| s.contains("POST   Click to bite")), "{labels:?}");
        let start = play(&app).game.rover.pos.z;
        app.world_mut().resource_mut::<ButtonInput<MouseButton>>().press(MouseButton::Left);
        app.update();
        app.world_mut().resource_mut::<ButtonInput<MouseButton>>().reset_all();
        assert_eq!(play(&app).game.arm.bite.unwrap().hold, None);
        assert!(frame(&app).iter().any(|(s, ..)| s.contains("F haul")));
        for _ in 0..100 { hold(&mut app, &[KeyCode::KeyF]); }
        let hauled = play(&app).game.rover.pos.z;
        assert!(start - hauled > 0.2, "hauled {} m", start - hauled);
        tap(&mut app, &[]);
        for _ in 0..80 { hold(&mut app, &[KeyCode::KeyR]); }
        assert!(play(&app).game.rover.pos.z - hauled > 0.15);
        app.world_mut().resource_mut::<ButtonInput<MouseButton>>().press(MouseButton::Right);
        app.update();
        assert!(play(&app).game.arm.bite.is_none());
        assert!(frame(&app).iter().any(|(s, ..)| s == "Move to aim"));
    }

    #[test]
    fn middle_click_frames_the_claw_without_moving_it_and_driving_restores_the_view() {
        let mut app = desk();
        let grip = play(&app).game.arm.grip_local();
        app.world_mut().resource_mut::<ButtonInput<MouseButton>>().press(MouseButton::Middle);
        app.update();
        assert_eq!(play(&app).game.arm.grip_local(), grip);
        assert!(play(&app).assist.is_none());
        let mut play = app.world_mut().resource_mut::<Play>();
        let chase = &mut play.chase;
        chase.follow(false, 0.5);
        let (angle, distance, blend) = chase.framing();
        assert!(angle.y > 0.65 && distance < 2.0 && blend == 1.0);
        chase.adjust(true, Vec2::splat(60.0), 1.0);
        chase.adjust(false, Vec2::ZERO, 0.0);
        let work = chase.framing();
        chase.follow(true, 0.1);
        assert!((0.0..1.0).contains(&chase.framing().2));
        chase.follow(true, 0.5);
        assert_eq!(chase.framing(), (Vec2::ZERO, 2.5, 0.0));
        chase.close = true;
        chase.follow(false, 0.5);
        assert_eq!(chase.framing(), work);
    }

    #[test]
    fn the_winch_throws_on_2_and_its_lever_stays_where_a_tap_puts_it() {
        use tango_core::winch::Lever;
        use KeyCode::*;
        let mut app = driving_desk();
        tap(&mut app, &[Digit2]);
        assert!(play(&app).game.winch.stowed(), "no winch fitted, nothing to throw");
        app.world_mut().resource_mut::<Play>().game.fit(tango_core::kit::Fitting::Winch);
        tap(&mut app, &[Digit2]);
        assert!(!play(&app).game.winch.stowed(), "2 did not throw the hook");
        // Nothing is held down: each tap moves the lever and it stays.
        tap(&mut app, &[Digit2]);
        assert_eq!(play(&app).game.winch.lever, Lever::In);
        app.update();
        assert_eq!(play(&app).game.winch.lever, Lever::In);
        tap(&mut app, &[Digit3]);
        assert_eq!(play(&app).game.winch.lever, Lever::Out);
        tap(&mut app, &[Digit3]);
        assert_eq!(play(&app).game.winch.lever, Lever::Hold);
    }

    #[test]
    fn a_released_sled_stays_unhooked_across_reload_until_backed_up_to_again() {
        use tango_core::tow;
        use KeyCode::*;
        let dir = std::env::temp_dir().join(format!("tango-hitch-{}", std::process::id()));
        let mut app = desk();
        app.init_resource::<crate::spray::Spray>().add_message::<bevy::window::WindowCloseRequested>();
        crate::play::plugin(&mut app);
        let mut session = app.world_mut().resource_mut::<Play>();
        session.slot = Some(crate::storage::Slot::new(dir.clone()));
        let game = &mut session.game;
        let sled = game.items.iter().position(|it| tow::towable(it.kind)).unwrap();
        let nose = game.items[sled].rot * Vec3::NEG_Z;
        let at = tow::ring(&game.items[sled]) + nose * 1.2;
        game.place_rover(Vec2::new(at.x, at.z), nose.x.atan2(-nose.z));
        let reverse_to_ring = |app: &mut App| {
            for _ in 0..240 {
                hold(app, &[KeyS]);
                if play(app).game.towing().is_some() {
                    break;
                }
            }
            tap(app, &[]);
            assert_eq!(play(app).game.towing(), Some(sled));
        };
        reverse_to_ring(&mut app);
        tap(&mut app, &[Enter]);
        assert_eq!(play(&app).game.towing(), None);
        tap(&mut app, &[F6]);
        tap(&mut app, &[F9]);
        assert!(play(&app).storage_error.is_none());
        for _ in 0..60 {
            app.update();
        }
        assert_eq!(play(&app).game.towing(), None, "reloading took the ring again");
        for _ in 0..45 {
            hold(&mut app, &[KeyW]);
        }
        tap(&mut app, &[]);
        let game = &play(&app).game;
        assert_eq!(game.towing(), None);
        assert!(tow::hook(&game.rover).distance(tow::ring(&game.items[sled])) > tow::ROPE);
        reverse_to_ring(&mut app);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn recovery_can_be_cancelled_and_only_charges_once_per_hold() {
        let mut app = desk();
        app.world_mut().resource_mut::<Time>().advance_by(std::time::Duration::from_millis(100));
        let before = play(&app).game.clock;
        for _ in 0..10 {
            hold(&mut app, &[KeyCode::Backspace]);
        }
        tap(&mut app, &[]);
        app.update();
        for _ in 0..10 {
            hold(&mut app, &[KeyCode::Backspace]);
        }
        assert_eq!(play(&app).game.clock, before);
        for _ in 0..30 {
            hold(&mut app, &[KeyCode::Backspace]);
        }
        assert_eq!(play(&app).game.clock, before + 1800.0);
    }

    #[test]
    fn held_keys_are_the_rover_s_controls_until_let_go() {
        let mut app = desk();
        hold(&mut app, &[KeyCode::KeyW, KeyCode::KeyD, KeyCode::Space]);
        let held = play(&app).held;
        assert_eq!((held.throttle, held.steer, held.handbrake), (1.0, 1.0, true));
        tap(&mut app, &[]);
        app.update();
        let held = play(&app).held;
        assert_eq!((held.throttle, held.steer, held.handbrake), (0.0, 0.0, false));
    }

    #[test]
    fn driving_hints_follow_the_saved_trip() {
        use KeyCode::*;
        let dir = std::env::temp_dir().join(format!("tango-hints-{}", std::process::id()));
        let mut app = desk();
        app.init_resource::<crate::spray::Spray>().add_message::<bevy::window::WindowCloseRequested>();
        crate::play::plugin(&mut app);
        app.world_mut().resource_mut::<Play>().slot = Some(crate::storage::Slot::new(dir.clone()));
        tap(&mut app, &[]);
        assert!(play(&app).tape.any());
        tap(&mut app, &[KeyN]);
        let shown = play(&app).game.hints.drive_seconds;
        for _ in 0..60 {
            app.update();
        }
        assert_eq!(play(&app).game.hints.drive_seconds, shown);
        tap(&mut app, &[KeyV]);
        tap(&mut app, &[KeyM]);
        tap(&mut app, &[KeyM]);
        tap(&mut app, &[F6]);
        assert!(play(&app).storage_error.is_none());
        for _ in 0..180 {
            hold(&mut app, &[KeyW]);
        }
        tap(&mut app, &[]);
        assert!(!play(&app).tape.any());
        tap(&mut app, &[F9]);
        assert!(play(&app).tape.any());
        assert!(play(&app).game.hints.mapped);
        assert!(!play(&app).game.hints.looked);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn cinema_tango_takes_the_hands_off_the_rover_and_gives_them_back() {
        let mut app = desk();
        tap(&mut app, &[KeyCode::KeyN]);
        assert_eq!(play(&app).cam, CamMode::Cinema);
        // The driving keys choose who to watch instead.
        hold(&mut app, &[KeyCode::KeyD]);
        assert_eq!(play(&app).held.steer, 0.0);
        assert!(play(&app).cinema.as_ref().is_some_and(|cinema| cinema.pinned));
        tap(&mut app, &[KeyCode::KeyV]);
        assert_eq!(play(&app).cam, CamMode::Chase);
        hold(&mut app, &[KeyCode::KeyD]);
        assert_eq!(play(&app).held.steer, 1.0);
    }

    #[test]
    fn escape_puts_things_away_before_it_opens_the_menu() {
        let mut app = desk();
        // The game opens beside the depot's charging post; let the rover settle there.
        for _ in 0..120 {
            app.world_mut().resource_mut::<Play>().game.tick(&Controls::default(), 1.0 / 60.0);
        }
        tap(&mut app, &[KeyCode::KeyU]);
        assert_eq!(play(&app).bench, Some(0));
        tap(&mut app, &[KeyCode::KeyS]);
        assert_eq!(play(&app).bench, Some(1));
        assert_eq!(play(&app).held.throttle, 0.0);
        tap(&mut app, &[KeyCode::Escape]);
        assert_eq!((play(&app).bench, play(&app).panel, play(&app).paused), (None, Panel::None, false));
        tap(&mut app, &[KeyCode::Escape]);
        assert_eq!((play(&app).panel, play(&app).paused), (Panel::Menu, true));
        tap(&mut app, &[KeyCode::Escape]);
        assert_eq!((play(&app).panel, play(&app).paused), (Panel::None, false));
    }
}
