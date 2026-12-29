// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use super::*;
use crate::Page;
use crate::input::tests::{driving_desk, hold, play, readouts, tap};
use bevy_egui::egui;
use bevy::input::mouse::AccumulatedMouseMotion;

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
    assert!(play(&app).game.arm.closed && play(&app).held.throttle > 0.3);
    press(&mut app, Btn::A);
    assert!(!play(&app).game.arm.closed);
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

#[test]
fn hold_a_speed_with_the_shoulders_and_let_it_go_with_the_brake() {
    let mut app = driving_desk();
    with(&mut app, 90, |raw| raw.rt = 1.0);
    press(&mut app, Btn::Rb);
    with(&mut app, 30, |raw| raw.rt = 0.0);
    let target = |app: &App| play(app).cruise.as_ref().unwrap().display().parse::<i32>().unwrap();
    let set = target(&app);
    assert_eq!(play(&app).game.hints.held_speed, [false, true]);
    press(&mut app, Btn::Up);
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

fn dashboard_mouse(accelerate: bool) -> impl Fn(&mut App, f32, f32, bool) {
    move |app, dx, dy, down| {
        let mut buttons = app.world_mut().resource_mut::<ButtonInput<MouseButton>>();
        buttons.clear();
        if down { buttons.press(MouseButton::Left); } else { buttons.release(MouseButton::Left); }
        app.world_mut().resource_mut::<AccumulatedMouseMotion>().delta = Vec2::new(dx, dy);
        let keys = [KeyCode::ControlLeft, KeyCode::KeyW];
        hold(app, if accelerate { &keys } else { &keys[..1] });
    }
}

#[test]
fn share_the_speed_dial_between_mouse_shoulders_and_keys() {
    let mut app = driving_desk();
    let frame = readouts();
    let mouse = dashboard_mouse(false);
    frame(&app); // Initial sizing pass for the instrument panel.
    mouse(&mut app, -412., -14., true);
    mouse(&mut app, 0., 0., false);
    assert!(play(&app).cruise.is_none());
    with(&mut app, 85, |raw| raw.rt = 1.);
    with(&mut app, 1, |raw| raw.rt = 0.);
    assert!(frame(&app).iter().any(|(s, ..)| s.contains("CLICK TO HOLD")));
    mouse(&mut app, 0., 0., true);
    mouse(&mut app, 0., 0., false);
    let speed = |app: &App| play(app).cruise.as_ref().unwrap().kmh().round();
    let set = speed(&app);
    assert!(frame(&app).iter().any(|(s, ..)| s.contains("CLICK OFF")));
    mouse(&mut app, 0., 0., true);
    mouse(&mut app, 0., 19., true);
    mouse(&mut app, 0., 0., false);
    assert_eq!(speed(&app), set - 2.);
    assert_eq!(play(&app).game.hints.adjusted_speed, [true, false]);
    assert!(!play(&app).game.arm.closed);
    press(&mut app, Btn::Rb);
    assert_eq!(speed(&app), set - 1.);
    tap(&mut app, &[KeyCode::Equal]);
    assert_eq!(speed(&app), set);
    mouse(&mut app, 0., 0., true);
    mouse(&mut app, 0., 0., false);
    assert!(play(&app).cruise.is_none());

    // Braking during a drag takes priority. Finishing the stroke must
    // never switch the motor back on.
    mouse(&mut app, 0., 0., true);
    mouse(&mut app, 0., 0., false);
    assert!(play(&app).cruise.is_some());
    mouse(&mut app, 0., 0., true);
    mouse(&mut app, 0., -16., true);
    app.world_mut().resource_mut::<AccumulatedMouseMotion>().delta = Vec2::ZERO;
    with(&mut app, 2, |raw| raw.lt = 0.5);
    assert!(play(&app).cruise.is_none() && play(&app).held.throttle < 0.);
    with(&mut app, 2, |raw| raw.lt = 0.);
    mouse(&mut app, 0., -16., false);
    assert!(play(&app).cruise.is_none());
}

#[test]
fn work_the_dashboard_while_driving() {
    use tango_core::rover::DriveMode;
    let mouse = dashboard_mouse(true);

    let mut app = driving_desk();
    let frame = readouts();
    mouse(&mut app, 0., 0., true);
    assert!(frame(&app).iter().any(|(s, ..)| s.contains("BOOST")));
    mouse(&mut app, 37., 0., true);
    assert_eq!(play(&app).game.rover.drive.mode, DriveMode::Boost);
    mouse(&mut app, 0., 0., false);
    mouse(&mut app, 101., 0., true);
    mouse(&mut app, 0., 32., true);
    mouse(&mut app, 0., 0., false);
    assert!(play(&app).game.rover.tyres.soft);
    let lit = play(&app).game.lights_asked();
    mouse(&mut app, 106., -34., true);
    mouse(&mut app, 0., 0., false);
    assert_ne!(play(&app).game.lights_asked(), lit);
    let p = play(&app);
    assert!(!p.game.arm.closed && p.held.throttle > 0.9);
    assert_eq!(p.chase.orbit, Vec2::ZERO);
    // The other hand can still use the controller while the mouse rests on the lamps.
    app.world_mut().resource_mut::<AccumulatedMouseMotion>().delta = Vec2::ZERO;
    press(&mut app, Btn::A);
    assert!(play(&app).game.arm.closed);
    assert_ne!(play(&app).game.lights_asked(), lit);
    tap(&mut app, &[]);
    tap(&mut app, &[KeyCode::KeyH, KeyCode::KeyB]);
    assert_eq!(play(&app).game.lights_asked(), lit);
    assert!(!play(&app).game.rover.tyres.soft);
    press(&mut app, Btn::Down);
    assert_eq!(play(&app).game.rover.drive.mode, DriveMode::Normal);
    assert!(play(&app).dashboard.is_none());
}

#[test]
fn the_switch_row_throws_what_the_rover_has() {
    let mut app = driving_desk();
    press(&mut app, Btn::Up);
    assert_eq!(play(&app).game.rover.drive.mode, tango_core::rover::DriveMode::Boost);
    press(&mut app, Btn::Up);
    assert_eq!(play(&app).game.rover.drive.mode, tango_core::rover::DriveMode::Boost, "it is already as far as it goes");
    press(&mut app, Btn::Right);
    assert_eq!(play(&app).pad.switch, Switch::Tyres);
    press(&mut app, Btn::Down);
    assert!(play(&app).game.rover.tyres.soft);
    press(&mut app, Btn::Down);
    assert!(play(&app).game.rover.tyres.soft);
    // Something new on the rover is on the row, and works from it.
    assert!(!row(play(&app)).contains(&Switch::Winch));
    app.world_mut().resource_mut::<Play>().game.fit(tango_core::kit::Fitting::Winch);
    for _ in 0..3 {
        press(&mut app, Btn::Right);
    }
    assert_eq!(play(&app).pad.switch, Switch::Winch);
    press(&mut app, Btn::Up);
    assert!(!play(&app).game.winch.stowed());
    // On its side there is one thing to do, and the D-pad is already on it.
    let mut session = app.world_mut().resource_mut::<Play>();
    let rover = &mut session.game.rover;
    rover.rot = Quat::from_rotation_z(1.5) * rover.rot;
    app.update();
    assert_eq!(play(&app).pad.switch, Switch::Right);
    with(&mut app, 2, |raw| raw.set(Btn::Up, true));
    assert!(play(&app).held.right);
}

#[test]
fn time_passes_without_a_button_held_until_a_hand_goes_back_on() {
    let mut app = driving_desk();
    for _ in 0..90 {
        app.update();
    }
    app.world_mut().resource_mut::<Play>().pad.switch = Switch::Time;
    press(&mut app, Btn::Up);
    with(&mut app, 30, |_| {});
    assert_eq!(play(&app).rate, 10);
    with(&mut app, 2, |raw| raw.rt = 0.6);
    assert_eq!(play(&app).rate, 1);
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
    press(&mut app, Btn::A);
    assert!(play(&app).pin.is_some());
    press(&mut app, Btn::B);
    assert!(play(&app).panel == Panel::None);
}

#[test]
fn hints_name_what_is_in_the_players_hands() {
    let mut app = driving_desk();
    let frame = readouts();
    tap(&mut app, &[]);
    frame(&app);
    let words = |app: &App| frame(app).into_iter().map(|(s, ..)| s).collect::<Vec<_>>();
    assert!(words(&app).contains(&"MOUSE".to_string()));
    with(&mut app, 2, |raw| raw.rt = 0.3);
    let pad = words(&app);
    assert!(pad.contains(&"RT".to_string()) && !pad.contains(&"MOUSE".to_string()), "{pad:?}");
    with(&mut app, 2, |raw| raw.family = Family::Sony);
    assert!(words(&app).contains(&"R2".to_string()));
    with(&mut app, 1, |raw| raw.rt = 0.0);
    tap(&mut app, &[KeyCode::KeyA]);
    assert!(!words(&app).contains(&"R2".to_string()));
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
            if matches!(session.panel, Panel::Menu | Panel::Log) {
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
    tap(&mut app, &[KeyCode::F6]);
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
fn wait_to_a_chosen_time_and_take_the_wheel_early() {
    use Btn::*;
    let mut app = driving_desk();
    let (shown, push) = menu_controls();
    for _ in 0..90 { app.update(); }
    let start = |app: &mut App| {
        push(app, Menu);
        for _ in 0..3 { shown(app); }
        for _ in 0..2 { push(app, Down); }
        push(app, A);
        for _ in 0..3 { shown(app); }
        assert!(matches!(play(app).page, Page::Wait(15)));
        push(app, Right);
        push(app, A);
        assert!(matches!(play(app).page, Page::Wait(10)));
        push(app, Down);
        push(app, A);
        play(app).wait_until.expect("waiting with the menu closed")
    };
    let end = start(&mut app);
    assert_eq!(end % 300.0, 0.0);
    let at = play(&app).game.rover.pos;
    for _ in 0..100 {
        if play(&app).wait_until.is_none() { break; }
        app.update();
    }
    assert!(play(&app).wait_until.is_none());
    assert!((0.0..1.0).contains(&(play(&app).game.clock - end)));
    assert!(play(&app).game.rover.pos.distance(at) < 0.3);
    start(&mut app);
    let before = play(&app).game.clock;
    tap(&mut app, &[KeyCode::KeyW]);
    assert!(play(&app).wait_until.is_none());
    assert!(play(&app).game.clock - before < 1.0);
    assert!(play(&app).held.throttle > 0.5);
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

    // The logbook goes from pin to pin, past the bottom of what is in view.
    app.world_mut().resource_mut::<Play>().game.found.fill(Some(1.0));
    app.world_mut().resource_mut::<Play>().paused = false;
    app.world_mut().resource_mut::<Play>().panel = Panel::Log;
    for _ in 0..3 {
        shown(&mut app);
    }
    for _ in 0..8 {
        push(&mut app, Btn::Down);
        for _ in 0..20 {
            shown(&mut app);
        }
    }
    push(&mut app, Btn::A);
    assert!(play(&app).panel == Panel::Map, "a pin was pressed");
    let first = tango_core::island::JETTY_CRADLE;
    assert!(play(&app).pin.is_some_and(|p| p != first), "and not the first one");
}

#[test]
fn workshop_zoom_never_turns_into_throttle_on_exit() {
    let mut app = driving_desk();
    with(&mut app, 90, |_| {});
    app.world_mut().resource_mut::<Play>().pad.switch = Switch::Spanners;
    press(&mut app, Btn::Up);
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
    app.world_mut().resource_mut::<Play>().pad.switch = Switch::Spanners;
    press(&mut app, Btn::Up);
    assert_eq!(play(&app).bench, Some(0));
    for _ in tango_core::setup::Dial::ALL {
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
    assert!(!play(&app).mouse_arm && play(&app).assist.is_none());
    press(&mut app, Btn::Up);
    assert_eq!(play(&app).bench, Some(0));
}

#[test]
fn fit_flotation_tyres_and_drive_out_of_the_depot() {
    use tango_core::setup::Dial;
    let mut app = driving_desk();
    with(&mut app, 90, |_| {});
    let start = play(&app).game.rover.pos;
    app.world_mut().resource_mut::<Play>().pad.switch = Switch::Spanners;
    press(&mut app, Btn::Up);
    for _ in Dial::ALL.into_iter().take_while(|d| *d != Dial::Width) {
        press(&mut app, Btn::Down);
    }
    press(&mut app, Btn::Right);
    press(&mut app, Btn::Right);
    press(&mut app, Btn::B);
    with(&mut app, 120, |raw| raw.rt = 0.7);
    let game = &play(&app).game;
    assert!(game.rover.pos.distance(start) > 1.0);
    assert!(game.rover.spec.wheels.iter().all(|w| w.attach.x.abs() > 0.28));
    assert!(game.rover.spec.tyre_half() > 0.08);
}
