// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The rover's own controls: its switches, its arm, the view from it and
//! the pedals.

use super::{Desk, Habit};
use crate::{CamMode, Panel, Play};
use bevy::prelude::*;
use tango_core::rover::Controls;

pub(super) fn hands(play: &mut Play, mut desk: Desk, habit: &mut Habit) {
    let working = play.panel == Panel::None && !play.paused;
    if working && desk.tapped(KeyCode::KeyQ) {
        play.toggle_arm();
    }
    desk.mouse = play.pad.with_mouse(&desk.mouse);
    let looking = glance(play, &desk, working, habit);
    let mounted = play.cam == CamMode::Mount;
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
        switches(play, &desk);
    }
    look(play, &desk, working, looking, mounted);
    pedals(play, &desk, working);
    if working {
        if play.game.arm.quick && !play.chomping() {
            play.game.arm.hand_over();
            play.game.arm.chompy.on = false;
        }
        if play.mouse_arm && !looking {
            play.game.arm.nudge(desk.motion.x * 0.004, -desk.motion.y * 0.004);
        }
        if play.chomping() {
            let left = MouseButton::Left;
            crate::chomp::hands(play, desk.mouse.just_pressed(left), desk.mouse.pressed(left), desk.dt);
        } else if play.mouse_arm && desk.mouse.just_pressed(MouseButton::Left) {
            play.claw(true);
        }
        if desk.mouse.just_pressed(MouseButton::Right) {
            play.claw(false);
        }
    }
    // Parked with nothing to do but wait: let the island get on with it.
    crate::waiting::hands(play, working && desk.keys.pressed(KeyCode::Tab));
    call_for_recovery(play, &desk);
}

/// Whether the player is looking about them. A glance lingers between mouse
/// strokes. An idle mouse must leave the camera free to frame a visitor and
/// follow the road again.
fn glance(play: &Play, desk: &Desk, working: bool, habit: &mut Habit) -> bool {
    if !working || play.mouse_arm || desk.alt() || desk.tapped(KeyCode::KeyV) {
        habit.glance = 0.0;
    } else if desk.motion != Vec2::ZERO || desk.scroll != 0.0 {
        habit.glance = 1.6;
    } else if play.game.rover.vel.length() > 0.8 {
        habit.glance = (habit.glance - desk.dt).max(0.0);
    }
    desk.alt() || habit.glance > 0.0
}

/// Everything on the rover that is thrown, clicked or let go with one tap.
fn switches(play: &mut Play, desk: &Desk) {
    if desk.tapped(KeyCode::KeyH) { play.game.toggle_lights(); }
    // The pin of the tail hook.
    if desk.tapped(KeyCode::Enter) {
        play.game.work_hitch();
    }
}

/// Turn the view.
fn look(play: &mut Play, desk: &Desk, working: bool, looking: bool, mounted: bool) {
    let turn = play.settings.look(desk.motion);
    if mounted {
        if working && looking {
            play.mount.look(turn, desk.scroll);
        }
    } else {
        if working && desk.mouse.just_pressed(MouseButton::Middle) {
            play.chase.close = !play.chase.close;
        }
        play.chase.adjust(working && looking, turn, if working { desk.scroll } else { 0.0 });
    }
}

/// How far down the pedal goes with the key for going gently: a brisk walk.
const GENTLY: f32 = 0.2;

/// What is held down for as long as it is wanted.
fn pedals(play: &mut Play, desk: &Desk, working: bool) {
    // On the open map the driving keys are the map's, and nobody drives a
    // rover that is up on the jack.
    if play.paused || matches!(play.panel, Panel::Map | Panel::Bay) {
        play.held = Controls::default();
        return;
    }
    // In a panel the sticks are busy with the panel.
    let (steer, gas, brake) = if working { (play.pad.steer, play.pad.gas, play.pad.brake) } else { (0.0, 0.0, 0.0) };
    // A key is all or nothing, so one beside it stands in for a light foot.
    let foot = if desk.either(KeyCode::ControlLeft, KeyCode::ControlRight) { GENTLY } else { 1.0 };
    let throttle = (desk.ahead() * foot + gas - brake).clamp(-1.0, 1.0);
    play.game.rover.drive.boost = working && throttle != 0.0 && desk.either(KeyCode::ShiftLeft, KeyCode::ShiftRight);
    play.held = Controls {
        throttle,
        steer: (desk.across() + steer).clamp(-1.0, 1.0),
        handbrake: desk.keys.pressed(KeyCode::Space),
        wrist: desk.axis(KeyCode::KeyX, KeyCode::KeyZ),
        reach: desk.axis(KeyCode::KeyR, KeyCode::KeyF),
    };
}

/// Recovery is a deliberate, held request.
fn call_for_recovery(play: &mut Play, desk: &Desk) {
    if !desk.keys.pressed(KeyCode::Backspace) || play.paused {
        play.recover_hold = 0.0;
    } else if play.recover_hold < 1.0 {
        // Latch at full travel until release. One call costs half an hour.
        play.recover_hold = (play.recover_hold + desk.dt / 1.5).min(1.0);
        if play.recover_hold == 1.0 {
            play.held = Controls::default();
            play.game.recover();
        }
    }
}
