// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The claw set into the island: hauling, pushing off, and what gives.

use std::sync::{Arc, OnceLock};
use tango_core::game::Game;
use tango_core::glam::{Vec2, Vec3, Vec3Swizzles};
use tango_core::rover::Controls;
use tango_core::world::{Look, Surface, World};

fn island() -> Arc<World> {
    static WORLD: OnceLock<Arc<World>> = OnceLock::new();
    WORLD.get_or_init(|| Arc::new(World::new(42))).clone()
}

/// A bench of one surface. `grade` is the climb ahead of the nose.
fn bench(surface: Surface, grade: f32) -> Game {
    let mut game = Game::in_world(Arc::new(World::bench(surface, 0.0, -grade)), Vec2::new(1000.0, 1000.0), 0.0);
    run(&mut game, Controls::default(), 1.0);
    game
}

fn run(game: &mut Game, input: Controls, seconds: f32) {
    for _ in 0..(seconds * 60.0) as usize {
        game.tick(&input, 1.0 / 60.0);
    }
}

/// Put the open claw on the ground `ahead` metres off the nose and `right`
/// of the centreline, as a driver would, and close it.
fn bite_ahead(game: &mut Game, ahead: f32, right: f32) -> bool {
    game.claw_open();
    let r = &game.rover;
    let nose = r.pos + r.rot * Vec3::new(right, 0.0, -(r.spec.body_half.z + ahead));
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

/// Distance gained along the nose's heading.
fn gained(game: &Game, from: Vec3) -> f32 {
    (game.rover.pos - from).dot(Vec3::NEG_Z)
}

#[test]
fn the_claw_set_in_turf_hauls_the_rover_to_it() {
    let mut game = bench(Surface::Grass, 0.0);
    let start = game.rover.pos;
    assert!(bite_ahead(&mut game, 0.55, 0.0), "the claw should find a hold in turf");
    let set = Vec3::from(game.arm.bite.unwrap().at);
    run(&mut game, Controls { reach: -1.0, ..Controls::default() }, 4.0);
    let hauled = gained(&game, start);
    assert!(hauled > 0.3, "boom drawn in on a hold should bring the rover along: {hauled} m");
    assert!(game.arm.bite.is_some(), "it should still have hold");
    assert!(Vec3::from(game.arm.bite.unwrap().at).distance(set) < 0.05, "turf holds against a rover on the flat");
    // Running the boom out again pushes it back off the same hold.
    run(&mut game, Controls { reach: 1.0, ..Controls::default() }, 4.0);
    assert!(gained(&game, start) < hauled - 0.25, "pushed off: {} from {hauled}", gained(&game, start));
    assert_eq!(game.claw_open(), None);
    assert!(game.arm.bite.is_none());
}

#[test]
fn paving_gives_the_fingers_nothing_to_close_on() {
    for surface in [Surface::Asphalt, Surface::Deck] {
        let mut game = bench(surface, 0.0);
        assert!(!bite_ahead(&mut game, 0.5, 0.0), "{surface:?}");
        let at = game.rover.pos;
        run(&mut game, Controls { reach: -1.0, ..Controls::default() }, 2.0);
        assert!(game.rover.pos.distance(at) < 0.05);
    }
}

/// Throttle held up a muddy bank too steep for the tyres; with `claw`,
/// reach, bite and haul over and over as well.
fn climb(claw: bool) -> f32 {
    let mut game = bench(Surface::Mud, 0.28);
    let start = game.rover.pos;
    let drive = Controls { throttle: 1.0, ..Controls::default() };
    for _ in 0..6 {
        if claw && bite_ahead(&mut game, 0.6, 0.0) {
            run(&mut game, Controls { reach: -1.0, ..drive }, 3.0);
        } else {
            run(&mut game, drive, 3.0);
        }
    }
    gained(&game, start)
}

#[test]
fn hauling_on_the_claw_climbs_a_bank_the_wheels_alone_cannot() {
    let (wheels, hauled) = (climb(false), climb(true));
    assert!(wheels < 0.5, "the bank should beat the tyres: {wheels} m");
    assert!(hauled > wheels + 1.0, "six bites should make ground: {hauled} m against {wheels} m");
}

#[test]
fn hauling_on_a_bank_never_lets_the_rover_roll_back() {
    // Sand holds less than this bank pulls: the claw rakes, the wheels ratchet.
    let mut game = bench(Surface::Sand, 0.3);
    let start = game.rover.pos;
    assert!(bite_ahead(&mut game, 0.55, 0.0));
    run(&mut game, Controls { reach: -1.0, ..Controls::default() }, 4.0);
    assert!(gained(&game, start) > -0.12, "rolled back {} m", -gained(&game, start));
    // Let go of the boom and the motors hold it again.
    let held = game.rover.pos;
    run(&mut game, Controls::default(), 2.0);
    assert!(game.rover.pos.distance(held) < 0.05);
}

#[test]
fn sand_lets_the_fingers_rake_through() {
    // Brakes on: sand cannot hold what it takes to drag locked wheels.
    let mut game = bench(Surface::Sand, 0.0);
    let start = game.rover.pos;
    assert!(bite_ahead(&mut game, 0.55, 0.0));
    let set = Vec3::from(game.arm.bite.unwrap().at);
    let mut raked = false;
    for _ in 0..240 {
        game.tick(&Controls { reach: -1.0, handbrake: true, ..Controls::default() }, 1.0 / 60.0);
        raked |= game.arm.strain >= 1.0;
    }
    let bite = game.arm.bite.expect("raking is not letting go");
    assert!(raked && Vec3::from(bite.at).distance(set) > 0.15, "the hold should have dragged: {} m", Vec3::from(bite.at).distance(set));
    assert!(gained(&game, start) < 0.15, "the rover should mostly have stayed: {} m", gained(&game, start));
}

#[test]
fn a_marker_post_holds_until_the_rover_drives_off_it() {
    let mut game = Game::in_world(island(), tango_core::island::START, 0.0);
    let world = game.world.clone();
    // A roadside post on ground level enough to park at.
    let post = world
        .obstacles
        .iter()
        .find(|ob| ob.look == Look::Post && world.normal(ob.centre.x, ob.centre.z - 0.8).y > 0.97)
        .expect("a marker post somewhere level");
    let foot = post.centre.xz() + Vec2::new(0.0, 0.62 + game.rover.spec.body_half.z);
    game.place_rover(foot, 0.0);
    run(&mut game, Controls::default(), 1.0);
    let target = Vec3::new(post.centre.x, game.rover.pos.y + 0.12, post.centre.z + post.half.z + 0.03);
    for _ in 0..60 * 20 {
        let boom = game.arm.steer_to(&game.rover, target).expect("the post should be in reach");
        game.tick(&Controls { reach: boom, ..Controls::default() }, 1.0 / 60.0);
        if game.arm.at(&game.rover, target, 0.02) {
            break;
        }
    }
    game.claw_close();
    let bite = game.arm.bite.expect("a post is narrow enough to close on");
    assert_eq!(bite.hold, None, "a post does not give");

    // A save keeps the hold.
    let saved = game.save();
    let mut later = Game::in_world(island(), tango_core::island::START, 0.0);
    later.load(&saved).unwrap();
    assert_eq!(later.arm.bite, Some(bite));

    // The arm is stronger than the motors: the post holds the rover.
    run(&mut game, Controls { throttle: -1.0, ..Controls::default() }, 2.0);
    // (Its tail may swing round, but it stays on the end of its arm.)
    let off = game.rover.pos.xz().distance(post.centre.xz());
    assert!(game.arm.bite.is_some() && off < 1.2, "{off} m from the post");
    // With a feebler arm the tyres win, and the fingers are dragged off.
    game.arm.spec.strength = 40.0;
    run(&mut game, Controls { throttle: -1.0, ..Controls::default() }, 3.0);
    assert!(game.arm.bite.is_none(), "the tyres outpull the arm");
    assert!(game.arm.closed, "torn off, not opened");
    run(&mut game, Controls { throttle: -1.0, ..Controls::default() }, 1.0);
    assert!(game.rover.pos.xz().distance(post.centre.xz()) > 1.5);
}
