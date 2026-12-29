// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The island truck: its hours, its passengers, and what it does about a
//! rover at the roadside.

use tango_core::cargo::{Item, ItemKind};
use tango_core::game::events::{Event, TruckEvent};
use tango_core::game::Game;
use tango_core::kit::Fitting;
use tango_core::glam::{Quat, Vec2, Vec3, Vec3Swizzles};
use tango_core::people::{self, Doing};
use tango_core::rover::Controls;
use tango_core::truck::{self, SLIP, Truck, WHEEL, YARD};
use tango_core::weather::Sky;
use tango_core::winch::Hook;

const DT: f32 = 1.0 / 20.0;

/// The island at this hour of day 5, dry, with everybody where they would be.
fn at(hour: f64) -> Game {
    let mut game = crate::new_game();
    game.place_rover(Vec2::new(2300.0, 2500.0), 0.0);
    game.force_sky(Some(Sky::FAIR));
    game.clock = (5.0 * 24.0 + hour) * 3600.0;
    game.sail();
    people::settle(&mut game.people, &game.errands, &game.world, game.clock);
    game
}

/// People, boat and truck only, in long steps: a day of it in seconds.
fn stride(game: &mut Game) {
    game.clock += DT as f64 * 30.0;
    game.sail();
    game.step_truck(&Controls::default(), DT);
    let around = people::Around { words: &[], world: &game.world, rover: &mut game.rover, arm: &mut game.arm, items: &mut game.items, clock: game.clock, over: 0.0, shown: None, gesture: None, bot: None, bot_over: 0.0, chores: &[], owed: &[], tasks: &[], sore: &[], bogged: 0.0, sights: &[], towing: None, found: &[] };
    people::step(&mut game.people, &mut game.errands, around, DT, &mut Vec::new());
}

fn hour(game: &Game) -> f64 {
    game.clock.rem_euclid(86_400.0) / 3600.0
}

fn truck(game: &Game) -> &Truck {
    game.truck.as_ref().unwrap()
}

fn named(game: &Game, name: &str) -> usize {
    game.people.iter().position(|p| p.name == name).unwrap()
}

#[test]
fn a_day_of_the_truck_carries_people_about_their_business() {
    let mut game = at(5.0);
    game.bot = None;
    let mut runs: Vec<(usize, f64, Vec<&str>)> = Vec::new();
    let mut ends = Vec::new();
    stride(&mut game);
    let mut was = truck(&game).stopped_at();
    while hour(&game) < 23.6 {
        stride(&mut game);
        let now = hour(&game);
        let t = truck(&game);
        match (was, t.stopped_at()) {
            (Some(from), None) => runs.push((from, now, t.seats.iter().skip(1).flatten().map(|&i| game.people[i].name).collect())),
            (None, Some(_)) => ends.push(now),
            _ => {}
        }
        was = t.stopped_at();
        assert!(t.rot.y.is_finite() && t.pos.y > game.world.height(t.pos.x, t.pos.z) - 0.2);
        for p in game.people.iter().filter(|p| p.outdoors() && !p.in_truck() && !p.riding()) {
            let l = t.local(p.pos);
            assert!(!(l.x.abs() < truck::HALF_WIDTH - 0.1 && l.z > -truck::NOSE + 0.1 && l.z < truck::TAIL - 0.1), "{} is stood in the truck at {now:.2}: {l}, {:?}", p.name, p.doing);
        }
    }
    println!("{runs:?}, there at {ends:?}");
    for (run, end) in runs.iter().zip(&ends) {
        let took = (end - run.1) as f32 * 60.0;
        assert!((took - truck::RIDE).abs() < 7.0, "everybody plans on {} minutes, and it took {took}", truck::RIDE);
    }
    assert_eq!(runs.len(), 8, "four times each way");
    for (from, at, _) in &runs {
        let due = truck::LEAVES[*from].iter().map(|m| (*at - *m as f64 / 60.0).abs()).fold(f64::MAX, f64::min);
        assert!(due < 0.2, "left on time, not {due:.2} h out at {at:.2}");
    }
    let rode = |name: &str, from: usize| runs.iter().any(|(f, _, who)| *f == from && who.contains(&name));
    for name in ["Mattis", "Jory", "Iver", "Toma", "Joss", "Aud"] {
        assert!(rode(name, YARD) && rode(name, SLIP), "{name} goes one way by it and comes back");
    }
    assert!(runs.iter().any(|(_, _, who)| who.len() >= 4), "there is a crowd in the bed once a day");
    for name in ["Mattis", "Jory", "Iver", "Toma", "Joss", "Aud", "Bente", "Linnea"] {
        let p = &game.people[named(&game, name)];
        assert_eq!(p.doing, Doing::Indoors, "{name} is home by night, not at {}", p.at());
    }
}

/// On the road from Saltgrass, with the rover parked `off` metres to the
/// right of the line some way ahead of the truck.
fn on_the_road(off: f32) -> Game {
    let mut game = at(12.27);
    game.bot = None;
    game.tick(&Controls::default(), 0.1);
    let from = truck(&game).pos.xz();
    let way = game.world.route(from, truck::stop(SLIP));
    let mut gone = 0.0;
    let mut k = 1;
    while gone < 45.0 {
        gone += way[k].distance(way[k - 1]);
        k += 1;
    }
    let on = (way[k] - way[k - 1]).normalize();
    let spot = way[k] + Vec2::new(-on.y, on.x) * off;
    game.place_rover(spot, people::heading_to(on));
    game
}

fn run(game: &mut Game, input: &Controls, seconds: f32, mut each: impl FnMut(&Game) -> bool) -> bool {
    for _ in 0..(seconds * 20.0) as usize {
        game.tick(input, 0.05);
        if each(game) {
            return true;
        }
    }
    false
}

#[test]
fn it_goes_round_a_rover_parked_in_the_road_and_never_touches_it() {
    let mut game = on_the_road(0.3);
    let spot = game.rover.pos;
    let mut nearest = f32::MAX;
    let past = run(&mut game, &Controls::default(), 40.0, |g| {
        nearest = nearest.min(truck(g).pos.distance(g.rover.pos));
        truck(g).local(g.rover.pos).z > 12.0
    });
    assert!(past, "it is stood {} m off, {:?}", truck(&game).pos.distance(spot), truck(&game).pause);
    assert!(nearest < 4.0, "it came by it: {nearest}");
    assert!(game.rover.pos.distance(spot) < 0.1 && game.rover.knock < 0.3, "and left it where it was, not {} m off", game.rover.pos.distance(spot));
}

#[test]
fn a_rover_that_wiggles_its_wheels_gets_a_tow_and_can_let_go() {
    let mut game = on_the_road(3.4);
    let mut log = Vec::new();
    for k in 0..75 * 20 {
        let left = (k as f32 / 20.0 * 2.2).fract() < 0.5;
        // Once, for a moment, with the truck still a good way off.
        let asking = k < 40;
        let steer = if !asking { 0.0 } else if left { 1.0 } else { -1.0 };
        game.tick(&Controls { steer, ..Default::default() }, 0.05);
        for e in game.events.drain(..) {
            if let Event::Truck(e) = e {
                log.push(e);
            }
        }
        if truck(&game).rope.is_some() && truck(&game).speed > 3.0 {
            break;
        }
    }
    let bente = named(&game, "Bente");
    assert!(log.contains(&TruckEvent::Stopping) && log.contains(&TruckEvent::Roped(bente)), "{log:?}, Bente is {:?}", game.people[bente].doing);
    // A good way along behind it, on its wheels, saved and loaded on the rope.
    let (from, text) = (game.rover.pos, game.save());
    game.load(&text).unwrap();
    assert!(run(&mut game, &Controls::default(), 40.0, |g| g.rover.pos.distance(from) > 60.0), "it was only taken {} m", game.rover.pos.distance(from));
    let t = truck(&game);
    assert!(t.rope.is_some() && t.seats[WHEEL] == Some(bente) && !game.rover.tipped());
    assert!(t.pos.distance(game.rover.pos) < 6.5 && t.local(game.rover.pos).z > truck::TAIL);
    // The brake, held: the knot lets go, and the truck goes on without it.
    let brake = Controls { handbrake: true, ..Default::default() };
    assert!(run(&mut game, &brake, 3.0, |g| truck(g).rope.is_none()));
    assert!(run(&mut game, &brake, 30.0, |g| truck(g).pos.distance(g.rover.pos) > 40.0));
}

/// Wherever the rover is stood, whoever tied it on goes straight round the
/// tail and back to the wheel, and does not dither at the corners.
#[test]
fn the_driver_goes_straight_back_to_the_wheel_from_the_knot() {
    let mut slow = Vec::new();
    for off in [1.9, 2.1, 2.3, 2.6, 3.0, -2.4, -3.2] {
        let mut game = on_the_road(off);
        let ask = |k: usize| Controls { steer: if k >= 60 { 0.0 } else if (k / 5).is_multiple_of(2) { 1.0 } else { -1.0 }, ..Default::default() };
        let tied = (0..60 * 20).find(|&k| {
            game.tick(&ask(k), 0.05);
            truck(&game).rope.is_some()
        });
        let mut took = 0.0;
        let off_again = run(&mut game, &Controls::default(), 40.0, |g| {
            took += 0.05;
            truck(g).pause.is_none()
        });
        println!("{off} m: tied {tied:?}, away in {took:.1} s");
        if tied.is_none() || !off_again || took > 16.0 {
            slow.push((off, tied, took));
        }
    }
    assert!(slow.is_empty(), "{slow:?}");
}

#[test]
fn a_rover_on_its_side_by_the_road_is_stood_up_by_whoever_gets_down() {
    let mut game = on_the_road(3.6);
    game.rover.rot *= Quat::from_rotation_z(1.9);
    game.rover.pos.y += 0.3;
    assert!(run(&mut game, &Controls::default(), 60.0, |g| g.rover.tipped() && truck(g).helping()), "it stops for it");
    assert!(run(&mut game, &Controls::default(), 60.0, |g| !g.rover.tipped()), "and up it comes");
    let bente = named(&game, "Bente");
    assert!(run(&mut game, &Controls::default(), 120.0, |g| truck(g).pause.is_none() && truck(g).speed > 1.0), "and on they go: {:?}", game.people[bente].doing);
}

#[test]
fn the_winch_hook_takes_hold_of_the_truck_and_goes_with_it() {
    let mut game = on_the_road(3.4);
    game.items.push(Item::at(ItemKind::Winch, game.rover.pos + Vec3::X * 3.0, game.rover.rot).tagged("kit-winch"));
    game.fit(Fitting::Winch);
    assert!(run(&mut game, &Controls::default(), 30.0, |g| truck(g).pos.distance(g.rover.pos) < 6.0));
    let from = game.rover.pos;
    game.winch.hook = Hook::Flying { pos: truck(&game).to_world(Vec3::new(0.86, 0.6, 0.0)), vel: Vec3::ZERO };
    game.winch.out = 8.0;
    game.tick(&Controls::default(), 1.0 / 120.0);
    assert!(truck(&game).hooked.is_some() && game.winch.set() == Some(true), "{:?}", game.winch.hook);
    assert!(run(&mut game, &Controls::default(), 12.0, |g| g.rover.pos.distance(from) > 8.0), "the rover only went {} m", game.rover.pos.distance(from));
}

#[test]
fn a_save_on_the_road_keeps_everybody_in_their_seats() {
    let mut game = at(12.57);
    game.tick(&Controls::default(), 0.2);
    let seats = |g: &Game| truck(g).seats.iter().map(|s| s.map(|i| g.people[i].name)).collect::<Vec<_>>();
    let before = seats(&game);
    assert!(before[WHEEL] == Some("Bente") && before.iter().flatten().count() >= 4, "an hour dropped into has them aboard: {before:?}");
    let at = truck(&game).pos;
    let text = game.save();
    game.tick(&Controls::default(), 0.25);
    game.load(&text).unwrap();
    game.tick(&Controls::default(), 0.05);
    assert_eq!(seats(&game), before);
    assert!(truck(&game).pos.distance(at) < 1.0);
    for who in truck(&game).seats.iter().flatten() {
        let p = &game.people[*who];
        assert!(p.doing == Doing::Aboard && truck(&game).local(p.pos).y > 0.4, "{} is {:?}", p.name, p.doing);
    }
}
