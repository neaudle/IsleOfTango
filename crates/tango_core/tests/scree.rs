// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Stones on the hill roads: where they sit, when they come down and what
//! a cooler makes of meeting one.

use std::sync::{Arc, OnceLock};
use tango_core::cargo::{Item, ItemKind};
use tango_core::game::events::ScreeEvent;
use tango_core::game::{Event, Game};
use tango_core::glam::{Vec2, Vec3Swizzles};
use tango_core::inspect::{self, Subject};
use tango_core::island;
use tango_core::rover::Controls;
use tango_core::scree;
use tango_core::weather::Sky;
use tango_core::world::{Surface, World};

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

const DOWNPOUR: Sky = Sky { cover: 1.0, rain: 1.0, fog: 0.2, wet: 1.0, wind: Vec2::new(3.0, -1.0) };

fn stones(game: &Game) -> Vec<usize> {
    (0..game.items.len()).filter(|&i| matches!(game.items[i].kind, ItemKind::Stone | ItemKind::Rock)).collect()
}

#[test]
fn stones_sit_on_steep_banks_over_unsealed_roads_and_some_are_already_down() {
    let world = island();
    let lies = scree::lies(&world);
    assert!(lies.len() >= 15, "the island has several shedding banks: {}", lies.len());
    for lie in &lies {
        assert!(world.off_road(lie.perch.x, lie.perch.y, 0.3), "{} is perched clear of the road", lie.tag);
        assert!(!world.off_road(lie.fall.x, lie.fall.y, 0.0), "{} comes down onto the carriageway", lie.tag);
        assert_ne!(world.land(lie.fall.x, lie.fall.y).surface, Surface::Asphalt, "the sealed road is kept clear");
        let rise = world.land_height(lie.perch.x, lie.perch.y) - world.land_height(lie.fall.x, lie.fall.y);
        assert!(rise > 0.4,"{} sits above the road it falls on: {rise:.2} m", lie.tag);
    }
    let down = lies.iter().filter(|l| l.down).count();
    assert!(down >= 4 && down * 2 < lies.len(), "a few lie in the road on the first day, most are still up: {down}");
    // Every one is a thing in the game with a name of its own.
    let game = Game::new(42);
    for lie in &lies {
        let i = island::tagged(&game.items, lie.tag).expect("a stone for every lie");
        let at = if lie.down { lie.fall } else { lie.perch };
        assert!(game.items[i].pos.xz().distance(at) < 0.05);
        assert_eq!(game.perched(i), !lie.down);
    }
}

#[test]
fn a_dry_day_moves_nothing_and_a_downpour_brings_stones_down_out_of_sight() {
    let mut game = Game::new(42);
    let all = stones(&game);
    let perched = |game: &Game| all.iter().filter(|&&i| game.perched(i)).count();
    let before = perched(&game);
    game.force_sky(Some(Sky::FAIR));
    let seen = run(&mut game, Controls::default(), 45.0);
    assert!(!seen.iter().any(|e| matches!(e, Event::Scree(_))), "nothing moves in the dry");
    assert_eq!(perched(&game), before);

    game.force_sky(Some(DOWNPOUR));
    let seen = run(&mut game, Controls { handbrake: true, ..Default::default() }, 150.0);
    let fell: Vec<usize> = seen.iter().filter_map(|e| if let Event::Scree(ScreeEvent::Fell(i)) = e { Some(*i) } else { None }).collect();
    assert!(fell.len() >= 3, "hours of rain bring several down: {}", fell.len());
    assert!(perched(&game) > 0, "and not the whole hill at once");
    for &i in &fell {
        let it = &game.items[i];
        assert!(!game.world.off_road(it.pos.x, it.pos.z, 0.0), "a fallen stone lies on the carriageway");
        assert!(it.pos.xz().distance(game.rover.pos.xz()) > 100.0, "nothing lands where the rover could have been watching");
        assert!(!game.perched(i));
        let card = inspect::card(&game, Subject::Item(i));
        let text = format!("{:?}", card);
        assert!(text.contains("he rain brought it down off the bank"), "its card says how it got there: {text}");
    }
}

#[test]
fn a_stone_beside_the_rover_stays_on_its_bank_whatever_the_weather() {
    let mut game = Game::new(42);
    let lies = scree::lies(&game.world);
    let lie = lies.iter().find(|l| !l.down).unwrap();
    let i = island::tagged(&game.items, lie.tag).unwrap();
    game.place_rover(lie.fall, 0.0);
    game.force_sky(Some(DOWNPOUR));
    run(&mut game, Controls { handbrake: true, ..Default::default() }, 70.0);
    assert!(game.items[i].pos.xz().distance(lie.perch) < 1.0, "nothing drops onto a rover that is standing there");
}

#[test]
fn getting_a_stone_off_the_road_is_written_on_its_card() {
    let mut game = Game::new(42);
    game.force_sky(Some(Sky::FAIR));
    let lies = scree::lies(&game.world);
    let lie = lies.iter().find(|l| l.down && l.kind == ItemKind::Rock).unwrap();
    let i = island::tagged(&game.items, lie.tag).unwrap();
    let back = (lie.fall - lie.perch).normalize();
    game.place_rover(lie.fall + back * 1.2, 0.0);
    let seen = run(&mut game, Controls { handbrake: true, ..Default::default() }, 2.5);
    assert!(!seen.iter().any(|e| matches!(e, Event::Scree(_))), "a stone lying in the road is no news");
    // Set down on the bank, as the claw would leave it.
    let aside = lie.fall - back * 3.4;
    assert!(game.world.off_road(aside.x, aside.y, 0.0));
    let fresh = Item::on_ground(lie.kind, &game.world, aside.x, aside.y, 0.0);
    (game.items[i].pos, game.items[i].rot) = (fresh.pos, fresh.rot);
    game.items[i].wake();
    let seen = run(&mut game, Controls { handbrake: true, ..Default::default() }, 4.0);
    assert_eq!(seen.iter().filter(|e| **e == Event::Scree(ScreeEvent::Cleared(i))).count(), 1, "cleared once");
    let text = format!("{:?}", inspect::card(&game, Subject::Item(i)));
    assert!(text.contains("ou got it off the road"), "{text}");
    // And it is not waiting to fall again: it has been handled.
    game.place_rover(island::START, 0.0);
    game.force_sky(Some(DOWNPOUR));
    let seen = run(&mut game, Controls { handbrake: true, ..Default::default() }, 70.0);
    assert!(!seen.contains(&Event::Scree(ScreeEvent::Fell(i))));
}

fn bench() -> Game {
    Game::in_world(Arc::new(World::bench(Surface::Gravel, 0.0, 0.0)), Vec2::new(1000.0, 1000.0), 0.0)
}

/// Something lying `ahead` metres up the road and `across` to the right.
fn lay(game: &mut Game, kind: ItemKind, ahead: f32, across: f32) -> usize {
    let r = &game.rover;
    let at = r.pos + r.rot * tango_core::glam::Vec3::new(across, 0.0, -ahead);
    game.items.push(Item::on_ground(kind, &game.world, at.x, at.z, 0.4).tagged("test-stone"));
    game.items.len() - 1
}

#[test]
fn a_stone_passes_between_the_wheels_and_jolts_the_one_that_meets_it() {
    let cruise = Controls { throttle: 0.5, ..Default::default() };
    // Straddled: the stone is left where it lay.
    let mut game = bench();
    let stone = lay(&mut game, ItemKind::Stone, 2.0, 0.0);
    let lay_at = game.items[stone].pos;
    let start = game.rover.pos;
    run(&mut game, cruise, 4.0);
    assert!(game.rover.pos.distance(start) > 4.0, "the rover drove on");
    assert!(game.items[stone].pos.distance(lay_at) < 0.08, "a stone between the wheels is not disturbed: {:.2} m", game.items[stone].pos.distance(lay_at));

    // Met with a wheel: the stone is kicked up the road and the wheel that
    // is doing the kicking drags the rover off its line.
    let mut game = bench();
    let track = game.rover.spec.wheels[0].attach.x.abs();
    lay(&mut game, ItemKind::Stone, 2.0, track);
    let start = game.rover.pos;
    run(&mut game, cruise, 4.0);
    let s = &game.items[game.items.len() - 1];
    assert!(game.rover.pos.distance(start) > 3.0, "one stone does not stop a cooler");
    assert!(!game.rover.tipped(), "nor turn it over");
    assert!(s.pos.distance(start) > 2.5, "the stone went up the road ahead of the wheel");
    assert!((game.rover.pos.x - start.x).abs() > 0.12, "and pulled the rover off its line: {:.2} m", game.rover.pos.x - start.x);
}

#[test]
fn a_rock_will_not_go_under_but_can_be_shoved_or_driven_round() {
    let cruise = Controls { throttle: 0.5, ..Default::default() };
    let mut clear = bench();
    let start = clear.rover.pos;
    run(&mut clear, cruise, 4.0);
    let free = clear.rover.pos.distance(start);

    let mut game = bench();
    let rock = lay(&mut game, ItemKind::Rock, 2.0, 0.0);
    let lay_at = game.items[rock].pos;
    let start = game.rover.pos;
    run(&mut game, cruise, 4.0);
    let made = game.rover.pos.distance(start);
    assert!(!game.rover.tipped(), "meeting a rock head on is a knock, not a wreck");
    assert!(game.items[rock].pos.distance(lay_at) > 0.3, "the bumper shoves it along");
    assert!(made < free - 0.5, "and shoving it costs ground: {made:.1} m against {free:.1} m");

    // A little steering in good time and it is not touched at all.
    let mut game = bench();
    let rock = lay(&mut game, ItemKind::Rock, 3.0, 0.0);
    let lay_at = game.items[rock].pos;
    run(&mut game, Controls { throttle: 0.5, steer: 0.6, ..Default::default() }, 1.1);
    run(&mut game, cruise, 2.5);
    assert!(game.items[rock].pos.distance(lay_at) < 0.02, "steered round");
}

#[test]
fn reload_distinguishes_a_bedded_stone_from_a_stone_just_released_in_midair() {
    let mut game = bench();
    let i = lay(&mut game, ItemKind::Stone, 3.0, 0.0);
    let stone = &mut game.items[i];
    stone.asleep = true;
    let bedded = stone.save();
    stone.wake();
    stone.pos.y += 1.0;
    let falling = stone.save();
    stone.restore(&bedded);
    assert!(stone.asleep);
    stone.restore(&falling);
    assert!(!stone.asleep);
    run(&mut game, Controls::default(), 1.0);
    assert!(game.items[i].pos.y < falling.pos[1] - 0.8);
}
