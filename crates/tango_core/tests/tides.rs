// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The sea goes out and comes back, and Tern Holm is an island for only
//! some of the day: over the sands in the dry, oil for the light, and
//! what becomes of anybody who stays out there too long.

use std::sync::{Arc, OnceLock};
use tango_core::game::{DAY, Game};
use tango_core::glam::{Vec2, Vec3, Vec3Swizzles};
use tango_core::inspect::{self, Subject};
use tango_core::island::{self, HOLM, LIGHT, OIL_RUN, TIDE_CLOCK, VIGDIS};
use tango_core::rover::Controls;
use tango_core::tide::{self, RANGE};
use tango_core::weather::Sky;
use tango_core::world::{Look, STRAND, STRAND_CROWN, World};

const LOW: f64 = 3.0 * DAY + (15.0 * 60.0 + 20.0) * 60.0;

fn world() -> Arc<World> {
    static WORLD: OnceLock<Arc<World>> = OnceLock::new();
    WORLD.get_or_init(|| Arc::new(World::new(42))).clone()
}

fn game_at(clock: f64) -> Game {
    let mut game = Game::in_world(world(), island::START, island::START_HEADING);
    game.force_sky(Some(Sky::FAIR));
    game.clock = clock;
    game.tick(&Controls::default(), 0.1);
    game
}

fn strand(world: &World) -> Vec<Vec2> {
    world.roads.iter().find(|r| r.name == STRAND).unwrap().pts.iter().map(|p| p.xz()).collect()
}

/// Hold the middle of the road at a walking driver's pace. True once it is
/// over, false if the sea got it first.
fn drive(game: &mut Game, way: &[Vec2], seconds: f32) -> bool {
    let mut k = 0;
    for _ in 0..(seconds * 60.0) as usize {
        let at = game.rover.pos.xz();
        while k + 1 < way.len() && way[k].distance(at) < 3.5 {
            k += 1;
        }
        if way[way.len() - 1].distance(at) < 4.0 {
            return true;
        }
        if game.rover.flooded {
            return false;
        }
        let to = way[k] - at;
        let off = (to.x.atan2(-to.y) - game.rover.heading() + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
        let throttle = if game.rover.vel.xz().length() < 3.2 { 0.7 } else { 0.0 };
        game.tick(&Controls { throttle, steer: (off * 1.6).clamp(-1.0, 1.0), ..Controls::default() }, 1.0 / 60.0);
    }
    false
}

#[test]
fn the_road_to_the_holm_is_bare_at_low_water_and_gone_at_high() {
    let world = world().trackless();
    let way = strand(&world);
    let under = |level: f32| {
        world.set_tide(level);
        way.iter().map(|p| world.ground(p.x, p.y)).filter(|g| g.water.is_some()).count()
    };
    assert_eq!(under(-RANGE), 0, "nothing over it at low water");
    assert_eq!(under(STRAND_CROWN - 0.12), 0, "nor when the clock first says so");
    assert!(under(0.0) > way.len() / 3, "a good stretch is gone at high water");
    let deepest = way.iter().map(|p| -world.land_height(p.x, p.y)).fold(0.0, f32::max);
    assert!((0.7..1.1).contains(&deepest), "deep enough to stop a cooler: {deepest}");
    // Poles all the way over, with their heads out of the highest water.
    let poles: Vec<_> = world.obstacles.iter().filter(|o| o.look == Look::Post && way.iter().any(|p| p.distance(o.centre.xz()) < 4.0)).collect();
    assert!(poles.len() > 9 && poles.iter().filter(|o| world.land_height(o.centre.x, o.centre.z) < 0.0).all(|o| o.centre.y + o.half.y > 0.8), "{} poles", poles.len());
    // The sea leaves nothing afloat on the bottom.
    for boat in world.obstacles.iter().filter(|o| o.look == Look::Boat) {
        assert!(-RANGE - world.land_height(boat.centre.x, boat.centre.z) > 0.5, "aground at {}", boat.centre);
    }
    // One island at low water does not empty the sea round another.
    assert_eq!(self::world().tide(), 0.0);
}

#[test]
fn over_the_sands_dry_and_caught_by_the_sea() {
    let way = strand(&world());
    let heading = |a: Vec2, b: Vec2| (b - a).x.atan2(-(b - a).y);
    let mut game = game_at(LOW - 3600.0);
    assert!(game.strand_bare());
    game.place_rover(way[0], heading(way[0], way[3]));
    assert!(drive(&mut game, &way, 150.0), "stopped at {}", game.rover.pos);
    assert!(!game.rover.flooded && !game.rover.drying());
    let holm = game.world.place_named(HOLM).unwrap();
    game.tick(&Controls::default(), 1.0);
    assert!(game.found[holm].is_some(), "and it is somewhere it has been");
    // Six hours later there is no way back.
    let back: Vec<Vec2> = way.iter().rev().copied().collect();
    game.clock = LOW + tide::TURN * 0.5 - 1800.0;
    game.place_rover(back[0], heading(back[0], back[3]));
    assert!(!game.strand_bare());
    assert!(!drive(&mut game, &back, 150.0) && game.rover.flooded, "the sea had it at {}", game.rover.pos);
}

#[test]
fn oil_brought_over_the_sands_lights_the_bay() {
    let night = 3.0 * DAY + 23.5 * 3600.0;
    let mut game = game_at(night);
    assert!(!game.light_burns(), "no oil, no light");
    game.clock = 4.0 * DAY + 14.0 * 3600.0;
    game.tick(&Controls::default(), 0.5);
    let run = &game.runs.all[OIL_RUN];
    let (item, into) = (run.item, run.route.into);
    assert!(run.packed && run.store == 0.0);
    // Set down by the tower, near enough to where it goes.
    let rests = game.world.height(LIGHT.x + 5.0, LIGHT.y - 5.0) + 0.12;
    game.items[item].pos = Vec3::new(LIGHT.x + 5.0, rests, LIGHT.y - 5.0);
    game.items[item].wake();
    let mut waited = 0.0;
    while game.runs.all[OIL_RUN].packed && waited < 240.0 {
        game.tick(&Controls::default(), 0.1);
        waited += 0.1;
    }
    assert!(!game.runs.all[OIL_RUN].packed, "{} never put it by the tower: {:?} at {}", game.people[VIGDIS].name, game.people[VIGDIS].doing, game.people[VIGDIS].pos);
    assert!(game.items[item].pos.distance(into.at) < 0.4);
    assert!(!game.light_burns(), "not in broad daylight");
    game.clock = 4.0 * DAY + 23.5 * 3600.0;
    game.tick(&Controls::default(), 0.5);
    assert!(game.light_burns());
    game.clock = 5.0 * DAY + 14.0 * 3600.0;
    game.force_sky(Some(Sky { fog: 0.9, ..Sky::FAIR }));
    game.tick(&Controls::default(), 0.5);
    assert!(game.light_burns(), "and in fog at any hour");
    game.force_sky(Some(Sky::FAIR));
    game.clock = 8.0 * DAY;
    // (The stores are seen to once a second.)
    for _ in 0..15 {
        game.tick(&Controls::default(), 0.1);
    }
    assert!(!game.light_burns(), "three nights to a drum");
}

#[test]
fn the_keepers_keep_to_the_holm_and_out_of_the_water() {
    // Out of the door and round their first jobs.
    let mut game = game_at(4.0 * DAY + 6.5 * 3600.0);
    let corin = game.people.iter().position(|p| p.name == "Corin").unwrap();
    let mut worked = [false; 2];
    for _ in 0..(3.0 * 3600.0 / 30.0 / 0.25) as usize {
        game.tick(&Controls::default(), 0.25);
        for (k, i) in [VIGDIS, corin].into_iter().enumerate() {
            let p = &game.people[i];
            assert!(p.at().distance(LIGHT) < 60.0, "{} is off the holm at {}", p.name, p.pos);
            assert!(game.world.dry(p.pos.x, p.pos.z), "{} has wet feet at {}", p.name, p.pos);
            worked[k] |= matches!(p.doing, tango_core::people::Doing::At(_));
        }
    }
    assert_eq!(worked, [true; 2]);
}

#[test]
fn the_clock_and_the_tower_say_how_things_stand() {
    let mut game = game_at(LOW);
    let of = |game: &Game, look: Look| {
        let k = game.world.obstacles.iter().position(|o| o.look == look).unwrap();
        inspect::card(game, Subject::Fixture(k))
    };
    let clock = of(&game, Look::TideClock);
    assert!(clock.now[0].starts_with("The road lies bare until 18:1"), "{:?}", clock.now);
    assert!(of(&game, Look::Light).now[0].starts_with("Dark"));
    assert!(of(&game, Look::Light).now[1].contains("depot"));
    // The drum is not still at the depot once somebody has driven off with it.
    let item = game.runs.all[OIL_RUN].item;
    game.items[item].pos = game.rover.pos + game.rover.rot * Vec3::Y * 0.3;
    game.items[item].vel = game.rover.vel;
    assert!(of(&game, Look::Light).now[1].contains("with you"), "{:?}", of(&game, Look::Light).now);
    game.items[item].pos += Vec3::X * 30.0;
    assert!(!of(&game, Look::Light).now.iter().any(|line| line.contains("drum")));
    game.clock = LOW + tide::TURN * 0.5;
    game.tick(&Controls::default(), 0.1);
    let clock = of(&game, Look::TideClock);
    assert!(clock.now[0].starts_with("Under water. The road lies bare from 00:4"), "{:?}", clock.now);
    assert!(game.world.height(TIDE_CLOCK.x, TIDE_CLOCK.y) > 1.5, "and it stands clear of the sea itself");
    // The hour comes back with a save, and the sea with the hour.
    let mut back = game_at(LOW);
    back.load(&game.save()).unwrap();
    assert!((back.world.tide() - game.world.tide()).abs() < 0.01);
}
