// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What the rover's body shows of where it has been: dirt off the road,
//! scrapes off walls, and what people fix to it in thanks.

use tango_core::game::events::MotionEvent::{Knock, Scuffed};
use tango_core::game::events::PeopleEvent::{Finished, Gifted, Handed};
use std::sync::{Arc, OnceLock};
use tango_core::cargo::{self, Item, ItemKind};
use tango_core::game::{Event, Game};
use tango_core::glam::{Vec2, Vec3, Vec3Swizzles};
use tango_core::inspect::{self, Subject};
use tango_core::island;
use tango_core::ledger::Deed;
use tango_core::people::heading_to;
use tango_core::rover::Controls;
use tango_core::wear::Keepsake;
use tango_core::weather::Sky;
use tango_core::world::{Look, Surface, World};

fn island() -> Arc<World> {
    static WORLD: OnceLock<Arc<World>> = OnceLock::new();
    WORLD.get_or_init(|| Arc::new(World::new(42))).clone()
}

fn game_at(at: Vec2, heading: f32) -> Game {
    let mut game = Game::in_world(island(), at, heading);
    game.bot = None;
    game.force_sky(Some(Sky::FAIR));
    game
}

fn bench(surface: Surface) -> Game {
    Game::in_world(Arc::new(World::bench(surface, 0.0, 0.0)), Vec2::new(1000.0, 1000.0), 0.0)
}

fn run(game: &mut Game, input: Controls, seconds: f32) -> Vec<Event> {
    let mut seen = Vec::new();
    for _ in 0..(seconds * 60.0) as usize {
        game.tick(&input, 1.0 / 60.0);
        seen.append(&mut game.events);
    }
    seen
}

const GO: Controls = Controls { throttle: 1.0, steer: 0.0, handbrake: false, right: false, reach: 0.0, wrist: 0.0 };
const IDLE: Controls = Controls { throttle: 0.0, steer: 0.0, handbrake: false, right: false, reach: 0.0, wrist: 0.0 };

fn card(game: &Game) -> String {
    let c = inspect::card(game, Subject::Rover);
    c.now.iter().chain(c.past.iter().map(|(_, line)| line)).cloned().collect::<Vec<_>>().join("\n")
}

#[test]
fn mud_cakes_on_in_a_bog_stays_off_on_the_road_and_rain_takes_it_off_again() {
    let mut road = bench(Surface::Asphalt);
    run(&mut road, GO, 20.0);
    assert_eq!(road.wear.mud, 0.0, "a made road leaves nothing on it");
    let mut bog = bench(Surface::Mud);
    run(&mut bog, GO, 6.0);
    let some = bog.wear.mud;
    assert!(some > 0.05 && some < 0.6, "a few seconds in a bog is a start: {some}");
    run(&mut bog, GO, 40.0);
    let caked = bog.wear.mud;
    assert!(caked > 0.6, "most of a minute in it is a mess: {caked}");
    assert!(card(&bog).to_lowercase().contains("mud"), "and looking at the rover says so:\n{}", card(&bog));
    // A save keeps it dirty.
    let text = bog.save();
    let mut again = Game::in_world(bog.world.clone(), Vec2::new(1000.0, 1000.0), 0.0);
    again.load(&text).unwrap();
    assert_eq!(again.wear.mud, caked);
    // Parked under a downpour it comes clean, slowly.
    bog.force_sky(Some(Sky { rain: 1.0, wet: 1.0, cover: 1.0, ..Sky::FAIR }));
    run(&mut bog, IDLE, 60.0);
    assert!(bog.wear.mud < caked - 0.15, "a minute of hard rain: {} from {caked}", bog.wear.mud);
    run(&mut bog, IDLE, 240.0);
    assert!(bog.wear.mud < 0.05, "and a long shower finishes the job: {}", bog.wear.mud);
    // Wheels in standing water do it in seconds.
    let mut ford = bench(Surface::Water);
    ford.wear.mud = 0.9;
    run(&mut ford, GO, 12.0);
    assert!(ford.wear.mud < 0.2, "a ford rinses the wheels: {}", ford.wear.mud);
}

#[test]
fn driving_into_a_house_leaves_a_scrape_on_the_nose_for_good() {
    let world = island();
    let house = world.obstacles.iter().filter(|o| o.look == Look::House).min_by(|a, b| a.centre.xz().distance(island::START).total_cmp(&b.centre.xz().distance(island::START))).unwrap();
    // Square on to its long wall from eight metres off.
    let out = house.dir_to_world(Vec3::Z).xz().normalize();
    let from = house.centre.xz() + out * (house.half.z + 8.0);
    let mut game = game_at(from, heading_to(-out));
    // It came scuffed: a few marks nobody now remembers making.
    let old = game.wear.scuffs.len();
    assert!(old > 0 && game.wear.scuffs.iter().all(|s| s.t < 0.0));
    assert!(card(&game).contains("from before your time"), "{}", card(&game));
    let seen = run(&mut game, GO, 8.0);
    assert!(seen.contains(&Event::Motion(Scuffed)), "it hit the wall: {:?}", seen.iter().filter(|e| matches!(e, Event::Motion(Knock(_)))).collect::<Vec<_>>());
    let s = *game.wear.scuffs.iter().find(|s| s.t >= 0.0).unwrap();
    let h = game.rover.spec.body_half;
    assert!(s.at[2] < -h.z + 0.08, "the mark is at the front, at {:?}", s.at);
    assert!(s.kmh > 9.0);
    assert!(card(&game).contains("A scrape on"), "{}", card(&game));
    // Backing off and doing it again deepens marks, it does not pile them up without end.
    for _ in 0..4 {
        run(&mut game, Controls { throttle: -1.0, ..IDLE }, 3.0);
        run(&mut game, GO, 5.0);
    }
    assert!(game.wear.scuffs.len() <= old + 12, "{} marks from five knocks", game.wear.scuffs.len());
    // A soft nudge marks nothing.
    let before = game.wear.scuffs.clone();
    run(&mut game, Controls { throttle: -0.3, ..IDLE }, 1.0);
    run(&mut game, Controls { throttle: 0.25, ..IDLE }, 6.0);
    assert_eq!(game.wear.scuffs, before);
    // And the marks are in the save.
    let text = game.save();
    let mut again = game_at(island::START, 0.0);
    again.load(&text).unwrap();
    assert_eq!(again.wear.scuffs, before);
}

#[test]
fn the_fisherman_ties_a_cork_float_on_the_rover_that_brought_his_glass_one_home() {
    let mut game = game_at(island::START, 0.0);
    let i = island::IBUKI;
    let item = game.errands[island::FLOAT_ERRAND].item;
    game.place_rover(game.people[i].at() + Vec2::new(0.0, -2.2), 0.0);
    assert!(run(&mut game, IDLE, 20.0).iter().all(|e| !matches!(e, Event::People(Gifted(_)))), "nothing is owed before anything is done");
    game.items[item] = Item::at(ItemKind::Float, cargo::rack_centre(&game.rover) + Vec3::Y * 0.1, game.rover.rot);
    let seen = run(&mut game, IDLE, 60.0);
    let order: Vec<&Event> = seen.iter().filter(|e| matches!(e, Event::People(Finished(_)) | Event::People(Gifted(_)))).collect();
    assert_eq!(order, [&Event::People(Finished(island::FLOAT_ERRAND)), &Event::People(Gifted(i))], "he put the float away, then came back with the cork");
    assert!(game.wear.has(Keepsake::CorkFloat));
    assert_eq!(game.ledger.count(|d| matches!(d, Deed::Gifted(_))), 1);
    assert!(card(&game).contains("cork net float"), "{}", card(&game));
    assert!(game.rover.pos.xz().distance(game.people[i].at()) > 0.5 && !game.rover.tipped(), "and he did not shove it about doing so");
    // Once is enough.
    assert!(run(&mut game, IDLE, 40.0).iter().all(|e| !matches!(e, Event::People(Gifted(_)))));
    let text = game.save();
    let mut again = game_at(island::START, 0.0);
    again.load(&text).unwrap();
    assert_eq!(again.wear.gifts, game.wear.gifts);
    assert!(run(&mut again, IDLE, 40.0).iter().all(|e| !matches!(e, Event::People(Gifted(_)))), "nor again after a load");
}

#[test]
fn a_rover_that_drives_straight_off_gets_its_keepsake_the_next_time_it_stops_by() {
    let mut game = game_at(island::START, 0.0);
    let i = island::IBUKI;
    let item = game.errands[island::FLOAT_ERRAND].item;
    let beside = game.people[i].at() + Vec2::new(0.0, -2.2);
    game.place_rover(beside, 0.0);
    game.items[item] = Item::at(ItemKind::Float, cargo::rack_centre(&game.rover) + Vec3::Y * 0.1, game.rover.rot);
    // Gone the moment he has it in his hands.
    let mut seen = Vec::new();
    while !seen.iter().any(|e| matches!(e, Event::People(Handed(..)))) {
        seen.extend(run(&mut game, IDLE, 0.5));
    }
    game.place_rover(island::START, 0.0);
    let seen = run(&mut game, IDLE, 60.0);
    assert!(seen.contains(&Event::People(Finished(island::FLOAT_ERRAND))) && !seen.contains(&Event::People(Gifted(i))));
    // Whatever a child in the yard has stuck on it meanwhile, his is not there.
    assert!(!game.wear.has(Keepsake::CorkFloat));
    // Nor is it thrown at a rover going past.
    game.place_rover(beside, 0.0);
    game.rover.vel = game.rover.forward() * 2.0;
    assert!(run(&mut game, Controls { throttle: 0.5, ..IDLE }, 1.0).iter().all(|e| !matches!(e, Event::People(Gifted(_)))));
    // Back beside him and standing still.
    game.place_rover(game.people[i].at() + Vec2::new(0.0, -2.2), 0.0);
    let seen = run(&mut game, IDLE, 40.0);
    assert!(seen.contains(&Event::People(Gifted(i))), "he came over with it: {:?}", game.people[i].doing);
}

#[test]
fn everybody_with_a_keepsake_can_get_round_the_rover_to_put_it_on() {
    // Parked on each side of each of them in turn, with their reason already in the book.
    for k in tango_core::wear::KEEPSAKES {
        for offset in [Vec2::new(0.0, -2.2), Vec2::new(2.2, 0.0), Vec2::new(0.0, 2.2), Vec2::new(-2.2, 0.0)] {
            let mut game = game_at(island::START, 0.0);
            game.clock = 13.0 * 3600.0 + 2.0 * 86_400.0;
            game.sail();
            tango_core::people::settle(&mut game.people, &game.errands, &game.world, game.clock);
            let who = k.who();
            for e in &mut game.errands {
                if e.who == who {
                    e.stage = tango_core::people::Stage::Done;
                    e.finished = Some(game.clock);
                    game.items[e.item].carried = true;
                    game.items[e.item].pos = e.bench;
                }
            }
            if k == Keepsake::Raddle {
                game.ledger.write(game.clock, Vec2::ZERO, Deed::Herded(0));
            }
            if k == Keepsake::BathToken {
                game.ledger.write(game.clock, Vec2::ZERO, Deed::SpringFreed);
            }
            if k == Keepsake::DeckMat {
                // Maro's other one is on already.
                game.wear.gifts.push(tango_core::wear::Gift { what: Keepsake::StoresTag, t: 0.0 });
                for _ in 0..tango_core::runs::REGULAR {
                    game.ledger.write(game.clock, Vec2::ZERO, Deed::Supplied(who, 0));
                }
            }
            let at = game.people[who].at() + offset;
            if game.world.ground(at.x, at.y).water.is_some() || game.world.obstacles_near(at.x, at.y).any(|o| o.to_local(Vec3::new(at.x, o.centre.y, at.y)).abs().cmplt(o.half + 2.0).all()) {
                continue;
            }
            game.place_rover(at, 0.7);
            let seen = run(&mut game, IDLE, 45.0);
            assert!(seen.contains(&Event::People(Gifted(who))), "{} from {offset}: {:?} at {} rover {} spot {}", game.people[who].name, game.people[who].doing, game.people[who].pos, game.rover.pos, game.rover.pos + game.rover.rot * k.mount(&game.rover.spec));
            assert!(game.wear.has(k) && !game.rover.tipped());
        }
    }
}
