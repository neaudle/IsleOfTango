// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Board walls: a cooler driven hard into a lean-to leaves a hole that
//! stays until its keeper boards it over, with boards they fetch
//! themselves or boards the rover brings.

use tango_core::game::events::PeopleEvent::Answered;
use tango_core::game::events::WallEvent::Broke;
use std::sync::{Arc, OnceLock};
use tango_core::cargo::{self, ItemKind};
use tango_core::face::Sign;
use tango_core::game::{Event, Game, DAY};
use tango_core::glam::{Vec2, Vec3, Vec3Swizzles};
use tango_core::inspect::{self, Subject};
use tango_core::island;
use tango_core::ledger::Deed;
use tango_core::people::{heading_to, Act, Answer, Doing};
use tango_core::rover::Controls;
use tango_core::walls::{self, Fix, Hole};
use tango_core::weather::Sky;
use tango_core::world::{Look, World};

fn island() -> Arc<World> {
    static WORLD: OnceLock<Arc<World>> = OnceLock::new();
    WORLD.get_or_init(|| Arc::new(World::new(42))).clone()
}

const GO: Controls = Controls { throttle: 1.0, steer: 0.0, handbrake: false, right: false, reach: 0.0, wrist: 0.0 };
const IDLE: Controls = Controls { throttle: 0.0, steer: 0.0, handbrake: false, right: false, reach: 0.0, wrist: 0.0 };

fn run(game: &mut Game, input: Controls, seconds: f32) -> Vec<Event> {
    let mut seen = Vec::new();
    for _ in 0..(seconds * 60.0) as usize {
        game.tick(&input, 1.0 / 60.0);
        seen.append(&mut game.events);
    }
    seen
}

fn run_until(game: &mut Game, limit: f32, done: impl Fn(&Game) -> bool) -> bool {
    for _ in 0..(limit * 60.0) as usize {
        game.tick(&IDLE, 1.0 / 60.0);
        game.events.clear();
        if done(game) {
            return true;
        }
    }
    false
}

/// The lean-to built onto somebody's own house, and one end wall of it.
fn lean_to(game: &Game, who: usize) -> (usize, u8) {
    let (k, ob) = game
        .world
        .obstacles
        .iter()
        .enumerate()
        .filter(|(_, o)| o.look == Look::Leanto)
        .min_by(|a, b| a.1.centre.xz().distance(game.people[who].door).total_cmp(&b.1.centre.xz().distance(game.people[who].door)))
        .unwrap();
    assert_eq!(walls::keeper(&game.world, &game.people, ob), Some(who));
    // The uphill end wall: open ground above it to take a run from.
    (k, 3)
}

fn probe(ob: usize, face: u8) -> Hole {
    Hole { ob, face, along: 0.0, t: 0.0, kmh: 0.0, by_bot: false, keeper: None, seen_by: None, known: None, looked: None, brought: false, fix: Fix::Open, progress: 0.0, times: 1 }
}

/// A game with the rover set down `back` metres out from a wall, facing it.
fn facing_wall(who: usize, back: f32) -> (Game, usize, u8) {
    let mut game = Game::in_world(island(), island::START, 0.0);
    game.bot = None;
    game.force_sky(Some(Sky::FAIR));
    let (ob, face) = lean_to(&game, who);
    let hole = probe(ob, face);
    let o = &game.world.obstacles[ob];
    let (out, _) = hole.facing(o);
    let at = hole.sill(o) + out * back;
    game.place_rover(at.xz(), heading_to(-out.xz()));
    run(&mut game, IDLE, 1.0);
    (game, ob, face)
}

fn load(game: &mut Game, item: usize) {
    game.items[item].pos = cargo::rack_centre(&game.rover) + Vec3::Y * 0.08;
    game.items[item].rot = game.rover.rot;
    game.items[item].vel = Vec3::ZERO;
    game.items[item].wake();
}

#[test]
fn a_cooler_at_speed_goes_through_the_boards_and_one_at_a_crawl_does_not() {
    let (mut slow, ..) = facing_wall(island::MARO, 2.2);
    run(&mut slow, GO, 3.0);
    assert!(slow.holes.is_empty(), "a nudge from two metres leaves the boards alone");

    let (mut game, ob, face) = facing_wall(island::MARO, 15.0);
    let mut seen = Vec::new();
    let mut fastest = 0.0f32;
    for _ in 0..(8.0 * 60.0) as usize {
        game.tick(&GO, 1.0 / 60.0);
        fastest = fastest.max(game.rover.vel.length());
        seen.append(&mut game.events);
        if !game.holes.is_empty() {
            break;
        }
    }
    assert_eq!(game.holes.len(), 1, "flat out from fifteen metres takes the boards out (reached {:.1} m/s)", fastest);
    let hole = game.holes[0];
    assert_eq!((hole.ob, hole.face), (ob, face));
    assert!(hole.kmh >= walls::BREAK * 3.6, "{}", hole.kmh);
    assert!(seen.contains(&Event::Wall(Broke(0))));
    assert!(game.rover.vel.length() < fastest * 0.6, "the boards took the speed off it: {:.1} of {:.1}", game.rover.vel.length(), fastest);
    assert!(game.ledger.entries.iter().any(|e| matches!(e.deed, Deed::Broke(0, _))));
    // Hitting the same gap again makes no second hole.
    run(&mut game, Controls { throttle: -1.0, ..IDLE }, 3.0);
    run(&mut game, GO, 5.0);
    assert_eq!(game.holes.len(), 1);
    // And it is still there tomorrow.
    game.clock += DAY;
    assert!(game.holes[0].open());
    let card = inspect::card(&game, Subject::Fixture(ob));
    assert!(card.now.iter().any(|l| l.starts_with("A hole in the boards")), "{card:?}");
    assert!(card.past.iter().any(|(_, l)| l.contains("went through the boards")), "{card:?}");
}

#[test]
fn the_keeper_comes_to_look_and_has_an_arm_out_at_the_hole_instead_of_a_wave() {
    let (mut game, ob, face) = facing_wall(island::MARO, 3.0);
    let h = game.break_wall(ob, face, 0.0, 20.0, false).unwrap();
    let hole = game.holes[h];
    assert_eq!(hole.keeper, Some(island::MARO));
    assert!(hole.known.is_some(), "it is on his own house: he saw it or heard it");
    assert!(hole.sore());
    let stand = hole.stand(&game.world).at;
    let seen = {
        let mut seen = Vec::new();
        for _ in 0..(75.0 * 60.0) as usize {
            game.tick(&IDLE, 1.0 / 60.0);
            seen.append(&mut game.events);
        }
        seen
    };
    let _ = stand;
    assert!(game.holes[h].looked.is_some(), "Maro went and stood in front of it");
    assert!(seen.contains(&Event::People(Answered(island::MARO, Answer::Blame))), "an arm out at the hole for the rover parked beside it");
    assert!(!seen.iter().any(|e| matches!(e, Event::People(Answered(_, Answer::Wave)))));
    // A hello gets the same, back at his own work.
    assert!(run_until(&mut game, 120.0, |g| matches!(g.people[island::MARO].doing, Doing::At(_)) && g.tasks[island::MARO].is_none()));
    let maro = game.people[island::MARO].at();
    game.place_rover(maro + Vec2::new(0.0, 3.0), 0.0);
    run(&mut game, IDLE, 4.5);
    game.face.set(Sign::Hello);
    let seen = run(&mut game, IDLE, 3.0);
    assert!(seen.contains(&Event::People(Answered(island::MARO, Answer::Blame))), "{seen:?}");
    let card = inspect::card(&game, Subject::Person(island::MARO));
    assert!(card.about.iter().any(|l| l.contains("no wave for you")), "{card:?}");
}

#[test]
fn left_to_it_the_keeper_walks_for_boards_the_next_morning_and_nails_them_up() {
    let (mut game, ob, face) = facing_wall(island::MARO, 3.0);
    game.place_rover(island::START, 0.0);
    let h = game.break_wall(ob, face, 0.0, 20.0, false).unwrap();
    // Until the morning he goes on with his day, and the boards stay on the stack.
    assert!(run_until(&mut game, 90.0, |g| g.holes[h].looked.is_some() && g.tasks[island::MARO].is_none()), "he has been to look, and looked his fill");
    run(&mut game, IDLE, 20.0);
    assert_eq!(game.holes[h].fix, Fix::Open);
    assert!(game.people[island::MARO].carrying.is_none());
    // The morning after.
    let known = game.holes[h].known.unwrap();
    game.holes[h].known = Some(known - DAY);
    let bundles: Vec<usize> = (0..game.items.len()).filter(|&i| game.items[i].kind == ItemKind::Boards).collect();
    assert!(run_until(&mut game, 240.0, |g| matches!(g.holes[h].fix, Fix::Boards { .. })), "he fetched a bundle: {:?}", game.people[island::MARO].doing);
    assert!(!game.holes[h].brought);
    assert!(run_until(&mut game, 120.0, |g| g.people[island::MARO].doing == Doing::At(Act::Mend)), "{:?}", game.people[island::MARO].doing);
    assert!(run_until(&mut game, 120.0, |g| !g.holes[h].open()), "boarded over: {:.2}", game.holes[h].progress);
    assert!(game.ledger.entries.iter().any(|e| e.deed == Deed::Mended(island::MARO, h)));
    assert!(bundles.iter().all(|&i| game.items[i].pos.distance(game.items[i].home.0) < 0.3 && !game.items[i].carried), "the stack is made up again");
    assert!(game.sore[island::MARO].is_none() || run_until(&mut game, 2.0, |g| g.sore[island::MARO].is_none()));
    let card = inspect::card(&game, Subject::Fixture(ob));
    assert!(card.about.iter().any(|l| l.contains("Maro fetched the boards")), "{card:?}");
    // Through the patch again, and it is a hole again.
    assert!(game.break_wall(ob, face, 0.0, 20.0, false).is_some());
    assert_eq!((game.holes.len(), game.holes[h].times), (1, 2));
}

#[test]
fn boards_brought_on_the_rack_are_taken_at_once_and_end_the_grudge() {
    let (mut game, ob, face) = facing_wall(island::MARO, 3.0);
    let h = game.break_wall(ob, face, 0.0, 20.0, false).unwrap();
    assert!(run_until(&mut game, 60.0, |g| matches!(g.people[island::MARO].doing, Doing::At(_)) && g.tasks[island::MARO].is_some()), "Maro is at the hole");
    // The question on the screen with boards aboard: everybody knows whose wall.
    let bundle = game.item_of(ItemKind::Boards).unwrap();
    load(&mut game, bundle);
    run(&mut game, IDLE, 1.5);
    assert!(game.aboard(bundle));
    assert_eq!(game.in_question(), Some(bundle));
    assert!(run_until(&mut game, 60.0, |g| matches!(g.holes[h].fix, Fix::Boards { .. })), "he took them off the rack and laid them at the wall: {:?}", game.people[island::MARO].doing);
    assert!(game.holes[h].brought);
    assert!(!game.holes[h].sore());
    assert!(run_until(&mut game, 150.0, |g| !g.holes[h].open()), "{:?} {:.2}", game.people[island::MARO].doing, game.holes[h].progress);
    let card = inspect::card(&game, Subject::Fixture(ob));
    assert!(card.about.iter().any(|l| l.contains("You brought the boards")), "{card:?}");
    // A wave again, now, once he is back at his own work.
    assert!(run_until(&mut game, 120.0, |g| matches!(g.people[island::MARO].doing, Doing::At(_)) && g.tasks[island::MARO].is_none()));
    run(&mut game, IDLE, 4.5);
    assert!(run_until(&mut game, 60.0, |g| matches!(g.people[island::MARO].doing, Doing::At(_))));
    // Close by him, and stopped there: walking off, he would have his back to it.
    game.place_rover(game.people[island::MARO].at() + Vec2::new(0.0, 3.0), 0.0);
    run(&mut game, IDLE, 0.5);
    game.face.set(Sign::Hello);
    let seen = run(&mut game, IDLE, 3.0);
    assert!(seen.contains(&Event::People(Answered(island::MARO, Answer::Wave))), "{seen:?}");
}

#[test]
fn nobody_about_means_nobody_knows_and_the_rover_gets_the_blame() {
    let mut game = Game::in_world(island(), island::START, 0.0);
    game.force_sky(Some(Sky::FAIR));
    // Two in the morning, at the far end of the village, out of earshot of every bed.
    game.clock = 4.0 * DAY + 2.0 * 3600.0;
    tango_core::people::settle(&mut game.people, &game.errands, &game.world, game.clock);
    let far = game.world.obstacles.iter().position(|o| o.look == Look::Leanto && game.people.iter().all(|p| p.door.distance(o.centre.xz()) > 30.0) && o.centre.x < 4500.0).unwrap();
    let h = game.break_wall(far, 0, 0.0, 22.0, true).unwrap();
    let hole = game.holes[h];
    assert_eq!((hole.seen_by, hole.known), (None, None));
    assert!(hole.keeper.is_some(), "somebody minds even the empty houses");
    assert!(!hole.sore(), "nobody is sore about what they do not know");
    // Word gets to the keeper in the end, and with nobody to say otherwise it was the rover.
    game.clock += 2.0 * DAY;
    run(&mut game, IDLE, 1.5);
    assert!(game.holes[h].known.is_some());
    assert!(game.holes[h].blames_rover() && game.holes[h].sore(), "blamed for what the depot's cooler did");
    let card = inspect::card(&game, Subject::Fixture(far));
    assert!(card.about.iter().any(|l| l.contains("Nobody saw")), "{card:?}");
    assert!(card.past.iter().any(|(_, l)| l.contains(tango_core::bot::NAME)), "the record has what really happened: {card:?}");
}

#[test]
fn a_save_keeps_the_hole_and_the_boards_lying_at_it() {
    let (mut game, ob, face) = facing_wall(island::MARO, 3.0);
    let h = game.break_wall(ob, face, 0.3, 20.0, false).unwrap();
    let bundle = game.item_of(ItemKind::Boards).unwrap();
    let (at, _) = game.holes[h].lay(&game.world);
    game.items[bundle].pos = at;
    game.items[bundle].carried = true;
    run(&mut game, IDLE, 0.5);
    assert_eq!(game.holes[h].fix, Fix::Boards { item: bundle });
    let text = game.save();
    let mut again = Game::in_world(island(), island::START, 0.0);
    again.load(&text).unwrap();
    assert_eq!(again.holes.len(), 1);
    assert_eq!(again.holes[0].fix, Fix::Boards { item: bundle });
    assert!((again.holes[0].along - 0.3).abs() < 1e-4);
    assert!(again.items[bundle].carried && again.items[bundle].pos.distance(at) < 0.01);
    assert!(again.ledger.entries.iter().any(|e| matches!(e.deed, Deed::Broke(0, _))));
}
