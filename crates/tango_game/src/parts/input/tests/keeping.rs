// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Saving, leaving, checkpoints and coming back.
use super::*;

#[test]
fn debug_jump_drive_and_restore() {
    let mut app = desk();
    hold(&mut app, "W", 0.5);
    hold(&mut app, "F2", 0.05);
    assert!(play(&app).paused);
    let original = &play(&app).game;
    let here = original.rover.pos;
    let time = original.clock;
    let ground = original.world.clone();
    let snapshot = tango_core::game::save::snapshot(original).unwrap();
    hold(&mut app, "ENTER", 0.05);
    hold(&mut app, "ENTER", 0.05);
    assert!(!play(&app).menu_up());
    let start = play(&app).game.rover.pos;
    assert!(start.distance(here) > 5.);
    hold(&mut app, "W", 2.5);
    assert!(start.distance(play(&app).game.rover.pos) > 8.);
    hold(&mut app, "F2", 0.05);
    for key in ["UP", "UP", "UP", "ENTER", "ENTER"] {
        hold(&mut app, key, 0.05);
    }
    assert!(play(&app).game.clock > time + 60.);
    let path = format!("../../target/debug-{}.save", std::process::id());
    crate::save::now(play(&app), app.world().resource::<Rig>(), &path).unwrap();
    let saved = crate::save::open(std::path::Path::new(&path)).unwrap().unwrap().0;
    std::fs::remove_file(path).unwrap();
    assert_eq!((saved.clock, saved.rover.pos), (time, here));
    for key in ["F2", "UP", "UP", "ENTER"] {
        hold(&mut app, key, 0.05);
    }
    let restored = play(&app);
    assert!(restored.paused && restored.menu.original.is_none());
    assert!(std::sync::Arc::ptr_eq(&ground, &restored.game.world));
    assert!(snapshot == tango_core::game::save::snapshot(&restored.game).unwrap());
}

fn protected_window(app: &mut App) -> Entity {
    let mut windows = WindowPlugin::default();
    crate::save::protect_window(app, &mut windows);
    app.add_plugins(windows);
    app.world_mut().query_filtered::<Entity, With<PrimaryWindow>>().single(app.world()).unwrap()
}

fn close_window(app: &mut App, window: Entity) {
    app.world_mut().write_message(bevy::window::WindowCloseRequested { window });
    frames(app, 1);
    assert!(play(app).paused && app.should_exit().is_none());
    await_departure(app);
}

fn await_departure(app: &mut App) {
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while play(app).menu.leave.is_some() && app.should_exit().is_none() {
        assert!(std::time::Instant::now() < deadline);
        std::thread::sleep(std::time::Duration::from_millis(2));
        frames(app, 1);
    }
}

#[test]
fn window_close_keeps_the_drive_until_storage_returns() {
    let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../target/close-{}", std::process::id()));
    let path = folder.join("drive.save");
    let mut app = desk();
    let window = protected_window(&mut app);
    crate::save::install(&mut app, path.to_str().unwrap().to_owned(), true);
    hold(&mut app, "W", 1.0);
    let here = play(&app).game.rover.pos;
    let clock = play(&app).game.clock;
    assert!(play(&app).game.rover.speed() > 3.0);
    hold(&mut app, "M", 0.1);
    assert!(play(&app).chart.open);
    close_window(&mut app, window);
    assert!(play(&app).paused && play(&app).menu.save_failed && !play(&app).chart.open);
    close_window(&mut app, window);
    assert!(app.should_exit().is_none() && app.world().get::<Window>(window).is_some());
    assert_eq!(play(&app).game.clock, clock);
    std::fs::create_dir(&folder).unwrap();
    hold(&mut app, "ENTER", 0.05);
    await_departure(&mut app);
    assert_eq!(app.should_exit(), Some(AppExit::Success));
    let (saved, _) = crate::save::open(&path).unwrap().unwrap();
    assert_eq!((saved.clock, saved.rover.pos), (clock, here));
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn quit_waits_for_the_drive_to_be_saved() {
    let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../target/quit-{}", std::process::id()));
    let path = folder.join("drive.save");
    let mut app = desk();
    crate::save::install(&mut app, path.to_str().unwrap().to_owned(), true);
    hold(&mut app, "W", 0.5);
    hold(&mut app, "ESC", 0.1);
    let here = play(&app).game.rover.pos;
    hold(&mut app, "UP", 0.05);
    hold(&mut app, "ENTER", 0.05);
    await_departure(&mut app);
    assert!(app.should_exit().is_none());
    assert!(play(&app).paused && play(&app).menu.save_failed && play(&app).menu.leave.is_none());

    // The same selection works again immediately, before the timed retry.
    std::fs::create_dir(&folder).unwrap();
    hold(&mut app, "ENTER", 0.05);
    await_departure(&mut app);
    assert_eq!(app.should_exit(), Some(AppExit::Success));
    assert_eq!(crate::save::open(&path).unwrap().unwrap().0.rover.pos, here);
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn quit_without_saving_requires_a_separate_choice() {
    let mut app = desk();
    let unavailable = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml/drive.save");
    crate::save::install(&mut app, unavailable.to_str().unwrap().into(), false);
    hold(&mut app, "W", 0.5);
    hold(&mut app, "ESC", 0.1);
    hold(&mut app, "UP", 0.05);
    hold(&mut app, "ENTER", 0.05);
    await_departure(&mut app);
    hold(&mut app, "ENTER", 0.05);
    await_departure(&mut app);
    assert!(app.should_exit().is_none());
    hold(&mut app, "DOWN", 0.05);
    hold(&mut app, "ENTER", 0.05);
    await_departure(&mut app);
    assert_eq!(app.should_exit(), Some(AppExit::Success));
}

#[test]
fn a_paused_drive_retries_when_storage_returns() {
    use std::time::{Duration, Instant};

    let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../target/retry-{}", std::process::id()));
    let path = folder.join("Eider.save");
    let shelf = crate::shelf::Shelf::at(folder.clone()).unwrap();
    let mut app = desk();
    let name = path.to_str().unwrap();
    app.world_mut().resource_mut::<Play>().menu.set_up(shelf, name, false, false, None);
    crate::save::install(&mut app, name.into(), true);
    hold(&mut app, "W", 0.5);
    std::fs::remove_dir(&folder).unwrap();
    hold(&mut app, "ESC", 0.1);
    let paused = play(&app).game.clock;
    let wait_for_warning = |app: &mut App, visible| {
        let deadline = Instant::now() + Duration::from_secs(5);
        while play(app).menu.save_failed != visible {
            assert!(Instant::now() < deadline);
            std::thread::sleep(Duration::from_millis(5));
            frames(app, 1);
        }
    };
    wait_for_warning(&mut app, true);
    // New Island must also wait for storage. Recovery should leave the
    // driver in control instead of switching islands unexpectedly.
    hold(&mut app, "DOWN", 0.05);
    hold(&mut app, "ENTER", 0.05);
    await_departure(&mut app);
    assert!(app.should_exit().is_none() && play(&app).menu.leave.is_none());
    std::fs::create_dir(&folder).unwrap();
    app.world_mut().resource_mut::<Time>().advance_by(Duration::from_secs(5));
    wait_for_warning(&mut app, false);
    assert!(play(&app).paused);
    hold(&mut app, "ENTER", 0.05);
    assert!(!play(&app).paused && app.should_exit().is_none());
    assert_eq!(crate::save::open(&path).unwrap().unwrap().0.clock, paused);
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn recover_a_drive_without_closing() {
    use std::time::{Duration, Instant};

    let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../target/checkpoint-{}", std::process::id()));
    let shelf = crate::shelf::Shelf::at(folder.clone()).unwrap();
    let slot = shelf.open(None, true).unwrap().slot;
    let path = std::path::PathBuf::from(&slot.path);
    let mut app = desk();
    crate::save::checkpoints(&mut app, slot.path.clone(), 3.0, true);
    let recover = |before: Option<&[u8]>| {
        let deadline = Instant::now() + Duration::from_secs(5);
        while std::fs::read(&path).ok().as_deref() == before {
            assert!(Instant::now() < deadline, "no checkpoint");
            std::thread::sleep(Duration::from_millis(5));
        }
        crate::save::open(&path).unwrap().unwrap()
    };

    hold(&mut app, "W", 0.8);
    assert!(!path.exists());
    hold(&mut app, "ESC", 0.1);
    assert!(play(&app).paused);
    let (paused, session) = recover(None);
    let first = std::fs::read(&path).unwrap();
    assert_eq!(session.mode, CamMode::Chase);
    assert_eq!(paused.clock, play(&app).game.clock);
    assert_eq!(paused.rover.pos, play(&app).game.rover.pos);
    frames(&mut app, 2); // Release Escape before tapping it again.

    hold(&mut app, "ESC", 0.1);
    hold(&mut app, "C", 0.1);
    assert!(!play(&app).paused);
    hold(&mut app, "SPACE", 3.0);
    let (later, session) = recover(Some(&first));
    assert_eq!(session.mode, CamMode::Mount);
    let elapsed = (later.clock - paused.clock) / tango_core::game::TIME_RATE;
    assert!((3.0..3.02).contains(&elapsed));
    assert!(later.rover.vel.length() < 0.2);
    drop((app, slot));

    let mut bytes = std::fs::read(&path).unwrap();
    let view_end = bytes.iter().position(|&b| b == b'\n').unwrap();
    // A broken island label still leaves both payloads intact.
    let mut broken = bytes.clone();
    broken[view_end + 1] = 0xff;
    std::fs::write(&path, &broken).unwrap();
    assert_eq!(shelf.kept()[0].clock, Some(later.clock));
    let opened = shelf.open(None, false).unwrap();
    let (game, view) = opened.island.unwrap();
    assert_eq!(view.mode, CamMode::Mount);
    assert_eq!((game.clock, game.rover.pos), (later.clock, later.rover.pos));
    drop(opened.slot);

    // A good camera timestamp cannot vouch for the drive beneath it.
    for cut in [view_end + 1, bytes.len() - 1] {
        std::fs::write(&path, &bytes[..cut]).unwrap();
        assert_eq!(shelf.kept()[0].clock, Some(paused.clock));
    }
    // Lose the camera separator. Recover the latest drive behind the rover.
    bytes[view_end] = 0xff;
    std::fs::write(&path, &bytes).unwrap();
    assert_eq!(shelf.kept()[0].clock, Some(later.clock));
    let recovered = shelf.open(None, false).unwrap();
    let (game, session) = recovered.island.unwrap();
    assert_eq!((game.clock, game.rover.pos), (later.clock, later.rover.pos));
    assert_eq!(session.mode, CamMode::Chase);
    let (driver, rig) = session.load(game, true);
    let mut resumed = desk_with(driver);
    resumed.insert_resource(rig);
    hold(&mut resumed, "ESC", 0.1);
    hold(&mut resumed, "W", 0.5);
    assert_ne!(play(&resumed).game.rover.pos, later.rover.pos);
    drop((resumed, recovered.slot));
    assert_eq!(std::fs::read(&path).unwrap(), bytes);

    bytes[view_end] = b'\n';
    bytes.truncate(view_end + 1);
    std::fs::write(&path, bytes).unwrap();
    let restored = shelf.open(None, false).unwrap();
    assert!(restored.trouble.is_some());
    let (game, session) = restored.island.unwrap();
    assert_eq!(game.clock, paused.clock);
    assert_eq!(game.rover.pos, paused.rover.pos);
    assert_eq!(session.mode, CamMode::Chase);

    // Continue playing. The next save repairs the primary without
    // rotating the broken file over the only working checkpoint.
    let (driver, rig) = session.load(game, true);
    let mut next = desk_with(driver);
    next.insert_resource(rig);
    crate::save::install(&mut next, restored.slot.path.clone(), true);
    hold(&mut next, "ESC", 0.1);
    hold(&mut next, "W D", 0.5);
    // An unfamiliar file arriving during play must not replace either
    // checkpoint. Once it is moved aside a retry can safely save.
    let previous = crate::save::previous(&path);
    let interrupted = std::fs::read(&path).unwrap();
    std::fs::write(&path, b"View 2 future").unwrap();
    next.world_mut().write_message(AppExit::Success);
    frames(&mut next, 1);
    assert!(play(&next).menu.save_failed);
    assert_eq!(std::fs::read(&path).unwrap(), b"View 2 future");
    assert_eq!(std::fs::read(&previous).unwrap(), first);
    std::fs::write(&path, interrupted).unwrap();
    next.world_mut().write_message(AppExit::Success);
    frames(&mut next, 1);
    let (continued, _) = crate::save::open(&path).unwrap().unwrap();
    assert_ne!(continued.rover.pos, paused.rover.pos);
    assert_eq!(continued.rover.pos, play(&next).game.rover.pos);
    drop((next, restored.slot));

    // A truncated header must still be discoverable on the shelf.
    std::fs::write(&path, b"").unwrap();
    assert_eq!(shelf.kept()[0].clock, Some(paused.clock));
    assert_eq!(std::fs::read(&previous).unwrap(), first);
    std::fs::write(&path, b"drive\nTango island 1\n").unwrap();
    assert!(shelf.open(None, false).unwrap().island.is_none());
    shelf.delete(&shelf.kept()[0].name).unwrap();
    assert!(!path.exists() && !previous.exists());
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn resume_the_picture_and_continue_the_shot() {
    use crate::focus::Focus;

    fn with_camera(mut app: App) -> App {
        app.init_resource::<Focus>().add_systems(Update, crate::camera::place.after(crate::play::simulate));
        app.world_mut().spawn((crate::MainCam, Transform::default(), Projection::default()));
        app
    }

    fn same_picture(a: &App, b: &App) {
        assert_eq!(play(a).cam, play(b).cam);
        let (eye, direction) = play(a).view;
        let (other, facing) = play(b).view;
        assert!(eye.distance(other) < 0.001, "{eye:?} vs {other:?}");
        assert!(direction.distance(facing) < 0.001, "{direction:?} vs {facing:?}");
        assert_eq!(a.world().resource::<Focus>().now().fov, b.world().resource::<Focus>().now().fov);
    }

    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../target/view-{}.save", std::process::id()));
    let mut app = with_camera(desk());
    hold(&mut app, "TAB", 0.1);
    for (mode, keys) in [
        (CamMode::Chase, "W LOOK250x100"),
        (CamMode::Mount, "C LOOK200x-70"),
        (CamMode::Free, "V E W LOOK300x100"),
        (CamMode::Cinema, "N D"),
    ] {
        crate::save::install(&mut app, path.to_str().unwrap().to_owned(), false);
        hold(&mut app, keys, 0.7);
        app.world_mut().write_message(AppExit::Success);
        frames(&mut app, 1);
        assert_eq!(play(&app).cam, mode);
        let (game, session) = crate::save::open(&path).unwrap().unwrap();
        std::fs::remove_file(&path).unwrap();
        let (loaded, rig) = session.load(game, true);
        let mut next = with_camera(desk_with(loaded));
        next.insert_resource(rig);
        frames(&mut next, 1);
        assert!(play(&next).paused && play(&next).chart.folded);
        same_picture(&app, &next);
        if mode == CamMode::Cinema {
            let director = play(&next).cinema.as_ref().unwrap();
            assert!(director.pinned);
            assert_eq!(director.subject, play(&app).cinema.as_ref().unwrap().subject);
        }
        hold(&mut next, "ESC", 0.1);
        frames(&mut app, 7);
        same_picture(&app, &next);
        app = next;
    }
}

#[test]
fn try_another_route_from_a_live_checkpoint() {
    use crate::slots::start;
    use std::fs;

    let dir = format!("{}/../../target/routes-{}", env!("CARGO_MANIFEST_DIR"), std::process::id());
    fs::create_dir(&dir).unwrap();
    let original = format!("{dir}/home.save");
    let copy = format!("{dir}/detour.save");
    let home = ["--save".into(), original.clone()];
    let detour = ["--from".into(), original.clone(), "--save".into(), copy.clone()];
    let (owner, initial) = start(&home, false).unwrap();
    assert!(initial.is_none());
    assert!(start(&home, false).is_err());
    assert!(start(&detour, false).is_err()); // Nothing saved yet.

    let mut app = desk();
    crate::save::install(&mut app, owner.as_ref().unwrap().path.clone(), false);
    hold(&mut app, "C", 0.1);
    hold(&mut app, "W", 1.0);
    app.world_mut().write_message(AppExit::Success);
    frames(&mut app, 1);
    let checkpoint = fs::read(&original).unwrap();
    assert!(start(&home, false).is_err()); // The rename didn't release ownership.
    assert!(start(&detour, true).is_err());
    assert!(start(&home, true).is_err());
    // Photograph the live drive from the side, then through the
    // saved lens. Neither the rover nor the owner should be disturbed.
    use crate::{focus::Focus, harness};
    let (temporary, preview) = start(&detour[..2], true).unwrap();
    assert!(temporary.is_none());
    let (game, session) = preview.unwrap();
    let (still, rig) = crate::start_view(game, Some(session), true, true);
    let mut photo = desk_with(still);
    photo.insert_resource(rig)
        .init_resource::<Focus>()
        .insert_resource(harness::Target { windowless: true, size: (800, 600) })
        .add_systems(Update, harness::drive.after(hands).before(crate::play::simulate))
        .add_systems(Update, crate::camera::place.after(crate::play::simulate));
    photo.world_mut().spawn((crate::MainCam, Transform::default(), Projection::default()));
    let capture = |views: &str| {
        let args = ["--capture-views".into(), views.into(), "--windowless-capture".into(), "test".into()];
        harness::Session::new(harness::parse(&args).unwrap())
    };
    photo.insert_resource(capture(r#"[{"rover":[4,2,0],"fov":35},null,[1,2,3]]"#));
    frames(&mut photo, 46);
    let rover = &play(&app).game.rover;
    let right = rover.forward().cross(Vec3::Y).normalize();
    let (eye, direction) = play(&photo).view;
    let at = play(&app).game.shown_rover().0;
    assert!(eye.distance(at + right * 4.0 + Vec3::Y * 2.0) < 0.001);
    assert!(direction.dot((at - eye).normalize()) > 0.999);
    photo.insert_resource(capture("[null]"));
    frames(&mut photo, 46);
    assert!(play(&photo).paused && !play(&photo).menu_up());
    assert_eq!(play(&photo).cam, CamMode::Mount);
    assert_eq!(play(&photo).game.clock, play(&app).game.clock);
    assert_eq!(play(&photo).game.rover.pos, rover.pos);
    assert!(play(&photo).shot.is_none());
    drop(photo);

    let (branch, saved) = start(&detour, false).unwrap();
    let (game, view) = saved.unwrap();
    let (driver, rig) = view.load(game, true);
    assert!(driver.paused && driver.cam == CamMode::Mount);
    assert_eq!(driver.game.rover.vel, play(&app).game.rover.vel);
    let mut next = desk_with(driver);
    next.insert_resource(rig);
    crate::save::install(&mut next, branch.as_ref().unwrap().path.clone(), false);
    hold(&mut next, "ESC", 0.1);
    hold(&mut next, "W D", 1.0);
    next.world_mut().write_message(AppExit::Success);
    frames(&mut next, 1);
    drop((next, branch, app, owner));

    assert!(start(&detour, false).is_err()); // Never overwrite an existing branch.
    let (_, resumed) = start(&detour[2..], false).unwrap();
    let (_, source) = start(&home, false).unwrap();
    assert_ne!(resumed.unwrap().0.rover.pos, source.unwrap().0.rover.pos);
    assert_eq!(fs::read(&original).unwrap(), checkpoint);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn close_and_resume_a_drive() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../target/drive-{}.save", std::process::id()));
    let mut app = desk();
    let window = protected_window(&mut app);
    crate::save::install(&mut app, path.to_str().unwrap().to_owned(), false);
    hold(&mut app, "C", 0.1);
    hold(&mut app, "H", 0.1);
    hold(&mut app, "W", 1.0);
    close_window(&mut app, window);
    assert_eq!(app.should_exit(), Some(AppExit::Success));

    let (game, session) = crate::save::open(&path).unwrap().unwrap();
    std::fs::remove_file(path).unwrap();
    let before = &play(&app).game;
    assert_eq!(session.mode, CamMode::Mount);
    assert_eq!(game.lights_asked(), before.lights_asked());
    assert_eq!(game.clock, before.clock);
    assert_eq!(game.rover.pos, before.rover.pos);
    assert!(game.rover.speed() > 3.0);
    let (loaded, rig) = session.load(game, true);
    let mut next = desk_with(loaded);
    next.insert_resource(rig);
    hold(&mut next, "CLICK W F", 1.0);
    let waiting = play(&next);
    assert!(waiting.paused);
    assert_eq!(waiting.cam, CamMode::Mount);
    assert_eq!(waiting.game.clock, before.clock);
    use tango_core::game::save::snapshot;
    assert!(snapshot(&waiting.game).unwrap() == snapshot(before).unwrap(), "paused input changed the island");
    assert_eq!(waiting.game.rover.pos, before.rover.pos);
    assert_eq!(waiting.game.rover.vel, before.rover.vel);
    assert_eq!(waiting.game.lights_asked(), before.lights_asked());
    hold(&mut next, "ESC SPACE", 0.1);
    assert!(!play(&next).paused && play(&next).game.clock > before.clock);
    hold(&mut next, "SPACE", 2.5);
    assert!(play(&next).game.rover.vel.length() < 0.2);
}

