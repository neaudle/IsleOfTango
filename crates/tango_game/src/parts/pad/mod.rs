// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A controller in the player's hands, alone or along with the keyboard.
//!
//! `linux`, `windows` and `macos` each read whatever is plugged in with what
//! the system already has. From there a button is a key: `press` says which
//! one it stands for where the player is right now, and `input::hands`
//! reads the two boards as one. A new key works from a pad as soon as some
//! button, or a line of the operating menu (`osd.rs`), is given to it. Sticks
//! and triggers keep their travel and are added to the keys' all or nothing.
//!
//! A button keeps the meaning it had when it went down until it is let go,
//! so opening the map never turns a held brake into something else.

mod raw;
#[cfg(test)]
mod tests;

#[cfg(target_os = "linux")]
#[path = "linux.rs"]
mod device;
#[cfg(target_os = "macos")]
#[path = "macos.rs"]
mod device;
#[cfg(target_os = "windows")]
#[path = "windows.rs"]
mod device;
// The readers for other systems are never run here, but the tests build
// them, so a mistake in one shows on whatever machine it was made.
#[cfg(all(test, not(target_os = "windows")))]
#[path = "windows.rs"]
#[allow(dead_code)]
mod windows_reader;
#[cfg(all(test, not(target_os = "macos")))]
#[path = "macos.rs"]
#[allow(dead_code)]
mod macos_reader;

pub use raw::{Btn, Family, Raw};

use crate::{CamMode, Panel, Play, harness, osd};
use bevy::prelude::*;
use raw::{pulled, shaped};

/// What a button has been taken to mean.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Act {
    #[default]
    None,
    Key(KeyCode),
    Mouse(MouseButton),
    /// Something that is done again and again while the button is held.
    Again,
    RepeatOsd,
}

/// Moving about a panel of buttons.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Nav {
    Go(Btn),
    Press,
}

#[derive(Default)]
pub struct Pad {
    /// The controller is what the player last used: hints name its buttons.
    pub active: bool,
    pub family: Family,
    /// Where the player has the controls on the keyboard, for naming them.
    pub map: crate::input::keys::Keymap,
    /// Steering, -1 left to 1 right.
    pub steer: f32,
    pub gas: f32,
    pub brake: f32,
    /// The left stick as a direction to go, the right as one to look.
    pub walk: Vec2,
    pub look: Vec2,
    pub zoom: f32,
    workshop_triggers: bool,
    /// The triggers have been let go since the map was opened: until then
    /// they are still a foot on the pedals.
    map_triggers: bool,
    /// Letting the island's time go by.
    pub passing: bool,
    /// Where the crosshair stands on the open map, in world metres.
    pub chart: Option<Vec2>,
    /// Waiting for the open panel to act on.
    pub nav: Vec<Nav>,
    /// A playtest's hands on a controller that is not there.
    pub script: Option<Raw>,
    /// Buttons a playtest has tapped, and how long each has left.
    pub taps: Vec<(Btn, f32)>,
    device: Option<Raw>,
    was: Raw,
    held: [Act; Btn::ALL.len()],
    again: f32,
    keys: ButtonInput<KeyCode>,
    mouse: ButtonInput<MouseButton>,
    /// What the operating menu has pressed for the player, to be let go next frame.
    tapped: (Vec<KeyCode>, Vec<MouseButton>),
    upset: bool,
    drowned: bool,
}

pub fn plugin(app: &mut App) {
    app.add_systems(Update, poll.in_set(crate::Stage::Input).before(crate::input::hands));
}

/// Ask the system what the controller is doing. macOS only answers on the
/// main thread.
fn poll(_: bevy::ecs::system::NonSendMarker, target: Res<harness::Target>, time: Res<Time>, mut reader: Local<device::Reader>, mut play: ResMut<Play>) {
    if !target.windowless {
        play.pad.device = reader.read(time.delta_secs());
    }
}

/// Where the player is, as far as the buttons are concerned.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Place {
    Sheet,
    Map,
    Paused,
    Cinema,
    Free,
    Drone,
    Bench,
    Wheel,
}

fn place(play: &Play) -> Place {
    match play.panel {
        Panel::Map => Place::Map,
        Panel::Menu => Place::Sheet,
        Panel::None if play.paused => Place::Paused,
        Panel::None => match play.cam {
            CamMode::Cinema => Place::Cinema,
            CamMode::Free => Place::Free,
            CamMode::Drone => Place::Drone,
            _ if play.bench.is_some() => Place::Bench,
            _ => Place::Wheel,
        },
    }
}

/// What this button stands for here, doing at once whatever has no key.
fn press(play: &mut Play, b: Btn) -> Act {
    use KeyCode::*;
    let here = place(play);
    // The menu is one press away wherever the player is.
    if b == Btn::Menu {
        if here == Place::Paused {
            return Act::Key(KeyP);
        }
        play.hang_up();
        play.look = None;
        return Act::Key(Escape);
    }
    match here {
        Place::Sheet => match b {
            Btn::Up | Btn::Down | Btn::Left | Btn::Right => {
                play.pad.nav.push(Nav::Go(b));
                Act::Again
            }
            Btn::A => {
                play.pad.nav.push(Nav::Press);
                Act::None
            }
            Btn::B => Act::Key(Escape),
            Btn::View => Act::Key(KeyM),
            _ => Act::None,
        },
        Place::Map => match b {
            Btn::A => {
                if let Some(at) = play.pad.chart {
                    crate::hud::pin_at(play, at);
                }
                Act::None
            }
            Btn::X => {
                play.gps = !play.gps;
                Act::None
            }
            Btn::Y => {
                play.toggle_minimap();
                Act::None
            }
            Btn::B | Btn::View => Act::Key(KeyM),
            _ => Act::None,
        },
        Place::Paused => match b {
            Btn::A | Btn::B => Act::Key(KeyP),
            _ => Act::None,
        },
        Place::Cinema => match b {
            Btn::Left | Btn::Lb => Act::Key(KeyA),
            Btn::Right | Btn::Rb => Act::Key(KeyD),
            Btn::A | Btn::Up => Act::Key(KeyW),
            Btn::B => Act::Key(KeyV),
            Btn::X => Act::Key(KeyI),
            Btn::Y => Act::Key(KeyC),
            Btn::Rt => Act::Key(Tab),
            Btn::View => Act::Key(KeyM),
            _ => Act::None,
        },
        Place::Free => match b {
            Btn::B => Act::Key(KeyC),
            Btn::X => Act::Key(KeyI),
            Btn::Y => Act::Key(KeyN),
            Btn::Rt => Act::Key(Space),
            Btn::Lt => Act::Key(ControlLeft),
            Btn::Lb | Btn::Rb | Btn::L3 => Act::Key(ShiftLeft),
            Btn::View => Act::Key(KeyM),
            _ => Act::None,
        },
        Place::Drone => match b {
            Btn::A => Act::Mouse(MouseButton::Left),
            Btn::B => Act::Key(KeyO),
            Btn::X => Act::Key(KeyI),
            Btn::Y => Act::Key(KeyV),
            Btn::View => Act::Key(KeyM),
            _ => Act::None,
        },
        Place::Bench => match b {
            Btn::Up => Act::Key(ArrowUp),
            Btn::Down => Act::Key(ArrowDown),
            Btn::Left => Act::Key(ArrowLeft),
            Btn::Right => Act::Key(ArrowRight),
            Btn::A => Act::Key(Enter),
            Btn::B => Act::Key(Escape),
            Btn::X => Act::Key(KeyE),
            Btn::Y => Act::Key(KeyV),
            Btn::Lb => Act::Key(KeyZ),
            Btn::Rb => Act::Key(KeyX),
            _ => Act::None,
        },
        Place::Wheel => at_the_wheel(play, b),
    }
}

fn at_the_wheel(play: &mut Play, b: Btn) -> Act {
    use KeyCode::*;
    if let Some(act) = osd::press(play, b) {
        return act;
    }
    let arm = &play.game.arm;
    let holding = arm.held.is_some();
    let (gripping, bite) = (arm.held.is_some() || arm.bite.is_some() || arm.closed, arm.bite.is_some());
    let (aiming, chomping) = (play.assist.is_some(), play.chomping());
    // The shoulders work whatever is in hand: the hold, the claw, the boom
    // or the speed.
    match b {
        Btn::A => Act::Mouse(if gripping && !chomping { MouseButton::Right } else { MouseButton::Left }),
        Btn::B if play.look.is_some() && play.game.rover.vel.length() < 0.3 => Act::Key(Escape),
        Btn::B => Act::Key(Space),
        Btn::X => Act::Key(KeyI),
        Btn::Y => Act::Key(KeyQ),
        Btn::Lb if bite => Act::Key(KeyF),
        Btn::Rb if bite => Act::Key(KeyR),
        Btn::Lb if aiming || chomping && holding => Act::Key(KeyZ),
        Btn::Rb if aiming || chomping && holding => Act::Key(KeyX),
        Btn::Lb if play.mouse_arm => Act::Key(KeyF),
        Btn::Rb if play.mouse_arm => Act::Key(KeyR),
        // A gear lever comes before a held speed, which is still in the menu.
        Btn::Lb if play.shifts() => Act::Key(KeyZ),
        Btn::Rb if play.shifts() => Act::Key(KeyX),
        Btn::Lb if play.cruise.is_some() => Act::Key(Minus),
        Btn::Rb if play.cruise.is_some() => Act::Key(Equal),
        Btn::Rb => Act::Key(ShiftLeft),
        Btn::Lb if play.game.kit.has(tango_core::kit::Fitting::Drone) => Act::Key(KeyO),
        Btn::View => Act::Key(KeyM),
        Btn::L3 => Act::Key(KeyV),
        // Held under the pointer, the right stick walks the view round.
        Btn::R3 if aiming => Act::Key(AltLeft),
        Btn::R3 => Act::Mouse(MouseButton::Middle),
        Btn::Left if play.mouse_arm && !aiming => Act::Key(KeyZ),
        Btn::Right if play.mouse_arm && !aiming => Act::Key(KeyX),
        _ => Act::None,
    }
}

/// One frame of the controller. `listening` is false while the window is
/// behind another one: everything is let go.
pub fn step(play: &mut Play, listening: bool, dt: f32) {
    let now = play.pad.sample(place(play), dt).filter(|_| listening).unwrap_or(Raw { family: play.pad.family, ..Raw::default() });
    let was = std::mem::replace(&mut play.pad.was, now);
    let pad = &mut play.pad;
    pad.keys.clear();
    pad.mouse.clear();
    pad.nav.clear();
    pad.tapped.0.drain(..).for_each(|key| pad.keys.release(key));
    pad.tapped.1.drain(..).for_each(|button| pad.mouse.release(button));
    pad.zoom = 0.0;
    pad.family = now.family;
    pad.gas = pulled(now.rt);
    pad.brake = pulled(now.lt);
    pad.steer = shaped(Vec2::new(now.left.x, 0.0), 1.4).x;
    pad.walk = shaped(now.left, 1.3);
    pad.look = shaped(now.right, 1.7);
    if pad.gas > 0.1 || pad.brake > 0.1 || pad.walk.length() > 0.2 || pad.look.length() > 0.1 {
        pad.active = true;
    }
    // Upside down or under water there is one line of the menu anybody wants.
    let (tipped, drowned) = (play.game.rover.tipped(), play.game.rover.flooded);
    if (tipped && !play.pad.upset) || (drowned && !play.pad.drowned) {
        osd::focus(play, osd::Tool::Tow);
    }
    (play.pad.upset, play.pad.drowned) = (tipped, drowned);
    osd::tidy(play);
    play.osd.passing = play.pad.passing;
    // Any hand on the controls stops the clock running on.
    let stirred = pad_stirred(&play.pad, &was, &now) || !play.game.parked();
    play.pad.passing &= !stirred;
    if stirred {
        play.wait_until = None;
    }

    for (k, b) in Btn::ALL.into_iter().enumerate() {
        match (was.down(b), now.down(b)) {
            (false, true) => {
                play.pad.active = true;
                play.pad.again = 0.38;
                let act = press(play, b);
                play.pad.held[k] = act;
                match act {
                    Act::Key(key) => play.pad.keys.press(key),
                    Act::Mouse(button) => play.pad.mouse.press(button),
                    _ => {}
                }
            }
            (true, true) if matches!(play.pad.held[k], Act::Again | Act::RepeatOsd) => {
                play.pad.again -= dt;
                if play.pad.again <= 0.0 {
                    play.pad.again += 0.13;
                    press(play, b);
                }
            }
            (true, false) => match std::mem::take(&mut play.pad.held[k]) {
                Act::Key(key) => play.pad.keys.release(key),
                Act::Mouse(button) => play.pad.mouse.release(button),
                _ => {}
            },
            _ => {}
        }
    }
    // Finish a zoom gesture before handing the triggers back to the motors.
    let pad = &mut play.pad;
    pad.workshop_triggers = (play.bench.is_some() || pad.workshop_triggers) && (pad.gas > 0.0 || pad.brake > 0.0);
    if pad.workshop_triggers {
        if play.bench.is_some() {
            pad.zoom = pad.gas - pad.brake;
        }
        (pad.gas, pad.brake) = (0.0, 0.0);
    }
    if play.panel == Panel::Map {
        play.pad.map_triggers |= play.pad.gas == 0.0 && play.pad.brake == 0.0;
        if play.pad.map_triggers {
            play.pad.zoom = play.pad.gas - play.pad.brake;
        }
    } else {
        play.pad.map_triggers = false;
    }
    if play.pad.passing {
        play.pad.keys.press(KeyCode::Tab);
    } else if !now.down(Btn::Rt) {
        play.pad.keys.release(KeyCode::Tab);
    }

    // The crosshair starts from the pin, or wherever the chart is about.
    if play.panel == Panel::Map {
        use tango_core::world::{WORLD_D, WORLD_W};
        let from = play.pad.chart.unwrap_or_else(|| crate::hud::chart_focus(play));
        let to = from + (play.pad.walk + play.pad.look * 0.3) * play.chart.across * 0.5 * dt;
        play.pad.chart = Some(to.clamp(Vec2::ZERO, Vec2::new(WORLD_W, WORLD_D)));
    } else {
        play.pad.chart = None;
    }
}

fn pad_stirred(pad: &Pad, was: &Raw, now: &Raw) -> bool {
    pad.gas > 0.1 || pad.brake > 0.1 || pad.steer != 0.0 || Btn::ALL.into_iter().any(|b| now.down(b) && !was.down(b))
}

impl Pad {
    /// The controller as it stands, with the triggers and, in a panel, the
    /// left stick read as buttons too.
    fn sample(&mut self, here: Place, dt: f32) -> Option<Raw> {
        let mut raw = self.script.or(self.device)?;
        for (b, left) in &mut self.taps {
            raw.set(*b, true);
            *left -= dt;
        }
        self.taps.retain(|(_, left)| *left > 0.0);
        raw.set(Btn::Lt, raw.lt > if self.was.down(Btn::Lt) { 0.3 } else { 0.5 });
        raw.set(Btn::Rt, raw.rt > if self.was.down(Btn::Rt) { 0.3 } else { 0.5 });
        if matches!(here, Place::Sheet | Place::Bench | Place::Cinema) {
            let tilt = raw.left;
            let across = tilt.x.abs() > tilt.y.abs();
            for (b, push) in [
                (Btn::Left, if across { -tilt.x } else { 0.0 }),
                (Btn::Right, if across { tilt.x } else { 0.0 }),
                (Btn::Up, if across { 0.0 } else { -tilt.y }),
                (Btn::Down, if across { 0.0 } else { tilt.y }),
            ] {
                if push > if self.was.down(b) { 0.4 } else { 0.65 } {
                    raw.set(b, true);
                }
            }
        }
        Some(raw)
    }

    /// Press a control for a frame, whichever hand asked for it.
    pub fn tap(&mut self, key: KeyCode) {
        self.keys.press(key);
        self.tapped.0.push(key);
    }

    pub fn click(&mut self, button: MouseButton) {
        self.mouse.press(button);
        self.tapped.1.push(button);
    }

    /// The two boards as one.
    pub fn with_keys(&self, keys: &ButtonInput<KeyCode>) -> ButtonInput<KeyCode> {
        merge(keys, &self.keys)
    }

    pub fn with_mouse(&self, mouse: &ButtonInput<MouseButton>) -> ButtonInput<MouseButton> {
        merge(mouse, &self.mouse)
    }

    /// A direction held over a page change must not work the new control.
    pub fn stop_osd_repeat(&mut self) {
        for act in &mut self.held {
            if *act == Act::RepeatOsd {
                *act = Act::None;
            }
        }
    }

    /// The words for whichever the player has in their hands. In the pad's,
    /// `{A}` and the like become what is printed on this make of pad, and in
    /// the keyboard's `<Q>` becomes the key that control is on now.
    pub fn say(&self, keys: &str, pad: &str) -> String {
        if self.active { self.print(pad) } else { self.map.print(keys) }
    }

    pub fn print(&self, text: &str) -> String {
        if !text.contains('{') {
            return text.to_owned();
        }
        let sony = self.family == Family::Sony;
        [
            ("{A}", "A", "\u{d7}"),
            ("{B}", "B", "\u{25cb}"),
            ("{X}", "X", "\u{25a1}"),
            ("{Y}", "Y", "\u{25b3}"),
            ("{LB}", "LB", "L1"),
            ("{RB}", "RB", "R1"),
            ("{LT}", "LT", "L2"),
            ("{RT}", "RT", "R2"),
            ("{VIEW}", "VIEW", "CREATE"),
            ("{MENU}", "MENU", "OPTIONS"),
        ]
        .into_iter()
        .fold(text.to_owned(), |text, (mark, letters, shapes)| text.replace(mark, if sony { shapes } else { letters }))
    }
}

fn merge<T: Copy + Eq + std::hash::Hash + Send + Sync + 'static>(desk: &ButtonInput<T>, pad: &ButtonInput<T>) -> ButtonInput<T> {
    let mut both = desk.clone();
    for &key in pad.get_pressed() {
        both.press(key);
        if !pad.just_pressed(key) && !desk.just_pressed(key) {
            both.clear_just_pressed(key);
        }
    }
    for &key in pad.get_just_released() {
        if !desk.pressed(key) {
            both.press(key);
            both.clear_just_pressed(key);
            both.release(key);
        }
    }
    both
}
