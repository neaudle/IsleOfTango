// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use super::*;
use crate::Page;
use crate::input::tests::{driving_desk, hold, play, tap};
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
fn time_passes_without_a_button_held_until_a_hand_goes_back_on() {
    let mut app = driving_desk();
    for _ in 0..90 {
        app.update();
    }
    press(&mut app, Btn::Right);
    with(&mut app, 30, |_| {});
    assert!(play(&app).wait.set());
    press(&mut app, Btn::A);
    with(&mut app, 5, |_| {});
    assert!(play(&app).wait.going.is_none(), "the press that stops it does not start another");
    assert!(play(&app).game.arm.held.is_none() && !play(&app).game.arm.busy());
    press(&mut app, Btn::Right);
    assert!(play(&app).wait.set());
    with(&mut app, 5, |raw| raw.rt = 0.6);
    assert!(play(&app).wait.going.is_none());
}

#[test]
fn the_d_pad_and_a_shoulder_work_the_rest_of_the_rover() {
    let mut app = driving_desk();
    for _ in 0..90 { app.update(); }
    let lit = play(&app).game.lights_asked();
    press(&mut app, Btn::Up);
    assert_ne!(play(&app).game.lights_asked(), lit);
    press(&mut app, Btn::L3);
    assert!(play(&app).cam == CamMode::Chase, "a thumb that leans on the stick changes nothing");
    for cam in [CamMode::Mount, CamMode::Chase] {
        press(&mut app, Btn::Left);
        assert!(play(&app).cam == cam);
    }
    let boost = |app: &App| play(app).game.rover.drive.boost;
    with(&mut app, 2, |raw| {
        raw.rt = 1.0;
        raw.set(Btn::Rb, true);
    });
    assert!(boost(&app));
    with(&mut app, 2, |raw| {
        raw.rt = 0.0;
        raw.set(Btn::Rb, false);
    });
    assert!(!boost(&app));
    let clock = play(&app).game.clock;
    with(&mut app, 120, |raw| raw.set(Btn::Lb, true));
    assert!(play(&app).game.clock - clock < 1800.0, "a shoulder leaned on is no call for a tow");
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
    assert!(play(&app).way.is_some());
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
            match session.panel {
                Panel::Menu => crate::hud::panels(ctx, &mut session),
                Panel::Bay => crate::hud::bay(ctx, &mut session),
                _ => {}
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
    assert!(matches!(play(&app).page, Page::Settings(None)));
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
fn work_down_the_parts_sheet_in_the_depot_and_drive_out() {
    let mut app = driving_desk();
    let (shown, push) = menu_controls();
    {
        let game = &mut app.world_mut().resource_mut::<Play>().game;
        let hall = game.world.plots.halls[0];
        game.place_rover(hall.out(tango_core::glam::Vec2::new(0.6, 1.5)), 0.0);
        game.stores.credit = 11;
    }
    for _ in 0..60 { app.update(); }
    push(&mut app, Btn::Down);
    assert!(play(&app).panel == Panel::Bay);
    for _ in 0..3 { shown(&mut app); }
    // The hand starts on the first part, and stays put while the rover hops.
    for b in [Btn::A, Btn::Down, Btn::A] {
        push(&mut app, b);
    }
    let p = play(&app);
    assert!(p.panel == Panel::Bay, "the hop off the jack shut the sheet");
    let on: Vec<_> = tango_core::kit::PARTS.iter().map(|part| p.game.parts.has(part)).collect();
    assert_eq!((on, p.game.stores.credit), (vec![true, true, false, false], 0));
    // Again takes it off, for what it cost.
    push(&mut app, Btn::A);
    assert_eq!(play(&app).game.stores.credit, 5);
    with(&mut app, 30, |raw| raw.rt = 1.0);
    assert_eq!(play(&app).held.throttle, 0.0, "nobody is driving");
    with(&mut app, 2, |raw| raw.rt = 0.0);
    push(&mut app, Btn::B);
    assert!(play(&app).panel == Panel::None);
    with(&mut app, 60, |raw| raw.rt = 0.6);
    assert!(play(&app).game.rover.speed() > 0.5);
}
