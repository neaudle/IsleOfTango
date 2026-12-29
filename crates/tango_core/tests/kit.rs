// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The rover's fittings: what it can do without them, and how they go on.

use std::sync::{Arc, OnceLock};
use tango_core::cargo::{self, Item, ItemKind};
use tango_core::face::Sign;
use tango_core::game::events::KitEvent;
use tango_core::game::{Event, Game};
use tango_core::glam::{Quat, Vec2, Vec3, Vec3Swizzles};
use tango_core::inspect::{self, Subject};
use tango_core::island;
use tango_core::kit::{Fitting, RUNNING, Spot};
use tango_core::rover::Controls;
use tango_core::world::{Surface, World};

fn game() -> Game {
    static WORLD: OnceLock<Arc<World>> = OnceLock::new();
    Game::in_world(WORLD.get_or_init(|| Arc::new(World::new(42))).clone(), island::START, island::START_HEADING)
}

/// In the depot's workshop, where the pennants are.
fn indoors() -> Game {
    let mut game = game();
    let hall = game.world.plots.halls[0];
    game.place_rover(hall.centre, hall.yaw);
    game
}

fn run(game: &mut Game, input: Controls, seconds: f32) {
    for _ in 0..(seconds * 60.0) as usize {
        game.tick(&input, 1.0 / 60.0);
    }
}

/// As the claw would leave it: lying on the lid.
fn set_on_lid(game: &mut Game, tag: &str) -> usize {
    let i = island::tagged(&game.items, tag).unwrap();
    let at = cargo::rack_centre(&game.rover) + game.rover.up() * (game.items[i].half.y + 0.01);
    let rot = game.rover.rot;
    let it = &mut game.items[i];
    (it.pos, it.rot, it.vel, it.ang) = (at, rot, Vec3::ZERO, Vec3::ZERO);
    it.wake();
    i
}

#[test]
fn the_cooler_leaves_the_depot_with_everything_on() {
    let game = game();
    assert!(game.kit.complete());
    assert_eq!(game.kit.pennant(), Some("orange"));
    assert!(game.rover.spec.rails && game.rover.spec.headlamps);
    // What is on the rover is not also lying in the yard.
    let rack = island::tagged(&game.items, "kit-rack").unwrap();
    assert!(game.items[rack].carried);
    // The two pennants nobody chose are still there to be had.
    let spare = island::tagged(&game.items, "pennant-blue").unwrap();
    assert!(!game.items[spare].carried && game.items[spare].pos.distance(game.items[spare].home.0) < 0.05);
}

#[test]
fn a_stripped_cooler_does_without() {
    let mut game = game();
    game.strip_kit();
    run(&mut game, Controls::default(), 1.0);
    assert_eq!(game.kit.fitted, RUNNING, "it keeps only what it runs on");
    let hall = game.world.plots.halls[0];
    for tag in ["kit-rack", "kit-screen", "kit-lamps", "pennant-orange", "pennant-blue", "pennant-yellow"] {
        let it = &game.items[island::tagged(&game.items, tag).unwrap()];
        assert!(!it.carried && it.pos.distance(it.home.0) < 0.1, "{tag} is where the depot keeps it");
        assert!(hall.covers(it.pos.xz()), "{tag} is kept in the workshop");
    }
    // No lamp bar: dark ahead at midnight, and the switch has nothing to work.
    assert!(!game.rover.lamps(-1.0).0);
    game.toggle_lights();
    assert!(!game.rover.lamps(-1.0).0);
    // No screen: nothing lit, and the dial does not hold a sign.
    assert!(game.face_glyph().iter().all(|row| *row == 0));
    game.face.turn(1);
    run(&mut game, Controls::default(), 0.1);
    assert_eq!(game.face.sign, Sign::Eyes);
    let card = inspect::card(&game, Subject::Rover);
    assert!(card.now.iter().any(|l| l.contains("Not fitted: lid rack, nose screen, lamp bar, pennant")), "{:?}", card.now);
}

#[test]
fn the_rack_is_what_keeps_a_load_aboard() {
    let ride = |racked: bool| {
        // Dry road and nothing on it: only the ride itself can shift the load.
        let mut game = Game::in_world(Arc::new(World::bench(Surface::Asphalt, 0.0, 0.0)), Vec2::new(1000.0, 1000.0), 0.0);
        game.items.push(Item::at(ItemKind::LidRack, Vec3::new(1010.0, 51.0, 1010.0), Quat::IDENTITY).tagged("kit-rack"));
        game.strip_kit();
        if racked {
            game.fit(Fitting::Rack);
        }
        let at = cargo::rack_centre(&game.rover) + game.rover.up() * 0.09;
        let tote = game.items.len();
        game.items.push(Item::at(ItemKind::Tote, at, game.rover.rot));
        run(&mut game, Controls::default(), 1.0);
        assert!(game.aboard(tote));
        // Away hard, then a swerve, then hard on the brake.
        run(&mut game, Controls { throttle: 1.0, ..Default::default() }, 3.0);
        run(&mut game, Controls { throttle: 1.0, steer: 1.0, ..Default::default() }, 1.5);
        run(&mut game, Controls { throttle: 1.0, steer: -1.0, ..Default::default() }, 1.5);
        run(&mut game, Controls { throttle: -1.0, handbrake: true, ..Default::default() }, 1.0);
        run(&mut game, Controls { handbrake: true, ..Default::default() }, 1.0);
        game.aboard(tote)
    };
    assert!(ride(true), "the rails hold the tote through a hard start and a swerve");
    assert!(!ride(false), "a bare lid lets it go");
}

#[test]
fn one_pennant_at_a_time() {
    let mut game = indoors();
    let orange = island::tagged(&game.items, "pennant-orange").unwrap();
    let blue = island::tagged(&game.items, "pennant-blue").unwrap();
    run(&mut game, Controls::default(), 1.5);
    game.bench_put(blue, Spot::On).unwrap();
    run(&mut game, Controls::default(), 1.0);
    assert_eq!(game.kit.pennant(), Some("blue"));
    assert!(game.items[blue].carried && !game.items[orange].carried);
    assert!(game.events.contains(&Event::Kit(KitEvent::Shed(orange))));
    // The old one dropped beside the rover, not back on the lid to swap again.
    assert!(!game.aboard(orange) && game.items[orange].pos.distance(game.rover.pos) < 1.2);
    assert_eq!(game.kit.fitted.iter().filter(|t| t.starts_with("pennant-")).count(), 1);
}

#[test]
fn the_kit_is_kept_in_the_save() {
    let mut game = indoors();
    game.strip_kit();
    game.fit(Fitting::Screen);
    let yellow = island::tagged(&game.items, "pennant-yellow").unwrap();
    run(&mut game, Controls::default(), 1.5);
    game.bench_put(yellow, Spot::On).unwrap();
    let text = game.save();
    let mut again = self::game();
    again.load(&text).unwrap();
    assert!(again.kit.has(Fitting::Screen) && !again.kit.has(Fitting::Rack) && !again.kit.has(Fitting::Lamps));
    assert_eq!(again.kit.pennant(), Some("yellow"));
    assert!(again.items[yellow].carried);
    assert!(!again.rover.spec.rails && !again.rover.spec.headlamps);
    let rack = island::tagged(&again.items, "kit-rack").unwrap();
    assert!(!again.items[rack].carried && again.items[rack].kind == ItemKind::LidRack);
}

/// Work the arm until the claw is on `target`, as an operator would.
fn reach(game: &mut Game, target: Vec3) -> bool {
    for _ in 0..60 * 30 {
        let Some(boom) = game.arm.steer_to(&game.rover, target) else { return false };
        game.tick(&Controls { reach: boom, ..Default::default() }, 1.0 / 60.0);
        if game.arm.at(&game.rover, target, 0.02) {
            return true;
        }
    }
    false
}

#[test]
fn a_part_dropped_on_the_lid_is_only_cargo() {
    // Even parked at the post, where the spanners would put it on.
    for tag in ["kit-rack", "kit-screen", "kit-lamps", "pennant-blue", "kit-winch", "kit-blower", "kit-pack"] {
        let mut game = game();
        game.strip_kit();
        let i = set_on_lid(&mut game, tag);
        run(&mut game, Controls::default(), 2.0);
        assert!(game.at_post() && game.kit.fitted == RUNNING && !game.items[i].carried, "{tag} fitted itself");
        assert!(game.aboard(i), "{tag} is not lying on the lid");
    }
}

#[test]
fn the_claw_cannot_pull_a_bolted_part_off() {
    let mut game = game();
    game.fit(Fitting::Blower);
    run(&mut game, Controls::default(), 1.0);
    let fan = game.items[island::tagged(&game.items, "kit-blower").unwrap()].pos + game.rover.up() * 0.02;
    assert!(reach(&mut game, fan), "the claw should get to the blower");
    game.claw_close();
    assert!(game.arm.held.is_none() && game.kit.has(Fitting::Blower));
}
