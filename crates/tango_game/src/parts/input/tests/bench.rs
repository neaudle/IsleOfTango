// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The rover workshop.
use super::*;

#[test]
fn workshop_answers_to_the_players_own_keys() {
    use crate::binds::{Given, Press};
    use tango_core::cargo::ItemKind;
    let mut app = desk();
    let game = &mut app.world_mut().resource_mut::<Play>().game;
    let bush = game.items[game.item_of(ItemKind::BushWheel).unwrap()].pos.xz();
    game.place_rover(bush - Vec2::X * 2., 0.);
    let picture = |app: &App| {
        let p = play(app);
        p.workshop.as_ref().unwrap().draw(p).dots
    };
    frames(&mut app, 90);
    hold(&mut app, "H", 0.1);
    let standard = picture(&app);
    // The driving keys go from tile to tile and back, as the arrows do.
    for (there, again) in [("D", "A"), ("S", "W"), ("RIGHT", "LEFT")] {
        hold(&mut app, there, 0.1);
        assert!(picture(&app) != standard, "{there}");
        hold(&mut app, again, 0.1);
        assert!(picture(&app) == standard, "{again}");
    }
    // Space does as well as Enter, without a hand leaving the keys.
    for _ in 0..2 {
        hold(&mut app, "SPACE", 0.1);
        frames(&mut app, 2);
    }
    assert!(play(&app).game.rover.spec.wheels.iter().all(|w| w.radius() > 0.16));
    hold(&mut app, "H", 0.1);
    assert!(play(&app).workshop.is_none());
    frames(&mut app, 60); // The bigger wheels settle, and H comes up.

    let binds = &mut app.world_mut().resource_mut::<Play>().menu.binds;
    assert_eq!(binds.give(Act::Undo, Press::Key(KeyCode::KeyH)), Given::Done);
    assert_eq!(binds.give(Act::Builds, Press::Key(KeyCode::KeyO)), Given::Done);
    hold(&mut app, "H", 0.1);
    let parts = picture(&app);
    hold(&mut app, "F", 0.1);
    assert!(picture(&app) == parts, "F has been given up");
    hold(&mut app, "O", 0.1);
    assert!(picture(&app) != parts);
    // It opened the bench, but in here the player has given H other work.
    hold(&mut app, "H", 0.1);
    assert!(play(&app).workshop.is_some());
    // Back from the builds, and then away.
    hold(&mut app, "ESC", 0.1);
    frames(&mut app, 2);
    assert!(picture(&app) == parts);
    hold(&mut app, "ESC", 0.1);
    assert!(play(&app).workshop.is_none());
}

#[test]
fn workshop_click_the_visible_motor_to_store_it_and_undo() {
    use tango_core::{cargo::ItemKind, rover::parts::Slot};
    for kind in [ItemKind::StockMotor, ItemKind::RallyMotor, ItemKind::Clockwork] {
        let mut app = desk();
        let game = &mut app.world_mut().resource_mut::<Play>().game;
        let bush = game.items[game.item_of(ItemKind::BushWheel).unwrap()].pos.xz();
        game.place_rover(bush - Vec2::X * 2.0, 0.0);
        let motor = game.item_of(kind).unwrap();
        if kind != ItemKind::StockMotor {
            game.fit(motor);
        }
        frames(&mut app, 90);
        let window = app.world_mut().spawn((Window { resolution: (960, 600).into(), ..default() }, PrimaryWindow)).id();
        hold(&mut app, "H", 0.1);
        let p = play(&app);
        let view = p.workshop.as_ref().unwrap().view(&p.game);
        let pixel = (30..202).flat_map(|y| (8..180).map(move |x| IVec2::new(x,y)))
            .find(|&p| view.pick(p) == Some(Slot::Motor) && (p - view.point(Slot::Motor)).length_squared() > 81)
            .expect("motor hidden outside the socket");
        app.world_mut().get_mut::<Window>(window).unwrap()
            .set_physical_cursor_position(Some((pixel.x as f64*2.+16., pixel.y as f64*2.+14.).into()));
        for _ in 0..2 {
            hold(&mut app, "CLICK", 0.1);
            frames(&mut app, 2);
        }
        assert!(play(&app).game.stored_parts().any(|i| i == motor), "{kind:?}");
        hold(&mut app, "BACKSPACE", 0.1);
        assert_eq!(play(&app).game.items[motor].fitted, Some(Slot::Motor));
    }
}

#[test]
fn workshop_clicks_snap_to_the_visible_hub() {
    use tango_core::{cargo::ItemKind, rover::parts::Slot};
    let mut app = desk();
    app.init_resource::<crate::focus::Focus>().add_systems(Update, crate::camera::place.after(crate::play::simulate));
    let camera = app.world_mut().spawn((crate::MainCam, Transform::default(), Projection::default())).id();
    let game = &mut app.world_mut().resource_mut::<Play>().game;
    let bush = game.items[game.item_of(ItemKind::BushWheel).unwrap()].pos.xz();
    game.place_rover(bush - Vec2::X * 2.0, 0.0);
    frames(&mut app, 90);
    let window = app.world_mut().spawn((Window { resolution: (960, 600).into(), ..default() }, PrimaryWindow)).id();
    hold(&mut app, "H", 0.1);
    let click = |app: &mut App, x: f64, y: f64| {
        app.world_mut().get_mut::<Window>(window).unwrap()
            .set_physical_cursor_position(Some((x*2.+16., y*2.+14.).into()));
        hold(app, "CLICK", 0.1);
        frames(app, 2);
    };
    click(&mut app, 230., 54.);
    let picture = |app: &App| {
        let p = play(app);
        p.workshop.as_ref().unwrap().draw(p)
    };
    let preview = picture(&app);
    assert_eq!(preview.dots[10*preview.wide+32], crate::overlay::AMBER);
    // The actual camera must put the hub under its clickable socket.
    let p = play(&app);
    let view = p.workshop.as_ref().unwrap().view(&p.game);
    let (at, rot) = p.game.shown_rover();
    let hub = at + p.hoist() + rot * view.spec.place(Slot::Wheel(2), ItemKind::BushWheel).0;
    let local = app.world().get::<Transform>(camera).unwrap().compute_affine().inverse().transform_point3(hub);
    let Projection::Perspective(lens) = app.world().get::<Projection>(camera).unwrap() else { panic!() };
    assert!(-local.z > lens.near);
    let xy = Vec2::new(232.,143.) + local.truncate()*Vec2::new(150.,-150.)/(-local.z*(lens.fov*0.5).tan());
    assert!(xy.distance(view.point(Slot::Wheel(2)).as_vec2()) < 1.5);
    click(&mut app, 10., 10.);
    assert_eq!(play(&app).game.nearby_parts().count(), 4);
    // Hit the rear left tread away from its socket marker.
    click(&mut app, 64., 161.);
    let game = &play(&app).game;
    assert_eq!(game.nearby_parts().count(), 3);
    assert!(game.items.iter().any(|it| it.kind == ItemKind::BushWheel && it.fitted == Some(Slot::Wheel(2))));
    let fitted = picture(&app);
    click(&mut app, 64., 161.);
    let selected = picture(&app);
    let tread = 161*selected.wide+64;
    assert!(selected.dots[tread][0] > fitted.dots[tread][0]);
    assert_eq!(play(&app).game.stored_parts().count(), 1);
    pad_with(&mut app, |r| r.set(Btn::Rb, true), 2);
    let silhouette = |s: &crate::overlay::Sheet| s.dots.chunks_exact(s.wide).skip(30).take(172)
        .flat_map(|line| &line[8..180]).copied().collect::<Vec<_>>();
    assert!(silhouette(&picture(&app)) != silhouette(&selected));
    hold(&mut app, "Q", 0.1);
    assert!(silhouette(&picture(&app)) == silhouette(&selected));
    click(&mut app, 64., 161.);
    let game = &play(&app).game;
    assert!(game.stored_parts().any(|i| game.items[i].kind == ItemKind::BushWheel));
    hold(&mut app, "BACKSPACE", 0.1);
    assert!(play(&app).game.items.iter().any(|it| it.kind == ItemKind::BushWheel && it.fitted == Some(Slot::Wheel(2))));
}

#[test]
fn workshop_drag_and_part_first_swap_only_touch_one_hub() {
    use tango_core::{cargo::ItemKind, rover::parts::Slot};
    let mut app = desk();
    let game = &mut app.world_mut().resource_mut::<Play>().game;
    let bush = game.items[game.item_of(ItemKind::BushWheel).unwrap()].pos.xz();
    game.place_rover(bush - Vec2::X * 2., 0.);
    frames(&mut app, 90);
    let window = app.world_mut().spawn((Window { resolution: (1280, 720).into(), ..default() }, PrimaryWindow)).id();
    hold(&mut app, "H", 0.1);
    let aim = |app: &mut App, x: f64, y: f64| {
        app.world_mut().get_mut::<Window>(window).unwrap()
            .set_physical_cursor_position(Some(((x-231.5)*2.4+640., (y-142.5)*2.4+360.).into()));
    };
    let single = |app: &App| {
        let game = &play(app).game;
        assert_eq!(game.nearby_parts().count(), 3);
        assert!(game.items.iter().any(|it| it.kind == ItemKind::BushWheel && it.fitted == Some(Slot::Wheel(2))));
    };
    aim(&mut app, 230., 54.);
    app.world_mut().resource_mut::<ButtonInput<MouseButton>>().press(MouseButton::Left);
    frames(&mut app, 2);
    aim(&mut app, 64., 161.);
    app.world_mut().resource_mut::<AccumulatedMouseMotion>().delta = Vec2::ONE;
    frames(&mut app, 2);
    assert_eq!(play(&app).game.nearby_parts().count(), 4);
    app.world_mut().resource_mut::<ButtonInput<MouseButton>>().release(MouseButton::Left);
    frames(&mut app, 2);
    single(&app);
    hold(&mut app, "BACKSPACE", 0.1);
    hold(&mut app, "CLICK", 0.1);
    frames(&mut app, 2);
    aim(&mut app, 230., 54.);
    hold(&mut app, "CLICK", 0.1);
    frames(&mut app, 2);
    hold(&mut app, "ENTER", 0.1);
    single(&app);
}

#[test]
fn workshop_previews_and_swaps_just_one_axle() {
    use tango_core::cargo::ItemKind;
    let mut app = desk();
    let game = &mut app.world_mut().resource_mut::<Play>().game;
    let bush = game.items[game.item_of(ItemKind::BushWheel).unwrap()].pos.xz();
    game.place_rover(bush - Vec2::X * 2., 0.);
    frames(&mut app, 90);
    let window = app.world_mut().spawn((Window { resolution: (960, 600).into(), ..default() }, PrimaryWindow)).id();
    for key in ["H", "ENTER"] { hold(&mut app, key, 0.1); }
    let tap = |app: &mut App, btn| pad_with(app, |raw| raw.set(btn, true), 2);
    let wide = |spec: &tango_core::rover::RoverSpec| spec.wheels.iter().map(|w| w.radius() > 0.16).collect::<Vec<_>>();
    tap(&mut app, Btn::Right);
    let p = play(&app);
    let bench = p.workshop.as_ref().unwrap();
    assert_eq!(wide(&bench.view(&p.game).spec), [true, true, false, false]);
    assert_eq!(wide(&p.game.rover.spec), [false; 4]);
    bench.draw(p);
    tap(&mut app, Btn::Right);
    tap(&mut app, Btn::A);
    assert_eq!(wide(&play(&app).game.rover.spec), [false, false, true, true]);
    assert_eq!(play(&app).game.nearby_parts().count(), 2);
    tap(&mut app, Btn::X);
    assert_eq!(play(&app).game.nearby_parts().count(), 4);
    hold(&mut app, "ENTER", 0.1);
    app.world_mut().get_mut::<Window>(window).unwrap()
        .set_physical_cursor_position(Some((204., 48.).into()));
    hold(&mut app, "CLICK", 0.1);
    assert_eq!(wide(&play(&app).game.rover.spec), [true, true, false, false]);
    hold(&mut app, "ESC", 0.1);
    hold(&mut app, "W", 1.);
    assert!(play(&app).game.rover.speed() > 1.);
}

#[test]
fn workshop_turns_the_same_four_tyres_into_duals_or_all_round_bush_wheels() {
    use tango_core::{cargo::ItemKind, game::save::{snapshot, reopen_with}, rover::parts::Slot};
    let mut app = desk();
    let game = &mut app.world_mut().resource_mut::<Play>().game;
    let bush = game.items[game.item_of(ItemKind::BushWheel).unwrap()].pos.xz();
    game.place_rover(bush - Vec2::X * 2., 0.);
    frames(&mut app, 90);
    for key in ["H", "RIGHT", "ENTER"] { hold(&mut app, key, 0.1); }
    let p = play(&app);
    let bench = p.workshop.as_ref().unwrap();
    let view = bench.view(&p.game);
    assert!(view.spec.wheels[2..].iter().all(|w| w.twin));
    assert_ne!(view.point(Slot::Twin(2)), view.point(Slot::Wheel(2)));
    assert!(!p.game.rover.spec.wheels[2].twin);
    bench.draw(p);
    let tap = |app: &mut App, btn| pad_with(app, |raw| raw.set(btn, true), 2);
    tap(&mut app, Btn::A);
    let game = &play(&app).game;
    let wide = game.current_build();
    assert!(wide.parts.contains(&(Slot::Twin(3), ItemKind::BushWheel)));
    assert_eq!(game.stored_parts().count(), 2);
    assert_eq!(game.nearby_parts().count(), 0);
    // The short rack cannot take four loose tyres. Leave all four where they were.
    for key in ["F", "ENTER", "ESC", "BACKSPACE", "F", "P"] { hold(&mut app, key, 0.1); }
    let game = &play(&app).game;
    assert!(game.packing_list(&wide).is_err());
    assert_eq!(game.nearby_parts().filter(|&i| !game.on_rover(i)).count(), 4);
    for key in ["ESC", "LEFT"] { hold(&mut app, key, 0.1); }
    fit_selected(&mut app);
    assert!(play(&app).game.rover.spec.wheels.iter().all(|w| !w.twin && w.radius() > 0.16));
    for key in ["F", "ENTER", "ESC"] { hold(&mut app, key, 0.1); }
    hold(&mut app, "W", 1.);
    let game = &play(&app).game;
    assert!(game.rover.speed() > 1.);
    assert!(wide.parts.iter().all(|part| game.current_build().parts.contains(part)));
    let (resumed, exact) = reopen_with(&snapshot(game).unwrap(), |_| crate::test_island::new_world()).unwrap();
    assert!(exact && resumed.rover.spec.wheels[2..].iter().all(|w| w.twin));
}

#[test]
fn field_workshop_exchanges_real_sets_and_drives_away() {
    use tango_core::{cargo::ItemKind, rover::parts::fitted};
    let mut app = desk();
    let game = &mut app.world_mut().resource_mut::<Play>().game;
    let bush = game.items[game.item_of(ItemKind::BushWheel).unwrap()].pos.xz();
    game.place_rover(bush - Vec2::X * 2.0, 0.0);
    frames(&mut app, 90);
    let hints = crate::hints::wanted(play(&app), false);
    assert!(hints.iter().any(|h| h.does.contains("workshop")), "{hints:?}");
    hold(&mut app, "H", 0.1);
    let clock = play(&app).game.clock;
    hold(&mut app, "DOWN", 0.1);
    hold(&mut app, "UP", 0.1);
    fit_selected(&mut app);
    let count = |app: &App, kind| fitted(&play(app).game.items).filter(|(_, _, k)| *k == kind).count();
    assert_eq!(count(&app, ItemKind::BushWheel), 4);
    assert_eq!(play(&app).game.clock, clock);
    pad_with(&mut app, |r| r.set(Btn::A, true), 2);
    pad_with(&mut app, |r| r.set(Btn::A, true), 2);
    assert_eq!(count(&app, ItemKind::RoadWheel), 4);
    // Browse past the set to just one front wheel.
    pad_with(&mut app, |r| r.set(Btn::A, true), 2);
    pad_with(&mut app, |r| r.set(Btn::Down, true), 2);
    pad_with(&mut app, |r| r.set(Btn::B, true), 2);
    assert_eq!(count(&app, ItemKind::BushWheel), 0);
    assert!(play(&app).workshop.is_some());
    pad_with(&mut app, |r| r.set(Btn::A, true), 2);
    pad_with(&mut app, |r| r.set(Btn::Down, true), 2);
    pad_with(&mut app, |r| r.set(Btn::A, true), 2);
    assert_eq!(count(&app, ItemKind::BushWheel), 1);
    pad_with(&mut app, |r| r.set(Btn::B, true), 2);
    frames(&mut app, 60);
    pad_with(&mut app, |r| r.set(Btn::B, true), 2);
    fit_selected(&mut app);
    assert_eq!(count(&app, ItemKind::BushWheel), 4);
    hold(&mut app, "ESC", 0.1);
    hold(&mut app, "W", 1.0);
    assert!(play(&app).game.rover.speed() > 1.0);
}

#[test]
fn workshop_can_choose_high_jets_even_with_both_sides_free() {
    use tango_core::island::tagged;
    let mut app = desk();
    let game = &mut app.world_mut().resource_mut::<Play>().game;
    for tag in ["ladder-frame", "frame-wheel-a", "frame-wheel-b"] {
        let i = tagged(&game.items, tag).unwrap();
        assert!(game.fit(i).is_none());
    }
    let jets = game.items[tagged(&game.items, "jet-a").unwrap()].pos.xz();
    game.place_rover(jets + Vec2::new(1.9, -1.4), 0.);
    frames(&mut app, 120);
    for key in ["H", "ENTER"] { hold(&mut app, key, 0.1); }
    let p = play(&app);
    let spec = &p.workshop.as_ref().unwrap().view(&p.game).spec;
    assert!(spec.bolted[..2].iter().all(Option::is_some));
    assert_eq!(spec.pylons, [false; 2]);
    for key in ["RIGHT", "ENTER"] { hold(&mut app, key, 0.1); }
    let spec = &play(&app).game.rover.spec;
    assert_eq!(spec.pylons, [true; 2]);
    assert_eq!(spec.bolted, [None; 3]);
    // Lower the same pair to the flanks, then put them back overhead.
    for raised in [false, true] {
        for key in ["M", "ENTER"] { hold(&mut app, key, 0.1); }
        let game = &play(&app).game;
        assert_eq!(game.rover.spec.pylons, [raised; 2]);
        assert!(game.rover.spec.bolted[..2].iter().all(|k| k.is_some() != raised));
        assert_eq!(game.stored_parts().count(), 0);
    }
}

#[test]
fn workshop_drag_between_tyres_swaps_on_release() {
    use tango_core::{cargo::ItemKind, rover::parts::{in_slot,Slot::Wheel}};
    let mut app = desk();
    let game = &mut app.world_mut().resource_mut::<Play>().game;
    let bush = game.items[game.item_of(ItemKind::BushWheel).unwrap()].pos.xz();
    game.place_rover(bush - Vec2::X * 2., 0.);
    frames(&mut app, 90);
    let window = app.world_mut().spawn((Window { resolution: (960, 600).into(), ..default() }, PrimaryWindow)).id();
    for key in ["H","ENTER","RIGHT","ENTER"] { hold(&mut app,key,0.1); }
    let p = play(&app);
    let view = p.workshop.as_ref().unwrap().view(&p.game);
    let [a,b] = [0,2].map(|n| view.point(Wheel(n)));
    let hubs = |app: &App| [0,1,2,3].map(|n| in_slot(&play(app).game.items,Wheel(n)).unwrap());
    let original = hubs(&app);
    let cursor = |app: &mut App, pos: IVec2| {
        app.world_mut().get_mut::<Window>(window).unwrap()
            .set_physical_cursor_position(Some((pos.x as f64*2.+16.,pos.y as f64*2.+14.).into()));
    };
    cursor(&mut app,a);
    app.world_mut().resource_mut::<ButtonInput<MouseButton>>().press(MouseButton::Left);
    frames(&mut app,1);
    cursor(&mut app,b);
    app.world_mut().resource_mut::<AccumulatedMouseMotion>().delta = Vec2::ONE;
    frames(&mut app,1);
    assert_eq!(hubs(&app),original);
    let p = play(&app);
    let bench = p.workshop.as_ref().unwrap();
    bench.draw(p);
    assert!(bench.floating(&p.game).is_some());
    app.world_mut().resource_mut::<ButtonInput<MouseButton>>().release(MouseButton::Left);
    frames(&mut app,1);
    let [fl,fr,rl,rr] = original;
    assert_eq!(hubs(&app),[rl,fr,fl,rr]);
}

#[test]
fn workshop_trades_steering_axles_and_drives_with_the_new_pivot() {
    use tango_core::{cargo::ItemKind, rover::parts::{in_slot,Slot::Wheel}};
    let mut app = desk();
    let game = &mut app.world_mut().resource_mut::<Play>().game;
    let frame = game.items[game.item_of(ItemKind::LadderFrame).unwrap()].pos.xz();
    game.place_rover(frame - Vec2::Y * 1.9, 0.);
    frames(&mut app, 60);
    for key in ["H","RIGHT"] { hold(&mut app,key,0.1); }
    fit_selected(&mut app);
    let hubs = |app: &App| [2,3,4,5].map(|n| in_slot(&play(app).game.items,Wheel(n)).unwrap());
    let original = hubs(&app);
    let [a,b,c,d] = original;
    pad_with(&mut app, |r| r.rt = 1., 2);
    let p = play(&app);
    let bench = p.workshop.as_ref().unwrap();
    assert!(bench.view(&p.game).spec.wheels[2..4].iter().all(|w| w.swivel));
    assert_eq!(hubs(&app),original);
    pad_with(&mut app, |r| r.set(Btn::A,true), 2);
    assert_eq!(hubs(&app),[c,d,a,b]);
    pad_with(&mut app, |r| r.set(Btn::X,true), 2);
    assert_eq!(hubs(&app),original);
    for key in ["M","ENTER","ESC"] { hold(&mut app,key,0.1); }
    assert_eq!(hubs(&app),[c,d,a,b]);
    hold(&mut app,"W D",0.45);
    let r = &play(&app).game.rover;
    assert!(r.speed() > 0.5);
    assert!(r.wheels[0].steer*r.wheels[2].steer > 0.001);
    assert_eq!(r.wheels[4].steer,0.);
}

#[test]
fn crab_walk_from_the_mantel_workbench() {
    use tango_core::cargo::ItemKind;
    let mut app = desk();
    let game = &mut app.world_mut().resource_mut::<Play>().game;
    let frame = game.items[game.item_of(ItemKind::LadderFrame).unwrap()].pos.xz();
    game.place_rover(frame - Vec2::Y * 1.9, 0.);
    frames(&mut app, 60);
    for key in ["H", "DOWN", "ENTER"] { hold(&mut app, key, 0.1); }
    let p = play(&app);
    let bench = p.workshop.as_ref().unwrap();
    bench.draw(p);
    assert!(bench.view(&p.game).spec.can_crab());
    assert!(!p.game.rover.spec.can_crab());
    frames(&mut app, 2);
    hold(&mut app, "ENTER", 0.1);
    assert!(play(&app).game.rover.spec.can_crab());
    hold(&mut app, "ESC", 0.1);
    assert!(play(&app).at_the_wheel());
    let hints = crate::hints::wanted(play(&app), false);
    assert!(hints.iter().any(|h| h.does.contains("crab") && h.key.contains("SHIFT")), "{hints:?}");
    let start = play(&app).game.rover.pos;
    hold(&mut app, "W D SHIFT", 1.);
    let r = &play(&app).game.rover;
    println!("Mantel {:?} heading {}", r.pos - start, r.heading());
    assert!(r.pos.x > start.x + 0.3 && r.heading().abs() < 0.15);
}

#[test]
fn field_workshop_tries_both_rear_axles_and_drives_away() {
    use tango_core::cargo::ItemKind;
    let mut app = desk();
    let game = &mut app.world_mut().resource_mut::<Play>().game;
    let frame = game.items[game.item_of(ItemKind::LadderFrame).unwrap()].pos.xz();
    game.place_rover(frame - Vec2::Y * 1.9, 0.0);
    frames(&mut app, 60);
    hold(&mut app, "H", 0.1);
    fit_selected(&mut app);
    let spec = &play(&app).game.rover.spec;
    assert_eq!(spec.tyres().count(), 6);
    assert!(spec.wheels[4..].iter().all(|w| !w.swivel));
    hold(&mut app, "BACKSPACE", 0.1);
    assert_eq!(play(&app).game.rover.spec.wheels.len(), 4);
    hold(&mut app, "RIGHT", 0.1);
    fit_selected(&mut app);
    let spec = &play(&app).game.rover.spec;
    assert_eq!(spec.tyres().count(), 6);
    assert!(spec.wheels[4..].iter().all(|w| w.swivel));
    let installed = |app: &App| tango_core::rover::parts::fitted(&play(app).game.items).collect::<Vec<_>>();
    let long = installed(&app);
    pad_with(&mut app, |r| r.set(Btn::Left, true), 2);
    pad_with(&mut app, |r| r.set(Btn::A, true), 2);
    pad_with(&mut app, |r| r.set(Btn::A, true), 2);
    assert_eq!(play(&app).game.rover.spec.wheels.len(), 4);
    let game = &play(&app).game;
    let loose: Vec<_> = game.workshop_parts().collect();
    for &(i, _, kind) in &long {
        if matches!(kind, ItemKind::LadderFrame | ItemKind::SwivelWheel) {
            assert!(loose.contains(&i));
        }
    }
    pad_with(&mut app, |r| r.set(Btn::X, true), 2);
    assert_eq!(installed(&app), long);
    hold(&mut app, "BACKSPACE", 0.1);
    assert_eq!(play(&app).game.rover.spec.wheels.len(), 4);
    fit_selected(&mut app);
    assert_eq!(installed(&app), long);
    hold(&mut app, "ESC", 0.1);
    hold(&mut app, "W", 0.8);
    assert!(play(&app).game.rover.speed() > 1.0);
}

#[test]
fn workshop_moves_chompy_to_reach_across_the_verge() {
    use tango_core::{arm::Socket, cargo::{Item, ItemKind}, game::save::{snapshot, reopen_with}};
    let mut app = desk();
    let game = &mut app.world_mut().resource_mut::<Play>().game;
    game.place_rover(game.world.plots.halls[0].centre, 0.);
    frames(&mut app, 60);
    for key in ["H", "C", "LEFT"] { hold(&mut app,key,0.1); }
    let p = play(&app);
    let bench = p.workshop.as_ref().unwrap();
    bench.draw(p);
    assert!(bench.view(&p.game).arm.spec.base.x < -0.13);
    assert_eq!(p.game.rover.socket, Socket::Centre);
    for key in ["ENTER","F","ENTER","ESC","C","RIGHT","ENTER"] { hold(&mut app,key,0.1); }
    assert_eq!(play(&app).game.rover.socket, Socket::Centre);
    for btn in [Btn::R3, Btn::A] { pad_with(&mut app, |raw| raw.set(btn,true), 2); }
    assert_eq!(play(&app).game.rover.socket, Socket::Left);
    pad_with(&mut app, |raw| raw.set(Btn::X,true), 2);
    assert_eq!(play(&app).game.arm.spec.base.x,0.);
    pad_with(&mut app, |raw| raw.lt = 1., 2);
    for btn in [Btn::Right, Btn::A, Btn::B] { pad_with(&mut app, |raw| raw.set(btn,true), 2); }
    let (mut game, exact) = reopen_with(&snapshot(&play(&app).game).unwrap(), |_| crate::test_island::new_world()).unwrap();
    assert!(exact);
    assert_eq!(game.rover.socket, Socket::Right);
    assert_eq!(game.builds[0].socket, Socket::Left);
    let at = game.rover.pos + game.rover.rot * Vec3::new(1.02,0.,game.arm.spec.base.z);
    let ball = game.items.len();
    game.items.push(Item::on_ground(ItemKind::Ball,&game.world,at.x,at.z,0.));
    let mut app = desk_with(Play::new(game,true));
    follow_rover(&mut app);
    frames(&mut app,30);
    hold(&mut app,"LOOK300x0",0.1);
    frames(&mut app,30);
    // Try the same shot from the opposite socket, without moving the rover.
    for key in ["H", "F", "ENTER", "ESC"] { hold(&mut app,key,0.1); }
    frames(&mut app,10);
    assert_eq!(play(&app).game.rover.socket, Socket::Left);
    assert_eq!(play(&app).chomp.item, Some((ball, Some(tango_core::chompy::Balk::Far))));
    hold(&mut app,"CLICK",0.1);
    frames(&mut app,120);
    assert!(play(&app).game.arm.held.is_none());
    hold(&mut app,"H",0.1);
    let window = app.world_mut().spawn((Window { resolution: (960, 600).into(), ..default() }, PrimaryWindow)).id();
    assert!(play(&app).workshop.is_some(), "{:?}", play(&app).game.arm.chompy.task);
    for (x,y) in [(62.,15.), (404.,101.)] {
        app.world_mut().get_mut::<Window>(window).unwrap()
            .set_physical_cursor_position(Some((x*2.+16., y*2.+14.).into()));
        hold(&mut app,"CLICK",0.1);
        frames(&mut app,2);
    }
    hold(&mut app,"ESC",0.1);
    frames(&mut app,10);
    assert_eq!(play(&app).game.rover.socket, Socket::Right);
    hold(&mut app,"CLICK",0.1);
    frames(&mut app,120);
    let p = play(&app);
    assert_eq!(p.game.arm.held.map(|h| h.item),Some(ball),"{:?} {:?} {:?}",p.chomp.item,p.view,p.game.arm.chompy.task);
}

#[test]
fn workshop_builds_preview_restore_and_drive_after_reopening() {
    use tango_core::{cargo::ItemKind, game::save::{snapshot, reopen_with}};
    let mut app = desk();
    let game = &mut app.world_mut().resource_mut::<Play>().game;
    let frame = game.items[game.item_of(ItemKind::LadderFrame).unwrap()].pos.xz();
    game.place_rover(frame - Vec2::Y * 1.9, 0.0);
    frames(&mut app, 60);
    let window = app.world_mut().spawn((Window { resolution: (960, 600).into(), ..default() }, PrimaryWindow)).id();
    let click = |app: &mut App, x: f64, y: f64| {
        app.world_mut().get_mut::<Window>(window).unwrap()
            .set_physical_cursor_position(Some((x*2.+16., y*2.+14.).into()));
        hold(app, "CLICK", 0.1);
        frames(app, 2);
    };
    hold(&mut app, "H", 0.1);
    let short = play(&app).game.current_build();
    click(&mut app, 400., 15.);
    click(&mut app, 420., 50.);
    assert_eq!(play(&app).game.builds[0], short);
    click(&mut app, 400., 15.);
    hold(&mut app, "RIGHT", 0.1);
    fit_selected(&mut app);
    let long = play(&app).game.current_build();
    assert_eq!(long.parts.len(), short.parts.len()+3);
    let tap = |app: &mut App, btn| pad_with(app, |raw| raw.set(btn, true), 2);
    for btn in [Btn::R3, Btn::Right, Btn::A, Btn::B, Btn::Down, Btn::A, Btn::Up] {
        tap(&mut app, btn);
    }
    let p = play(&app);
    assert_eq!(p.game.builds[0], short);
    assert_eq!(p.game.builds[1], long);
    assert_eq!(p.workshop.as_ref().unwrap().view(&p.game).spec.links, 0);
    assert_eq!(p.game.rover.spec.links, 1);
    tap(&mut app, Btn::A);
    assert_eq!(play(&app).game.current_build(), short);
    hold(&mut app, "ESC", 0.1);
    frames(&mut app, 30);
    let (mut game, exact) = reopen_with(&snapshot(&play(&app).game).unwrap(), |_| crate::test_island::new_world()).unwrap();
    assert!(exact);
    game.place_rover(game.world.plots.halls[0].centre, 0.0);
    let mut app = desk_with(Play::new(game, true));
    frames(&mut app, 60);
    for key in ["H", "F", "DOWN", "E"] { hold(&mut app, key, 0.1); }
    let p = play(&app);
    let bench = p.workshop.as_ref().unwrap();
    assert_eq!(bench.view(&p.game).spec.links, 1);
    let sheet = bench.draw(p);
    // The proposed extension is outlined over the parked rover.
    assert!(sheet.dots.chunks_exact(sheet.wide).skip(30).take(172)
        .any(|line| line[8..180].contains(&crate::overlay::AMBER)));
    hold(&mut app, "ENTER", 0.1);
    assert_eq!(play(&app).game.current_build(), long);
    hold(&mut app, "BACKSPACE", 0.1);
    assert_eq!(play(&app).game.current_build(), short);
    for key in ["F", "DOWN", "ENTER", "ESC"] { hold(&mut app, key, 0.1); }
    hold(&mut app, "W", 0.8);
    assert_eq!(play(&app).game.current_build(), long);
    assert!(play(&app).game.rover.speed() > 1.0);
}

#[test]
fn workshop_builds_trade_hubs_and_leave_missing_tyres_in_the_field() {
    use tango_core::{cargo::ItemKind, rover::parts::fitted};
    let mut app = desk();
    let game = &mut app.world_mut().resource_mut::<Play>().game;
    let bush = game.items[game.item_of(ItemKind::BushWheel).unwrap()].pos.xz();
    game.place_rover(bush - Vec2::X * 2., 0.);
    frames(&mut app, 90);
    let installed = |app: &App| fitted(&play(app).game.items).collect::<Vec<_>>();
    keys(&mut app, "H ENTER DOWN ENTER");
    let one = installed(&app);
    keys(&mut app, "F ENTER ESC BACKSPACE ENTER DOWN RIGHT ENTER");
    let other = installed(&app);
    assert_ne!(one, other);
    keys(&mut app, "F ENTER");
    // The two fitted wheels trade hubs even with spare tyres nearby.
    let swapped = installed(&app);
    assert_eq!(swapped.iter().map(|(i,_,_)| i).collect::<Vec<_>>(), other.iter().map(|(i,_,_)| i).collect::<Vec<_>>());
    assert!(one.iter().all(|(_,s,k)| swapped.iter().any(|(_,t,l)| (s,k)==(t,l))));
    keys(&mut app, "BACKSPACE");
    assert_eq!(installed(&app), other);
    keys(&mut app, "BACKSPACE ESC");
    let game = &mut app.world_mut().resource_mut::<Play>().game;
    game.place_rover(game.world.plots.halls[0].centre, 0.);
    frames(&mut app, 60);
    let road = installed(&app);
    keys(&mut app, "H F P ENTER");
    let game = &play(&app).game;
    assert!(game.packing_list(&game.builds[0]).unwrap_err().contains(ItemKind::BushWheel.name()));
    assert!(game.build_order(&game.builds[0]).unwrap_err().contains(ItemKind::BushWheel.name()));
    assert_eq!(installed(&app), road);
    assert_eq!(game.stored_parts().count(), 0);
}

#[test]
fn workshop_packs_a_real_spare_and_drives_it_away() {
    use tango_core::cargo::ItemKind;
    let mut app = desk();
    let game = &mut app.world_mut().resource_mut::<Play>().game;
    let bush = game.items[game.item_of(ItemKind::BushWheel).unwrap()].pos.xz();
    game.place_rover(bush - Vec2::X * 2., 0.);
    frames(&mut app, 90);
    hold(&mut app, "H", 0.1);
    hold(&mut app, "TAB", 0.1);
    let i = play(&app).game.stored_parts().next().unwrap();
    hold(&mut app, "P", 0.1);
    hold(&mut app, "RIGHT", 0.1);
    hold(&mut app, "ENTER", 0.1);
    assert!(play(&app).game.on_rover(i));
    frames(&mut app, 3);
    hold(&mut app, "ENTER", 0.1);
    assert_eq!(play(&app).game.stored_parts().count(), 3);
    pad_with(&mut app, |r| r.set(Btn::X,true), 2);
    assert_eq!(play(&app).game.stored_parts().count(), 4);
    pad_with(&mut app, |r| r.set(Btn::A,true), 2);
    pad_with(&mut app, |r| r.set(Btn::Down,true), 2);
    pad_with(&mut app, |r| r.set(Btn::A,true), 2);
    assert_eq!(play(&app).game.stored_parts().count(), 4);
    pad_with(&mut app, |r| r.set(Btn::A,true), 2);
    hold(&mut app,"ESC",0.1);
    frames(&mut app, 3);
    hold(&mut app,"ESC",0.1);
    frames(&mut app, 3);
    assert!(play(&app).workshop.is_none());
    let start = play(&app).game.rover.pos;
    hold(&mut app,"W",1.5);
    let game = &play(&app).game;
    assert!(game.rover.pos.distance(start) > 1., "{start:?} {:?} {:?}",game.rover.pos,game.rover.vel);
    assert!(game.on_rover(i));
    follow_rover(&mut app);
    hold(&mut app, "SPACE", 1.5);
    frames(&mut app, 40);
    assert_eq!(play(&app).chomp.item, Some((i,None)));
    hold(&mut app, "CLICK", 0.1);
    frames(&mut app, 150);
    assert_eq!(play(&app).game.arm.held.map(|h| h.item), Some(i));
    hold(&mut app, "SPACE", 0.1);
    hold(&mut app, "CLICK", 0.1);
    frames(&mut app, 150);
    assert!(play(&app).game.items[i].fitted.is_some());
}

fn depot_with_floats() -> (App, [usize; 2]) {
    use tango_core::cargo::{Item, ItemKind};
    let mut app = desk();
    let game = &mut app.world_mut().resource_mut::<Play>().game;
    game.place_rover(game.world.plots.halls[0].centre, 0.);
    let floats = ["float-a", "float-b"].map(|tag| tango_core::island::tagged(&game.items, tag).unwrap());
    for (i, side) in floats.into_iter().zip([-1., 1.]) {
        let p = game.rover.pos + Vec3::X * side;
        let it = Item::on_ground(ItemKind::Float, &game.world, p.x, p.z, 0.);
        game.items[i].stand(it.pos, it.rot);
    }
    frames(&mut app, 60);
    (app, floats)
}

#[test]
fn workshop_loads_two_floats_side_by_side() {
    let (mut app, floats) = depot_with_floats();
    let window = app.world_mut().spawn((Window { resolution: (960, 600).into(), ..default() }, PrimaryWindow)).id();
    hold(&mut app, "H", 0.1);
    for (x,y) in [(140.,14.),(390.,213.),(390.,213.)] {
        app.world_mut().get_mut::<Window>(window).unwrap()
            .set_physical_cursor_position(Some((x*2.+16., y*2.+14.).into()));
        hold(&mut app, "CLICK", 0.1);
        frames(&mut app, 2);
    }
    let game = &play(&app).game;
    assert!(floats.iter().all(|&i| game.on_rover(i)));
    assert!(game.rack_bounds(floats[0]).0.x * game.rack_bounds(floats[1]).0.x < 0.);
    pad_with(&mut app, |r| r.set(Btn::L3, true), 2);
    hold(&mut app, "ESC", 0.1);
    assert!(play(&app).workshop.is_none());
    frames(&mut app, 120);
    let game = &play(&app).game;
    assert!(floats.iter().all(|&i| game.on_rover(i)), "{:?}", floats.map(|i| game.rack_bounds(i)));
}

#[test]
fn workshop_spares_travel_to_the_depot_through_a_save() {
    use tango_core::{cargo::ItemKind, game::save::{snapshot, reopen_with}, rover::parts::fitted};
    let mut app = desk();
    let game = &mut app.world_mut().resource_mut::<Play>().game;
    let bush = game.items[game.item_of(ItemKind::BushWheel).unwrap()].pos.xz();
    game.place_rover(bush - Vec2::X * 2.0, 0.0);
    frames(&mut app, 90);
    hold(&mut app, "H", 0.1);
    let game = &play(&app).game;
    let spares: Vec<_> = game.nearby_parts().map(|i| (i, game.items[i].pos)).collect();
    assert_eq!(spares.len(), 4);
    hold(&mut app, "TAB", 0.1);
    assert_eq!(play(&app).game.nearby_parts().count(), 0);
    pad_with(&mut app, |r| r.set(Btn::X, true), 2);
    let game = &play(&app).game;
    assert_eq!(game.nearby_parts().map(|i| (i, game.items[i].pos)).collect::<Vec<_>>(), spares);
    pad_with(&mut app, |r| r.set(Btn::Y, true), 2);
    hold(&mut app, "ESC", 0.1);
    frames(&mut app, 30);
    let (mut game, exact) = reopen_with(&snapshot(&play(&app).game).unwrap(), |_| crate::test_island::new_world()).unwrap();
    assert!(exact);
    assert!(game.stored_parts().eq(spares.iter().map(|&(i, _)| i)));
    game.place_rover(game.world.plots.halls[0].centre, 0.0);
    let mut app = desk_with(Play::new(game, true));
    frames(&mut app, 60);
    hold(&mut app, "H", 0.1);
    hold(&mut app, "ENTER", 0.1);
    // Enter the rear pair from the rightmost button, then its right socket.
    hold(&mut app, "LEFT", 0.1);
    hold(&mut app, "DOWN", 0.1);
    hold(&mut app, "RIGHT", 0.1);
    hold(&mut app, "ENTER", 0.1);
    assert!(spares.iter().any(|&(i, _)| play(&app).game.items[i].fitted == Some(tango_core::rover::parts::Slot::Wheel(3))));
    hold(&mut app, "BACKSPACE", 0.1);
    fit_selected(&mut app);
    let game = &play(&app).game;
    assert!(spares.iter().all(|&(i, _)| game.items[i].fitted.is_some()));
    assert_eq!(game.stored_parts().count(), 4);
    assert!(game.stored_parts().all(|i| game.items[i].kind == ItemKind::RoadWheel));
    hold(&mut app, "ESC", 0.1);
    hold(&mut app, "W", 0.8);
    assert_eq!(fitted(&play(&app).game.items).filter(|(_, _, k)| *k == ItemKind::BushWheel).count(), 4);
    assert!(play(&app).game.rover.speed() > 1.0);
}

#[test]
fn depot_workshop_stores_a_part_and_refits_the_same_one() {
    use tango_core::rover::parts::fitted;
    let mut app = desk();
    let game = &mut app.world_mut().resource_mut::<Play>().game;
    game.place_rover(game.world.plots.halls[0].centre, 0.0);
    frames(&mut app, 60);
    let before: Vec<_> = fitted(&play(&app).game.items).collect();
    hold(&mut app, "H", 0.1);
    hold(&mut app, "UP", 0.1);
    fit_selected(&mut app);
    assert_eq!(fitted(&play(&app).game.items).count(), before.len() - 1);
    frames(&mut app, 2);
    fit_selected(&mut app);
    assert_eq!(fitted(&play(&app).game.items).collect::<Vec<_>>(), before);
}

#[test]
fn workshop_pack_build_takes_both_floats_without_refitting() {
    use tango_core::rover::parts::Slot;
    let (mut app, floats) = depot_with_floats();
    let road = play(&app).game.current_build();
    keys(&mut app, "H TAB ENTER ENTER F ENTER ESC BACKSPACE F P");
    let p = play(&app);
    assert_eq!(p.game.stored_parts().count(), 2);
    assert_eq!(p.game.current_build(), road);
    let sheet = p.workshop.as_ref().unwrap().draw(p);
    assert!(sheet.dots.chunks_exact(sheet.wide).skip(43).take(160)
        .any(|line| line[8..180].contains(&crate::overlay::AMBER)));
    let tap = |app: &mut App, btn| pad_with(app, |raw| raw.set(btn, true), 2);
    for btn in [Btn::B, Btn::L3, Btn::A] { tap(&mut app, btn); }
    assert!(floats.iter().all(|&i| play(&app).game.on_rover(i)));
    tap(&mut app, Btn::X);
    assert_eq!(play(&app).game.stored_parts().count(), 2);
    // With one aboard, top up from the card using the mouse.
    keys(&mut app, "ENTER F");
    let window = app.world_mut().spawn((Window { resolution: (960, 600).into(), ..default() }, PrimaryWindow)).id();
    for (x,y) in [(380.,50.),(285.,213.)] {
        app.world_mut().get_mut::<Window>(window).unwrap()
            .set_physical_cursor_position(Some((x*2.+16., y*2.+14.).into()));
        keys(&mut app, "CLICK");
    }
    let game = &play(&app).game;
    assert!(floats.iter().all(|&i| game.on_rover(i)));
    assert_eq!(game.current_build(), road);
    assert!(game.packing_list(&game.builds[0]).unwrap_err().contains("aboard"));
    keys(&mut app, "ESC ESC");
    let start = play(&app).game.rover.pos;
    hold(&mut app, "W", 0.75);
    let game = &play(&app).game;
    assert!(game.rover.pos.distance(start) > 1.);
    assert!(floats.iter().all(|&i| game.on_rover(i)), "{:?}", floats.map(|i| game.rack_bounds(i)));
    follow_rover(&mut app);
    hold(&mut app, "SPACE", 1.0);
    frames(&mut app, 60);
    for side in [Slot::Left, Slot::Right] {
        let p = play(&app);
        let i = p.chomp.item.unwrap().0;
        assert!(floats.contains(&i));
        keys(&mut app, "CLICK");
        frames(&mut app, 150);
        assert_eq!(play(&app).game.arm.held.map(|h| h.item), Some(i));
        for _ in 0..3 {
            if play(&app).chomp.slot == Some(side) { break; }
            keys(&mut app, "SPACE");
        }
        assert_eq!(play(&app).chomp.slot, Some(side));
        keys(&mut app, "CLICK");
        frames(&mut app, 90);
        assert_eq!(play(&app).game.items[i].fitted, Some(side));
    }
}

#[test]
fn ride_height_preview_undo_and_drive_a_saved_setup() {
    use tango_core::{game::save::{snapshot, reopen_with}, rover::Ride};
    let mut app = desk();
    let game = &mut app.world_mut().resource_mut::<Play>().game;
    game.place_rover(game.world.plots.halls[0].centre, 0.);
    frames(&mut app, 100);
    let stock = play(&app).game.rover.pos.y;
    for key in ["H", "C", "UP"] { hold(&mut app, key, 0.1); }
    let p = play(&app);
    let bench = p.workshop.as_ref().unwrap();
    let high = bench.draw(p).dots;
    hold(&mut app, "DOWN", 0.1);
    let p = play(&app);
    let bench = p.workshop.as_ref().unwrap();
    assert!(bench.draw(p).dots != high);
    assert_eq!(bench.view(&p.game).spec.ride, Ride::Stock);
    hold(&mut app, "UP", 0.1);
    let p = play(&app);
    let bench = p.workshop.as_ref().unwrap();
    assert_eq!(bench.view(&p.game).spec.ride, Ride::High);
    assert_eq!(p.game.rover.spec.ride, Ride::Stock);
    for key in ["ENTER", "F", "ENTER", "ESC"] { hold(&mut app, key, 0.1); }
    pad_with(&mut app, |raw| raw.set(Btn::X, true), 2);
    assert_eq!(play(&app).game.rover.spec.ride, Ride::Stock);
    pad_with(&mut app, |raw| raw.lt = 1., 2);
    for btn in [Btn::Down, Btn::A, Btn::B] {
        pad_with(&mut app, |raw| raw.set(btn, true), 2);
    }
    frames(&mut app, 90);
    let game = &play(&app).game;
    assert_eq!(game.rover.spec.ride, Ride::Low);
    assert!((game.rover.pos.y - stock + 0.03).abs() < 0.005);
    let (game, exact) = reopen_with(&snapshot(game).unwrap(), |_| crate::test_island::new_world()).unwrap();
    assert!(exact);
    assert_eq!(game.rover.spec.ride, Ride::Low);
    assert_eq!(game.builds[0].ride, Ride::High);
    let mut app = desk_with(Play::new(game, true));
    frames(&mut app, 30);
    for key in ["H", "F", "ENTER", "ESC"] { hold(&mut app, key, 0.1); }
    for _ in 0..60 {
        frames(&mut app, 1);
        assert_eq!(play(&app).game.rover.grounded_wheels(), 4);
    }
    let r = &play(&app).game.rover;
    assert_eq!(r.spec.ride, Ride::High);
    assert!((r.pos.y - stock - 0.07).abs() < 0.005);
    hold(&mut app, "W", 0.7);
    assert!(play(&app).game.rover.speed() > 2.);
}

#[test]
fn crossing_chompy_to_click_a_lift_keeps_his_socket() {
    use tango_core::{arm::Socket, rover::Ride};
    let mut app = desk();
    let game = &mut app.world_mut().resource_mut::<Play>().game;
    game.place_rover(game.world.plots.halls[0].centre, 0.);
    frames(&mut app, 90);
    for key in ["H", "C"] { hold(&mut app, key, 0.1); }
    let window = app.world_mut().spawn((Window { resolution: (960, 600).into(), ..default() }, PrimaryWindow)).id();
    for y in [90., 180.] {
        app.world_mut().get_mut::<Window>(window).unwrap()
            .set_physical_cursor_position(Some((824., y*2.+14.).into()));
        frames(&mut app, 2);
    }
    hold(&mut app, "CLICK", 0.1);
    let r = &play(&app).game.rover;
    assert_eq!(r.spec.ride, Ride::High);
    assert_eq!(r.socket, Socket::Centre);
}

#[test]
fn a_fifth_build_gets_a_card_and_an_old_one_can_be_forgotten() {
    use tango_core::{arm::Socket, game::save::{snapshot, reopen_with}, rover::build::Build};
    let (mut app, _) = depot_with_floats();
    let names = |app: &App| play(app).game.builds.iter().map(|b| b.nickname()).collect::<Vec<_>>();
    let game = &mut app.world_mut().resource_mut::<Play>().game;
    let stock = game.current_build();
    game.builds = Socket::ALL.map(|socket| Build { socket, ..stock.clone() }).to_vec();
    game.builds.push(Build { ride: tango_core::rover::Ride::High, ..stock });
    // Up from the first card is the blank one. This rover has a card already.
    keys(&mut app, "H F UP ENTER ESC");
    assert_eq!(names(&app), ["Runabout"; 4]);
    keys(&mut app, "TAB ENTER ENTER F UP");
    keys(&mut app, "ENTER");
    assert_eq!(names(&app)[4], "Raft");
    let raft = play(&app).game.builds[4].clone();
    assert_eq!(raft, play(&app).game.current_build());

    // Thinking better of it leaves the card alone.
    keys(&mut app, "DOWN DOWN RIGHT RIGHT ENTER");
    keys(&mut app, "ESC");
    assert_eq!(names(&app).len(), 5);
    let window = app.world_mut().spawn((Window { resolution: (960, 600).into(), ..default() }, PrimaryWindow)).id();
    for _ in 0..2 {
        app.world_mut().get_mut::<Window>(window).unwrap()
            .set_physical_cursor_position(Some((424.*2.+16., 60.*2.+14.).into()));
        keys(&mut app, "CLICK");
    }
    assert_eq!(names(&app), ["Runabout", "Runabout", "Runabout", "Raft"]);
    assert_eq!(play(&app).game.current_build(), raft);

    // The rest are still there to fit on another day.
    let (game, exact) = reopen_with(&snapshot(&play(&app).game).unwrap(), |_| crate::test_island::new_world()).unwrap();
    assert!(exact);
    let mut app = desk_with(Play::new(game, true));
    frames(&mut app, 30);
    keys(&mut app, "H F ENTER F DOWN DOWN DOWN ENTER");
    assert_eq!(play(&app).game.current_build(), raft);
}

fn drive_out_with_raft(pack: &str) -> (App, [usize; 2]) {
    let (mut app, floats) = depot_with_floats();
    let game = &mut app.world_mut().resource_mut::<Play>().game;
    let hall = &game.world.plots.halls[0];
    game.place_rover(hall.centre, std::f32::consts::PI - hall.yaw);
    frames(&mut app, 60);
    keys(&mut app, "H TAB ENTER ENTER F ENTER ESC BACKSPACE");
    keys(&mut app, pack);
    keys(&mut app, "ESC ESC");
    let game = &play(&app).game;
    let start = game.rover.pos;
    hold(&mut app, "W", 1.35);
    hold(&mut app, "SPACE", 2.);
    frames(&mut app, 30);
    let game = &play(&app).game;
    assert!(game.rover.pos.distance(start) > 6. && game.roadside_builds());
    (app, floats)
}

fn keys(app: &mut App, words: &str) {
    for word in words.split_whitespace() {
        hold(app, word, 0.1);
        frames(app, 2);
    }
}

#[test]
fn roadside_builds_cannot_reach_back_into_the_depot() {
    let (mut app, floats) = drive_out_with_raft("P ENTER");
    let road = play(&app).game.current_build();
    keys(&mut app, "H P TAB F C ENTER");
    let p = play(&app);
    p.workshop.as_ref().unwrap().draw(p);
    assert!(p.game.build_order(&p.game.builds[0]).unwrap_err().contains("Missing"));
    assert_eq!(p.game.current_build(), road);
    assert_eq!(floats.iter().filter(|&&i| p.game.on_rover(i)).count(), 1);
    assert_eq!(p.game.stored_parts().count(), 1);
}

#[test]
fn roadside_builds_take_the_raft_out_and_bring_both_floats_home() {
    let (mut app, floats) = drive_out_with_raft("F P ENTER");
    let road = play(&app).game.current_build();
    assert!(hints::wanted(play(&app), false).iter().any(|h| h.does.contains("roadside")));
    let tap = |app: &mut App, btn| pad_with(app, |raw| raw.set(btn, true), 2);
    tap(&mut app, Btn::B);
    let p = play(&app);
    let sheet = p.workshop.as_ref().unwrap().draw(p);
    assert!(sheet.dots.chunks_exact(sheet.wide).skip(35).take(158)
        .any(|line| line[8..180].contains(&crate::overlay::AMBER)));
    keys(&mut app, "DOWN ENTER UP");
    assert_eq!(play(&app).game.builds[1], road);
    tap(&mut app, Btn::A);
    assert!(floats.iter().all(|&i| play(&app).game.items[i].fitted.is_some()));
    tap(&mut app, Btn::X);
    assert!(floats.iter().all(|&i| play(&app).game.on_rover(i)));
    let mut window = Window { resolution: (960, 600).into(), ..default() };
    window.set_physical_cursor_position(Some((810., 116.).into()));
    app.world_mut().spawn((window, PrimaryWindow));
    keys(&mut app, "CLICK ESC");
    frames(&mut app, 30);
    let game = &play(&app).game;
    assert_eq!(game.current_build(), game.builds[0]);
    keys(&mut app, "H ENTER ESC");
    frames(&mut app, 45);
    let game = &play(&app).game;
    assert_eq!(game.current_build(), road);
    assert!(floats.iter().all(|&i| game.on_rover(i)));
    assert_eq!(game.stored_parts().count(), 0);
}

#[test]
fn roadside_builds_leave_the_raft_intact_when_cargo_is_in_the_way() {
    use tango_core::cargo::ItemKind;
    let (mut app, floats) = drive_out_with_raft("F P ENTER");
    keys(&mut app, "H DOWN ENTER UP ENTER ESC");
    let game = &mut app.world_mut().resource_mut::<Play>().game;
    let spare = game.item_of(ItemKind::BushWheel).unwrap();
    let spot = game.packing_places(spare).unwrap()[0];
    game.items[spare].stand(game.rover.pos + game.rover.rot * spot, game.rover.rot);
    frames(&mut app, 30);
    keys(&mut app, "H DOWN ENTER");
    let game = &play(&app).game;
    assert!(game.build_order(&game.builds[1]).unwrap_err().contains("No room"));
    assert!(floats.iter().all(|&i| game.items[i].fitted.is_some()));
    assert!(game.on_rover(spare));
}

#[test]
fn workshop_recovers_only_the_spare_we_took_and_can_undo_it() {
    use tango_core::game::save;
    let (mut app, floats) = depot_with_floats();
    keys(&mut app, "H P ENTER ESC ESC");
    let game = &mut app.world_mut().resource_mut::<Play>().game;
    let i = floats.into_iter().find(|&i| game.on_rover(i)).unwrap();
    // Leave the packed float behind at the depot and visit another workshop.
    let bush = game.items[game.item_of(tango_core::cargo::ItemKind::BushWheel).unwrap()].pos.xz();
    game.place_rover(bush - Vec2::X * 2., 0.);
    frames(&mut app, 120);
    let game = &mut app.world_mut().resource_mut::<Play>().game;
    *game = save::resume(&save::snapshot(game).unwrap()).unwrap();
    assert_eq!(game.away_parts().collect::<Vec<_>>(), [i]);
    keys(&mut app, "H P UP");
    let p = play(&app);
    let old = p.game.items[i].pos;
    let before = p.workshop.as_ref().unwrap().draw(p).dots;
    pad_with(&mut app, |r| r.set(Btn::A,true), 2);
    let p = play(&app);
    assert!(p.game.stored_parts().any(|j| j == i));
    assert_ne!(p.game.items[i].pos, old);
    assert!(before != p.workshop.as_ref().unwrap().draw(p).dots);
    keys(&mut app, "BACKSPACE");
    assert_eq!(play(&app).game.items[i].pos, old);
    let window = app.world_mut().spawn((Window { resolution: (960, 600).into(), ..default() }, PrimaryWindow)).id();
    for (x,y) in [(336.,14.),(390.,213.),(390.,213.)] {
        app.world_mut().get_mut::<Window>(window).unwrap()
            .set_physical_cursor_position(Some((x*2.+16., y*2.+14.).into()));
        keys(&mut app, "CLICK");
    }
    assert!(play(&app).game.on_rover(i));
}

#[test]
fn lift_orbit_move_jet_to_empty_tail_and_store_it() {
    use tango_core::{island::tagged, rover::parts::Slot};
    let mut app = desk();
    app.init_resource::<crate::focus::Focus>().add_systems(Update, crate::camera::place.after(crate::play::simulate));
    let camera = app.world_mut().spawn((crate::MainCam, Transform::default(), Projection::default())).id();
    let game = &mut app.world_mut().resource_mut::<Play>().game;
    let jet = tagged(&game.items, "jet-a").unwrap();
    game.place_rover(game.items[jet].pos.xz() + Vec2::new(1.9,-1.4),0.);
    game.fit_at(jet,Slot::Left);
    frames(&mut app,120);
    let window = app.world_mut().spawn((Window { resolution: (960,600).into(), ..default() }, PrimaryWindow)).id();
    let aim = |app: &mut App, pos: IVec2| {
        app.world_mut().get_mut::<Window>(window).unwrap()
            .set_physical_cursor_position(Some((pos.x as f64*2.+17.,pos.y as f64*2.+15.).into()));
        app.world_mut().resource_mut::<AccumulatedMouseMotion>().delta = Vec2::ONE;
        frames(app,1);
    };
    let press = |app: &mut App, down: bool| {
        let mut mouse = app.world_mut().resource_mut::<ButtonInput<MouseButton>>();
        if down { mouse.press(MouseButton::Left); } else { mouse.release(MouseButton::Left); }
        frames(app,1);
    };
    let point = |app: &App,slot| {
        let p = play(app);
        let bench = p.workshop.as_ref().unwrap();
        bench.draw(p);
        bench.view(&p.game).point(slot)
    };
    hold(&mut app,"H",0.1);
    assert!((0.01..0.5).contains(&play(&app).hoist().y));
    let parked = play(&app).game.rover.pos;
    frames(&mut app,26);
    assert_eq!(play(&app).game.rover.pos,parked);
    let initial = *app.world().get::<Transform>(camera).unwrap();
    pad_with(&mut app, |r| r.right = Vec2::X, 5);
    let first = *app.world().get::<Transform>(camera).unwrap();
    assert!(initial.rotation.angle_between(first.rotation)>0.1);
    aim(&mut app,IVec2::new(16,39));
    press(&mut app,true);
    aim(&mut app,IVec2::new(34,54));
    press(&mut app,false);
    let turned = *app.world().get::<Transform>(camera).unwrap();
    assert!(first.rotation.angle_between(turned.rotation)>0.2);
    for slot in [Slot::Left,Slot::Tail] {
        let start = point(&app,slot);
        aim(&mut app,start);
        press(&mut app,true);
        aim(&mut app,IVec2::new(16,42));
        let p = play(&app);
        let bench = p.workshop.as_ref().unwrap();
        let (_,pose) = bench.floating(&p.game).expect("lifted jet");
        let (eye,fov,near) = bench.view(&p.game).camera(300.);
        let local = eye.compute_affine().inverse().transform_point3(pose.translation);
        assert!(-local.z > near);
        let xy = Vec2::new(232.,143.) + local.truncate()*Vec2::new(150.,-150.)/(-local.z*(fov*0.5).tan());
        assert!(xy.distance(Vec2::new(16.5,42.5)) < 0.1);
        let end = if slot == Slot::Left { point(&app,Slot::Tail) } else { IVec2::new(262,90) };
        aim(&mut app,end);
        assert_eq!(play(&app).game.items[jet].fitted,Some(slot));
        press(&mut app,false);
        if slot == Slot::Left {
            assert_eq!(play(&app).game.items[jet].fitted,Some(Slot::Tail));
        }
    }
    assert!(play(&app).game.stored_parts().any(|i| i==jet));
    for slot in [Slot::Tail,Slot::Left] {
        hold(&mut app,"BACKSPACE",0.1);
        frames(&mut app,2);
        assert_eq!(play(&app).game.items[jet].fitted,Some(slot));
    }
    hold(&mut app,"H",0.1);
    frames(&mut app,20);
    assert_eq!(play(&app).hoist(),Vec3::ZERO);
}
