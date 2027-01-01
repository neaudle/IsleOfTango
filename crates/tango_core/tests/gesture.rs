// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The rover saying things with its body and its lamps, made the way a
//! driver makes them (jabs at the throttle, the wheel and the lamp switch)
//! and answered by whoever was placed to see.

use crate::shared_island as island;
use tango_core::game::Game;
use tango_core::gesture::Gesture;
use tango_core::glam::Vec2;
use tango_core::island;
use tango_core::people::{self, Act, Spot};
use tango_core::rover::Controls;

fn run(game: &mut Game, input: Controls, seconds: f32) {
    for _ in 0..(seconds * 60.0) as usize {
        game.tick(&input, 1.0 / 60.0);
    }
}

/// Work the controls as a driver's hands would, then let go and wait.
fn make(game: &mut Game, gesture: Gesture) {
    let mut t = 0.0;
    while let Some(input) = gesture.hands(t) {
        game.tick(&input, 1.0 / 60.0);
        t += 1.0 / 60.0;
    }
    run(game, Controls::default(), 0.5);
}

fn flash(game: &mut Game) {
    game.toggle_lights();
    run(game, Controls::default(), 0.25);
    game.toggle_lights();
    run(game, Controls::default(), 0.5);
}

fn who(game: &Game, name: &str) -> usize {
    game.people.iter().position(|p| p.name == name).unwrap()
}

/// The rover set down `offset` from somebody stood by the Quay, turned `turn`
/// radians away from facing them, with the first hello over and done.
fn beside(name: &str, offset: Vec2, turn: f32) -> (Game, usize) {
    let mut game = Game::in_world(island(), island::START, 0.0);
    let i = who(&game, name);
    let stood = Spot { at: Vec2::new(2625.15, 2504.0), face: std::f32::consts::PI, act: Act::Stand };
    game.people[i].drawn = Some(stood);
    people::settle(&mut game.people, &game.world);
    let at = game.people[i].at() + offset;
    game.place_rover(at, people::heading_to(-offset) + turn);
    run(&mut game, Controls::default(), 4.0);
    (game, i)
}

#[test]
fn a_rocked_rover_gets_a_nod() {
    // Side on to Tove: a body can be read from any side.
    let (mut game, tove) = beside("Tove", Vec2::new(4.0, 0.0), 1.57);
    let from = game.rover.pos;
    make(&mut game, Gesture::Nod);
    assert_eq!(game.body.last().map(|(g, _)| g), Some(Gesture::Nod));
    assert!(game.people[tove].nod > 0.0);
    assert!(game.rover.pos.distance(from) < 0.8, "a nod stays on the spot: it went {} m", game.rover.pos.distance(from));
}

#[test]
fn a_wiggle_gets_a_wave_from_across_the_yard() {
    let (mut game, tove) = beside("Tove", Vec2::new(10.5, 0.0), 1.57);
    make(&mut game, Gesture::Wiggle);
    assert_eq!(game.body.last().map(|(g, _)| g), Some(Gesture::Wiggle));
    assert!(game.people[tove].wave > 0.0);
}

#[test]
fn blinked_lamps_carry_down_the_road_but_only_ahead() {
    let (mut game, tove) = beside("Tove", Vec2::new(30.0, 0.0), 0.0);
    flash(&mut game);
    assert_eq!(game.body.last().map(|(g, _)| g), Some(Gesture::Flash));
    assert!(game.people[tove].wave > 0.0);
    assert_eq!(game.lights_asked(), false, "two flicks leave the switch where it was");

    // Tail on to her, she is not in the beam. Anybody further along may be.
    let (mut game, tove) = beside("Tove", Vec2::new(30.0, 0.0), 3.14);
    flash(&mut game);
    assert_eq!(game.body.last().map(|(g, _)| g), Some(Gesture::Flash));
    assert_eq!(game.people[tove].wave, 0.0);
}

#[test]
fn driving_and_parking_say_nothing() {
    let world = tango_core::world::World::bench(tango_core::world::Surface::Gravel, 0.0, 0.0);
    let mut game = Game::in_world(std::sync::Arc::new(world), Vec2::splat(1000.0), 0.0);
    // Off down the road, a hard stop, back a little, and on again.
    for (throttle, steer, seconds) in [(1.0, 0.0, 2.0), (-1.0, 0.0, 1.6), (1.0, 0.6, 2.0), (1.0, -0.6, 2.0), (0.0, 0.0, 1.0)] {
        run(&mut game, Controls { throttle, steer, ..Default::default() }, seconds);
    }
    assert_eq!(game.body.last(), None);
}

#[test]
fn hello_across_the_hot_water() {
    use tango_core::island::simmer::BATH;
    use tango_core::sitting::{Kind, seated};

    let mut game = Game::in_world(island(), island::START, 0.0);
    game.clock = (3.0 * 24.0 + 14.0) * 3600.0;
    game.force_sky(Some(tango_core::weather::Sky::FAIR));
    game.gather();
    game.look_up();
    let i = who(&game, "Tove");
    let bath = game.sitting.find(Kind::Bath).unwrap();
    assert!(game.go_and_sit(bath, i));
    let at = game.people[i].drawn.unwrap().at;
    let out = (at - BATH).normalize();
    game.people[i].stand_at(&game.world, at + out * 0.4);
    game.place_rover(BATH - out * 5.0, people::heading_to(out));
    run(&mut game, Controls::default(), 7.0);
    let seat = &game.people[i];
    assert!(seated(seat), "{:?}", seat.doing);
    let hips = seat.sat(0.0).unwrap().pelvis();
    flash(&mut game);
    let p = &game.people[i];
    assert!(p.wave > 0.0 && seated(p), "{:?}, wave {}", p.doing, p.wave);
    let pose = p.sat(0.0).unwrap();
    assert!(pose.hands()[1].y > pose.head().y);
    assert!(p.gaze.unwrap().distance(game.rover.pos) < 0.3);
    run(&mut game, Controls::default(), 2.5);
    make(&mut game, Gesture::Nod);
    assert!(game.people[i].nod > 0.0);
    run(&mut game, Controls::default(), 3.0);
    let p = &game.people[i];
    assert_eq!(p.act(), Some(Act::Soak));
    assert!(p.sat(0.0).unwrap().pelvis().distance(hips) < 0.01);
    assert_eq!((p.wave, p.nod), (0.0, 0.0));
}
