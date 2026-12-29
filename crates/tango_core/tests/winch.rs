// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The line winch: a hook on a cord that holds by what it lands in, and a
//! drum that hauls the rover where its wheels will not take it.

use std::sync::{Arc, OnceLock};
use tango_core::cargo::{Item, ItemKind};
use tango_core::game::events::WinchEvent;
use tango_core::game::{Event, Game};
use tango_core::glam::{Vec2, Vec3, Vec3Swizzles};
use tango_core::island;
use tango_core::kit::Fitting;
use tango_core::rover::Controls;
use tango_core::winch::{self, Hook, Lever};
use tango_core::world::{Look, Surface, World};

const GO: Controls = Controls { throttle: 1.0, steer: 0.0, handbrake: false, right: false, reach: 0.0, wrist: 0.0 };
const IDLE: Controls = Controls { throttle: 0.0, ..GO };
const BRAKED: Controls = Controls { handbrake: true, ..IDLE };

fn island_world() -> Arc<World> {
    static WORLD: OnceLock<Arc<World>> = OnceLock::new();
    WORLD.get_or_init(|| Arc::new(World::new(42))).clone()
}

/// A rover with the winch on, nose up a slope that rises `grade` ahead.
fn slope(surface: Surface, grade: f32) -> Game {
    let mut game = Game::in_world(Arc::new(World::bench(surface, 0.0, -grade)), Vec2::new(1000.0, 1000.0), 0.0);
    fit(&mut game);
    game
}

fn fit(game: &mut Game) {
    game.items.push(Item::at(ItemKind::Winch, game.rover.pos + Vec3::X * 3.0, game.rover.rot).tagged("kit-winch"));
    game.fit(Fitting::Winch);
    assert!(game.fairlead().is_some());
}

fn run(game: &mut Game, input: Controls, seconds: f32) {
    for _ in 0..(seconds * 60.0) as usize {
        game.tick(&input, 1.0 / 60.0);
    }
}

fn saw(game: &Game, event: WinchEvent) -> bool {
    game.events.contains(&Event::Winch(event))
}

#[test]
fn it_is_kept_by_the_bench_at_the_halfway_hut_where_the_claw_can_reach_it() {
    let game = Game::in_world(island_world(), island::START, island::START_HEADING);
    let it = &game.items[island::tagged(&game.items, "kit-winch").unwrap()];
    let hut = game.world.places.iter().find(|p| p.name == island::HUT).unwrap();
    assert!(!game.kit.has(Fitting::Winch) && game.fairlead().is_none());
    assert!(it.pos.xz().distance(hut.pos) < hut.radius, "the winch is not in the hut yard");
    for o in game.world.obstacles_near(it.pos.x, it.pos.z) {
        let l = o.to_local(it.pos);
        assert!(l.x.abs() > o.half.x + 0.05 || l.z.abs() > o.half.z + 0.05, "the winch is inside {:?}", o.look);
    }
    assert!((it.pos.y - game.world.height(it.pos.x, it.pos.z)).abs() < 0.2);
}

#[test]
fn with_no_winch_fitted_there_is_nothing_to_throw() {
    let mut game = Game::in_world(Arc::new(World::bench(Surface::Grass, 0.0, 0.0)), Vec2::new(1000.0, 1000.0), 0.0);
    assert!(!game.cast_winch(None));
    assert!(game.winch.stowed());
}

#[test]
fn the_hook_flies_ahead_lands_and_digs_into_turf_when_the_line_drags_it() {
    let mut game = slope(Surface::Grass, 0.0);
    assert!(game.cast_winch(None));
    assert!(!game.cast_winch(None), "one hook, one throw");
    run(&mut game, BRAKED, 3.0);
    let Hook::Lying { pos, .. } = game.winch.hook else { panic!("{:?}", game.winch.hook) };
    let ahead = (pos - game.rover.pos).dot(game.rover.forward());
    assert!((7.0..winch::LINE).contains(&ahead), "it landed {ahead} m ahead");
    assert!(game.winch.tension == 0.0, "a hook lying slack pulls on nothing");
    game.winch_lever(Lever::In);
    run(&mut game, IDLE, 2.0);
    assert_eq!(game.winch.set(), Some(false), "{:?}", game.winch.hook);
    assert!(saw(&game, WinchEvent::Bit { fast: false }));
    // On the level the drum simply rolls the rover up to its hook, on its wheels.
    let start = game.rover.pos;
    run(&mut game, IDLE, 8.0);
    assert!(game.rover.pos.distance(start) > 1.5, "it was hauled {} m", game.rover.pos.distance(start));
    assert!(game.rover.up().y > 0.95 && game.rover.grounded_wheels() == 4, "the line pulled it over");
    // And with nothing hanging on the line, the hook comes out and home.
    run(&mut game, IDLE, 60.0);
    assert!(saw(&game, WinchEvent::Short) && game.winch.lever == Lever::Hold, "{:?} {:.0} N", game.winch.hook, game.winch.tension);
    // Asked again, it takes the hook out and home.
    game.winch_lever(Lever::In);
    run(&mut game, IDLE, 1.0);
    assert!(game.winch.stowed() && saw(&game, WinchEvent::Home), "{:?}", game.winch.hook);
    assert_eq!(game.winch.lever, Lever::Hold);
}

#[test]
fn it_hauls_the_rover_up_a_bank_its_wheels_cannot_climb() {
    // Wheels alone.
    let mut bare = slope(Surface::Grass, 0.5);
    let start = bare.rover.pos;
    run(&mut bare, GO, 10.0);
    let driven = bare.rover.pos.y - start.y;
    assert!(driven < 0.5, "the wheels took it {driven} m up on their own");

    let mut game = slope(Surface::Grass, 0.5);
    let (start, charge) = (game.rover.pos, game.rover.battery_wh);
    assert!(game.cast_winch(None));
    game.winch_lever(Lever::In);
    // Wheels and drum together, the way anybody would.
    run(&mut game, GO, 20.0);
    let hauled = game.rover.pos.y - start.y;
    assert!(hauled > 1.5, "the winch took it {hauled} m up: {:?}, {:.0} N, {:.1} m out", game.winch.hook, game.winch.tension, game.winch.out);
    assert!(game.rover.up().y > 0.6 && game.rover.grounded_wheels() >= 2, "it did not stay on its wheels");
    assert!(game.rover.battery_wh < charge - 0.2, "hauling is paid for from the battery");
    // Wound right up to its hook with the rover's weight on the line, the
    // drum stops and holds it there instead of letting it go.
    run(&mut game, GO, 12.0);
    assert_eq!((game.winch.set(), game.winch.lever), (Some(false), Lever::Hold), "{:?}", game.winch.hook);
    let top = game.rover.pos;
    run(&mut game, IDLE, 4.0);
    assert!(game.rover.pos.distance(top) < 0.3, "it slid {} m back off a short line", game.rover.pos.distance(top));
}

#[test]
fn sand_lets_go_of_a_hook_asked_to_hold_a_cooler_on_a_steep_bank() {
    let mut game = slope(Surface::Sand, 0.7);
    assert!(game.cast_winch(None));
    run(&mut game, BRAKED, 3.0);
    game.winch_lever(Lever::In);
    run(&mut game, IDLE, 14.0);
    assert!(saw(&game, WinchEvent::Tore), "sand held: {:?}", game.winch.hook);
}

#[test]
fn a_hook_in_gravel_rolls_a_free_rover_along_without_pulling_it_over() {
    let mut game = slope(Surface::Gravel, 0.0);
    assert!(game.cast_winch(None));
    game.winch_lever(Lever::In);
    let start = game.rover.pos;
    for _ in 0..(12.0 * 60.0) as usize {
        game.tick(&IDLE, 1.0 / 60.0);
        assert!(game.rover.up().y > 0.95, "the line pulled it over");
    }
    assert!(game.rover.pos.distance(start) > 2.0);
}

#[test]
fn it_skates_home_over_tar_without_ever_biting() {
    let mut game = slope(Surface::Asphalt, 0.0);
    let start = game.rover.pos;
    assert!(game.cast_winch(None));
    run(&mut game, BRAKED, 3.0);
    game.winch_lever(Lever::In);
    run(&mut game, IDLE, 50.0);
    assert!(game.winch.stowed() && saw(&game, WinchEvent::Home));
    assert!(!game.events.iter().any(|e| matches!(e, Event::Winch(WinchEvent::Bit { .. }))));
    assert!(game.rover.pos.distance(start) < 0.3, "an empty hook moved the rover");
}

#[test]
fn a_set_hook_holds_the_rover_backing_down_and_slack_drops_it_free() {
    const BACK: Controls = Controls { throttle: -0.5, ..IDLE };
    let mut game = slope(Surface::Grass, 0.4);
    assert!(game.cast_winch(None));
    game.winch_lever(Lever::In);
    run(&mut game, IDLE, 6.0);
    game.winch_lever(Lever::In);
    assert_eq!((game.winch.set(), game.winch.lever), (Some(false), Lever::Hold), "{:?}", game.winch.hook);
    // Backing against a held line goes nowhere.
    let held = game.rover.pos;
    run(&mut game, BACK, 4.0);
    assert!(game.rover.pos.distance(held) < 0.4, "it backed {} m off a held line", game.rover.pos.distance(held));
    assert!(game.winch.tension > 20.0);
    // Paid out, it backs down on the line.
    game.winch_lever(Lever::Out);
    run(&mut game, BACK, 3.0);
    assert!(held.y - game.rover.pos.y > 0.3, "it did not come down on the line");
    assert_eq!(game.winch.set(), Some(false));
    // Parked with the brake on, more line only makes slack, and the hook drops out.
    run(&mut game, BRAKED, 5.0);
    assert!(saw(&game, WinchEvent::Freed), "{:?} {:.1} m out", game.winch.hook, game.winch.out);
    assert!(matches!(game.winch.hook, Hook::Lying { .. }));
}

#[test]
fn thrown_at_a_boulder_it_catches_fast() {
    let world = island_world();
    // A boulder on open ground with room in front of it to stand.
    let rock = world
        .obstacles
        .iter()
        .find(|o| {
            let c = o.centre.xz();
            o.look == Look::Rock && o.half.y > 0.25 && world.slope_at(c.x, c.y - 6.0) < 0.15 && world.ground(c.x, c.y + 6.0).water.is_none() && world.obstacles_near(c.x, c.y + 6.0).count() <= 1
        })
        .expect("a boulder on easy ground");
    let c = rock.centre.xz();
    let mut game = Game::in_world(world.clone(), c + Vec2::Y * 6.0, 0.0);
    fit(&mut game);
    assert!(game.cast_winch(None));
    run(&mut game, BRAKED, 3.0);
    game.winch_lever(Lever::In);
    run(&mut game, BRAKED, 40.0);
    assert_eq!(game.winch.set(), Some(true), "{:?} by a rock at {c}", game.winch.hook);
    let Hook::Set { hold, .. } = game.winch.hook else { unreachable!() };
    assert!(hold > winch::PULL, "what is fast holds more than the drum can pull");
}

#[test]
fn a_line_left_out_is_still_out_after_a_save_and_the_winch_takes_it_along_when_lifted_off() {
    let mut game = slope(Surface::Grass, 0.3);
    assert!(game.cast_winch(None));
    game.winch_lever(Lever::In);
    run(&mut game, IDLE, 5.0);
    game.winch_lever(Lever::In);
    let (hook, out) = (game.winch.hook, game.winch.out);
    assert!(game.winch.set().is_some());
    let text = game.save();
    let mut again = slope(Surface::Grass, 0.3);
    again.load(&text).unwrap();
    assert_eq!((again.winch.hook, again.winch.out), (hook, out));
    again.kit.fitted.retain(|t| t != "kit-winch");
    run(&mut again, BRAKED, 0.2);
    assert!(again.winch.stowed());
}

#[test]
fn a_throw_survives_reload_and_a_released_hook_trails_home_over_turf() {
    let mut game = slope(Surface::Grass, 0.0);
    assert!(game.cast_winch(None));
    run(&mut game, BRAKED, 0.4);
    let flying = game.winch.hook;
    assert!(matches!(flying, Hook::Flying { .. }));
    let save = game.save();
    game.load(&save).unwrap();
    assert_eq!(game.winch.hook, flying);
    game.winch_lever(Lever::In);
    run(&mut game, IDLE, 5.0);
    assert_eq!(game.winch.set(), Some(false));
    game.winch_lever(Lever::Out);
    run(&mut game, BRAKED, 3.0);
    assert!(saw(&game, WinchEvent::Freed));
    game.winch_lever(Lever::In);
    run(&mut game, BRAKED, 50.0);
    assert!(game.winch.stowed());
}

#[test]
fn the_winch_seats_clear_of_the_arm_and_can_be_lifted_by_its_outside_edge() {
    use tango_core::cargo::{rack_centre, rover_solids};
    let mut game = Game::in_world(island_world(), island::START, island::START_HEADING);
    let i = island::tagged(&game.items, "kit-winch").unwrap();
    let it = &mut game.items[i];
    it.pos = rack_centre(&game.rover) + game.rover.up() * (it.half.y + 0.01);
    it.rot = game.rover.rot;
    it.wake();
    run(&mut game, IDLE, 2.0);
    assert!(game.rover.spec.winch);
    let solids = rover_solids(&game.rover);
    let drum = solids[7];
    assert_eq!(drum.half, game.items[i].half);
    assert!(drum.centre.distance(game.items[i].pos) < 0.01);
    let offset = game.rover.rot.inverse() * (drum.centre - solids[1].centre);
    assert!(offset.x.abs() > drum.half.x + solids[1].half.x || offset.z.abs() > drum.half.z + solids[1].half.z);
    // Its cord passes the crane on the way to the nose.
    assert!(offset.x.abs() > solids[1].half.x + 0.03);
    for _ in 0..600 {
        let edge = game.items[i].pos + game.rover.rot * Vec3::new(-0.055, 0.02, 0.0);
        if game.arm.at(&game.rover, edge, 0.02) {
            break;
        }
        let reach = game.arm.steer_to(&game.rover, edge).unwrap();
        game.tick(&Controls { reach, ..IDLE }, 1.0 / 60.0);
    }
    assert_eq!(game.claw_close(), Some(i));
    assert!(!game.rover.spec.winch);
    assert_eq!(rover_solids(&game.rover)[7].half, Vec3::ZERO);
}

#[test]
fn tension_the_line_before_releasing_the_brake() {
    for surface in [Surface::Gravel, Surface::Sand, Surface::Mud] {
        let mut game = slope(surface, 0.0);
        assert!(game.cast_winch(None));
        game.winch_lever(Lever::In);
        run(&mut game, BRAKED, 9.0);
        let grip = winch::hold(surface, game.sky.wet);
        assert!(!saw(&game, WinchEvent::Tore), "{surface:?}");
        assert_eq!(game.winch.set(), Some(false));
        assert!(game.winch.tension > grip * 0.7 && game.winch.tension <= grip);
        let start = game.rover.pos;
        run(&mut game, IDLE, 6.0);
        assert!(start.z - game.rover.pos.z > 0.3, "{surface:?}");
        assert!(!saw(&game, WinchEvent::Tore));
    }
}

#[test]
fn drive_with_the_taut_line_to_get_moving_up_a_muddy_bank() {
    let mut game = slope(Surface::Mud, 0.28);
    let start = game.rover.pos;
    run(&mut game, GO, 8.0);
    assert!(start.z - game.rover.pos.z < 0.3);

    let mut game = slope(Surface::Mud, 0.28);
    assert!(game.cast_winch(None));
    game.winch_lever(Lever::In);
    run(&mut game, BRAKED, 9.0);
    let parked = game.rover.pos;
    assert_eq!(game.winch.set(), Some(false));
    run(&mut game, GO, 8.0);
    assert!(parked.z - game.rover.pos.z > 1.0);
    assert!(!saw(&game, WinchEvent::Tore));
}
