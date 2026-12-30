// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use super::*;
use crate::Page;
use crate::input::tests::{driving_desk, hold, play, tap};
use crate::osd::{Leaf, Slot, Tool};
use bevy_egui::egui;
use tango_core::cargo::{Item, ItemKind};
use tango_core::chompy::Task;

/// The controller put into this state, and a number of frames.
fn with(app: &mut App, frames: usize, change: impl Fn(&mut Raw)) {
    let mut session = app.world_mut().resource_mut::<Play>();
    change(session.pad.script.get_or_insert_default());
    for _ in 0..frames {
        app.update();
    }
}

fn press(app: &mut App, b: Btn) {
    with(app, 2, |raw| raw.set(b, true));
    with(app, 2, |raw| raw.set(b, false));
}

/// Move down or up to the tool's row, then across to its cell.
fn choose(app: &mut App, tool: Tool) {
    if !play(app).osd.open {
        press(app, Btn::Down);
    }
    for _ in osd::ALL {
        let at = play(app).osd.at;
        if at == tool { return; }
        let pos = |t| osd::rows(play(app)).enumerate().find_map(|(y, row)| {
            row.iter().position(|cell| *cell == Some(t)).map(|x| (x, y))
        }).unwrap();
        let ((x, y), (tx, ty)) = (pos(at), pos(tool));
        press(app, if y < ty { Btn::Down } else if y > ty { Btn::Up }
            else if x < tx { Btn::Right } else { Btn::Left });
    }
    panic!("{tool:?} is not in the menu");
}

#[test]
fn inspect_depot_board_from_the_driving_seat() {
    use tango_core::{inspect::Subject, world::Look};
    let mut app = driving_desk();
    app.init_resource::<crate::focus::Focus>()
        .configure_sets(Update, crate::Stage::Camera.after(crate::Stage::Simulate));
    crate::camera::plugin(&mut app);
    with(&mut app, 8, |_| {});
    let p = play(&app);
    let (k, board) = p.game.world.obstacles.iter().enumerate()
        .find(|(_, ob)| ob.look == Look::JobBoard && ob.centre.distance(p.game.rover.pos) < 20.0).unwrap();
    let (eye, forward) = p.view;
    let pose = Transform::from_translation(eye).looking_to(forward, Vec3::Y);
    let local = pose.rotation.inverse() * (board.centre - eye);
    let offset = Vec2::new(local.x, -local.y) / (-local.z * 2.0 * 0.525_f32.tan());
    let frames = (offset.length() * 60.0 / 0.75).round() as usize;
    with(&mut app, frames, |raw| {
        raw.set(Btn::X, true);
        raw.right = offset.normalize();
    });
    let p = play(&app);
    // The middle of the board is a card, and it is the card that is read.
    let card = p.preview;
    assert!(matches!(card, Some(Subject::Notice(on, _)) if on == k), "{card:?}: {offset:?} in {frames} frames, aimed at {:?}", p.aim);
    assert_eq!(p.chase.orbit, Vec2::ZERO);
    with(&mut app, 1, |raw| {
        raw.set(Btn::X, false);
        raw.right = Vec2::ZERO;
    });
    assert_eq!(play(&app).look, card);
    press(&mut app, Btn::X);
    assert_eq!(play(&app).look, None);
}

#[test]
fn drive_look_and_work_the_claw_all_at_once() {
    let mut app = driving_desk();
    with(&mut app, 60, |raw| {
        raw.rt = 0.5;
        raw.left.x = 0.6;
        raw.right.x = 1.0;
    });
    let p = play(&app);
    assert!((0.3..0.7).contains(&p.held.throttle) && (0.2..0.7).contains(&p.held.steer), "{:?}", p.held);
    assert!(p.game.rover.speed() > 0.5 && p.chase.held && p.chase.orbit.x > 1.0);
    assert!(!p.game.arm.closed);
    press(&mut app, Btn::A);
    assert!(play(&app).game.arm.chompy.task != Task::Rest && play(&app).held.throttle > 0.3);
    press(&mut app, Btn::Y);
    assert!(play(&app).mouse_arm);
    for shut in [true, false] {
        press(&mut app, Btn::A);
        assert_eq!(play(&app).game.arm.closed, shut);
    }
    press(&mut app, Btn::Y);
    assert!(play(&app).chomping());
    // One hand on each: the keys steer while the trigger drives.
    with(&mut app, 1, |raw| raw.left.x = 0.0);
    hold(&mut app, &[KeyCode::KeyA]);
    let held = play(&app).held;
    assert!(held.steer == -1.0 && held.throttle > 0.3);
    // Sticks never rest quite at the middle.
    tap(&mut app, &[]);
    with(&mut app, 1, |raw| *raw = Raw { left: Vec2::new(0.09, -0.05), rt: 0.03, ..Raw::default() });
    assert_eq!((play(&app).held.steer, play(&app).held.throttle), (0.0, 0.0));
}

/// Chompy's one button, on the controller or the mouse.
fn button(app: &mut App, pad: bool, down: bool, frames: usize) {
    if pad {
        return with(app, frames, |raw| raw.set(Btn::A, down));
    }
    let mut mouse = app.world_mut().resource_mut::<ButtonInput<MouseButton>>();
    if down { mouse.press(MouseButton::Left) } else { mouse.release(MouseButton::Left) }
    app.update();
    app.world_mut().resource_mut::<ButtonInput<MouseButton>>().clear();
    for _ in 1..frames {
        app.update();
    }
}

/// Something on the ground, this far to the right of the crane and ahead of it.
fn lay(app: &mut App, kind: ItemKind, right: f32, ahead: f32) -> usize {
    let game = &mut app.world_mut().resource_mut::<Play>().game;
    let at = game.rover.pos + game.rover.rot * (game.arm.spec.base + Vec3::new(right, 0.0, -ahead));
    let i = game.items.iter().position(|it| it.kind == kind).unwrap();
    let Item { pos, rot, .. } = Item::on_ground(kind, &game.world, at.x, at.z, 0.4);
    if let Some(c) = game.shopping.all.iter_mut().find(|c| c.item == Some(i)) {
        c.at = tango_core::people::shopping::Whereabouts::Loose;
    }
    game.items[i].carried = false;
    game.items[i].stand(pos, rot);
    i
}

/// The tool bin's one button: 5 on the keys, or its place in the rover's menu.
fn work_bin(app: &mut App, pad: bool) {
    if pad {
        press(app, Btn::Down);
        // It opens where it was left, so this is walked only once.
        for b in [Btn::Down, Btn::Right, Btn::Right] {
            if play(app).osd.at != crate::osd::Tool::Bin {
                press(app, b);
            }
        }
        assert_eq!(play(app).osd.at, crate::osd::Tool::Bin);
        press(app, Btn::A);
        press(app, Btn::B);
    } else {
        tap(app, &[KeyCode::Digit5]);
    }
    button(app, pad, false, 150);
}

#[test]
fn stow_a_bottle_take_out_the_hammer_and_board_up_a_wall() {
    for pad in [false, true] {
        let mut app = driving_desk();
        app.init_resource::<crate::focus::Focus>()
            .configure_sets(Update, crate::Stage::Camera.after(crate::Stage::Simulate));
        crate::camera::plugin(&mut app);
        let holding = |app: &App| play(app).game.arm.held.map(|h| play(app).game.items[h.item].kind);
        let does = |app: &mut App, line: &str| crate::harness::command(&mut app.world_mut().resource_mut::<Play>(), line).unwrap();
        does(&mut app, "hammer wall");
        button(&mut app, pad, false, 150);
        assert_eq!(holding(&app), Some(ItemKind::Hammer));
        // A tap would set it down. Held, it is a hammer.
        button(&mut app, pad, true, 60);
        assert!(matches!(play(&app).game.arm.chompy.task, Task::Strike(..)), "pad {pad}: {:?}", play(&app).game.arm.chompy);
        let done = (0..60 * 60).any(|_| {
            app.update();
            !play(&app).game.holes[0].open()
        });
        assert!(done, "pad {pad}: {:?}", play(&app).game.holes[0]);
        button(&mut app, pad, false, 90);
        assert_eq!(holding(&app), Some(ItemKind::Hammer), "pad {pad}: it was let go of with the button");
        work_bin(&mut app, pad);
        assert!(holding(&app).is_none() && play(&app).game.bin.things().len() == 1, "pad {pad}: {:?}", play(&app).game.arm.chompy);

        // Something off the ground goes in beside it, and comes out again.
        does(&mut app, "at 2596 2372 149");
        button(&mut app, pad, false, 60);
        let bottle = lay(&mut app, ItemKind::Bottle, 0.3, 0.55);
        button(&mut app, pad, true, 3);
        button(&mut app, pad, false, 100);
        assert_eq!(holding(&app), Some(ItemKind::Bottle), "pad {pad}: {:?}", play(&app).game.arm.chompy);
        work_bin(&mut app, pad);
        assert!(holding(&app).is_none() && play(&app).game.binned(bottle), "pad {pad}: {:?}", play(&app).game.arm.chompy);
        work_bin(&mut app, pad);
        assert_eq!(holding(&app), Some(ItemKind::Bottle), "pad {pad}: {:?}", play(&app).game.arm.chompy);
    }
}

#[test]
fn chompy_loads_unloads_misses_and_throws_on_one_button() {
    for pad in [false, true] {
        let mut app = driving_desk();
        app.init_resource::<crate::focus::Focus>()
            .configure_sets(Update, crate::Stage::Camera.after(crate::Stage::Simulate));
        crate::camera::plugin(&mut app);
        button(&mut app, pad, false, 60);
        let tap = |app: &mut App| {
            button(app, pad, true, 3);
            button(app, pad, false, 100);
        };
        let holding = |app: &App| play(app).game.arm.held.map(|h| h.item);
        let i = lay(&mut app, ItemKind::Parcel, 0.3, 0.55);
        tap(&mut app);
        assert_eq!(holding(&app), Some(i), "pad {pad}: {:?}", play(&app).game.arm.chompy);
        tap(&mut app);
        assert!(holding(&app).is_none() && play(&app).game.aboard(i), "pad {pad}: {:?}", play(&app).game.arm.chompy);
        // What comes off the rack goes on the ground.
        tap(&mut app);
        assert_eq!(holding(&app), Some(i), "pad {pad}: {:?}", play(&app).game.arm.chompy);
        tap(&mut app);
        let p = play(&app);
        assert!(holding(&app).is_none() && !p.game.aboard(i), "pad {pad}: {:?}", p.game.arm.chompy);
        assert!(p.game.items[i].pos.y < p.game.rover.pos.y);

        // Too far: it snaps at the air, and nothing moves.
        lay(&mut app, ItemKind::Parcel, 0.0, 1.45);
        button(&mut app, pad, false, 30);
        let was = play(&app).game.items[i].pos;
        button(&mut app, pad, true, 3);
        let chompy = &play(&app).game.arm.chompy;
        assert!(matches!(chompy.task, Task::Miss(_)) && chompy.balked, "pad {pad}: {chompy:?}");
        button(&mut app, pad, false, 90);
        assert!(holding(&app).is_none() && play(&app).game.items[i].pos.distance(was) < 0.05);

        // Held, it swings, and the load goes as the button comes up.
        let i = lay(&mut app, ItemKind::Cabbage, 0.3, 0.55);
        tap(&mut app);
        assert_eq!(holding(&app), Some(i), "pad {pad}: {:?}", play(&app).game.arm.chompy);
        // Let go on the way up, as it flies out.
        let flung = |app: &App| {
            let game = &play(app).game;
            let speed = game.items[i].vel - game.rover.vel;
            matches!(game.arm.chompy.task, Task::Swing(_)) && game.arm.elev > 0.3 && speed.xz().length() > 1.5 && speed.y > 0.5
        };
        button(&mut app, pad, true, 1);
        let up = (0..240).position(|_| {
            app.update();
            flung(&app)
        });
        assert!(up.is_some(), "pad {pad}: never flung, {:?}", play(&app).game.arm.chompy);
        button(&mut app, pad, false, 2);
        let cabbage = &play(&app).game.items[i];
        let (from, speed) = (cabbage.pos, cabbage.vel.length());
        assert!(holding(&app).is_none() && speed > 1.0, "pad {pad}: let go at {speed} m/s, {:?}", play(&app).game.arm.swing);
        button(&mut app, pad, false, 60);
        assert!(play(&app).game.items[i].pos.xz().distance(from.xz()) > 0.5);
    }
}

#[test]
fn cruise_downhill_switches_from_acceleration_to_braking() {
    use tango_core::{game::Game, world::{Surface, World}};
    let mut app = driving_desk();
    app.world_mut().resource_mut::<Play>().game = Game::in_world(
        std::sync::Arc::new(World::bench(Surface::Asphalt, 0.0, 0.36)),
        Vec2::splat(1000.0), 0.0,
    );
    with(&mut app, 35, |raw| raw.rt = 0.5);
    press(&mut app, Btn::Rb);
    let before = play(&app).game.rover.speed();
    with(&mut app, 15, |raw| raw.rt = 0.0);
    assert!(play(&app).game.rover.speed() > before);
    press(&mut app, Btn::Lb);
    let target = play(&app).last_speed.unwrap();
    with(&mut app, 150, |_| {});
    let rover = &play(&app).game.rover;
    assert!((rover.speed() - target).abs() < 0.06 && rover.brake_lights());
}

#[test]
fn partial_trigger_cruise_remembers_speed_after_braking() {
    let mut app = driving_desk();
    with(&mut app, 70, |raw| raw.rt = 0.6);
    let pedal = play(&app).held.throttle;
    press(&mut app, Btn::Rb);
    with(&mut app, 15, |raw| raw.rt = 0.0);
    assert_eq!(play(&app).held.throttle, pedal);
    press(&mut app, Btn::Lb);
    press(&mut app, Btn::Rb);
    let target = play(&app).last_speed.unwrap();
    with(&mut app, 6, |raw| raw.lt = 0.5);
    assert!(play(&app).cruise.is_none());
    with(&mut app, 1, |raw| raw.lt = 0.0);
    press(&mut app, Btn::Rb);
    assert_eq!(play(&app).held.throttle, 0.0);
    press(&mut app, Btn::Rb);
    assert_eq!(play(&app).cruise.as_ref().unwrap().kmh(), Some(target * 3.6));
}

#[test]
fn hold_a_speed_with_the_shoulders_and_let_it_go_with_the_brake() {
    let mut app = driving_desk();
    with(&mut app, 90, |raw| raw.rt = 1.0);
    press(&mut app, Btn::Rb);
    with(&mut app, 30, |raw| raw.rt = 0.0);
    assert_eq!(play(&app).held.throttle, 1.0);
    assert_eq!(play(&app).cruise.as_ref().unwrap().display(), "100%");
    press(&mut app, Btn::Lb);
    let target = |app: &App| play(app).cruise.as_ref().unwrap().display().parse::<i32>().unwrap();
    let set = target(&app);
    press(&mut app, Btn::Menu);
    assert!(play(&app).paused);
    press(&mut app, Btn::B);
    assert!(!play(&app).paused);
    press(&mut app, Btn::View);
    assert!(play(&app).panel == Panel::Map);
    press(&mut app, Btn::B);
    assert!(play(&app).panel == Panel::None);
    with(&mut app, 1, |raw| raw.rt = 0.4);
    with(&mut app, 1, |raw| raw.rt = 0.0);
    assert_eq!(target(&app), set);
    assert_eq!(play(&app).game.hints.held_speed, [false, true]);
    choose(&mut app, Tool::Drive);
    press(&mut app, Btn::X);
    press(&mut app, Btn::Right);
    assert_eq!(play(&app).game.rover.drive.mode, tango_core::rover::DriveMode::Boost);
    assert_eq!(target(&app), set);
    press(&mut app, Btn::Lb);
    press(&mut app, Btn::Lb);
    assert_eq!(play(&app).game.hints.adjusted_speed, [false, true]);
    assert!((set - 2..set).contains(&target(&app)), "{} from {set}", target(&app));
    press(&mut app, Btn::Rb);
    assert!(play(&app).cruise.is_some());
    with(&mut app, 1, |raw| raw.lt = 0.4);
    assert!(play(&app).cruise.is_none() && play(&app).held.throttle < 0.0);
}

#[test]
fn a_manual_gearbox_has_the_shoulders_until_the_crane_wants_them() {
    let mut app = driving_desk();
    let gears = |app: &App| play(app).game.rover.gears;
    press(&mut app, Btn::Rb);
    assert_eq!(gears(&app).gear, 0, "there is nothing to change on the fixed gear");
    assert!(app.world_mut().resource_mut::<Play>().game.fit_tagged("kit-manual"));
    let wrist = play(&app).game.arm.wrist;
    with(&mut app, 60, |raw| raw.rt = 1.0);
    press(&mut app, Btn::Rb);
    assert_eq!((gears(&app).gear, play(&app).cruise.is_some()), (1, false));
    press(&mut app, Btn::Rb);
    press(&mut app, Btn::Lb);
    assert_eq!((gears(&app).gear, play(&app).game.arm.wrist), (1, wrist));
    // A held speed is worked from the menu instead.
    choose(&mut app, Tool::Speed);
    press(&mut app, Btn::A);
    assert!(play(&app).cruise.is_some());
    press(&mut app, Btn::B);
    press(&mut app, Btn::Lb);
    assert_eq!(gears(&app).gear, 0);
    // With the crane in hand the shoulders are its own, and the box minds itself.
    with(&mut app, 60, |raw| raw.lt = 1.0);
    press(&mut app, Btn::Y);
    assert!(play(&app).mouse_arm);
    let gearbox = play(&app).game.rover.spec.gearbox;
    assert!(gears(&app).minds_itself(gearbox));
    let boom = play(&app).game.arm.len;
    with(&mut app, 20, |raw| raw.set(Btn::Rb, true));
    assert!(play(&app).game.arm.len > boom);
    with(&mut app, 2, |raw| raw.set(Btn::Rb, false));
    press(&mut app, Btn::Y);
    app.update();
    assert!(!gears(&app).minds_itself(gearbox) && play(&app).shifts());
}

#[test]
fn the_menu_works_what_the_rover_has_while_it_is_driven() {
    use tango_core::kit::Fitting;
    let mut app = driving_desk();
    assert!(!osd::list(play(&app)).contains(&Tool::Tyres));
    app.world_mut().resource_mut::<Play>().game.fit(Fitting::Pump);
    with(&mut app, 60, |raw| {
        raw.rt = 0.5;
        raw.left.x = 0.4;
    });
    choose(&mut app, Tool::Tyres);
    press(&mut app, Btn::X);
    press(&mut app, Btn::Left);
    press(&mut app, Btn::Left);
    assert!(play(&app).game.rover.tyres.soft, "it stays where it was pushed");
    press(&mut app, Btn::A);
    assert!(!play(&app).game.rover.tyres.soft);
    let held = play(&app).held;
    assert!(held.throttle > 0.3 && held.steer > 0.1 && !held.handbrake, "{held:?}");
    assert!(!play(&app).game.arm.closed, "the menu has the A button, not the claw");
    press(&mut app, Btn::B);
    // Something new on the rover is in the menu, and works from it.
    assert!(!osd::list(play(&app)).contains(&Tool::Winch));
    app.world_mut().resource_mut::<Play>().game.fit(Fitting::Winch);
    choose(&mut app, Tool::Winch);
    press(&mut app, Btn::A);
    assert!(!play(&app).game.winch.stowed());
    // The blower sees to itself until it is told: round by the button, or
    // off, auto and on by left and right.
    app.world_mut().resource_mut::<Play>().game.fit(Fitting::Blower);
    choose(&mut app, Tool::Blower);
    let fan = |app: &App| (play(app).game.panel.fan, Tool::Blower.state(play(app)).0);
    assert_eq!(fan(&app), (None, "AUTO OFF".into()));
    for told in [Some(true), Some(false), None] {
        press(&mut app, Btn::A);
        assert_eq!(fan(&app).0, told);
    }
    press(&mut app, Btn::X);
    for (b, told) in [(Btn::Left, Some(false)), (Btn::Left, Some(false)), (Btn::Right, None), (Btn::Right, Some(true)), (Btn::Right, Some(true)), (Btn::Left, None)] {
        press(&mut app, b);
        assert_eq!(fan(&app).0, told);
    }
    press(&mut app, Btn::B);
    // Shut, the buttons are the claw and the brake again. The press that
    // shut it is not the brake.
    with(&mut app, 2, |raw| raw.set(Btn::B, true));
    assert!(!play(&app).osd.open && !play(&app).held.handbrake);
    with(&mut app, 2, |raw| raw.set(Btn::B, false));
    press(&mut app, Btn::A);
    assert_ne!(play(&app).game.arm.chompy.task, Task::Rest);
    // On its side the menu rests on the tow, for when the crane is no help.
    let mut session = app.world_mut().resource_mut::<Play>();
    let rover = &mut session.game.rover;
    rover.rot = Quat::from_rotation_z(1.5) * rover.rot;
    app.update();
    press(&mut app, Btn::Down);
    assert_eq!(play(&app).osd.at, Tool::Tow);
    with(&mut app, 2, |raw| raw.set(Btn::A, true));
    assert!(play(&app).recover_hold > 0.0);
    with(&mut app, 2, |raw| raw.set(Btn::A, false));
    assert_eq!(play(&app).recover_hold, 0.0);
}

#[test]
fn share_the_lamp_switch_then_unplug_it_while_driving() {
    use tango_core::{game::accessory::Switch, kit::Fitting};
    let mut app = driving_desk();
    app.world_mut().resource_mut::<Play>().game.fit(Fitting::Pump);
    with(&mut app, 30, |raw| raw.rt = 0.45);
    choose(&mut app, Tool::Tyres);
    for button in [Btn::X, Btn::Down, Btn::Left, Btn::B, Btn::B] {
        press(&mut app, button);
    }
    assert!(play(&app).held.throttle > 0.2);
    assert_eq!(Switch::Tyres.input(&play(&app).game), Some(Switch::Lamps));
    with(&mut app, 90, |raw| { raw.rt = 0.0; raw.set(Btn::B, true); });
    with(&mut app, 2, |raw| raw.set(Btn::B, false));
    let state = |app: &App| {
        let game = &play(app).game;
        (game.rover.lamps(game.light()).0, game.rover.tyres.soft)
    };
    let (lit, soft) = state(&app);
    tap(&mut app, &[KeyCode::KeyB]);
    assert_eq!(state(&app), (lit, soft));
    tap(&mut app, &[KeyCode::KeyH]);
    assert_eq!(state(&app), (!lit, !soft));
    choose(&mut app, Tool::Lamps);
    press(&mut app, Btn::A);
    assert_eq!(state(&app), (lit, soft));
    // Leave the pump on this switch, disconnect just the lights.
    for button in [Btn::X, Btn::Down, Btn::Left, Btn::B, Btn::B] {
        press(&mut app, button);
    }
    assert_eq!(Switch::Lamps.input(&play(&app).game), None);
    let save = play(&app).game.save();
    app.world_mut().resource_mut::<Play>().game.load(&save).unwrap();
    // Return the saved build to a workshop to remove the switch itself.
    {
        let mut session = app.world_mut().resource_mut::<Play>();
        let game = &mut session.game;
        let hall = game.world.plots.halls[0];
        game.place_rover(hall.centre, hall.yaw);
    }
    with(&mut app, 90, |_| {});
    let (lit, soft) = state(&app);
    tap(&mut app, &[KeyCode::KeyH]);
    assert_eq!(state(&app), (lit, !soft));
    {
        let mut session = app.world_mut().resource_mut::<Play>();
        let game = &mut session.game;
        let lamps = tango_core::island::tagged(&game.items, "kit-lamps").unwrap();
        game.bench_put(lamps, tango_core::kit::Spot::Ground).unwrap();
    }
    tap(&mut app, &[KeyCode::KeyH]);
    assert_eq!(state(&app), (false, !soft));
}

#[test]
fn put_the_lamps_on_a_button_use_it_and_move_it_again() {
    let mut app = driving_desk();
    let lit = |app: &App| play(app).game.lights_asked();
    let on = |app: &App, b| play(app).settings.binds.on(Slot::Pad(b));
    with(&mut app, 40, |raw| raw.rt = 0.4);
    let was = lit(&app);
    for (button, tool) in [(Btn::Down, Tool::Drive), (Btn::Right, Tool::Speed),
        (Btn::Down, Tool::Tow), (Btn::Up, Tool::Speed), (Btn::Right, Tool::Lamps)] {
        press(&mut app, button);
        assert_eq!(play(&app).osd.at, tool);
        assert!(play(&app).held.throttle > 0.2);
        assert_eq!(lit(&app), was);
    }
    with(&mut app, 1, |raw| raw.rt = 0.0);
    // Holding the direction at the edge must not set the relay on entry.
    with(&mut app, 2, |raw| raw.set(Btn::Right, true));
    press(&mut app, Btn::X);
    with(&mut app, 45, |_| {});
    assert!(!play(&app).game.panel.no_dusk);
    with(&mut app, 2, |raw| raw.set(Btn::Right, false));
    press(&mut app, Btn::Right);
    assert!(play(&app).game.panel.no_dusk);
    press(&mut app, Btn::Y);
    press(&mut app, Btn::A);
    assert!(play(&app).osd.refused.is_some() && !play(&app).game.arm.closed);
    // What a button is for already is not lost to one press.
    press(&mut app, Btn::Rb);
    assert_eq!((play(&app).osd.leaf, on(&app, Btn::Rb)), (Leaf::Bind(Some(Slot::Pad(Btn::Rb))), None));
    press(&mut app, Btn::L3);
    assert_eq!((play(&app).cam, on(&app, Btn::Rb), on(&app, Btn::L3)), (CamMode::Chase, None, None));
    press(&mut app, Btn::Rb);
    press(&mut app, Btn::Rb);
    assert_eq!((play(&app).osd.leaf, on(&app, Btn::Rb)), (Leaf::Grid, Some(Tool::Lamps)));
    let was = lit(&app);
    press(&mut app, Btn::B);
    press(&mut app, Btn::Rb);
    assert_ne!(lit(&app), was);
    // The crane has the shoulders while it is in hand.
    press(&mut app, Btn::Y);
    press(&mut app, Btn::Rb);
    assert!(play(&app).mouse_arm);
    assert_ne!(lit(&app), was);
    assert_eq!(Tool::Lamps.cap(play(&app)), None, "and the menu does not say otherwise");
    press(&mut app, Btn::Y);
    // Moved, it leaves the first button to what that was for.
    choose(&mut app, Tool::Lamps);
    press(&mut app, Btn::Y);
    press(&mut app, Btn::X);
    press(&mut app, Btn::X);
    press(&mut app, Btn::B);
    assert_eq!((on(&app, Btn::Rb), on(&app, Btn::X)), (None, Some(Tool::Lamps)));
    press(&mut app, Btn::X);
    assert_eq!((lit(&app), play(&app).aim), (was, None));
    // Off the rover, there is nothing on the end of the button.
    app.world_mut().resource_mut::<Play>().game.kit.fitted.retain(|tag| *tag != "kit-lamps");
    press(&mut app, Btn::X);
    assert_eq!(lit(&app), was);
    assert!(play(&app).banner.as_ref().unwrap().0.contains("not on the rover"));
    press(&mut app, Btn::Down);
    assert_eq!(play(&app).osd.at, Tool::Drive);
    press(&mut app, Btn::Right);
    press(&mut app, Btn::Right);
    assert_eq!(play(&app).osd.at, Tool::Speed);
}

#[test]
fn time_passes_without_a_button_held_until_a_hand_goes_back_on() {
    let mut app = driving_desk();
    for _ in 0..90 {
        app.update();
    }
    choose(&mut app, Tool::Time);
    // The dial first, then the wait it is set for.
    press(&mut app, Btn::A);
    assert!(play(&app).osd.open && play(&app).wait.going.is_none());
    press(&mut app, Btn::A);
    with(&mut app, 30, |_| {});
    assert!(play(&app).wait.set());
    press(&mut app, Btn::A);
    with(&mut app, 5, |_| {});
    assert!(play(&app).wait.going.is_none(), "the press that stops it does not start another");
    assert!(!play(&app).osd.open && play(&app).game.arm.held.is_none() && !play(&app).game.arm.busy());
    choose(&mut app, Tool::Time);
    press(&mut app, Btn::A);
    press(&mut app, Btn::A);
    assert!(play(&app).wait.set());
    with(&mut app, 5, |raw| raw.rt = 0.6);
    assert!(play(&app).wait.going.is_none());
}

#[test]
fn a_held_button_means_what_it_meant_when_it_went_down() {
    let mut app = driving_desk();
    with(&mut app, 2, |raw| raw.set(Btn::B, true));
    assert!(play(&app).held.handbrake);
    press(&mut app, Btn::View);
    assert!(play(&app).panel == Panel::Map, "the brake did not turn into closing the map");
    with(&mut app, 2, |raw| raw.set(Btn::B, false));
    assert!(!play(&app).held.handbrake && play(&app).panel == Panel::Map);
    // The stick has the crosshair now and the rover stays where it is.
    let from = play(&app).pad.chart.unwrap();
    with(&mut app, 30, |raw| raw.left.x = 1.0);
    assert!(play(&app).pad.chart.unwrap().x > from.x + 200.0);
    assert_eq!(play(&app).held.steer, 0.0);
    with(&mut app, 1, |raw| raw.left.x = 0.0);
    // The triggers look closer. One held since before the map opened is
    // still the accelerator.
    let asked = |app: &App| play(app).chart.zoom;
    with(&mut app, 5, |raw| raw.rt = 1.0);
    assert!(asked(&app) > 0.0 && play(&app).held.throttle == 0.0);
    press(&mut app, Btn::View);
    press(&mut app, Btn::View);
    let before = asked(&app);
    with(&mut app, 5, |_| {});
    assert!(play(&app).panel == Panel::Map && asked(&app) == before);
    with(&mut app, 1, |raw| raw.rt = 0.0);
    with(&mut app, 5, |raw| raw.lt = 1.0);
    assert!(asked(&app) < before);
    with(&mut app, 1, |raw| raw.lt = 0.0);
    press(&mut app, Btn::A);
    assert!(play(&app).pin.is_some());
    press(&mut app, Btn::B);
    assert!(play(&app).panel == Panel::None);
}

fn menu_controls() -> (impl Fn(&mut App), impl Fn(&mut App, Btn)) {
    let ctx = egui::Context::default();
    let shown = move |app: &mut App| {
        app.update();
        let mut session = app.world_mut().resource_mut::<Play>();
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280., 800.))),
            // As a playtest has it.
            focused: false,
            ..Default::default()
        };
        let _ = ctx.run(input, |ctx| {
            // Closed menus must lose focus between visits, as they do in play.
            if session.panel == Panel::Menu {
                crate::hud::panels(ctx, &mut session);
            }
        });
    };
    let render = shown.clone();
    let push = move |app: &mut App, b: Btn| {
        app.world_mut().resource_mut::<Play>().pad.script.get_or_insert_default().set(b, true);
        render(app);
        app.world_mut().resource_mut::<Play>().pad.script.as_mut().unwrap().set(b, false);
        render(app);
    };
    (shown, push)
}

#[test]
fn start_another_game_and_return_by_controller() {
    use crate::storage::Slot;
    use Btn::*;
    let dir = std::env::temp_dir().join(format!("tango-games-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let mut app = driving_desk();
    app.world_mut().resource_mut::<Play>().slot = Some(Slot::new(dir.clone()));
    let (shown, push) = menu_controls();
    let settle = |app: &mut App| for _ in 0..3 { shown(app) };
    let games = |app: &mut App| {
        push(app, Menu);
        settle(app);
        // RESUME, SAVE, LOAD.
        for _ in 0..2 { push(app, Down); }
        push(app, A);
        settle(app);
        assert!(matches!(play(app).page, Page::Games(_)));
    };
    for _ in 0..90 { hold(&mut app, &[KeyCode::KeyW]); }
    let parked = play(&app).game.rover.pos;
    games(&mut app);
    let at = play(&app).game.rover.pos;
    assert!(parked.distance(at) < 0.5);
    // Nothing saved: NEW GAME is all there is, and it asks about this one.
    push(&mut app, A);
    settle(&mut app);
    assert!(matches!(play(&app).page, Page::Leaving(_)));
    push(&mut app, A);
    settle(&mut app);
    assert_eq!(play(&app).slot.as_ref().unwrap().number, 2);
    assert!(play(&app).game.kit.fitted.is_empty());
    assert!(play(&app).game.rover.pos.distance(at) > 0.5);
    let old = std::fs::read(dir.join("save.json")).unwrap();
    // Not saved yet, so the first is still the one to continue.
    assert_eq!(Slot::new(dir.clone()).current().unwrap().number, 1);
    games(&mut app);
    push(&mut app, A);
    settle(&mut app);
    // SAVE AND LEAVE, then LEAVE WITHOUT SAVING.
    push(&mut app, Down);
    push(&mut app, A);
    settle(&mut app);
    assert_eq!(play(&app).slot.as_ref().unwrap().number, 1);
    assert!(play(&app).game.rover.pos.distance(at) < 0.5);
    assert!(!dir.join("game-2").exists());
    assert_eq!(std::fs::read(dir.join("save.json")).unwrap(), old);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn keep_an_earlier_drive_and_continue_in_a_new_slot() {
    use crate::storage::Slot;
    use Btn::*;
    let dir = std::env::temp_dir().join(format!("tango-fork-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let mut app = driving_desk();
    app.world_mut().resource_mut::<Play>().slot = Some(Slot::new(dir.clone()));
    let (shown, push) = menu_controls();
    let pause = |app: &mut App| {
        push(app, Menu);
        for _ in 0..3 { shown(app); }
        push(app, Down); // Save
    };
    pause(&mut app);
    push(&mut app, A);
    let old = std::fs::read(dir.join("save.json")).unwrap();
    push(&mut app, B);
    for _ in 0..90 { hold(&mut app, &[KeyCode::KeyW]); }
    pause(&mut app);
    let rover = &play(&app).game.rover;
    let motion = (rover.pos, rover.vel, rover.ang);
    assert!(rover.vel.length() > 0.5);
    push(&mut app, Right);
    push(&mut app, A);
    let session = play(&app);
    assert_eq!(session.slot.as_ref().unwrap().number, 2);
    assert_eq!(Slot::new(dir.clone()).current().unwrap().number, 2);
    let rover = &session.game.rover;
    assert_eq!((rover.pos, rover.vel, rover.ang), motion);
    let copy = dir.join("game-2/save.json");
    let before = std::fs::read(&copy).unwrap();
    assert!(before != old);
    push(&mut app, B);
    assert!(!play(&app).paused);
    for _ in 0..30 { hold(&mut app, &[KeyCode::KeyW]); }
    let requested = play(&app).game.clock;
    tap(&mut app, &[KeyCode::F6]);
    // Keep driving until the game acknowledges this particular snapshot.
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while play(&app).saved != Some(requested) {
        assert!(play(&app).storage_error.is_none());
        assert!(std::time::Instant::now() < deadline, "quicksave never acknowledged");
        hold(&mut app, &[KeyCode::KeyW]);
    }
    // And a little after, however soon that was: a key counts as fresh for
    // its first frame, and a fresh key takes the menu from the controller.
    for _ in 0..3 { hold(&mut app, &[KeyCode::KeyW]); }
    assert!(play(&app).unsaved(), "driving since the snapshot still counts");
    let quick = std::fs::read(&copy).unwrap();
    assert!(quick != before);
    for _ in 0..3 { shown(&mut app); }
    pause(&mut app);
    push(&mut app, A);
    assert!(std::fs::read(copy).unwrap() != quick);
    assert!(std::fs::read(dir.join("save.json")).unwrap() == old);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn from_the_title_to_the_wheel_leaves_the_save_as_it_was() {
    use crate::storage::Slot;
    use Btn::*;
    let dir = std::env::temp_dir().join(format!("tango-title-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let mut app = driving_desk();
    {
        let mut session = app.world_mut().resource_mut::<Play>();
        session.slot = Some(Slot::new(dir.clone()));
        assert!(session.save());
        session.open_title();
    }
    let saved = play(&app).game.clock;
    let (shown, push) = menu_controls();
    // The island goes on behind it, the keys drive nothing and Escape stays.
    for _ in 0..30 { hold(&mut app, &[KeyCode::KeyW, KeyCode::KeyM]); }
    tap(&mut app, &[KeyCode::Escape]);
    assert!(play(&app).title && play(&app).panel == Panel::Menu);
    assert_eq!(play(&app).held.throttle, 0.0);
    assert!(play(&app).game.clock > saved);
    for _ in 0..3 { shown(&mut app); }
    // The first press takes hold of CONTINUE. A look at the settings and
    // back, then on with it.
    for _ in 0..4 { push(&mut app, Down); }
    push(&mut app, A);
    assert!(matches!(play(&app).page, Page::Settings));
    for _ in 0..3 { shown(&mut app); }
    push(&mut app, A);
    assert!(play(&app).settings.autosave);
    push(&mut app, B);
    for _ in 0..3 { shown(&mut app); }
    assert!(matches!(play(&app).page, Page::Top));
    push(&mut app, A);
    let session = play(&app);
    assert_eq!(session.saved, Some(saved), "picked up where it was left");
    assert!(!session.title && !session.paused && session.panel == Panel::None);
    assert!(session.cam == crate::CamMode::Chase && session.settings.autosave);
    assert!(session.game.clock - saved < 3.0);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn walk_the_menu_to_a_button_and_press_it() {
    let mut app = driving_desk();
    let (shown, push) = menu_controls();
    push(&mut app, Btn::Menu);
    assert!(play(&app).panel == Panel::Menu && play(&app).paused);
    shown(&mut app);
    // RESUME is where the hand rests to begin with.
    push(&mut app, Btn::A);
    assert!(play(&app).panel == Panel::None && !play(&app).paused);
    // SAVE is next along, and says there is nowhere to save to at this desk.
    push(&mut app, Btn::Menu);
    shown(&mut app);
    push(&mut app, Btn::Down);
    push(&mut app, Btn::A);
    assert!(play(&app).storage_error.is_some() && play(&app).panel == Panel::Menu);
}

#[test]
fn workshop_zoom_never_turns_into_throttle_on_exit() {
    let mut app = driving_desk();
    with(&mut app, 90, |_| {});
    choose(&mut app, Tool::Spanners);
    press(&mut app, Btn::A);
    press(&mut app, Btn::Y);
    assert!(matches!(play(&app).hand.angle, crate::workbench::Angle::Lid));
    let distance = play(&app).hand.camera.distance;
    with(&mut app, 8, |raw| raw.rt = 0.9);
    assert!(play(&app).hand.camera.distance < distance);
    press(&mut app, Btn::B);
    assert!(play(&app).bench.is_none());
    assert_eq!(play(&app).held.throttle, 0.0);
    with(&mut app, 2, |raw| raw.rt = 0.0);
    with(&mut app, 2, |raw| raw.rt = 0.9);
    assert!(play(&app).held.throttle > 0.5);
}

#[test]
fn move_and_remove_the_crane_then_reopen_the_spanners_without_an_arm() {
    let mut app = driving_desk();
    with(&mut app, 90, |_| {});
    choose(&mut app, Tool::Spanners);
    press(&mut app, Btn::A);
    assert_eq!(play(&app).bench, Some(0));
    while !play(&app).bench_on("kit-crane") {
        press(&mut app, Btn::Down);
    }
    app.world_mut().resource_mut::<Play>().hand.pointing = true;
    // Picked up, turned to face right and bolted down a hole further over.
    let home = play(&app).game.arm.foot.unwrap();
    press(&mut app, Btn::A);
    assert!(!play(&app).hand.pointing && play(&app).hand.part.is_some());
    press(&mut app, Btn::Rb);
    press(&mut app, Btn::Left);
    press(&mut app, Btn::A);
    let foot = play(&app).game.arm.foot.unwrap();
    assert!(play(&app).hand.part.is_none());
    assert_eq!(foot.turn, tango_core::kit::Turn::Right);
    assert_eq!((foot.x - home.x).abs() + (foot.z - home.z).abs(), 1);
    press(&mut app, Btn::Left);
    assert_eq!(play(&app).game.arm.foot, None);
    press(&mut app, Btn::B);
    press(&mut app, Btn::Y);
    assert!(!play(&app).mouse_arm);
    choose(&mut app, Tool::Spanners);
    press(&mut app, Btn::A);
    assert_eq!(play(&app).bench, Some(0));
}

#[test]
fn motor_command_on_the_workshop_board_changes_the_launch() {
    use tango_core::{gearing::Controller, loom::MotorLead};
    let launch = |fit: bool, lead: MotorLead| {
        let mut app = driving_desk();
        {
            let game = &mut app.world_mut().resource_mut::<Play>().game;
            let hall = game.world.plots.halls[0];
            game.place_rover(hall.centre, hall.yaw);
            game.stores.credit = 100;
        }
        with(&mut app, 90, |_| {});
        choose(&mut app, Tool::Spanners);
        press(&mut app, Btn::A);
        if fit {
            for _ in 0..play(&app).bench_rows() {
                if play(&app).bench_on("kit-race") { break; }
                press(&mut app, Btn::Down);
            }
            assert!(play(&app).bench_on("kit-race"));
            press(&mut app, Btn::Right);
            assert_eq!(play(&app).game.rover.spec.controller, Controller::Race);
        }
        for _ in 0..3 { press(&mut app, Btn::Y); }
        assert!(play(&app).wiring());
        // Up past the buttons across the top to the foot of the diagram.
        for _ in 0..2 { press(&mut app, Btn::Up); }
        assert!(matches!(play(&app).hand.focus, crate::workbench::LoomEnd::Motor(_)));
        match lead {
            MotorLead::Direct => press(&mut app, Btn::Left),
            MotorLead::Esc => press(&mut app, Btn::Right),
            MotorLead::Auto | MotorLead::Off => {}
        }
        assert_eq!(play(&app).game.rover.spec.loom.motor, lead);
        press(&mut app, Btn::B);
        assert!(play(&app).bench.is_none());
        with(&mut app, 12, |raw| raw.rt = 1.0);
        let speed = play(&app).game.rover.speed();
        eprintln!("Race fitted {fit}, {lead:?}, 0.2 s: {speed:.3} m/s");
        speed
    };
    let stock = launch(false, MotorLead::Auto);
    let open = launch(false, MotorLead::Esc);
    let direct = launch(true, MotorLead::Direct);
    let race = launch(true, MotorLead::Auto);
    assert!(stock > 0.1 && open.abs() < 0.05);
    assert!(race > direct * 1.1);
}

#[test]
fn a_window_rewired_on_the_controller_misreads_on_the_road() {
    use crate::workbench::{Layer, LoomEnd};
    use tango_core::sense::{Input, Sense};
    let mut app = driving_desk();
    with(&mut app, 90, |_| {});
    choose(&mut app, Tool::Spanners);
    press(&mut app, Btn::A);
    for _ in 0..3 { press(&mut app, Btn::Y); }
    press(&mut app, Btn::Rb);
    assert_eq!((play(&app).hand.layer, play(&app).hand.focus), (Layer::Signals, LoomEnd::Input(Input::Speed)));
    // Off the free pair and on to the one the motor turns.
    let spec = &play(&app).game.rover.spec;
    assert_eq!(spec.source(Input::Speed), Some(Sense::RearWheels));
    press(&mut app, Btn::Left);
    assert_eq!(play(&app).game.rover.spec.source(Input::Speed), Some(Sense::FrontWheels));
    for _ in 0..3 { press(&mut app, Btn::Down); }
    press(&mut app, Btn::Left);
    assert_eq!(play(&app).game.rover.spec.source(Input::Heat), Some(Sense::Volts));
    press(&mut app, Btn::B);
    with(&mut app, 60, |raw| raw.rt = 1.0);
    let game = &play(&app).game;
    assert!(game.rover.speed() > 0.3);
    let (shown, real) = (game.rover.reads(Input::Heat).unwrap(), game.rover.drive.temperature());
    assert!(shown > real + 40.0, "{shown} for {real}");
}

#[test]
fn fit_oversize_flotation_tyres_and_drive_out_of_the_depot() {
    use tango_core::setup::Dial;
    let mut app = driving_desk();
    with(&mut app, 90, |_| {});
    let start = play(&app).game.rover.pos;
    choose(&mut app, Tool::Spanners);
    press(&mut app, Btn::A);
    press(&mut app, Btn::Y);
    press(&mut app, Btn::Y);
    for _ in Dial::ALL.into_iter().take_while(|d| *d != Dial::Width) {
        press(&mut app, Btn::Down);
    }
    press(&mut app, Btn::Right);
    press(&mut app, Btn::Right);
    press(&mut app, Btn::Down);
    press(&mut app, Btn::Right);
    press(&mut app, Btn::Right);
    with(&mut app, 60, |_| {});
    assert!(play(&app).game.at_post());
    press(&mut app, Btn::B);
    with(&mut app, 120, |raw| raw.rt = 0.7);
    let game = &play(&app).game;
    assert!(game.rover.pos.distance(start) > 1.0);
    assert!(game.rover.spec.wheels.iter().all(|w| w.attach.x.abs() > 0.28));
    assert!(game.rover.spec.tyre_half() > 0.08);
    assert!((game.rover.spec.wheel_radius - 0.135).abs() < 1e-5);
}
