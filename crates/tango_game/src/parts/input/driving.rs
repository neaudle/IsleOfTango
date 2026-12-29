// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The rover's own controls: its switches, its arm, the view from it, the
//! pedals and the spanners.

use super::{Cruise, Desk, Habit, axis};
use crate::switchbox::{Control, PANEL_KEYS};
use crate::{CamMode, Panel, Play};
use bevy::prelude::*;
use tango_core::rover::Controls;

pub(super) fn hands(play: &mut Play, mut desk: Desk, habit: &mut Habit) {
    let working = play.panel == Panel::None && !play.paused;
    choose_arm(play, &desk, working);
    desk.mouse = play.pad.with_mouse(&desk.mouse);
    let looking = glance(play, &desk, working, habit);
    let mounted = play.cam == CamMode::Mount && play.assist.is_none();
    if mounted && working && desk.tapped(KeyCode::KeyK) {
        play.game.rover.glass.wipe();
    }
    if mounted && working && desk.tapped(KeyCode::KeyJ) {
        play.cycle_mount();
    }
    if !mounted || !working || !looking {
        play.mount.release();
    }
    if working {
        if desk.tapped(KeyCode::KeyU) {
            play.toggle_bench();
        }
        if play.bench.is_some() {
            return spanners(play, &desk);
        }
        switches(play, &desk);
        play.game.rover.gears.hands_full = play.craning();
        if play.shifts() {
            for (key, up) in [(KeyCode::KeyZ, false), (KeyCode::KeyX, true)] {
                if desk.tapped(key) {
                    let gearbox = play.game.rover.spec.gearbox;
                    play.game.rover.gears.shift(gearbox, up);
                    play.game.hints.shifted[usize::from(play.pad.active)] = true;
                }
            }
        }
    }
    look(play, &desk, working, looking, mounted);
    pedals(play, &desk, working);
    hold_speed(play, &desk, working, habit);
    if working {
        if play.game.arm.quick && !play.chomping() {
            play.game.arm.hand_over();
            play.game.arm.chompy.on = false;
        }
        if play.mouse_arm && !looking && play.assist.is_none() {
            play.game.arm.nudge(desk.motion.x * 0.004, -desk.motion.y * 0.004);
        }
        if play.chomping() {
            let left = MouseButton::Left;
            crate::chomp::hands(play, desk.mouse.just_pressed(left), desk.mouse.pressed(left), desk.dt);
        } else if desk.mouse.just_pressed(MouseButton::Left) {
            play.claw(true);
        }
        if desk.mouse.just_pressed(MouseButton::Right) {
            play.claw(false);
        }
    }
    // Parked with nothing to do but wait: let the island get on with it.
    play.rate = if working && desk.keys.pressed(KeyCode::Tab) && play.game.parked() && play.driver.is_none() { 10 } else { 1 };
    call_for_recovery(play, &desk);
}

impl Play {
    /// The driver's hands are on the crane, or something else is driving.
    pub fn craning(&self) -> bool {
        self.assist.is_some() || self.mouse_arm || self.game.arm.bite.is_some() || self.game.arm.held.is_some() || self.driver.is_some()
    }

    /// There is a gear lever, and a hand free for it.
    pub fn shifts(&self) -> bool {
        self.game.rover.spec.gearbox == tango_core::gearing::Gearbox::Manual && !self.craning()
    }
}

/// Whether the mouse has the view, the pointer or the boom.
fn choose_arm(play: &mut Play, desk: &Desk, working: bool) {
    if (desk.tapped(KeyCode::KeyV) && play.panel == Panel::None) || desk.tapped(KeyCode::F9) {
        play.assist = None;
    } else if desk.tapped(KeyCode::KeyQ) && play.bench.is_none() && working {
        // Q cycles look -> pointer assist -> manual arm -> look.
        if play.mouse_arm {
            play.mouse_arm = false;
        } else {
            play.toggle_assist();
            play.mouse_arm = play.assist.is_none() && play.game.arm.foot.is_some();
        }
    }
    if working && play.bench.is_none() && play.assist.is_none() && play.game.arm.foot.is_some() && desk.tapped(KeyCode::Digit1) {
        play.mouse_arm = !play.mouse_arm;
    }
}

/// Whether the player is looking about them. A glance lingers between mouse
/// strokes. An idle mouse must leave the camera free to frame a visitor and
/// follow the road again.
fn glance(play: &Play, desk: &Desk, working: bool, habit: &mut Habit) -> bool {
    let camera_mouse = !play.mouse_arm && play.assist.is_none();
    if !working || !camera_mouse || desk.alt() || desk.tapped(KeyCode::KeyV) {
        habit.glance = 0.0;
    } else if desk.motion != Vec2::ZERO || desk.scroll != 0.0 {
        habit.glance = 1.6;
    } else if play.game.rover.vel.length() > 0.8 {
        habit.glance = (habit.glance - desk.dt).max(0.0);
    }
    desk.alt() || habit.glance > 0.0
}

/// Spanners out: the driving keys choose a setting or a part and move it,
/// and the mouse points at the parts themselves.
fn spanners(play: &mut Play, desk: &Desk) {
    play.cruise = None;
    panel_switches(play, desk);
    let wiring = play.wiring();
    // With a part held over the lid the same keys move and turn that.
    let holding = play.bench_held().is_some();
    if holding {
        let (x, y) = (desk.step_across() as f32, -desk.step_down() as f32);
        let tapped = x != 0.0 || y != 0.0;
        let push = if tapped { Vec2::new(x, y) } else { Vec2::new(desk.across(), desk.ahead()) };
        play.bench_slide(push, tapped, desk.dt);
        play.bench_twist(i32::from(desk.tapped(KeyCode::KeyX)) - i32::from(desk.tapped(KeyCode::KeyZ)));
    } else if desk.tapped(KeyCode::KeyX) || desk.tapped(KeyCode::KeyZ) {
        play.bench_hop();
    } else if desk.step_down() != 0 {
        if wiring { play.wiring_step(desk.step_down()) } else { play.bench_step(desk.step_down()) }
    }
    if desk.tapped(KeyCode::Enter) {
        if wiring { play.wiring_move(1) } else { play.bench_cycle() }
    }
    let orbiting = play.pad.look != Vec2::ZERO || desk.alt() || desk.mouse.pressed(MouseButton::Middle)
        || (desk.mouse.pressed(MouseButton::Right) && play.hand.part.is_none() && !play.wire_held());
    if !orbiting && desk.motion != Vec2::ZERO {
        let bounds = desk.size * 0.48 / desk.size.y;
        play.bench_point((play.hand.cursor + desk.motion / desk.size.y).clamp(-bounds, bounds));
    }
    if desk.mouse.just_pressed(MouseButton::Left) {
        play.bench_click();
    } else if desk.mouse.just_pressed(MouseButton::Right) {
        (play.hand.part, play.hand.marked) = (None, None);
        play.wire_drop();
    }
    if wiring && desk.step_across() != 0 {
        play.wiring_move(desk.step_across());
    } else if !holding && desk.step_across() != 0 {
        play.bench_turn(desk.step_across() as i8);
    }
    let turn = play.settings.look(desk.motion);
    play.hand.adjust(orbiting, turn, desk.scroll);
    play.held = Controls::default();
    play.rate = 1;
    play.recover_hold = 0.0;
}

/// The switches the driver has wired up. They work at the bench too, to try them.
fn panel_switches(play: &mut Play, desk: &Desk) {
    for (hole, key) in PANEL_KEYS.into_iter().enumerate() {
        if desk.tapped(key) {
            play.game.flip_switch(hole);
        }
    }
}

/// Everything on the rover that is thrown, clicked or let go with one tap.
fn switches(play: &mut Play, desk: &Desk) {
    panel_switches(play, desk);
    for (key, control) in [(KeyCode::KeyH, Control::Lamps), (KeyCode::KeyY, Control::Drive), (KeyCode::KeyB, Control::Tyres)] {
        if desk.tapped(key) {
            control.click(&mut play.game);
            if control == Control::Tyres {
                play.say(if !play.game.rover.spec.pump {
                    "NO TYRE PUMP   Set pressure in the workshop"
                } else if play.game.rover.tyres.soft {
                    "TYRE VALVE   Soft ground"
                } else {
                    "TYRE PUMP   Road"
                });
            }
        }
    }
    // The dial under the screen on the nose: one click each way.
    if desk.tapped(KeyCode::KeyE) {
        play.game.face.turn(1);
    }
    if desk.tapped(KeyCode::KeyG) {
        play.game.face.turn(-1);
    }
    // The pin of the tail hook.
    if desk.tapped(KeyCode::Enter) {
        play.game.work_hitch();
    }
    // The line winch: 2 throws the hook the way the driver is looking,
    // then stands the lever at in; 3 stands it at out. The lever stays
    // where it is put, so nothing has to be held.
    if desk.tapped(KeyCode::Digit2) {
        if play.game.winch_blocked() {
            play.say("THE WAGON IS IN THE WAY  let it go first");
        } else if play.game.winch.stowed() {
            let aim = play.view.1.xz();
            play.game.cast_winch((aim.length() > 0.2).then_some(aim));
        } else {
            play.game.winch_lever(tango_core::winch::Lever::In);
        }
    }
    if desk.tapped(KeyCode::Digit3) {
        play.game.winch_lever(tango_core::winch::Lever::Out);
    }
}

/// Turn the view, or move the pointer in it.
fn look(play: &mut Play, desk: &Desk, working: bool, looking: bool, mounted: bool) {
    let turn = play.settings.look(desk.motion);
    if let Some(a) = &mut play.assist {
        if !working || looking {
            a.active = false;
            if working {
                a.orbit += turn * Vec2::new(0.005, 0.004);
                a.orbit.y = a.orbit.y.clamp(-0.53, 0.36);
            }
        } else if desk.motion != Vec2::ZERO {
            let bounds = desk.size * 0.48 / desk.size.y;
            a.cursor = (a.cursor + desk.motion / desk.size.y).clamp(-bounds, bounds);
            a.active = true;
        }
    } else if mounted {
        if working && looking {
            play.mount.look(turn, desk.scroll);
        }
    } else {
        if working && play.game.arm.foot.is_some() && desk.mouse.just_pressed(MouseButton::Middle) {
            play.chase.close = !play.chase.close;
        }
        play.chase.adjust(working && looking, turn, if working { desk.scroll } else { 0.0 });
    }
}

/// What is held down for as long as it is wanted.
fn pedals(play: &mut Play, desk: &Desk, working: bool) {
    // In a panel the sticks are busy with the panel.
    let (steer, gas, brake) = if working { (play.pad.steer, play.pad.gas, play.pad.brake) } else { (0.0, 0.0, 0.0) };
    play.held = Controls {
        throttle: (desk.ahead() + gas - brake).clamp(-1.0, 1.0),
        steer: (desk.across() + steer).clamp(-1.0, 1.0),
        handbrake: desk.keys.pressed(KeyCode::Space),
        // The same two keys are the gear lever while the claw is not in hand.
        wrist: if play.shifts() { 0.0 } else { desk.axis(KeyCode::KeyX, KeyCode::KeyZ) },
        // The pointer runs the boom, except against a hold on the island.
        reach: if play.assist.is_some() && play.game.arm.bite.is_none() { 0.0 } else { desk.axis(KeyCode::KeyR, KeyCode::KeyF) },
    };
}

pub(super) const FASTER: [KeyCode; 3] = [KeyCode::KeyW, KeyCode::Equal, KeyCode::NumpadAdd];
pub(super) const SLOWER: [KeyCode; 3] = [KeyCode::KeyS, KeyCode::Minus, KeyCode::NumpadSubtract];

/// Hold a speed, change it, or give the pedal back.
fn hold_speed(play: &mut Play, desk: &Desk, working: bool, habit: &mut Habit) {
    let keys = &desk.keys;
    // Shift+M and typing a shifted plus must never toggle cruise.
    let shift = desk.either(KeyCode::ShiftLeft, KeyCode::ShiftRight);
    let tap = working && !desk.tapped(KeyCode::KeyM) && !keys.pressed(KeyCode::Equal) && !desk.tapped(KeyCode::Equal)
        && (desk.shift.is_some() || desk.tapped(KeyCode::ShiftLeft) || desk.tapped(KeyCode::ShiftRight));
    let pedal = desk.shift.unwrap_or(play.held.throttle);
    habit.shift = (tap && shift).then_some(pedal);
    let toggle = tap && !shift && (keys.just_released(KeyCode::ShiftLeft) || keys.just_released(KeyCode::ShiftRight));
    let rover = &play.game.rover;
    // A paused menu, or the map over the road, freezes the regulator too, including its trim for the
    // current slope. On the map the driving keys are the map's.
    if (play.paused || play.panel == Panel::Map) && !desk.tapped(KeyCode::F9) {
        if let Some(cruise) = &mut play.cruise {
            cruise.stop_repeating();
        }
        play.held = Controls::default();
        return;
    }
    let braking = (play.cruise.is_none() && desk.ahead() < 0.0)
        || (working && play.pad.brake > 0.1) || play.held.handbrake;
    if braking || desk.tapped(KeyCode::F9) || rover.tipped() || rover.flooded {
        play.cruise = None;
    } else if toggle {
        play.cruise = (play.cruise.is_none() && Cruise::available(rover)).then(|| Cruise::at_throttle(pedal));
        if play.cruise.is_some() {
            play.game.hints.held_speed[usize::from(!desk.toggled)] = true;
        }
    }
    let Some(cruise) = &mut play.cruise else { return };
    cruise.crawl = rover.drive.mode == tango_core::rover::DriveMode::Crawl;
    let previous = cruise.target;
    if working && !toggle {
        let pressed = axis(
            keys.any_just_pressed(FASTER) || desk.mouse.just_pressed(MouseButton::Forward),
            keys.any_just_pressed(SLOWER) || desk.mouse.just_pressed(MouseButton::Back),
        );
        let held = axis(
            keys.any_pressed(FASTER) || desk.mouse.pressed(MouseButton::Forward),
            keys.any_pressed(SLOWER) || desk.mouse.pressed(MouseButton::Back),
        );
        if cruise.target.is_some() {
            cruise.adjust(pressed, held, desk.dt);
        } else if pressed != 0.0 && Cruise::available(rover) {
            // The first click selects a speed. Require a fresh press to trim it.
            cruise.capture(rover.speed(), if pressed > 0.0 { play.last_speed } else { None });
        }
    } else {
        cruise.stop_repeating();
    }
    play.last_speed = cruise.target.or(play.last_speed);
    if previous.is_some() && cruise.target != previous {
        play.game.hints.adjusted_speed[usize::from(!desk.adjusted)] = true;
    }
    apply_cruise(play, desk.dt);
}

// Automatic pedal control continues even when the window loses focus.
pub(super) fn apply_cruise(play: &mut Play, dt: f32) {
    let rover = &play.game.rover;
    if rover.tipped() || rover.flooded {
        play.cruise = None;
    } else if let Some(cruise) = &mut play.cruise {
        play.held.throttle = cruise.step(rover.speed(), dt);
    }
}

/// Recovery is a deliberate, held request.
fn call_for_recovery(play: &mut Play, desk: &Desk) {
    if !desk.keys.pressed(KeyCode::Backspace) || play.paused {
        play.recover_hold = 0.0;
    } else if play.recover_hold < 1.0 {
        // Latch at full travel until release. One call costs half an hour.
        play.recover_hold = (play.recover_hold + desk.dt / 1.5).min(1.0);
        if play.recover_hold == 1.0 {
            play.cruise = None;
            play.held = Controls::default();
            play.game.recover();
        }
    }
}
