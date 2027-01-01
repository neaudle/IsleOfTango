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

/// Parked by the four bush wheels.
fn by_the_wheels() -> App {
    let mut app = desk();
    let g = game(&mut app);
    let bush = g.items[g.item_of(BushWheel).unwrap()].pos.xz();
    g.place_rover(bush - Vec2::X * 2., 0.);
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
    tap(app, "H");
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
    frames(app, 4);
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
    let hand = w.hand.as_ref().expect("nothing in the hand");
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
fn a_click_picks_up_and_another_puts_down() {
    let mut app = by_the_wheels();
    open(&mut app);
    let motor = on(&app, Spot::On(Grip::Part(Slot::Motor)));
    hold(&mut app, &word(motor), 0.05);
    hold(&mut app, &format!("{} CLICK", word(motor)), 0.05);
    frames(&mut app, 2);
    assert!(play(&app).workshop.as_ref().unwrap().hand.is_some(), "it stays in the hand");
    assert!(play(&app).game.rover.spec.pull > 0., "and on the rover until it is put down");
    // Clicked again where it was, it goes back.
    hold(&mut app, "CLICK", 0.05);
    frames(&mut app, 2);
    assert!(play(&app).game.rover.spec.pull > 0. && play(&app).workshop.as_ref().unwrap().hand.is_none());
    hold(&mut app, "CLICK", 0.05);
    let cell = shelf(&app, StockMotor);
    hold(&mut app, &word(cell), 0.1);
    hold(&mut app, "CLICK", 0.05);
    frames(&mut app, 2);
    assert_eq!((play(&app).game.rover.spec.pull, spares(&app, StockMotor)), (0., 1));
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
    // Up off the shelf onto the rover, and put away what is there.
    press(&mut app, Btn::Up);
    let spot = play(&app).workshop.as_ref().unwrap().spot;
    let Some(Spot::On(Grip::Part(slot))) = spot else { panic!("went to {spot:?}") };
    sketch(play(&app), "6-chosen");
    press(&mut app, Btn::X);
    assert_eq!(play(&app).game.current_build().at(slot), None);
    press(&mut app, Btn::Y);
    assert!(play(&app).game.current_build().at(slot).is_some());
    press(&mut app, Btn::B);
    assert!(play(&app).workshop.is_none());
}

#[test]
fn it_answers_to_the_players_own_keys() {
    use crate::binds::{Act, Given, Press};
    let mut app = by_the_wheels();
    let binds = &mut app.world_mut().resource_mut::<Play>().menu.binds;
    assert_eq!(binds.give(Act::Mirror, Press::Key(KeyCode::KeyH)), Given::Done);
    open(&mut app);
    tap(&mut app, "M");
    assert!(play(&app).workshop.as_ref().unwrap().mirror, "M has been given up");
    // It opened the workshop, but in here the player has given H other work.
    tap(&mut app, "H");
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
    g.outfit(&[LadderFrame, GullWing, GullWing, PulseJet, PulseJet, Float]);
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
    g.place_rover(g.items[jet].pos.xz() + Vec2::new(1.9, -1.4), 0.);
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
    let frame = g.items[g.item_of(LadderFrame).unwrap()].pos.xz();
    g.place_rover(frame - Vec2::Y * 1.9, 0.);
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
    let kind = GullWing;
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
    let hall = &g.world.plots.halls[0];
    let (at, yaw) = (hall.centre, hall.yaw);
    g.place_rover(at, std::f32::consts::PI - yaw);
    for (k, i) in floats.into_iter().enumerate() {
        let beside = g.rover.pos + g.rover.rot * Vec3::new(1.2, 0., k as f32 - 0.5);
        let laid = tango_core::cargo::Item::on_ground(Float, &g.world, beside.x, beside.z, 0.);
        g.items[i].stand(laid.pos, laid.rot);
    }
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
    hold(&mut app, "W", 1.35);
    hold(&mut app, "SPACE", 2.);
    frames(&mut app, 30);

    let g = &play(&app).game;
    assert!(g.roadside_builds() && g.stored_parts().count() == 0);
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
    for i in floats { g.items[i].acquired = true; }
    let bush = g.items[g.item_of(BushWheel).unwrap()].pos.xz();
    g.place_rover(bush - Vec2::X * 2., 0.);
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
    tap(&mut app, "H");
    assert!((0.0..0.5).contains(&play(&app).hoist().y));
    frames(&mut app, 50);
    let eye = |app: &App| *app.world().get::<Transform>(camera).unwrap();
    let first = eye(&app);
    pad_with(&mut app, |r| r.right = Vec2::X, 15);
    frames(&mut app, 30);
    let second = eye(&app);
    assert!(first.rotation.angle_between(second.rotation) > 0.2);
    // Drag the floor.
    let to = carry(&mut app, Vec2::new(-0.97, 0.2));
    to(&mut app, Vec2::new(-0.6, 0.2));
    let_go(&mut app);
    frames(&mut app, 30);
    assert!(eye(&app).rotation.angle_between(second.rotation) > 0.2);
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
        play.game.outfit(&[LadderFrame, GullWing, GullWing, PulseJet, Float]);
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
fn the_pair_on_bill_saddle_can_go_straight_on_and_jump() {
    let mut app = desk();
    game(&mut app).place_rover(Vec2::new(3376.0, 3828.6), 0.);
    frames(&mut app, 90);
    open(&mut app);
    frames(&mut app, 30);
    assert_eq!(spares(&app, SpringLeg), 2);
    let from = shelf(&app, SpringLeg);
    let to = carry(&mut app, from);
    to(&mut app, Vec2::new(-0.5, 0.5));
    let side = mount(&app, To::Mount(Slot::Left));
    to(&mut app, side);
    let_go(&mut app);
    frames(&mut app, 35);
    for side in [Slot::Left, Slot::Right] {
        assert_eq!(play(&app).game.current_build().at(side), Some(SpringLeg));
    }
    tap(&mut app, "ESC");
    frames(&mut app, 60);
    let y = play(&app).game.rover.pos.y;
    hold(&mut app, "E", 0.9);
    frames(&mut app, 24);
    assert!(play(&app).game.rover.pos.y > y + 0.7);
}
