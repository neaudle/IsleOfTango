// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The player's hands. `keys` says which key does what, and a controller's
//! buttons arrive as keys too (`pad`), so all of it works at once. `hands`
//! gathers a frame of that into a [`Desk`] and gives it to whatever is up:
//! the menu, Cinema Tango, the free camera, the spanners or the rover.

mod cruise;
mod driving;
pub mod keys;
#[cfg(test)]
pub(crate) mod tests;

pub use cruise::Cruise;

use crate::camera::Rig;
use crate::play::Page;
use crate::{CamMode, Panel, Play, harness};
use bevy::input::gestures::PinchGesture;
use bevy::input::mouse::{AccumulatedMouseMotion, MouseScrollUnit, MouseWheel};
use bevy::prelude::*;
use bevy::window::{CursorGrabMode, CursorOptions, PrimaryWindow};
use tango_core::rover::Controls;

pub fn plugin(app: &mut App) {
    app.add_systems(Update, hands.in_set(crate::Stage::Input))
        .add_systems(PostUpdate, capture_mouse);
}

#[cfg(any(windows, test))]
#[path = "../../mouse_clip.rs"]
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

/// What the hands remember from one frame to the next.
#[derive(Default)]
pub struct Habit {
    /// Seconds a glance aside has left before the view follows the road again.
    glance: f32,
    /// Shift has gone down on its own, and may yet turn out to be a tap.
    shift: Option<f32>,
}

/// One frame of the keyboard, the mouse and the controller together.
struct Desk {
    keys: ButtonInput<KeyCode>,
    mouse: ButtonInput<MouseButton>,
    /// How far the view or the pointer is being moved, in pixels.
    motion: Vec2,
    scroll: f32,
    /// The picture in pixels.
    size: Vec2,
    dt: f32,
    /// Pedal position when Shift went down, before the driver lifted off.
    shift: Option<f32>,
    /// The keyboard or mouse, not the controller, worked the held speed.
    toggled: bool,
    adjusted: bool,
}

impl Desk {
    fn tapped(&self, key: KeyCode) -> bool {
        self.keys.just_pressed(key)
    }
    fn either(&self, a: KeyCode, b: KeyCode) -> bool {
        self.keys.pressed(a) || self.keys.pressed(b)
    }
    /// From -1 to 1, for two keys that pull opposite ways.
    fn axis(&self, plus: KeyCode, minus: KeyCode) -> f32 {
        axis(self.keys.pressed(plus), self.keys.pressed(minus))
    }
    /// The driving keys, or the arrows: right, and forward.
    fn across(&self) -> f32 {
        axis(self.either(KeyCode::KeyD, KeyCode::ArrowRight), self.either(KeyCode::KeyA, KeyCode::ArrowLeft))
    }
    fn ahead(&self) -> f32 {
        axis(self.either(KeyCode::KeyW, KeyCode::ArrowUp), self.either(KeyCode::KeyS, KeyCode::ArrowDown))
    }
    /// The same as taps, for stepping through a list.
    fn step_across(&self) -> i32 {
        i32::from(self.tapped(KeyCode::KeyD) || self.tapped(KeyCode::ArrowRight)) - i32::from(self.tapped(KeyCode::KeyA) || self.tapped(KeyCode::ArrowLeft))
    }
    fn step_down(&self) -> i32 {
        i32::from(self.tapped(KeyCode::KeyS) || self.tapped(KeyCode::ArrowDown)) - i32::from(self.tapped(KeyCode::KeyW) || self.tapped(KeyCode::ArrowUp))
    }
    fn alt(&self) -> bool {
        self.either(KeyCode::AltLeft, KeyCode::AltRight)
    }
}

fn axis(plus: bool, minus: bool) -> f32 {
    (plus as i32 - minus as i32) as f32
}

/// The player's hands on the keyboard and mouse.
#[allow(clippy::too_many_arguments)]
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
    mut habit: Local<Habit>,
) {
    let play = &mut *play;
    play.start_frame(time.delta_secs());
    // Hints name keys where the player has them.
    play.pad.map = play.settings.keys;
    // A playtest works the controls itself, unless it has picked up a pad.
    if target.windowless && (play.waiting || play.pad.script.is_none()) {
        return;
    }
    // Count wheel steps, even if different devices report in the same frame.
    // Consume gestures while menus are open too, so closing one can't move the lens.
    let scale = window.as_ref().map_or(1.0, |w| w.scale_factor());
    let pinch = pinch.read().map(|gesture| gesture.0).sum::<f32>();
    let scroll = wheel.read().map(|event| match event.unit {
        MouseScrollUnit::Line => event.y,
        MouseScrollUnit::Pixel => event.y / (40.0 * scale),
    }).sum::<f32>() + pinch * 10.0;
    // Only a Shift tap in the driving context counts. Early returns
    // (free camera, Cinema Tango, workbench) discard a pending tap.
    let shift = std::mem::take(&mut habit.shift);
    let dt = play.fixed_dt.filter(|_| target.windowless).unwrap_or(play.frame_dt);
    let focused = window.as_ref().is_none_or(|w| w.focused);
    if focused && (keys.get_just_pressed().len() + mouse.get_just_pressed().len() > 0 || motion.delta.length() > 8.0) {
        play.pad.active = false;
    }
    crate::pad::step(play, focused, dt);
    if !focused || keys.get_just_pressed().len() > 0 || mouse.get_just_pressed().len() > 0 {
        play.wait_until = None;
        play.pad.passing = false;
    }
    if !focused {
        habit.glance = 0.0;
        return let_go(play, dt);
    }
    if name_a_key(play, &keys) {
        return;
    }
    let table = &keys;
    let mut keys = play.settings.keys.read(table);
    crate::osd::keyboard(play, table, &mut keys, dt);
    // Steering on a stick can keep pad hints active during a keyboard tap.
    // Credit the hand that actually worked the speed control.
    let toggled = keys.just_released(KeyCode::ShiftLeft) || keys.just_released(KeyCode::ShiftRight);
    let adjusted = keys.any_pressed(driving::FASTER) || keys.any_pressed(driving::SLOWER)
        || mouse.pressed(MouseButton::Forward) || mouse.pressed(MouseButton::Back);
    // From here on the keyboard, the mouse and the controller are one pair of hands.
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
    let sweep = match (play.cam, &play.assist) {
        _ if pointing => 0.75 * size.y,
        (CamMode::Free, _) => 520.0,
        // The pointer crosses the view in the same time on any screen.
        (_, Some(_)) if !keys.pressed(KeyCode::AltLeft) => 0.75 * size.y,
        _ if play.mouse_arm => 260.0,
        _ => 460.0,
    };
    let mut desk = Desk {
        mouse: mouse.clone(),
        motion: motion.delta + play.pad.look * dt * sweep,
        scroll: scroll + play.pad.zoom * dt * 9.0 + std::mem::take(&mut play.osd.scroll),
        keys, size, dt, shift, toggled, adjusted,
    };
    turn_pages(play, &desk);
    crate::chomp::look(play);
    inspect(play, &mut desk);
    if play.panel == Panel::Map {
        // A pinch is as much closer as the fingers have spread. The wheel
        // takes three notches or so to halve what is in view.
        let notches = desk.scroll - pinch * 10.0 + desk.axis(KeyCode::Equal, KeyCode::Minus) * dt * 6.0;
        play.chart.zoom += notches * 0.3 + (1.0 + pinch).max(0.1).log2();
        play.chart.push += Vec2::new(desk.across(), -desk.ahead()) * dt;
    }
    if play.cam != CamMode::Drone {
        play.game.drone.stick = None;
    }
    if play.cam == CamMode::Cinema {
        return watch(play, &desk);
    }
    if play.panel == Panel::None && desk.tapped(KeyCode::KeyC) {
        play.hang_up();
        play.cam = if play.cam == CamMode::Free { CamMode::Chase } else { CamMode::Free };
        if play.cam == CamMode::Free {
            let back = Quat::from_rotation_y(-rig.yaw) * Vec3::new(0.0, 1.2, 3.5);
            rig.free_eye = play.game.rover.pos + back;
            rig.free_yaw = rig.yaw;
            rig.free_pitch = -0.25;
        }
    }
    if desk.tapped(KeyCode::F6) {
        play.quicksave();
    }
    if desk.tapped(KeyCode::F9) {
        play.load();
    }
    if play.panel == Panel::None && !play.paused && play.bench.is_none() && desk.tapped(KeyCode::KeyO) {
        play.drone_key();
    }
    if play.cam == CamMode::Drone {
        habit.glance = 0.0;
        desk.mouse = play.pad.with_mouse(&desk.mouse);
        return pilot(play, &desk);
    }
    if play.cam == CamMode::Free {
        play.assist = None;
        habit.glance = 0.0;
        desk.mouse = play.pad.with_mouse(&desk.mouse);
        fly(play, &mut rig, &desk);
    } else {
        driving::hands(play, desk, &mut habit);
    }
}

/// The window is behind another one: everything is let go. Releases are
/// drained without turning a lost key-up into a tap, or letting desktop
/// mouse motion steer the camera or crane.
fn let_go(play: &mut Play, dt: f32) {
    play.chase.held = false;
    play.aim = None;
    play.preview = None;
    play.mount.release();
    if let Some(assist) = &mut play.assist {
        assist.active = false;
    }
    play.held = Controls::default();
    crate::chomp::let_go(play);
    if let Some(cruise) = &mut play.cruise {
        cruise.stop_repeating();
    }
    if !play.paused && play.panel != Panel::Map {
        driving::apply_cruise(play, dt);
    }
    play.recover_hold = 0.0;
    play.rate = 1;
}

/// The Controls page is waiting to be shown which key a control goes on.
/// Whatever is pressed is taken for that, and does nothing else.
fn name_a_key(play: &mut Play, desk: &ButtonInput<KeyCode>) -> bool {
    let Page::Controls(Some(control)) = play.page else { return false };
    if play.panel != Panel::Menu {
        return false;
    }
    let mut keys = play.settings.keys;
    let put = desk.get_just_pressed().find(|key| keys.put(control, **key));
    if put.is_some() || play.pad.with_keys(desk).just_pressed(KeyCode::Escape) {
        play.page = Page::Controls(None);
    }
    // A shortcut there from the operating menu would hide it.
    let mut binds = play.settings.binds;
    if let Some(key) = put {
        binds.free(crate::osd::Slot::Key(*key));
    }
    if (keys, binds) != (play.settings.keys, play.settings.binds) {
        play.set(crate::settings::Settings { keys, binds, ..play.settings });
    }
    play.held = Controls::default();
    play.rate = 1;
    true
}

/// Open and close what lies over the view, and change what the view is of.
fn turn_pages(play: &mut Play, desk: &Desk) {
    if desk.tapped(KeyCode::Escape) {
        if play.aim.take().is_some() {
            play.preview = None;
        } else if play.bench.is_some() && play.panel == Panel::None {
            // Put back what is in hand first.
            if play.hand.part.take().is_none() && !play.wire_drop() && play.hand.marked.take().is_none() {
                play.hang_up();
            }
        } else if play.look.is_some() && play.panel == Panel::None {
            // Put the card away first.
            play.look = None;
        } else {
            match play.panel {
                Panel::None => (play.panel, play.paused) = (Panel::Menu, true),
                Panel::Menu => play.back(),
                Panel::Map => (play.panel, play.paused) = (Panel::None, false),
            }
        }
    }
    if desk.tapped(KeyCode::KeyP) {
        play.paused = !play.paused;
    }
    if desk.tapped(KeyCode::KeyM) {
        if desk.either(KeyCode::ShiftLeft, KeyCode::ShiftRight) {
            play.toggle_minimap();
        } else {
            play.panel = if play.panel == Panel::Map { Panel::None } else { Panel::Map };
        }
    }
    // Nobody changes cameras behind an open map.
    if play.panel == Panel::None {
        if desk.tapped(KeyCode::KeyV) {
            if play.bench.is_some() {
                play.hand.change_view();
            } else {
                play.cam = if play.cam == CamMode::Chase { CamMode::Mount } else { CamMode::Chase };
            }
        }
        if desk.tapped(KeyCode::KeyN) {
            play.hang_up();
            play.toggle_cinema();
        }
    }
}

/// Look closely at something. Borrow only the pointing hand: leave steering
/// and travel alone, and never swing the camera or the crane to do it.
fn inspect(play: &mut Play, desk: &mut Desk) {
    if play.panel != Panel::None {
        play.aim = None;
        play.preview = None;
        return;
    }
    if desk.tapped(KeyCode::KeyI) && !desk.keys.pressed(KeyCode::KeyI) {
        play.look_closer();
        return;
    }
    let start = play.assist.as_ref().map_or(Vec2::ZERO, |a| a.cursor);
    if desk.tapped(KeyCode::KeyI) {
        play.aim = Some(start);
    }
    let Some(at) = play.aim else { return };
    if desk.keys.pressed(KeyCode::KeyI) {
        let bounds = desk.size * 0.49 / desk.size.y;
        play.aim = Some((at + desk.motion / desk.size.y).clamp(-bounds, bounds));
        desk.motion = Vec2::ZERO;
    } else {
        // Commit what was actually highlighted, even if it moved.
        play.look = if play.look.is_some() && at.distance(start) < 0.006 { None } else { play.preview };
        play.aim = None;
        play.preview = None;
    }
}

/// Cinema Tango: the driving keys choose who to watch.
fn watch(play: &mut Play, desk: &Desk) {
    play.cruise = None;
    play.held = Controls::default();
    play.recover_hold = 0.0;
    play.rate = 1;
    if play.panel != Panel::None || play.paused {
        return;
    }
    // V goes straight back to the rover; C flies on from where the set was looking.
    if desk.tapped(KeyCode::KeyV) {
        play.cam = CamMode::Chase;
    } else if desk.tapped(KeyCode::KeyC) {
        play.cam = CamMode::Free;
    }
    if let Some(cinema) = &mut play.cinema {
        let way = desk.step_across();
        if way != 0 {
            cinema.step_channel(&play.game, way);
        }
        if desk.tapped(KeyCode::KeyW) || desk.tapped(KeyCode::ArrowUp) {
            cinema.release();
        }
    }
    // Nobody is driving: the island can be let run on.
    if desk.keys.pressed(KeyCode::Tab) && play.game.parked() && play.driver.is_none() {
        play.rate = 10;
    }
}

/// The helper drone.
fn pilot(play: &mut Play, desk: &Desk) {
    let go = Vec2::new(desk.across() + play.pad.walk.x, desk.ahead() - play.pad.walk.y);
    let lift = desk.axis(KeyCode::Space, KeyCode::ControlLeft) + play.pad.gas - play.pad.brake;
    let turn = play.settings.look(desk.motion) * 0.004;
    if play.panel == Panel::None && !play.paused {
        let gripping = play.game.drone.load.is_some();
        if desk.mouse.just_pressed(MouseButton::Left) || (gripping && desk.mouse.just_pressed(MouseButton::Right)) {
            play.drone_claw();
        }
    }
    play.pilot(go, lift, turn, desk.scroll);
}

/// The free camera.
fn fly(play: &mut Play, rig: &mut Rig, desk: &Desk) {
    play.mount.release();
    play.cruise = None;
    play.held = Controls::default();
    if desk.mouse.pressed(MouseButton::Right) || (play.panel == Panel::None && !play.paused) {
        let turn = play.settings.look(desk.motion);
        rig.free_yaw += turn.x * 0.004;
        rig.free_pitch = (rig.free_pitch - turn.y * 0.004).clamp(-1.5, 1.5);
    }
    let speed = if desk.keys.pressed(KeyCode::ShiftLeft) { 60.0 } else { 8.0 };
    let turn = Quat::from_rotation_y(-rig.free_yaw) * Quat::from_rotation_x(rig.free_pitch);
    let step = turn * Vec3::new(desk.across() + play.pad.walk.x, 0.0, play.pad.walk.y - desk.ahead())
        + Vec3::Y * desk.axis(KeyCode::Space, KeyCode::ControlLeft);
    rig.free_eye += step * speed * desk.dt;
}
