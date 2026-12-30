// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The game worked from the keyboard and mouse, as a player would.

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

/// Parked on land, or on the deck of the ferry as it sails.
fn standing(aboard: bool) -> App {
    let mut app = driving_desk();
    if aboard {
        let game = &mut app.world_mut().resource_mut::<Play>().game;
        game.clock = 5.0 * 86_400.0 + 6.5 * 3600.0;
        game.sail();
        game.place_rover(game.world.deck.as_ref().unwrap().centre(), std::f32::consts::FRAC_PI_2);
    }
    for _ in 0..90 { app.update(); }
    app
}

#[test]
fn hold_tab_to_pass_time_on_land_and_aboard() {
    for aboard in [false, true] {
        let mut app = standing(aboard);
        let start = play(&app).game.clock;
        for _ in 0..120 { hold(&mut app, &[KeyCode::Tab]); }
        let game = &play(&app).game;
        assert!(game.clock - start > 1800.0, "aboard={aboard}, elapsed={}", game.clock - start);
        assert_eq!(game.on_ferry(), aboard);
        assert!(game.parked());
        // Let go, it is over, and nothing opens.
        tap(&mut app, &[]);
        tap(&mut app, &[]);
        assert!(play(&app).wait.going.is_none() && !play(&app).osd.open);
        let start = play(&app).game.clock;
        for _ in 0..30 { app.update(); }
        assert!((play(&app).game.clock - start - 15.0).abs() < 1.0);
        tap(&mut app, &[KeyCode::KeyW]);
        assert!(play(&app).held.throttle > 0.5);
    }
}

#[test]
fn a_tap_of_tab_chooses_a_time_and_another_goes_to_it() {
    for aboard in [false, true] {
        let mut app = standing(aboard);
        let at = play(&app).game.rover.pos;
        tap(&mut app, &[KeyCode::Tab]);
        tap(&mut app, &[]);
        assert!(play(&app).osd.open && play(&app).osd.at == crate::osd::Tool::Time);
        let until = if aboard {
            // It comes up at the landing by itself.
            let (at, lands) = play(&app).game.ferry_due().unwrap();
            assert!(lands && (crate::waiting::target(play(&app)) - at).abs() < 1.0);
            at
        } else {
            // From one thing that happens to the next, and by half hours.
            let first = crate::waiting::target(play(&app));
            tap(&mut app, &[KeyCode::ArrowRight]);
            assert!(crate::waiting::target(play(&app)) > first);
            tap(&mut app, &[KeyCode::ArrowUp]);
            tap(&mut app, &[KeyCode::ArrowRight]);
            let until = crate::waiting::target(play(&app));
            assert_eq!(until % 1800.0, 0.0);
            until
        };
        let start = play(&app).game.clock;
        tap(&mut app, &[KeyCode::Tab]);
        tap(&mut app, &[]);
        assert!(play(&app).wait.set() && !play(&app).osd.open);
        let (mut frames, mut calls) = (0, 0);
        while play(&app).game.clock < until {
            if play(&app).wait.going.is_none() {
                // Somebody came over. The same again waits on regardless.
                calls += 1;
                let (text, _) = play(&app).banner.clone().unwrap();
                assert!(text.ends_with("WANTS YOU") && calls < 4, "{text}");
                crate::waiting::begin(&mut app.world_mut().resource_mut::<Play>(), Some(until));
            }
            app.update();
            frames += 1;
            assert!(frames < 1200);
        }
        let game = &play(&app).game;
        assert!((game.clock - until).abs() < 2.0, "aboard={aboard}: {} from {until}, {:?}", game.clock - until, play(&app).banner);
        assert!(frames as f64 / 60.0 < 4.0 + 2.0 * calls as f64 + (until - start) / 3600.0, "aboard={aboard}: {frames} frames for {} s", until - start);
        assert_eq!(game.on_ferry(), aboard);
        // The banner and the clock agree.
        assert!(game.clock >= until);
        if aboard {
            assert!(play(&app).banner.as_ref().unwrap().0.ends_with("FERRY LANDS"));
        } else {
            assert!(game.rover.pos.distance(at) < 0.05);
        }
    }
}

#[test]
fn any_control_stops_a_set_wait_and_does_nothing_else() {
    let mut app = standing(false);
    for stop in [KeyCode::Tab, KeyCode::Enter] {
        tap(&mut app, &[KeyCode::Tab]);
        tap(&mut app, &[]);
        tap(&mut app, &[KeyCode::Tab]);
        tap(&mut app, &[]);
        for _ in 0..20 { app.update(); }
        assert!(play(&app).wait.set(), "{stop:?}");
        for _ in 0..3 { hold(&mut app, &[stop]); }
        tap(&mut app, &[]);
        tap(&mut app, &[]);
        assert!(play(&app).wait.going.is_none() && !play(&app).osd.open, "{stop:?}");
    }
}

#[test]
fn the_camera_keeps_its_place_on_the_deck_while_time_goes_by() {
    let mut app = standing(true);
    app.init_resource::<crate::focus::Focus>();
    app.world_mut().spawn((Transform::default(), Projection::default(), crate::MainCam));
    app.add_systems(Update, crate::camera::place.in_set(crate::Stage::Camera));
    app.configure_sets(Update, crate::Stage::Simulate.before(crate::Stage::Camera));
    // Of the lens itself, against the rover as it is drawn.
    let place = |app: &mut App| {
        let (rover, turn) = play(app).game.shown_rover();
        let lens = *app.world_mut().query_filtered::<&Transform, With<crate::MainCam>>().single(app.world()).unwrap();
        turn.inverse() * (lens.translation - rover)
    };
    for _ in 0..60 { app.update(); }
    let (was, sailed) = (place(&mut app), play(&app).game.rover.pos);
    for _ in 0..120 {
        hold(&mut app, &[KeyCode::Tab]);
        let now = place(&mut app);
        assert!(now.distance(was) < 0.1, "the view slid {} m along the deck", now.distance(was));
    }
    assert!(play(&app).game.rover.pos.distance(sailed) > 50.0);
    // Looked at from somewhere else, that view does not go with the ferry.
    tap(&mut app, &[]);
    app.world_mut().resource_mut::<Play>().cam = CamMode::Free;
    for _ in 0..120 { app.update(); }
    for _ in 0..60 {
        hold(&mut app, &[KeyCode::Tab]);
        assert!(!app.world().resource::<crate::focus::Focus>().waiting());
    }
}

#[test]
fn quicksave_and_resume_mid_turn_follow_the_uninterrupted_drive() {
    use KeyCode::*;
    let dir = std::env::temp_dir().join(format!("tango-turn-{}", std::process::id()));
    let mut app = driving_desk();
    app.world_mut().resource_mut::<Play>().slot = Some(crate::storage::Slot::new(dir.clone()));
    let motion = |app: &App| {
        let r = &play(app).game.rover;
        (r.pos, r.vel, r.rot, r.ang, r.steer, r.wheels.iter().map(|w| (w.spin, w.compression)).collect::<Vec<_>>())
    };
    let drive = |app: &mut App, key: Option<KeyCode>| {
        let mut frames = Vec::new();
        let mut keys = vec![KeyW, KeyD];
        keys.extend(key);
        tap(app, &keys);
        assert!(play(app).storage_error.is_none());
        frames.push(motion(app));
        for _ in 0..29 {
            hold(app, &[KeyW, KeyD]);
            frames.push(motion(app));
        }
        frames
    };
    let approach = |app: &mut App| {
        // Frames that straddle physics steps also exercise the saved time remainder.
        app.world_mut().resource_mut::<Play>().fixed_dt = Some(1.0 / 73.0);
        for _ in 0..75 {
            hold(app, &[KeyW]);
        }
        for _ in 0..10 {
            hold(app, &[KeyW, KeyD]);
        }
        let r = &play(app).game.rover;
        assert!(r.vel.length() > 1.0 && r.steer.abs() > 0.05);
    };
    let mut uninterrupted = driving_desk();
    approach(&mut uninterrupted);
    let expected = drive(&mut uninterrupted, None);
    approach(&mut app);
    let saved = drive(&mut app, Some(F6));
    for _ in 0..20 {
        tap(&mut app, &[KeyS, KeyA]);
    }
    let resumed = drive(&mut app, Some(F9));
    std::fs::remove_dir_all(dir).unwrap();
    for (frame, expected) in expected.iter().enumerate() {
        assert_eq!(&saved[frame], expected, "saving, frame {frame}");
        assert_eq!(&resumed[frame], expected, "resuming, frame {frame}");
    }
}

#[test]
fn slow_storage_does_not_drive_ahead_between_frames() {
    use KeyCode::*;
    use std::time::Duration;
    let dir = std::env::temp_dir().join(format!("tango-stall-{}", std::process::id()));
    let mut app = driving_desk();
    let mut session = app.world_mut().resource_mut::<Play>();
    session.fixed_dt = None;
    session.slot = Some(crate::storage::Slot::new(dir.clone()));
    let frame = |app: &mut App, keys: &[KeyCode], slow| {
        let dt = if slow { 0.25 } else { 1.0 / 60.0 };
        app.world_mut().resource_mut::<Time>().advance_by(Duration::from_secs_f32(dt));
        hold(app, keys);
        let r = &play(app).game.rover;
        (r.pos, r.vel, r.ang)
    };
    for _ in 0..110 {
        frame(&mut app, &[KeyW], false);
    }
    assert!(play(&app).game.rover.speed() > 1.0);
    frame(&mut app, &[KeyW, KeyD, F6], false);
    assert!(play(&app).storage_error.is_none());
    let saved = frame(&mut app, &[KeyW, KeyD], true);
    let later = frame(&mut app, &[KeyW, KeyD], false);
    frame(&mut app, &[KeyW, KeyD, F9], false);
    assert!(play(&app).storage_error.is_none());
    let ordinary = frame(&mut app, &[KeyW, KeyD], false);
    // Pipelined rendering can report the long frame one update later.
    let loaded = frame(&mut app, &[KeyW, KeyD], true);
    std::fs::remove_dir_all(dir).unwrap();
    assert_eq!(saved, ordinary);
    assert_eq!(loaded, later);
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
    app.init_resource::<crate::focus::Focus>()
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
fn the_open_map_has_the_driving_keys_and_the_wheel() {
    let mut app = driving_desk();
    tap(&mut app, &[KeyCode::KeyM]);
    hold(&mut app, &[KeyCode::KeyW, KeyCode::KeyD]);
    let p = play(&app);
    assert!(p.chart.push.x > 0.0 && p.chart.push.y < 0.0, "north and east: {:?}", p.chart.push);
    assert_eq!((p.held.throttle, p.held.steer), (0.0, 0.0), "nobody drives behind the map");
    tap(&mut app, &[]);
    let distance = play(&app).chase.distance;
    // Fingers spread to twice as far apart make it twice as large.
    app.world_mut().write_message(PinchGesture(1.0));
    app.update();
    assert!((play(&app).chart.zoom - 1.0).abs() < 1e-4);
    app.world_mut().write_message(MouseWheel { unit: MouseScrollUnit::Line, x: 0.0, y: -1.0, window: Entity::PLACEHOLDER });
    app.update();
    assert!((0.5..0.9).contains(&play(&app).chart.zoom));
    assert_eq!(play(&app).chase.distance, distance);
    // Closed again, the wheel is the camera's and leaves the map alone.
    tap(&mut app, &[KeyCode::KeyM]);
    let zoom = play(&app).chart.zoom;
    app.world_mut().write_message(PinchGesture(0.2));
    app.update();
    assert_eq!(play(&app).chart.zoom, zoom);
}

#[test]
fn trackpad_zoom_is_fine_reversible_and_stays_out_of_menus() {
    let mut app = driving_desk();
    app.init_resource::<crate::focus::Focus>()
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
fn manual_crane_follows_a_correction_during_a_fast_sweep() {
    let mut app = driving_desk();
    tap(&mut app, &[KeyCode::Digit1]);
    let stroke = |app: &mut App, x, y, frames| {
        app.world_mut().resource_mut::<AccumulatedMouseMotion>().delta = Vec2::new(x, y);
        for _ in 0..frames {
            app.update();
        }
        let arm = &play(app).game.arm;
        Vec2::new(arm.swing, arm.elev)
    };
    let start = stroke(&mut app, 0., 0., 1);
    let sweep = stroke(&mut app, 32., -14., 10);
    // Reverse both joints at speed. They need time to stop.
    let braking = stroke(&mut app, -10., 6., 9);
    let corrected = stroke(&mut app, -10., 6., 5);
    let rest = stroke(&mut app, 0., 0., 25);
    stroke(&mut app, 5., -3., 1);
    let end = stroke(&mut app, 0., 0., 12);
    assert!(sweep.cmpgt(start + Vec2::splat(0.15)).all());
    assert!(braking.cmpgt(sweep).all());
    assert!(corrected.cmplt(braking - Vec2::splat(0.03)).all());
    assert!(rest.cmplt(sweep).all());
    assert!((end - rest).distance(Vec2::new(0.020, 0.012)) < 0.001);
}

#[test]
fn crane_key_goes_between_chompy_and_by_hand_while_driving() {
    use KeyCode::*;
    let mut app = driving_desk();
    for by_hand in [true, false, true, false] {
        tap(&mut app, &[KeyW, KeyQ]);
        let p = play(&app);
        assert_eq!((p.mouse_arm, p.chomping()), (by_hand, !by_hand));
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
    assert!(frame(&app).iter().any(|(s, ..)| s == "[SHIFT] hold throttle"));
    tap(&mut app, &[ShiftLeft]);
    let target = play(&app).game.rover.speed();
    tap(&mut app, &[Minus]);
    for i in 0..240 {
        tap(&mut app, if i < 12 { &[KeyA] } else { &[] });
        let rover = &play(&app).game.rover;
        assert!((rover.speed() - target).abs() < 0.3, "{:.2} m/s for {target:.2} after {i} frames, at {}", rover.speed(), rover.pos);
    }
    assert!(frame(&app).iter().any(|(s, ..)| s.contains("W/S")));
    tap(&mut app, &[KeyV]);
    assert!(play(&app).cruise.is_some());
    tap(&mut app, &[Space]);
    assert!(play(&app).cruise.is_none());
    assert!(play(&app).held.handbrake);
}

#[test]
fn throttle_hold_keeps_driving_until_a_deliberate_speed_capture_or_resume() {
    use KeyCode::*;
    let mut app = driving_desk();
    let frame = readouts();
    frame(&app);
    for _ in 0..42 { hold(&mut app, &[KeyW]); }
    tap(&mut app, &[ShiftLeft]);
    // It holds what its own wheel sensor says, slip and all.
    let speed = |app: &App| super::cruise_reads(&play(app).game.rover).unwrap();
    let start = speed(&app);
    let clock = play(&app).game.clock;
    let window = app.world_mut().spawn((Window::default(), PrimaryWindow)).id();
    hold(&mut app, &[KeyA]);
    app.world_mut().get_mut::<Window>(window).unwrap().focused = false;
    for _ in 0..30 { tap(&mut app, &[]); }
    assert_eq!(play(&app).held.steer, 0.0);
    assert_eq!(play(&app).held.throttle, 1.0);
    assert!(play(&app).game.clock > clock && speed(&app) > start);
    app.world_mut().get_mut::<Window>(window).unwrap().focused = true;
    assert!(frame(&app).iter().any(|(s, ..)| s == "100%"));
    tap(&mut app, &[KeyP]);
    let paused = play(&app).game.clock;
    for _ in 0..10 { tap(&mut app, &[]); }
    assert_eq!(play(&app).game.clock, paused);
    tap(&mut app, &[KeyP]);
    let captured = speed(&app);
    for _ in 0..40 { hold(&mut app, &[KeyS]); }
    assert_eq!(play(&app).last_speed, Some(captured));
    assert!(frame(&app).iter().any(|(s, ..)| s == "SET"));
    tap(&mut app, &[]);
    for _ in 0..4 { tap(&mut app, &[Equal]); }
    let high = play(&app).last_speed.unwrap();
    tap(&mut app, &[ShiftLeft]);
    assert!(play(&app).cruise.is_none());
    tap(&mut app, &[ShiftLeft]);
    assert_eq!(play(&app).held.throttle, 0.0);
    assert!(frame(&app).iter().any(|(s, ..)| s.contains("resume") && s.contains("km/h")));
    tap(&mut app, &[KeyW]);
    assert_eq!(play(&app).cruise.as_ref().unwrap().target, Some(high));
    tap(&mut app, &[Space]);
    tap(&mut app, &[ShiftLeft]);
    let lower = speed(&app);
    assert!(lower < high);
    tap(&mut app, &[Minus]);
    assert_eq!(play(&app).last_speed, Some(lower));
    tap(&mut app, &[ShiftLeft]);
    for _ in 0..20 { hold(&mut app, &[KeyW]); }
    tap(&mut app, &[ShiftLeft]);
    let faster = speed(&app);
    assert!(faster > lower);
    tap(&mut app, &[Equal]);
    assert_eq!(play(&app).last_speed, Some(faster));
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
    tap(&mut app, &[Minus]);
    let initial = play(&app).cruise.as_ref().unwrap().kmh().unwrap();
    for target in [initial, initial.round() - 1.0] {
        if target < initial { tap(&mut app, &[KeyS]); }
        for _ in 0..150 { tap(&mut app, &[]); }
        let rover = &play(&app).game.rover;
        assert!((rover.speed() * 3.6 - target).abs() < 0.2, "{} at {target} km/h", rover.speed() * 3.6);
        assert!(rover.brake_lights());
    }
}

#[test]
fn hold_speed_setting_through_a_climb_in_crawl() {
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
    tap(&mut app, &[Minus]);
    let road = play(&app).cruise.as_ref().unwrap().kmh().unwrap();
    assert!(road > 7.0);
    // One up from the road gear is Boost.
    tap(&mut app, &[KeyY]);
    let boost = play(&app).cruise.as_ref().unwrap().kmh().unwrap();
    assert_eq!(boost, road);
    for _ in 0..150 { tap(&mut app, &[]); }
    let speed = |app: &App| play(app).game.rover.speed() * 3.6;
    assert!((speed(&app) - boost).abs() < 0.25, "{} from {boost}", speed(&app));
    // And round to the bottom.
    tap(&mut app, &[KeyY, Minus]);
    let setting = play(&app).cruise.as_ref().unwrap().kmh().unwrap();
    assert!((boost - setting - 0.1).abs() < 0.051);
    for _ in 0..150 { tap(&mut app, &[]); }
    assert!((1.2..2.2).contains(&speed(&app)), "{}", speed(&app));
    assert_eq!(play(&app).cruise.as_ref().unwrap().kmh().unwrap(), setting);
    tap(&mut app, &[Equal]);
    tap(&mut app, &[KeyY]);
    for _ in 0..150 { tap(&mut app, &[]); }
    assert!((speed(&app) - road).abs() < 0.25, "{}", speed(&app));
    tap(&mut app, &[Space]);
    assert!(play(&app).cruise.is_none());
}

#[test]
fn adjust_speed_by_mouse_in_crawl() {
    use KeyCode::*;
    let mut app = driving_desk();
    tap(&mut app, &[KeyY]);
    tap(&mut app, &[KeyY]);
    for _ in 0..90 { hold(&mut app, &[KeyW]); }
    tap(&mut app, &[ShiftLeft]);
    tap(&mut app, &[Minus]);
    let target = |app: &App| play(app).cruise.as_ref().unwrap().kmh().unwrap();
    let initial = target(&app);
    let frame = readouts();
    frame(&app);
    assert!(frame(&app).iter().any(|(s, ..)| s.contains("W/S")));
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
    tap(&mut app, &[Minus]);
    let initial = (play(&app).cruise.as_ref().unwrap().kmh().unwrap()).round() as i32;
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
    assert!(!frame(&app).iter().any(|(s, ..)| s.contains("hold throttle")));
    tap(&mut app, &[ShiftLeft]);
    assert!(play(&app).cruise.is_some());
    assert!(!frame(&app).iter().any(|(s, ..)| s.contains("W/S")));
}

#[test]
fn hold_speed_through_a_map_check_and_pause_then_trim_with_drive_keys() {
    use KeyCode::*;
    let mut app = driving_desk();
    for _ in 0..60 { hold(&mut app, &[KeyW]); }
    hold(&mut app, &[ShiftLeft]);
    app.world_mut().resource_mut::<ButtonInput<KeyCode>>().release(ShiftLeft);
    app.update();
    hold(&mut app, &[Minus]);
    let setting = |app: &App| play(app).cruise.as_ref().unwrap().kmh().unwrap();
    let start = setting(&app);
    for _ in 0..45 { hold(&mut app, &[KeyW]); }
    assert_eq!(setting(&app), start);
    tap(&mut app, &[]);
    for key in [KeyM, Escape, KeyP] {
        tap(&mut app, &[key]);
        let position = play(&app).game.rover.pos;
        for _ in 0..60 { hold(&mut app, &[KeyS]); }
        assert_eq!(play(&app).game.rover.pos, position);
        tap(&mut app, &[key]);
        assert_eq!(setting(&app), start);
        assert!((play(&app).game.rover.speed() * 3.6 - start).abs() < 0.6);
    }
    let window = app.world_mut().spawn((Window::default(), PrimaryWindow)).id();
    app.world_mut().get_mut::<Window>(window).unwrap().focused = false;
    let before = play(&app).game.rover.pos;
    let clock = play(&app).game.clock;
    for _ in 0..60 { tap(&mut app, &[]); }
    assert!(play(&app).game.clock > clock);
    assert!(play(&app).game.rover.pos.distance(before) > 1.0);
    assert_eq!(setting(&app), start);
    assert!((play(&app).game.rover.speed() * 3.6 - start).abs() < 0.6);
    app.world_mut().get_mut::<Window>(window).unwrap().focused = true;
    for _ in 0..120 { tap(&mut app, &[]); }
    assert_eq!(setting(&app), start);
    assert!((play(&app).game.rover.speed() * 3.6 - start).abs() < 0.6);
    tap(&mut app, &[KeyS]);
    assert_eq!(setting(&app).round(), start.round() - 1.0);
    assert_eq!(play(&app).game.hints.adjusted_speed, [true, false]);
    tap(&mut app, &[Equal]);
    tap(&mut app, &[KeyW]);
    assert_eq!(setting(&app).round(), start.round() + 1.0);
    for _ in 0..38 { hold(&mut app, &[KeyS]); }
    assert_eq!(setting(&app).round(), start.round() - 2.0);
    tap(&mut app, &[]);
    // Watch it settle on the clear stretch before the first obstacle.
    for _ in 0..60 { tap(&mut app, &[]); }
    assert!((play(&app).game.rover.speed() * 3.6 - setting(&app)).abs() < 0.5);
}

#[test]
fn hold_speed_releases_when_leaving_the_controls() {
    use KeyCode::*;
    let mut app = driving_desk();
    tap(&mut app, &[ShiftRight]);
    assert!(play(&app).cruise.is_none());
    for _ in 0..60 {
        hold(&mut app, &[KeyW]);
    }
    for key in [ShiftRight, KeyC, KeyN, Space] {
        tap(&mut app, &[ShiftLeft]);
        assert!(play(&app).cruise.is_some());
        tap(&mut app, &[key]);
        assert!(play(&app).cruise.is_none());
        if matches!(key, KeyC | KeyN) {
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
    tap(&mut app, &[Minus]);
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
    let move_by = |app: &mut App, x| {
        app.world_mut().resource_mut::<AccumulatedMouseMotion>().delta = Vec2::X * x;
    };
    let arm = play(&app).game.arm.want_swing;
    for _ in 0..45 { hold(&mut app, &[KeyW]); }
    move_by(&mut app, 200.0);
    hold(&mut app, &[KeyW]);
    assert_eq!(play(&app).game.arm.want_swing, arm);
    assert!((play(&app).chase.orbit.x - 1.0).abs() < 0.01);
    move_by(&mut app, 0.0);
    for _ in 0..30 { hold(&mut app, &[KeyW]); }
    assert!(play(&app).chase.held);
    for _ in 0..90 { hold(&mut app, &[KeyW]); }
    assert!(!play(&app).chase.held);
    move_by(&mut app, -40.0);
    tap(&mut app, &[Digit1]);
    let swung = play(&app).game.arm.want_swing;
    assert!((swung - arm + 0.16).abs() < 0.01);
    move_by(&mut app, -100.0);
    tap(&mut app, &[AltLeft]);
    assert_eq!(play(&app).game.arm.want_swing, swung);
    tap(&mut app, &[Digit1]);
    tap(&mut app, &[KeyV]);
    tap(&mut app, &[]);
    // Let go of, the arm is Chompy's again, and the mouse only looks.
    assert!((play(&app).game.arm.want_swing - arm).abs() < 0.01);
    let mut p = app.world_mut().resource_mut::<Play>();
    let body = p.game.rover.rot;
    let (view, _) = p.mount.view(body, 0.016);
    assert!((body.inverse() * view * Vec3::NEG_Z).x < -0.25);
}

#[test]
fn readings_stay_put_as_messages_come_and_go() {
    use KeyCode::*;
    let mut app = driving_desk();
    let frame = readouts();
    // egui measures new areas on their first pass.
    tap(&mut app, &[]);
    frame(&app);
    let mut baseline = None;
    for keys in [&[][..], &[Backspace], &[]] {
        tap(&mut app, keys);
        let labels = frame(&app);
        let (_, pos, clip) = labels.iter().find(|(s, ..)| s == "km/h").unwrap();
        assert!(clip.contains(*pos));
        assert_eq!(*pos, *baseline.get_or_insert(*pos));
        assert_eq!(labels.iter().any(|(s, ..)| s.starts_with("TOW  ")), keys.contains(&Backspace));
    }
}

#[test]
fn take_hold_of_a_road_post_by_hand_then_haul_and_push() {
    use tango_core::world::Look;
    let mut app = driving_desk();
    let world = play(&app).game.world.clone();
    let post = world.obstacles.iter().find(|o| o.look == Look::Post && world.normal(o.centre.x, o.centre.z - 0.8).y > 0.97).unwrap();
    let foot = post.centre.xz() + Vec2::Y * (0.62 + play(&app).game.rover.spec.body_half.z);
    app.world_mut().resource_mut::<Play>().game.place_rover(foot, 0.0);
    for _ in 0..60 { app.update(); }
    tap(&mut app, &[KeyCode::KeyQ]);
    // Lower the claw with the mouse while extending to the near face of the post.
    for _ in 0..47 {
        app.world_mut().resource_mut::<AccumulatedMouseMotion>().delta = Vec2::Y * 2.85;
        tap(&mut app, &[KeyCode::KeyR]);
    }
    app.world_mut().resource_mut::<AccumulatedMouseMotion>().delta = Vec2::ZERO;
    for _ in 0..20 { app.update(); }
    let start = play(&app).game.rover.pos.z;
    app.world_mut().resource_mut::<ButtonInput<MouseButton>>().press(MouseButton::Left);
    app.update();
    app.world_mut().resource_mut::<ButtonInput<MouseButton>>().reset_all();
    assert_eq!(play(&app).game.arm.bite.unwrap().hold, None);
    for _ in 0..100 { hold(&mut app, &[KeyCode::KeyF]); }
    let hauled = play(&app).game.rover.pos.z;
    assert!(start - hauled > 0.2, "hauled {} m", start - hauled);
    tap(&mut app, &[]);
    for _ in 0..80 { hold(&mut app, &[KeyCode::KeyR]); }
    assert!(play(&app).game.rover.pos.z - hauled > 0.15);
    app.world_mut().resource_mut::<ButtonInput<MouseButton>>().press(MouseButton::Right);
    app.update();
    assert!(play(&app).game.arm.bite.is_none());
}

#[test]
fn middle_click_frames_the_claw_without_moving_it_and_driving_restores_the_view() {
    let mut app = desk();
    let grip = play(&app).game.arm.grip_local();
    app.world_mut().resource_mut::<ButtonInput<MouseButton>>().press(MouseButton::Middle);
    app.update();
    assert_eq!(play(&app).game.arm.grip_local(), grip);
    assert!(!play(&app).mouse_arm);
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
fn cinema_tango_takes_the_hands_off_the_rover_and_gives_them_back() {
    let mut app = driving_desk();
    app.init_resource::<crate::focus::Focus>()
        .configure_sets(Update, crate::Stage::Camera.after(crate::Stage::Simulate));
    crate::camera::plugin(&mut app);
    tap(&mut app, &[KeyCode::KeyN]);
    assert_eq!(play(&app).cam, CamMode::Cinema);
    // The driving keys choose who to watch instead.
    hold(&mut app, &[KeyCode::KeyD]);
    assert_eq!(play(&app).held.steer, 0.0);
    assert!(play(&app).cinema.as_ref().is_some_and(|cinema| cinema.pinned));
    for _ in 0..tango_core::cinema::channels(&play(&app).game).len() {
        if matches!(play(&app).cinema.as_ref().unwrap().subject, tango_core::cinema::Subject::Person(_)) { break; }
        tap(&mut app, &[KeyCode::KeyD]);
    }
    tap(&mut app, &[KeyCode::KeyP]);
    assert!(play(&app).paused);
    tap(&mut app, &[KeyCode::KeyI]);
    assert!(matches!(play(&app).look, Some(tango_core::inspect::Subject::Person(_))), "{:?}", play(&app).look);
    tap(&mut app, &[KeyCode::KeyI]);
    assert!(play(&app).look.is_none());
    tap(&mut app, &[KeyCode::KeyP]);
    tap(&mut app, &[KeyCode::KeyV]);
    assert_eq!(play(&app).cam, CamMode::Chase);
    hold(&mut app, &[KeyCode::KeyD]);
    assert_eq!(play(&app).held.steer, 1.0);
}

/// Open the menu at its keys and ask for a control to be moved.
fn ask_for_a_key(app: &mut App, control: KeyCode) {
    tap(app, &[KeyCode::Escape]);
    let mut play = app.world_mut().resource_mut::<Play>();
    assert_eq!(play.panel, Panel::Menu);
    play.page = Page::Controls(Some(control));
}

#[test]
fn move_controls_to_other_keys_from_the_menu_and_drive_with_them() {
    use KeyCode::*;
    let mut app = driving_desk();
    ask_for_a_key(&mut app, KeyQ);
    // The game is only being shown the key: F9 does not load anything.
    tap(&mut app, &[F9]);
    assert!(matches!(play(&app).page, Page::Controls(None)));
    assert_eq!((play(&app).settings.keys.cap(KeyQ), play(&app).settings.keys.cap(F9)), ("F9", "Q"));
    ask_again(&mut app, KeyW);
    tap(&mut app, &[Backquote]);
    for _ in 0..4 {
        if play(&app).panel == Panel::None { break; }
        tap(&mut app, &[Escape]);
    }
    assert_eq!(play(&app).panel, Panel::None);
    tap(&mut app, &[F9]);
    assert!(play(&app).mouse_arm, "the crane did not follow its control to F9");
    assert_eq!(play(&app).pad.map.print("<Q> crane"), "F9 crane");
    app.world_mut().resource_mut::<Play>().say("CRANE ON  <Q> works the claw");
    assert_eq!(play(&app).banner.as_ref().unwrap().0, "CRANE ON  F9 works the claw");
    for (key, throttle) in [(Backquote, 1.0), (KeyW, 0.0)] {
        hold(&mut app, &[key]);
        assert_eq!(play(&app).held.throttle, throttle, "{key:?}");
        tap(&mut app, &[]);
        app.update();
    }
}

/// Ask for another control while the menu is still open.
fn ask_again(app: &mut App, control: KeyCode) {
    app.world_mut().resource_mut::<Play>().page = Page::Controls(Some(control));
}

#[test]
fn escape_leaves_a_control_where_it_was() {
    let mut app = driving_desk();
    ask_for_a_key(&mut app, KeyCode::KeyQ);
    tap(&mut app, &[KeyCode::ControlLeft]);
    assert!(matches!(play(&app).page, Page::Controls(Some(_))), "nothing goes on Ctrl");
    tap(&mut app, &[KeyCode::Escape]);
    assert!(matches!(play(&app).page, Page::Controls(None)));
    assert_eq!(play(&app).panel, Panel::Menu);
    assert_eq!(play(&app).settings.keys, keys::Keymap::default());
}

#[test]
fn work_the_menu_with_the_arrows_while_driving_with_the_other_hand() {
    use KeyCode::*;
    use crate::osd::{Leaf, Tool};
    let mut app = driving_desk();
    let frame = readouts();
    let lit = |app: &App| play(app).game.lights_asked();
    let arrow = |app: &mut App, key| {
        hold(app, &[KeyW]);
        hold(app, &[KeyW, key]);
        app.world_mut().resource_mut::<ButtonInput<KeyCode>>().release(key);
    };
    arrow(&mut app, ArrowDown);
    frame(&app);
    let cells = frame(&app);
    let pos = |tool: Tool| cells.iter().find(|(s, ..)| *s == tool.name()).unwrap().1;
    let (drive, speed, tow) = (pos(Tool::Drive), pos(Tool::Speed), pos(Tool::Tow));
    arrow(&mut app, ArrowRight);
    assert_eq!(play(&app).osd.at, Tool::Speed);
    assert!(speed.x > drive.x);
    arrow(&mut app, ArrowDown);
    assert_eq!(play(&app).osd.at, Tool::Tow);
    assert!(tow.y > speed.y);
    for key in [ArrowUp, ArrowRight] { arrow(&mut app, key); }
    assert_eq!(play(&app).osd.at, Tool::Lamps);
    arrow(&mut app, Backslash);
    arrow(&mut app, ArrowRight);
    assert!(play(&app).game.panel.no_dusk);
    arrow(&mut app, Backspace);
    assert_eq!((play(&app).osd.leaf, play(&app).osd.at), (Leaf::Grid, Tool::Lamps));
    assert_eq!(play(&app).held.throttle, 1.0, "the arrows are the menu's, and W still drives");
    frame(&app);
    assert!(frame(&app).iter().any(|(s, ..)| s == "LAMPS"));
    let was = lit(&app);
    tap(&mut app, &[Enter]);
    app.update();
    assert_ne!(lit(&app), was);
    // Confirm a conflict, try the reassigned key and move the shortcut again.
    tap(&mut app, &[Slash]);
    app.update();
    tap(&mut app, &[KeyV]);
    app.update();
    assert_eq!((play(&app).cam, lit(&app)), (CamMode::Chase, !was));
    assert!(matches!(play(&app).osd.leaf, Leaf::Bind(Some(_))));
    assert!(frame(&app).iter().any(|(s, ..)| s.contains("CAMERA")), "it says what V is for");
    arrow(&mut app, KeyV);
    assert_eq!((play(&app).osd.leaf, lit(&app)), (Leaf::Grid, !was));
    arrow(&mut app, KeyV);
    assert_eq!((play(&app).cam, lit(&app)), (CamMode::Chase, was));
    arrow(&mut app, Enter);
    arrow(&mut app, Slash);
    arrow(&mut app, KeyL);
    assert_eq!((play(&app).osd.leaf, lit(&app)), (Leaf::Grid, !was));
    tap(&mut app, &[KeyL]);
    app.update();
    assert_eq!(lit(&app), was);
    // Backspace shuts it, and goes on being held without calling for a tow.
    for _ in 0..30 { hold(&mut app, &[Backspace]); }
    assert!(!play(&app).osd.open && play(&app).recover_hold == 0.0);
    tap(&mut app, &[]);
    app.update();
    for _ in 0..5 { hold(&mut app, &[Backspace]); }
    assert!(play(&app).recover_hold > 0.0, "shut, it is the tow's again");
    tap(&mut app, &[]);
    app.update();
    // From the menu the tow is held too, and let go with the key.
    arrow(&mut app, ArrowDown);
    assert_eq!(play(&app).osd.at, Tool::Lamps);
    arrow(&mut app, ArrowDown);
    assert_eq!(play(&app).osd.at, Tool::Tow);
    for _ in 0..5 { hold(&mut app, &[Enter]); }
    assert!(play(&app).recover_hold > 0.0);
    tap(&mut app, &[]);
    app.update();
    assert_eq!(play(&app).recover_hold, 0.0);
    // Another control put on the key takes it back from the lamps.
    ask_for_a_key(&mut app, KeyQ);
    tap(&mut app, &[KeyL]);
    tap(&mut app, &[Escape]);
    tap(&mut app, &[Escape]);
    tap(&mut app, &[KeyL]);
    assert!(play(&app).mouse_arm && lit(&app) == was);
}

#[test]
fn cameras_stay_put_behind_an_open_map() {
    let mut app = driving_desk();
    tap(&mut app, &[KeyCode::KeyM]);
    for key in [KeyCode::KeyV, KeyCode::KeyC, KeyCode::KeyN] {
        tap(&mut app, &[key]);
        assert_eq!((play(&app).cam, play(&app).panel), (CamMode::Chase, Panel::Map), "{key:?}");
    }
}

#[test]
fn workshop_views_keep_the_crane_in_hand_and_return_to_the_mounted_camera() {
    use KeyCode::*;
    let mut app = driving_desk();
    app.init_resource::<crate::focus::Focus>()
        .configure_sets(Update, crate::Stage::Simulate.before(crate::Stage::Camera));
    crate::camera::plugin(&mut app);
    for _ in 0..90 {
        app.update();
    }
    tap(&mut app, &[KeyV]);
    assert_eq!(play(&app).cam, CamMode::Mount);
    tap(&mut app, &[KeyU]);
    assert!(play(&app).bench.is_some());
    while !play(&app).bench_on("kit-crane") {
        tap(&mut app, &[KeyS]);
    }
    tap(&mut app, &[Enter]);
    let home = play(&app).game.arm.foot.unwrap();
    tap(&mut app, &[KeyV]);
    assert!(play(&app).view.1.y < -0.99);
    tap(&mut app, &[KeyD]);
    assert_eq!(play(&app).hand.over.x, home.x + 1);
    tap(&mut app, &[KeyV]);
    assert!(play(&app).view.1.y.abs() < 0.4);
    tap(&mut app, &[Enter]);
    assert_eq!(play(&app).game.arm.foot.unwrap().x, home.x + 1);
    tap(&mut app, &[KeyU]);
    assert_eq!(play(&app).cam, CamMode::Mount);
}

#[test]
fn the_workshop_camera_goes_to_every_part_and_back_to_the_rover_for_a_view() {
    use KeyCode::*;
    let mut app = driving_desk();
    app.init_resource::<crate::focus::Focus>()
        .configure_sets(Update, crate::Stage::Simulate.before(crate::Stage::Camera));
    crate::camera::plugin(&mut app);
    app.world_mut().resource_mut::<Play>().go(crate::play::Exit::Game(None));
    let offset = |app: &App, at: Vec3| crate::workbench::project(play(app).view, at).map_or(9.0, |(p, _)| p.y.abs());
    for _ in 0..play(&app).bench_rows() {
        tap(&mut app, &[KeyS]);
        for _ in 0..60 {
            app.update();
        }
        let part = play(&app).bench_part().unwrap();
        let it = &play(&app).game.items[part];
        // One in the stores is in the list, and the rover stays in view.
        let stored = play(&app).game.in_store(part);
        assert_eq!(stored, play(&app).bench_list().iter().any(|(i, _)| *i == part), "{}", it.tag);
        let at = if stored { play(&app).game.rover.pos } else { it.pos };
        assert!(offset(&app, at) < 0.5, "{} is out of the picture", it.tag);
    }
    while !play(&app).bench_on("pennant-yellow") {
        tap(&mut app, &[KeyS]);
    }
    tap(&mut app, &[KeyV]);
    for _ in 0..60 {
        app.update();
    }
    assert!(offset(&app, play(&app).game.rover.pos) < 0.2);
}

#[test]
fn a_new_game_is_put_together_with_the_keys_and_driven_out_of_the_workshop() {
    use KeyCode::*;
    let mut app = driving_desk();
    app.world_mut().resource_mut::<Play>().go(crate::play::Exit::Game(None));
    assert!(play(&app).bench.is_some() && play(&app).game.kit.wanting().len() == 4);
    // Put away too soon, the spanners leave it going nowhere.
    let from = play(&app).game.rover.pos;
    tap(&mut app, &[KeyU]);
    for _ in 0..90 {
        hold(&mut app, &[KeyW]);
    }
    assert!(play(&app).game.rover.pos.distance(from) < 0.05);
    tap(&mut app, &[KeyU]);
    // Down the list, each onto the first place it goes.
    for part in ["kit-front", "kit-back", "kit-drive", "kit-battery"] {
        while !play(&app).bench_on(part) {
            tap(&mut app, &[KeyS]);
        }
        tap(&mut app, &[KeyD]);
    }
    assert!(play(&app).game.kit.wanting().is_empty());
    tap(&mut app, &[KeyU]);
    let hall = play(&app).game.world.plots.halls[0];
    for _ in 0..60 * 8 {
        hold(&mut app, &[KeyW]);
    }
    let rover = &play(&app).game.rover;
    assert!(!hall.covers(tango_core::glam::Vec2::new(rover.pos.x, rover.pos.z)) && !rover.tipped());
    assert!(rover.spec.wheels[0].driven && !rover.spec.wheels[2].driven, "front-wheel drive to begin with");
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
