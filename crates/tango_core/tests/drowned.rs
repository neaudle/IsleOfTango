// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A drowned drive: what still works, how the rover gets itself out of the
//! water and how the drive comes back.

use std::sync::{Arc, OnceLock};
use tango_core::game::{Event, Game};
use tango_core::game::events::MotionEvent;
use tango_core::glam::{Vec2, Vec3, Vec3Swizzles};
use tango_core::ledger::Deed;
use tango_core::rover::{Controls, Rover};
use tango_core::weather::Sky;
use tango_core::world::{Surface, World};
use tango_core::island;

fn world() -> Arc<World> {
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

/// Walk from `from` along `dir` to the first spot with `depth` of still
/// water over it, and say which way is back up the shore.
fn shelf(world: &World, from: Vec2, dir: Vec2, depth: f32) -> Vec2 {
    (0..4000)
        .map(|k| from + dir * (k as f32 * 0.1))
        .find(|p| {
            let g = world.ground(p.x, p.y);
            g.water.is_some_and(|w| w - g.height > depth)
        })
        .expect("the sea is that deep somewhere off this shore")
}

/// Sunk off the beach west of the Saltgrass jetty, nose to the shore.
fn sunk() -> (Game, Vec2) {
    let world = world();
    let at = shelf(&world, BEACH, Vec2::Y, 0.75);
    let mut game = Game::in_world(world, island::START, island::START_HEADING);
    game.force_sky(Some(Sky::FAIR));
    // At the top of the tide, so the sea does not go out from over it.
    game.clock = 3.0 * tango_core::game::DAY + 9.2 * 3600.0;
    game.place_rover(at, 0.0);
    run(&mut game, Controls::default(), 6.0);
    (game, at)
}

/// Dry sand above the tide line, on a beach that shelves gently south.
const BEACH: Vec2 = Vec2::new(2760.0, 2496.0);

/// Put the open claw on the bed ahead of the nose, as a driver would, and
/// close it.
fn bite_ahead(game: &mut Game, ahead: f32) -> bool {
    game.claw_open();
    let r = &game.rover;
    let nose = r.pos + r.rot * Vec3::new(0.0, 0.0, -(r.spec.body_half.z + ahead));
    let target = Vec3::new(nose.x, game.world.height(nose.x, nose.z) + 0.04, nose.z);
    for _ in 0..60 * 20 {
        let Some(boom) = game.arm.steer_to(&game.rover, target) else {
            return false;
        };
        game.tick(&Controls { reach: boom, ..Controls::default() }, 1.0 / 60.0);
        if game.arm.at(&game.rover, target, 0.02) {
            break;
        }
    }
    game.claw_close();
    game.arm.bite.is_some()
}

#[test]
fn a_drowned_drive_is_dead_but_the_arm_hauls_the_rover_out_and_it_dries() {
    let (mut game, at) = sunk();
    assert!(game.rover.flooded && game.rover.damp == 1.0, "half a metre of sea should be over the lid at {:?}", game.rover.pos);
    // Throttle does nothing, and sitting in the water never dries it.
    let before = game.rover.pos;
    run(&mut game, Controls { throttle: 1.0, ..Controls::default() }, 2.0);
    assert!(game.rover.wheels.iter().all(|w| w.spin < 0.5), "a drowned drive must not turn the wheels");
    run(&mut game, Controls::default(), 40.0);
    assert!(game.rover.flooded && game.rover.damp == 1.0, "it cannot drain under water");
    println!("sat {:.2} m from where it sank, at {:?}", game.rover.pos.distance(before), game.rover.pos);

    // Bite the bed ahead and draw the boom in, over and over.
    let mut seen = Vec::new();
    let mut bites = 0;
    while game.rover.flooded && bites < 40 {
        if bite_ahead(&mut game, 0.55) {
            seen.extend(run(&mut game, Controls { reach: -1.0, ..Controls::default() }, 3.0));
        }
        bites += 1;
    }
    let hauled = (at - game.rover.pos.xz()).y;
    println!("{bites} bites hauled it {hauled:.1} m up the beach; damp {:.2}", game.rover.damp);
    assert!(!game.rover.flooded, "forty bites should have it clear and drained: {hauled} m, damp {}", game.rover.damp);
    assert!(bites >= 3, "it should take some hauling: {bites}");
    assert!(seen.contains(&Event::Motion(MotionEvent::Woke)));
    assert_eq!(game.ledger.count(|d| matches!(d, Deed::DrainedOut)), 1);
    assert_eq!(game.ledger.count(|d| matches!(d, Deed::Recovered)), 0, "nobody towed it");

    assert!(game.rover.drying() && game.rover.damp <= Rover::WAKES);
}

/// Six seconds of full throttle from rest: how far, and how many sixtieths
/// of a second the drive dropped out for.
fn sprint(game: &mut Game) -> (f32, usize) {
    let from = game.rover.pos;
    let mut coughs = 0;
    for _ in 0..60 * 6 {
        game.tick(&Controls { throttle: 1.0, ..Controls::default() }, 1.0 / 60.0);
        coughs += game.rover.coughing as usize;
    }
    let far = game.rover.pos.distance(from);
    run(game, Controls { handbrake: true, ..Controls::default() }, 3.0);
    (far, coughs)
}

#[test]
fn a_drive_just_drained_runs_weak_and_misses_beats_until_it_has_dried() {
    let mut game = Game::in_world(Arc::new(World::bench(Surface::Gravel, 0.0, 0.0)), Vec2::new(1000.0, 1000.0), 0.0);
    run(&mut game, Controls::default(), 1.0);
    game.rover.flooded = true;
    game.rover.damp = 1.0;
    // Standing in the air, it drains and wakes without being asked.
    let seen = run(&mut game, Controls::default(), Rover::DRAIN_S * 0.5 + 1.0);
    assert!(seen.contains(&Event::Motion(MotionEvent::Woke)) && game.rover.drying());
    let dusk = -0.2;
    let (limped, coughs) = sprint(&mut game);
    assert!(limped > 2.0, "a damp drive still gets it along: {limped} m");
    assert!(coughs > 20 && coughs < 200, "it should miss beats, not most of them: {coughs} of 360");
    // The lamps drop out with it.
    let mut lit = [0; 2];
    for _ in 0..240 {
        game.tick(&Controls::default(), 1.0 / 60.0);
        lit[game.rover.lamps(dusk).0 as usize] += 1;
    }
    assert!(lit[0] > 5 && lit[1] > 60, "the lamps should flicker, mostly on: {lit:?}");
    // Left standing it dries right out and runs clean.
    let seen = run(&mut game, Controls::default(), Rover::DRY_S * Rover::WAKES + 2.0);
    assert!(game.rover.damp == 0.0 && !game.rover.drying());
    assert!(seen.contains(&Event::Motion(MotionEvent::Dried)));
    let (dry, coughs) = sprint(&mut game);
    assert_eq!(coughs, 0);
    assert!(dry > limped * 1.25, "dry, it pulls harder: {dry} m against {limped} m");
}

#[test]
fn a_damp_drive_survives_a_save_and_going_under_again_drowns_it_again() {
    let (mut game, at) = sunk();
    // Carried up the beach by hand, for the test.
    let heading = game.rover.heading();
    game.place_rover(BEACH, heading);
    game.rover.flooded = true;
    game.rover.damp = 1.0;
    run(&mut game, Controls::default(), Rover::DRAIN_S * 0.5 + 1.0);
    assert!(!game.rover.flooded && game.rover.drying());
    let damp = game.rover.damp;
    let mut later = Game::in_world(world(), island::START, island::START_HEADING);
    later.load(&game.save()).unwrap();
    assert!(later.rover.drying() && (later.rover.damp - damp).abs() < 0.01, "the damp is kept: {}", later.rover.damp);
    // Rain slows the drying.
    let mut rained = Game::in_world(world(), island::START, island::START_HEADING);
    rained.load(&game.save()).unwrap();
    rained.force_sky(Some(Sky { rain: 1.0, ..Sky::FAIR }));
    later.force_sky(Some(Sky::FAIR));
    run(&mut later, Controls::default(), 10.0);
    run(&mut rained, Controls::default(), 10.0);
    assert!(rained.rover.damp > later.rover.damp + 0.02, "rain {} fair {}", rained.rover.damp, later.rover.damp);
    // Back in over the lid: drowned again.
    later.place_rover(at, 0.0);
    run(&mut later, Controls::default(), 6.0);
    assert!(later.rover.flooded && later.rover.damp == 1.0);
}
