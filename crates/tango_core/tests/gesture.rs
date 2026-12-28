// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The rover saying things with its body and its lamps, made the way a
//! driver makes them (jabs at the throttle, the wheel and the lamp switch)
//! and answered by whoever was placed to see.

use std::sync::{Arc, OnceLock};
use tango_core::game::events::BotEvent::BotAnswered;
use tango_core::game::events::PeopleEvent::{Answered, Met};
use tango_core::game::{Event, Game};
use tango_core::gesture::Gesture;
use tango_core::glam::Vec2;
use tango_core::island;
use tango_core::people::{self, Answer};
use tango_core::rover::Controls;
use tango_core::world::World;

fn island() -> Arc<World> {
    static WORLD: OnceLock<Arc<World>> = OnceLock::new();
    WORLD.get_or_init(|| Arc::new(World::new(42))).clone()
}

fn run(game: &mut Game, input: Controls, seconds: f32) -> Vec<Event> {
    let mut seen = Vec::new();
    for _ in 0..(seconds * 60.0) as usize {
        game.tick(&input, 1.0 / 60.0);
        seen.append(&mut game.events);
    }
    seen
}

/// Work the controls as a driver's hands would, then let go and wait.
fn make(game: &mut Game, gesture: Gesture) -> Vec<Event> {
    let mut seen = Vec::new();
    let mut t = 0.0;
    while let Some(input) = gesture.hands(t) {
        game.tick(&input, 1.0 / 60.0);
        seen.append(&mut game.events);
        t += 1.0 / 60.0;
    }
    seen.extend(run(game, Controls::default(), 2.0));
    seen
}

fn flash(game: &mut Game) -> Vec<Event> {
    game.toggle_lights();
    let mut seen = run(game, Controls::default(), 0.25);
    game.toggle_lights();
    seen.extend(run(game, Controls::default(), 2.0));
    seen
}

fn who(game: &Game, name: &str) -> usize {
    game.people.iter().position(|p| p.name == name).unwrap()
}

/// The rover set down `offset` from somebody at their noon, turned `turn`
/// radians away from facing them, with the first hello over and done.
fn beside(name: &str, offset: Vec2, turn: f32) -> (Game, usize) {
    let mut game = Game::in_world(island(), island::START, 0.0);
    game.bot = None;
    let i = who(&game, name);
    let at = game.people[i].at() + offset;
    game.place_rover(at, people::heading_to(-offset) + turn);
    run(&mut game, Controls::default(), 4.0);
    (game, i)
}

#[test]
fn a_rocked_rover_gets_a_nod_from_somebody_who_knows_it() {
    // Side on to Tove: there is no screen she could read from there.
    let (mut game, tove) = beside("Tove", Vec2::new(4.0, 0.0), 1.57);
    assert!(game.people[tove].met, "she waved it in");
    let from = game.rover.pos;
    let seen = make(&mut game, Gesture::Nod);
    assert_eq!(game.body.last().map(|(g, _)| g), Some(Gesture::Nod));
    assert!(seen.contains(&Event::People(Answered(tove, Answer::Nod))), "{seen:?}");
    assert!(game.rover.pos.distance(from) < 0.8, "a nod stays on the spot: it went {} m", game.rover.pos.distance(from));
}

#[test]
fn a_stranger_only_watches_a_nod_but_waves_back_at_a_wiggle() {
    let (mut game, tove) = beside("Tove", Vec2::new(10.5, 0.0), 1.57);
    assert!(!game.people[tove].met, "too far off for the passing wave");
    let seen = make(&mut game, Gesture::Nod);
    assert_eq!(game.body.last().map(|(g, _)| g), Some(Gesture::Nod));
    assert!(!seen.iter().any(|e| matches!(e, Event::People(Answered(..)))), "{seen:?}");
    let seen = make(&mut game, Gesture::Wiggle);
    assert_eq!(game.body.last().map(|(g, _)| g), Some(Gesture::Wiggle));
    assert!(seen.contains(&Event::People(Answered(tove, Answer::Wave))), "{seen:?}");
    assert!(seen.contains(&Event::People(Met(tove))), "a hello is how they meet");
}

#[test]
fn it_needs_no_screen_on_its_nose() {
    let (mut game, tove) = beside("Tove", Vec2::new(4.0, 0.0), 0.0);
    game.strip_kit();
    let seen = make(&mut game, Gesture::Wiggle);
    assert!(seen.contains(&Event::People(Answered(tove, Answer::Wave))), "{seen:?}");
}

#[test]
fn blinked_lamps_carry_down_the_road_but_only_ahead() {
    let (mut game, tove) = beside("Tove", Vec2::new(30.0, 0.0), 0.0);
    let seen = flash(&mut game);
    assert_eq!(game.body.last().map(|(g, _)| g), Some(Gesture::Flash));
    assert!(seen.contains(&Event::People(Answered(tove, Answer::Wave))), "{seen:?}");
    assert!(game.people[tove].wave > 0.0 || seen.len() > 0);
    assert!(!game.people[tove].met, "a wave across thirty metres is not a meeting");
    assert_eq!(game.lights_asked(), false, "two flicks leave the switch where it was");

    // Tail on to her, nobody is in the beam.
    let (mut game, _) = beside("Tove", Vec2::new(30.0, 0.0), 3.14);
    let seen = flash(&mut game);
    assert_eq!(game.body.last().map(|(g, _)| g), Some(Gesture::Flash));
    assert!(!seen.iter().any(|e| matches!(e, Event::People(Answered(..)))), "{seen:?}");
}

#[test]
fn no_lamp_bar_no_flash() {
    let (mut game, _) = beside("Tove", Vec2::new(30.0, 0.0), 0.0);
    game.strip_kit();
    flash(&mut game);
    assert_eq!(game.body.last(), None);
}

#[test]
fn driving_and_parking_say_nothing() {
    let mut game = Game::in_world(island(), island::START, island::START_HEADING);
    game.bot = None;
    // Off down the yard, a hard stop, back a little, and on again.
    for (throttle, steer, seconds) in [(1.0, 0.0, 2.0), (-1.0, 0.0, 1.6), (1.0, 0.6, 2.0), (1.0, -0.6, 2.0), (0.0, 0.0, 1.0)] {
        run(&mut game, Controls { throttle, steer, ..Default::default() }, seconds);
    }
    assert_eq!(game.body.last(), None);
}

#[test]
fn a_rover_on_its_side_cannot_nod() {
    let (mut game, _) = beside("Tove", Vec2::new(4.0, 0.0), 1.57);
    game.rover.rot = tango_core::glam::Quat::from_rotation_z(1.5) * game.rover.rot;
    game.rover.pos.y += 0.1;
    run(&mut game, Controls::default(), 1.5);
    assert!(game.rover.tipped());
    make(&mut game, Gesture::Nod);
    make(&mut game, Gesture::Wiggle);
    assert_eq!(game.body.last(), None);
}

#[test]
fn the_depot_cooler_says_hello_back() {
    let mut game = Game::in_world(island(), island::START, 0.0);
    let at = game.bot.as_ref().unwrap().at();
    game.place_rover(at + Vec2::new(3.0, 0.0), 0.0);
    run(&mut game, Controls::default(), 1.0);
    let seen = make(&mut game, Gesture::Wiggle);
    assert!(seen.contains(&Event::Bot(BotAnswered)), "{seen:?}");
}
