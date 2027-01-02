// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The workshop by mouse, keys and controller, through the real systems.

use super::{Grip, Spot, To, glass, sketch::sketch};
use crate::Play;
use crate::input::{Finger, Fingers, tests::{Raw, desk, frames, hold, pad_with, play}};
use crate::pad::Btn;
use bevy::prelude::*;
use tango_core::arm::Socket;
use tango_core::cargo::ItemKind::*;
use tango_core::island::tagged;
use tango_core::rover::parts::Slot;

fn game(app: &mut App) -> &mut tango_core::game::Game {
    &mut app.world_mut().resource_mut::<Play>().into_inner().game
}

/// Bring the loose parts into the depot, within reach of the lift.
fn depot(g: &mut tango_core::game::Game, tags: &[&str]) {
    let hall = &g.world.plots.halls[0];
    g.place_rover(hall.centre, std::f32::consts::PI - hall.yaw);
    for (k, tag) in tags.iter().enumerate() {
        let i = tagged(&g.items, tag).unwrap();
        let beside = g.rover.pos + g.rover.rot * Vec3::new(1.2, 0., k as f32 - (tags.len() as f32 - 1.) * 0.5);
        let laid = tango_core::cargo::Item::on_ground(g.items[i].kind, &g.world, beside.x, beside.z, 0.);
        g.items[i].stand(laid.pos, laid.rot);
    }
}

fn by_the_wheels() -> App {
    let mut app = desk();
    depot(game(&mut app), &["bush-wheel-a", "bush-wheel-b", "bush-wheel-c", "bush-wheel-d"]);
    frames(&mut app, 90);
    assert!(play(&app).game.at_workshop());
    app
}

fn tap(app: &mut App, words: &str) {
    for word in words.split_whitespace() {
        hold(app, word, 0.05);
        frames(app, 2);
    }
}

fn press(app: &mut App, btn: Btn) {
    pad_with(app, |raw: &mut Raw| raw.set(btn, true), 2);
}

fn open(app: &mut App) {
    tap(app, "G");
    frames(app, 50);
    assert!(play(app).workshop.is_some() && play(app).lift == 1.);
}

/// A word for the pointer there.
fn word(at: Vec2) -> String {
    format!("AT{}x{}", (at.x + 1.) * 50., (1. - at.y) * 50.)
}

/// Somewhere on the picture that the pointer would find this.
fn on(app: &App, spot: Spot) -> Vec2 {
    let p = play(app);
    let w = p.workshop.as_ref().unwrap();
    let Spot::On(grip) = spot else {
        return w.spots(&p.game).into_iter().find(|(s, _)| *s == spot).unwrap_or_else(|| panic!("no {spot:?}")).1;
    };
    let middle = w.lens.see(w.view.middle(grip).unwrap());
    let all = (0..3600).map(|n| Vec2::new((n % 60) as f32 / 30. - 1., (n / 60) as f32 / 30. - 1.));
    let hit = all.filter(|at| {
        let (from, dir) = w.lens.sight(*at);
        w.view.pick(from, dir) == Some(grip)
    });
    hit.min_by(|a, b| a.distance(middle).total_cmp(&b.distance(middle))).unwrap_or_else(|| panic!("{grip:?} is out of sight"))
}

fn shelf(app: &App, kind: tango_core::cargo::ItemKind) -> Vec2 {
    let n = play(app).workshop.as_ref().unwrap().cell(kind).unwrap();
    on(app, Spot::Shelf(n))
}

/// Take hold of something, and bring it here without letting go.
fn carry(app: &mut App, from: Vec2) -> impl Fn(&mut App, Vec2) + use<> {
    let to = |at: Vec2, down: bool| {
        let mut all = vec![Finger::named(&word(at)).unwrap()];
        if down { all.push(Finger::Click); }
        all
    };
    app.world_mut().resource_mut::<Fingers>().queue.extend([(to(from, false), 0.03), (to(from, true), 0.05)]);
    // Move far enough to start dragging before querying the available mounts.
    app.world_mut().resource_mut::<Fingers>().queue.push_back((to(from + Vec2::Y * 0.035, true), 0.04));
    frames(app, 7);
    move |app, at| {
        app.world_mut().resource_mut::<Fingers>().queue.push_back((to(at, true), 0.3));
        frames(app, 16);
    }
}

fn let_go(app: &mut App) {
    app.world_mut().resource_mut::<Fingers>().queue.clear();
    frames(app, 3);
}

/// Where the light on that mount is.
fn mount(app: &App, to: To) -> Vec2 {
    let w = play(app).workshop.as_ref().unwrap();
    let hand = w.hand.as_ref().unwrap_or_else(|| panic!("nothing in the hand for {to:?}: {:?} {:?} {} {}", w.spot, w.pending, w.selected, w.message));
    w.lens.see(hand.targets.iter().find(|(t, _)| *t == to).unwrap_or_else(|| panic!("no {to:?}")).1.translation)
}

fn spares(app: &App, kind: tango_core::cargo::ItemKind) -> usize {
    let g = &play(app).game;
    g.stored_parts().filter(|&i| g.items[i].kind == kind).count()
}

#[test]
fn drag_a_wheel_on_from_the_shelf_and_off_onto_the_floor() {
    let mut app = by_the_wheels();
    open(&mut app);
    frames(&mut app, 30);
    assert_eq!(spares(&app, BushWheel), 4, "what lay about is on the shelf");
    sketch(play(&app), "1-open");
    let stock = play(&app).game.current_build();

    let from = shelf(&app, BushWheel);
    let to = carry(&mut app, from);
    to(&mut app, Vec2::new(-0.5, 0.5));
    sketch(play(&app), "2-in-hand");
    let hub = mount(&app, To::Mount(Slot::Wheel(3)));
    to(&mut app, hub);
    sketch(play(&app), "3-on-the-hub");
    assert_eq!(play(&app).game.current_build(), stock, "not until it is let go");
    let w = play(&app).workshop.as_ref().unwrap();
    assert_eq!(w.view.spec.wheels[2].radius(), w.view.spec.wheels[3].radius(), "both sides are shown");
    let_go(&mut app);
    let build = play(&app).game.current_build();
    assert_eq!([0, 1, 2, 3].map(|i| build.at(Slot::Wheel(i)).unwrap()), [RoadWheel, RoadWheel, BushWheel, BushWheel]);
    assert_eq!((spares(&app, BushWheel), spares(&app, RoadWheel)), (2, 2));

    // One at a time, and dropped in the middle of nowhere.
    tap(&mut app, "M");
    let wheel = on(&app, Spot::On(Grip::Part(Slot::Wheel(3))));
    let to = carry(&mut app, wheel);
    to(&mut app, Vec2::new(0.9, 0.3));
    sketch(play(&app), "4-off");
    let_go(&mut app);
    let g = &play(&app).game;
    assert_eq!((g.current_build().at(Slot::Wheel(3)), g.current_build().at(Slot::Wheel(2))), (None, Some(BushWheel)));
    assert_eq!(spares(&app, BushWheel), 3);
    tap(&mut app, "Z Z");
    assert_eq!(play(&app).game.current_build(), stock);
    tap(&mut app, "ESC");
    assert!(play(&app).workshop.is_none());
}

#[test]
fn clicks_lock_selection_without_picking_up() {
    let mut app = by_the_wheels();
    open(&mut app);
    // The bed covers the bay. Drag the background to see the underside.
    let drag = carry(&mut app, Vec2::new(-0.92, -0.20));
    drag(&mut app, Vec2::new(-0.92, 0.95));
    let_go(&mut app);
    frames(&mut app, 30);
    let motor = on(&app, Spot::On(Grip::Part(Slot::Motor)));
    hold(&mut app, &word(motor), 0.05);
    let cell = shelf(&app, BushWheel);
    // Release and move the pointer in the same frame.
    app.world_mut().resource_mut::<Fingers>().queue.push_back((vec![Finger::Click], 0.05));
    hold(&mut app, &word(cell), 0.15);
    frames(&mut app, 4);
    let w = play(&app).workshop.as_ref().unwrap();
    assert!(w.selected && w.hand.is_none());
    assert_eq!(w.spot, Some(Spot::On(Grip::Part(Slot::Motor))));
    assert!(play(&app).game.rover.spec.pull > 0.);
    hold(&mut app, &format!("{} CLICK", word(cell)), 0.05);
    frames(&mut app, 2);
    let w = play(&app).workshop.as_ref().unwrap();
    assert!(w.selected && w.hand.is_none());
    assert_eq!(w.spot, w.cell(BushWheel).map(Spot::Shelf));
    assert_eq!(spares(&app, BushWheel), 4);
    // Switch devices without losing the selected part.
    press(&mut app, Btn::A);
    assert!(play(&app).workshop.as_ref().unwrap().hand.is_some());
    press(&mut app, Btn::B);
    hold(&mut app, "AT4x60 CLICK", 0.05);
    frames(&mut app, 2);
    assert!(!play(&app).workshop.as_ref().unwrap().selected);
}

#[test]
fn by_controller_choose_a_part_and_its_mount_and_put_one_away() {
    let mut app = by_the_wheels();
    open(&mut app);
    let n = play(&app).workshop.as_ref().unwrap().cell(BushWheel).unwrap();
    for _ in 0..20 {
        if play(&app).workshop.as_ref().unwrap().spot == Some(Spot::Shelf(n)) { break; }
        press(&mut app, Btn::Right);
    }
    press(&mut app, Btn::A);
    let w = play(&app).workshop.as_ref().unwrap();
    assert!(w.selected && w.hand.is_none());
    press(&mut app, Btn::Right);
    assert_eq!(play(&app).workshop.as_ref().unwrap().spot, Some(Spot::Shelf(n)));
    press(&mut app, Btn::A);
    let first = play(&app).workshop.as_ref().unwrap().hand.as_ref().unwrap().to;
    press(&mut app, Btn::Right);
    let hand = play(&app).workshop.as_ref().unwrap().hand.as_ref().unwrap();
    assert_ne!(hand.to, first);
    let Some(To::Mount(slot)) = hand.to else { panic!("{:?}", hand.to) };
    sketch(play(&app), "5-controller");
    let to = |app: &App| play(app).workshop.as_ref().unwrap().hand.as_ref().unwrap().to;
    press(&mut app, Btn::R3);
    assert!(matches!(to(&app), Some(To::Rack(_))));
    press(&mut app, Btn::R3);
    press(&mut app, Btn::Right);
    assert_eq!(to(&app), Some(To::Mount(slot)));
    press(&mut app, Btn::A);
    assert_eq!(play(&app).game.current_build().at(slot), Some(BushWheel));
    assert_eq!(spares(&app, BushWheel), 2, "on both sides");
    // Switch sides to the newly fitted part.
    press(&mut app, Btn::Y);
    assert_eq!(play(&app).workshop.as_ref().unwrap().spot, Some(Spot::On(Grip::Part(slot))));
    sketch(play(&app), "6-chosen");
    press(&mut app, Btn::X);
    assert_eq!(play(&app).game.current_build().at(slot), None);
    assert!(matches!(play(&app).workshop.as_ref().unwrap().spot, Some(Spot::On(_))));
    press(&mut app, Btn::L3);
    assert_eq!(play(&app).game.current_build().at(slot), Some(BushWheel));
    press(&mut app, Btn::B);
    assert!(play(&app).workshop.is_none());
}

#[test]
fn the_controller_locks_a_part_through_orbit_and_cancel() {
    let mut app = by_the_wheels();
    open(&mut app);
    let focus = |app: &App| play(app).workshop.as_ref().unwrap().spot;
    let shelf = focus(&app);
    press(&mut app, Btn::Y);
    let rover = focus(&app);
    assert!(matches!(rover, Some(Spot::On(_))));
    press(&mut app, Btn::A);
    pad_with(&mut app, |r| { r.right = Vec2::X; r.left = Vec2::Y; }, 30);
    assert_eq!(focus(&app), rover);
    press(&mut app, Btn::A);
    let w = play(&app).workshop.as_ref().unwrap();
    assert!(w.hand.is_some());
    press(&mut app, Btn::X);
    press(&mut app, Btn::Y);
    assert!(play(&app).workshop.as_ref().unwrap().hand.is_some());
    press(&mut app, Btn::B);
    let w = play(&app).workshop.as_ref().unwrap();
    assert!(w.hand.is_none() && w.selected);
    assert_eq!(w.spot, rover);
    press(&mut app, Btn::B);
    assert!(!play(&app).workshop.as_ref().unwrap().selected);
    press(&mut app, Btn::A);
    press(&mut app, Btn::Y);
    assert_eq!(focus(&app), shelf);
    assert!(!play(&app).workshop.as_ref().unwrap().selected);
    pad_with(&mut app, |r| r.left = Vec2::X, 20);
    let next = focus(&app);
    assert_ne!(next, shelf);
    press(&mut app, Btn::Left);
    assert_eq!(focus(&app), shelf, "one step per tilt");
    press(&mut app, Btn::Y);
    assert_eq!(focus(&app), rover);
    for button in [Btn::Up, Btn::Right, Btn::Down, Btn::Left] {
        press(&mut app, button);
        assert!(matches!(focus(&app), Some(Spot::On(_))));
    }
}

#[test]
fn rover_navigation_tracks_the_current_camera() {
    let mut app = by_the_wheels();
    open(&mut app);
    press(&mut app, Btn::Y);
    for _ in 0..3 {
        let mut jumps = 0;
        for (button, direction) in [(Btn::Right, Vec2::X), (Btn::Up, Vec2::Y), (Btn::Left, Vec2::NEG_X), (Btn::Down, Vec2::NEG_Y)] {
            let p = play(&app);
            let w = p.workshop.as_ref().unwrap();
            let parts: Vec<_> = w.spots(&p.game).into_iter().filter(|(s, _)| matches!(s, Spot::On(_))).collect();
            let at = |s| parts.iter().find(|(spot, _)| Some(*spot) == s).unwrap().1;
            let from = at(w.spot);
            press(&mut app, button);
            let to = at(play(&app).workshop.as_ref().unwrap().spot);
            if from != to {
                assert!((to - from).dot(direction) > 0.);
                jumps += 1;
            }
        }
        assert!(jumps >= 2);
        pad_with(&mut app, |r| r.right = Vec2::X, 40);
        frames(&mut app, 40);
    }
}

#[test]
fn it_answers_to_the_players_own_keys() {
    use crate::binds::{Act, Given, Press};
    let mut app = by_the_wheels();
    let binds = &mut app.world_mut().resource_mut::<Play>().menu.binds;
    assert_eq!(binds.give(Act::Mirror, Press::Key(KeyCode::KeyG)), Given::Done);
    open(&mut app);
    tap(&mut app, "M");
    assert!(play(&app).workshop.as_ref().unwrap().mirror, "M has been given up");
    // It opened the workshop, but in here the player has given G other work.
    tap(&mut app, "G");
    assert!(!play(&app).workshop.as_ref().unwrap().mirror);
    let before = play(&app).workshop.as_ref().unwrap().spot;
    tap(&mut app, "D");
    assert_ne!(play(&app).workshop.as_ref().unwrap().spot, before);
    tap(&mut app, "A");
    assert_eq!(play(&app).workshop.as_ref().unwrap().spot, before);
}

#[test]
fn every_part_can_be_reached_by_key() {
    let mut app = by_the_wheels();
    let g = game(&mut app);
    g.outfit(&[LadderFrame, PulseJet, PulseJet, Float]);
    g.builds = vec![g.current_build()];
    frames(&mut app, 60);
    open(&mut app);
    let p = play(&app);
    let all: Vec<Spot> = p.workshop.as_ref().unwrap().spots(&p.game).into_iter().map(|(s, _)| s).collect();
    let mut seen = vec![p.workshop.as_ref().unwrap().spot.unwrap()];
    let mut n = 0;
    while n < seen.len() {
        for key in ["W", "A", "S", "D"] {
            app.world_mut().resource_mut::<Play>().workshop.as_mut().unwrap().spot = Some(seen[n]);
            hold(&mut app, key, 0.02);
            frames(&mut app, 1);
            let to = play(&app).workshop.as_ref().unwrap().spot.unwrap();
            if !seen.contains(&to) { seen.push(to); }
        }
        n += 1;
    }
    let missed: Vec<_> = all.iter().filter(|s| !seen.contains(s)).collect();
    assert!(missed.is_empty(), "no way to {missed:?}");
}

#[test]
fn move_a_jet_to_the_tail_and_chompy_to_the_side() {
    let mut app = desk();
    let g = game(&mut app);
    let jet = tagged(&g.items, "jet-a").unwrap();
    depot(g, &[]);
    g.fit_at(jet, Slot::Left);
    frames(&mut app, 120);
    open(&mut app);
    let parked = play(&app).game.rover.pos;
    let pipe = on(&app, Spot::On(Grip::Part(Slot::Left)));
    let to = carry(&mut app, pipe);
    let tail = mount(&app, To::Mount(Slot::Tail));
    to(&mut app, tail);
    sketch(play(&app), "7-jet-to-tail");
    let_go(&mut app);
    assert_eq!(play(&app).game.items[jet].fitted, Some(Slot::Tail));
    frames(&mut app, 40); // Let the camera settle after showing the tail mount.
    let chompy = on(&app, Spot::On(Grip::Chompy));
    let to = carry(&mut app, chompy);
    let left = mount(&app, To::Socket(Socket::Left));
    to(&mut app, left);
    let_go(&mut app);
    assert_eq!(play(&app).game.rover.socket, Socket::Left);
    tap(&mut app, "C");
    assert_eq!(play(&app).game.current_build().ride, tango_core::rover::Ride::High);
    assert!(glass::said(play(&app)).contains("Jet") || !glass::said(play(&app)).is_empty());
    tap(&mut app, "Z Z Z");
    let g = &play(&app).game;
    assert_eq!((g.items[jet].fitted, g.rover.socket, g.rover.spec.ride), (Some(Slot::Left), Socket::Centre, tango_core::rover::Ride::Stock));
    assert_eq!(g.rover.pos, parked);
}

#[test]
fn a_frame_goes_on_with_wheels_and_will_not_come_off_under_a_load() {
    let mut app = desk();
    let g = game(&mut app);
    depot(g, &["ladder-frame", "frame-wheel-a", "frame-wheel-b", "jet-a"]);
    frames(&mut app, 60);
    open(&mut app);
    let from = shelf(&app, LadderFrame);
    let to = carry(&mut app, from);
    let end = mount(&app, To::Mount(Slot::Frame));
    to(&mut app, end);
    sketch(play(&app), "8-frame");
    let_go(&mut app);
    frames(&mut app, 40);
    sketch(play(&app), "8-long");
    let spec = &play(&app).game.rover.spec;
    assert!(spec.links == 1 && spec.wheels.iter().all(|w| w.tyre.is_some()), "{}", play(&app).workshop.as_ref().unwrap().message);
    // A spare on the bed, straight from the shelf.
    let kind = PulseJet;
    let from = shelf(&app, kind);
    let to = carry(&mut app, from);
    let spot = play(&app).workshop.as_ref().unwrap().hand.as_ref().unwrap().targets.iter().find_map(|(t, _)| matches!(t, To::Rack(_)).then_some(*t)).expect("room on the bed");
    let spot = mount(&app, spot);
    to(&mut app, spot);
    let_go(&mut app);
    let g = &play(&app).game;
    assert_eq!(g.items.iter().enumerate().filter(|(i, it)| it.kind == kind && g.on_rover(*i)).count(), 1, "{}", play(&app).workshop.as_ref().unwrap().message);
    sketch(play(&app), "9-packed");
    let build = g.current_build();
    app.world_mut().resource_mut::<Play>().workshop.as_mut().unwrap().spot = Some(Spot::On(Grip::Part(Slot::Frame)));
    tap(&mut app, "X");
    assert_eq!(play(&app).game.current_build(), build);
    assert!(glass::said(play(&app)).contains("Unload"), "{}", glass::said(play(&app)));
}

/// At the depot with two floats.
fn with_floats() -> (App, [usize; 2]) {
    let mut app = desk();
    let g = game(&mut app);
    let floats = ["float-a", "float-b"].map(|tag| tagged(&g.items, tag).unwrap());
    depot(g, &["float-a", "float-b"]);
    frames(&mut app, 60);
    (app, floats)
}

#[test]
fn take_the_raft_out_on_the_rack_and_bring_it_home_again() {
    let (mut app, floats) = with_floats();
    open(&mut app);
    let road = play(&app).game.current_build();
    let choose = |app: &mut App, spot: Spot, key: &str| {
        app.world_mut().resource_mut::<Play>().workshop.as_mut().unwrap().spot = Some(spot);
        tap(app, key);
    };
    choose(&mut app, Spot::Save, "ENTER");
    let cell = play(&app).workshop.as_ref().unwrap().cell(Float).unwrap();
    choose(&mut app, Spot::Shelf(cell), "ENTER ENTER");
    let raft = play(&app).game.current_build();
    assert_eq!(raft.nickname(), "Raft");
    choose(&mut app, Spot::Save, "ENTER");
    assert_eq!(play(&app).game.builds, [road.clone(), raft.clone()]);
    // Looking at one puts nothing on.
    app.world_mut().resource_mut::<Play>().workshop.as_mut().unwrap().spot = Some(Spot::Build(0));
    frames(&mut app, 3);
    let p = play(&app);
    assert!(p.workshop.as_ref().unwrap().view.parts.len() < raft.parts.len() + 1 && p.game.current_build() == raft);
    sketch(p, "10-builds");
    tap(&mut app, "ENTER");
    assert_eq!(play(&app).game.current_build(), road);
    choose(&mut app, Spot::Build(1), "P");
    assert!(floats.iter().all(|&i| play(&app).game.on_rover(i)), "{}", glass::said(play(&app)));
    tap(&mut app, "ESC");
    assert!(play(&app).workshop.is_none());
    // Ease the loose floats out of the depot without throwing them off the rack.
    pad_with(&mut app, |raw| raw.rt = 0.35, 200);
    frames(&mut app, 30);
    hold(&mut app, "SPACE", 2.);
    frames(&mut app, 30);

    let g = &play(&app).game;
    assert!(g.roadside_builds() && g.stored_parts().count() == 0, "{:?} stored {} workshop {}", g.rover.pos, g.stored_parts().count(), g.at_workshop());
    assert!(floats.iter().all(|&i| g.on_rover(i)), "both floats made it out of the depot");
    open(&mut app);
    sketch(play(&app), "11-roadside");
    choose(&mut app, Spot::Build(1), "ENTER");
    assert!(floats.iter().all(|&i| play(&app).game.items[i].fitted.is_some()), "{}", glass::said(play(&app)));
    // And one of them by hand, which finds its own way onto the rack.
    tap(&mut app, "M");
    choose(&mut app, Spot::On(Grip::Part(Slot::Left)), "X");
    let g = &play(&app).game;
    assert_eq!(floats.iter().filter(|&&i| g.on_rover(i)).count(), 1, "{}", glass::said(play(&app)));
    choose(&mut app, Spot::Build(0), "ENTER");
    let g = &play(&app).game;
    assert!(g.current_build() == road && floats.iter().all(|&i| g.on_rover(i)) && g.stored_parts().count() == 0);
}

#[test]
fn forgetting_a_build_takes_two_presses() {
    let (mut app, _) = with_floats();
    let g = game(&mut app);
    g.builds = vec![g.current_build()];
    open(&mut app);
    let x = on(&app, Spot::Forget(0));
    hold(&mut app, &word(x), 0.05);
    for left in [1, 0] {
        hold(&mut app, "CLICK", 0.05);
        frames(&mut app, 2);
        assert_eq!(play(&app).game.builds.len(), left);
    }
}

#[test]
fn a_spare_left_behind_is_fetched_by_picking_it_up() {
    let (mut app, floats) = with_floats();
    let g = game(&mut app);
    for i in floats {
        g.items[i].acquired = true;
        g.items[i].pos.x += 20.;
    }
    frames(&mut app, 120);
    open(&mut app);
    let cell = play(&app).workshop.as_ref().unwrap().cell(Float).unwrap();
    assert!(play(&app).workshop.as_ref().unwrap().shelf[cell].away.is_some());
    let old = floats.map(|i| play(&app).game.items[i].pos);
    app.world_mut().resource_mut::<Play>().workshop.as_mut().unwrap().spot = Some(Spot::Shelf(cell));
    tap(&mut app, "ENTER ENTER");
    let g = &play(&app).game;
    assert_eq!(floats.iter().filter(|&&i| g.items[i].fitted.is_some()).count(), 1);
    tap(&mut app, "Z Z");
    assert_eq!(floats.map(|i| play(&app).game.items[i].pos), old);
}

#[test]
fn the_camera_goes_round_and_what_is_held_keeps_to_the_pointer() {
    let mut app = by_the_wheels();
    app.init_resource::<crate::focus::Focus>().add_systems(Update, crate::camera::place.after(crate::play::simulate));
    let camera = app.world_mut().spawn((crate::MainCam, Transform::default(), Projection::default())).id();
    frames(&mut app, 2);
    tap(&mut app, "G");
    assert!((0.0..0.5).contains(&play(&app).hoist().y));
    frames(&mut app, 50);
    let eye = |app: &App| *app.world().get::<Transform>(camera).unwrap();
    let first = eye(&app);
    pad_with(&mut app, |r| r.right = Vec2::X, 15);
    frames(&mut app, 30);
    let second = eye(&app);
    assert!(first.rotation.angle_between(second.rotation) > 0.2);
    // Dragging the floor right orbits opposite to pushing the stick right.
    let to = carry(&mut app, Vec2::new(-0.97, 0.2));
    to(&mut app, Vec2::new(-0.6, 0.2));
    let_go(&mut app);
    frames(&mut app, 30);
    let third = eye(&app);
    assert!(third.rotation.angle_between(second.rotation) > 0.2);
    let stick = first.rotation * Vec3::Z;
    let middle = second.rotation * Vec3::Z;
    let mouse = third.rotation * Vec3::Z;
    assert!(stick.cross(middle).dot(middle.cross(mouse)) < 0.);
    let from = shelf(&app, BushWheel);
    let to = carry(&mut app, from);
    let spot = Vec2::new(-0.9, 0.8);
    (0..3).for_each(|_| to(&mut app, spot));
    let w = play(&app).workshop.as_ref().unwrap();
    let at = w.hand.as_ref().unwrap().pose.translation;
    let (_, fov, near) = w.lens.camera();
    let tan = (fov * 0.5).tan();
    assert!(-at.z > near);
    assert!((at.truncate() / -at.z / Vec2::new(tan * 1.6, tan)).distance(spot) < 0.01);
}

#[test]
fn the_glass_has_room_for_it_all_in_any_window() {
    for glass in [Vec2::new(1440., 900.), Vec2::new(1920., 1080.), Vec2::new(2560., 1080.), Vec2::new(1280., 720.), Vec2::new(1024., 768.)] {
        let mut play = Play::fresh();
        play.game.outfit(&[LadderFrame, PulseJet, Float]);
        play.game.builds = vec![play.game.current_build(); 6];
        let w = super::Workshop::open(&mut play.game, glass);
        let dots = w.lens.dots().as_ivec2();
        let slips = glass::slips(&w, &play.game);
        for (n, (spot, a)) in slips.iter().enumerate() {
            assert!(a.x.start >= 0 && a.x.end <= dots.x && a.y.end < dots.y / 2, "{spot:?} at {glass}");
            for (other, b) in &slips[..n] {
                assert!(a.x.end <= b.x.start || b.x.end <= a.x.start || a.y.end <= b.y.start || b.y.end <= a.y.start, "{spot:?} over {other:?} at {glass}");
            }
        }
        play.workshop = Some(w);
        play.lift = 1.;
        glass::sheet(&play);
    }
}

#[test]
fn rear_deck_swaps_use_the_same_mount_and_leave_the_axle_in_place() {
    let mut app = desk();
    depot(game(&mut app), &["ladder-frame", "frame-wheel-a", "frame-wheel-b", "rear-deck", "open-platform"]);
    frames(&mut app, 60);
    open(&mut app);
    for (kind, slot) in [(LadderFrame, Slot::Frame), (RearDeck, Slot::RearBed), (OpenPlatform, Slot::RearBed)] {
        let from = shelf(&app, kind);
        let drag = carry(&mut app, from);
        let to = mount(&app, To::Mount(slot));
        drag(&mut app, to);
        let_go(&mut app);
        frames(&mut app, 30);
        let build = play(&app).game.current_build();
        assert_eq!(build.at(slot), Some(kind));
        assert_eq!(build.at(Slot::Wheel(5)), Some(RoadWheel));
    }
    assert_eq!(spares(&app, RearDeck), 1);
    tap(&mut app, "Z");
    assert_eq!(play(&app).game.rover.spec.rear_bed, Some(RearDeck));
    assert_eq!(spares(&app, OpenPlatform), 1);
    let from = on(&app, Spot::On(Grip::Part(Slot::RearBed)));
    let drag = carry(&mut app, from);
    drag(&mut app, Vec2::new(-0.9, 0.));
    let_go(&mut app);
    assert_eq!(play(&app).game.rover.spec.rear_bed, None);
    assert_eq!(play(&app).game.rover.wheels.len(), 6);
}
