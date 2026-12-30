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
    if keys.iter().any(|k| matches!(k, KeyCode::ShiftLeft | KeyCode::ShiftRight | KeyCode::KeyE)) {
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
        if !aboard {
            // Out of the way, where nobody comes over and stops it.
            let game = &mut app.world_mut().resource_mut::<Play>().game;
            let at = game.world.places[game.world.place_named("Halfway Hut").unwrap()].pos;
            game.place_rover(at, 0.0);
            for _ in 0..90 { app.update(); }
        }
        let start = play(&app).game.clock;
        for _ in 0..120 { hold(&mut app, &[KeyCode::Tab]); }
        let game = &play(&app).game;
        assert!(game.clock - start > 1800.0, "aboard={aboard}, elapsed={}", game.clock - start);
        assert_eq!(game.on_ferry(), aboard);
        assert!(game.parked());
        // Let go, it is over, and nothing opens.
        tap(&mut app, &[]);
        tap(&mut app, &[]);
        assert!(play(&app).wait.going.is_none(), "aboard={aboard}: {:?}", play(&app).banner);
        let start = play(&app).game.clock;
        for _ in 0..30 { app.update(); }
        assert!((play(&app).game.clock - start - 15.0).abs() < 1.0);
        tap(&mut app, &[KeyCode::KeyW]);
        assert!(play(&app).held.throttle > 0.5);
    }
}

#[test]
fn a_tap_of_tab_waits_for_what_is_next() {
    for aboard in [false, true] {
        let mut app = standing(aboard);
        let at = play(&app).game.rover.pos;
        let until = crate::waiting::usual(play(&app));
        if aboard {
            let (at, lands) = play(&app).game.ferry_due().unwrap();
            assert!(lands && (until - at).abs() < 1.0);
        }
        let start = play(&app).game.clock;
        tap(&mut app, &[KeyCode::Tab]);
        tap(&mut app, &[]);
        assert!(play(&app).wait.set());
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
    for stop in [KeyCode::Tab, KeyCode::KeyG] {
        tap(&mut app, &[KeyCode::Tab]);
        tap(&mut app, &[]);
        for _ in 0..20 { app.update(); }
        assert!(play(&app).wait.set(), "{stop:?}");
        for _ in 0..3 { hold(&mut app, &[stop]); }
        tap(&mut app, &[]);
        tap(&mut app, &[]);
        assert!(play(&app).wait.going.is_none(), "{stop:?}");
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
    hold(&mut app, &[KeyCode::KeyE]);
    assert_eq!(play(&app).view, before);
    assert_eq!(play(&app).preview, Some(tango_core::inspect::Subject::Rover));
    app.world_mut().resource_mut::<AccumulatedMouseMotion>().delta = Vec2::ZERO;
    tap(&mut app, &[KeyCode::KeyE]);
    assert_eq!(play(&app).look, Some(tango_core::inspect::Subject::Rover));
    tap(&mut app, &[KeyCode::KeyE]);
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
fn manual_crane_follows_a_correction_during_a_fast_sweep() {
    let mut app = driving_desk();
    tap(&mut app, &[KeyCode::KeyQ]);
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
    tap(&mut app, &[KeyQ]);
    let swung = play(&app).game.arm.want_swing;
    assert!((swung - arm + 0.16).abs() < 0.01);
    move_by(&mut app, -100.0);
    tap(&mut app, &[AltLeft]);
    assert_eq!(play(&app).game.arm.want_swing, swung);
    tap(&mut app, &[KeyQ]);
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
    // Parked with nothing to say there is nothing there.
    assert!(frame(&app).is_empty(), "{:?}", frame(&app));
    for keys in [&[Backspace][..], &[]] {
        tap(&mut app, keys);
        let labels = frame(&app);
        assert_eq!(labels.iter().any(|(s, ..)| s.starts_with("TOW  ")), keys.contains(&Backspace));
        assert!(labels.iter().all(|(_, pos, clip)| clip.contains(*pos)));
    }
    for _ in 0..60 { hold(&mut app, &[KeyW]); }
    // It fades in over a few frames.
    for _ in 0..30 { frame(&app); }
    assert!(frame(&app).iter().any(|(s, ..)| s == "km/h"));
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
fn recovery_returns_to_the_depot_with_room_to_drive_away() {
    let mut app = standing(false);
    let yard = play(&app).game.rover.pos;
    for at in [Vec2::new(1849.0, 1226.0), Vec2::new(2646.0, 2640.0)] {
        app.world_mut().resource_mut::<Play>().game.place_rover(at, 0.0);
        for _ in 0..180 { app.update(); }
        for _ in 0..100 { hold(&mut app, &[KeyCode::Backspace]); }
        tap(&mut app, &[]);
        for _ in 0..60 { app.update(); }
        assert!(play(&app).game.rover.pos.distance(yard) < 1.0);
        for _ in 0..120 { hold(&mut app, &[KeyCode::KeyW]); }
        let rover = &play(&app).game.rover;
        assert!(!rover.tipped() && rover.pos.distance(yard) > 3.0, "from {at} to {}", rover.pos);
        tap(&mut app, &[]);
    }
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
    tap(&mut app, &[KeyCode::KeyE]);
    assert!(matches!(play(&app).look, Some(tango_core::inspect::Subject::Person(_))), "{:?}", play(&app).look);
    tap(&mut app, &[KeyCode::KeyE]);
    assert!(play(&app).look.is_none());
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
    play.page = Page::Settings(Some(control));
}

#[test]
fn move_controls_to_other_keys_from_the_menu_and_drive_with_them() {
    use KeyCode::*;
    let mut app = driving_desk();
    ask_for_a_key(&mut app, KeyQ);
    // The game is only being shown the key: F9 does not load anything.
    tap(&mut app, &[F9]);
    assert!(matches!(play(&app).page, Page::Settings(None)));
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
    app.world_mut().resource_mut::<Play>().page = Page::Settings(Some(control));
}

#[test]
fn escape_leaves_a_control_where_it_was() {
    let mut app = driving_desk();
    ask_for_a_key(&mut app, KeyCode::KeyQ);
    tap(&mut app, &[KeyCode::AltLeft]);
    assert!(matches!(play(&app).page, Page::Settings(Some(_))), "nothing goes on Alt");
    tap(&mut app, &[KeyCode::Escape]);
    assert!(matches!(play(&app).page, Page::Settings(None)));
    assert_eq!(play(&app).panel, Panel::Menu);
    assert_eq!(play(&app).settings.keys, keys::Keymap::default());
}

#[test]
fn one_key_held_goes_harder_and_another_goes_gently() {
    let mut app = driving_desk();
    let asked = |app: &App| (play(app).held.throttle, play(app).game.rover.drive.boost);
    hold(&mut app, &[KeyCode::KeyW]);
    assert_eq!(asked(&app), (1.0, false));
    hold(&mut app, &[KeyCode::KeyW, KeyCode::ShiftLeft]);
    assert_eq!(asked(&app), (1.0, true));
    tap(&mut app, &[]);
    hold(&mut app, &[KeyCode::KeyS, KeyCode::ControlLeft]);
    let (back, boost) = asked(&app);
    assert!((-0.4..-0.05).contains(&back) && !boost, "{back}");
    tap(&mut app, &[]);
    // Neither lasts longer than the finger on it, or into the menu.
    hold(&mut app, &[KeyCode::KeyW, KeyCode::ShiftLeft]);
    tap(&mut app, &[KeyCode::Escape]);
    assert_eq!(asked(&app), (0.0, false));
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
fn escape_puts_things_away_before_it_opens_the_menu() {
    let mut app = desk();
    app.world_mut().resource_mut::<Play>().look = Some(tango_core::inspect::Subject::Rover);
    tap(&mut app, &[KeyCode::Escape]);
    assert_eq!((play(&app).look, play(&app).panel, play(&app).paused), (None, Panel::None, false));
    tap(&mut app, &[KeyCode::Escape]);
    assert_eq!((play(&app).panel, play(&app).paused), (Panel::Menu, true));
    tap(&mut app, &[KeyCode::Escape]);
    assert_eq!((play(&app).panel, play(&app).paused), (Panel::None, false));
}
