// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The trailer, through the driver's own controls: what it does for the rover,
//! what it costs, and what becomes of what is in it.

use std::sync::Arc;
use super::save::resume;
use tango_core::cargo::{Item, ItemKind, rack_centre};
use tango_core::chompy::{self, Task};
use tango_core::game::save::snapshot;
use tango_core::game::{Driver, Game};
use tango_core::glam::{Quat, Vec2, Vec3, Vec3Swizzles};
use tango_core::rover::Controls;
use tango_core::trailer::{IN, OUT, Trailer, ball};
use tango_core::world::{Surface, World};

const IDLE: Controls = Controls::IDLE;
const GO: Controls = Controls { throttle: 1.0, ..IDLE };

fn run(game: &mut Game, input: Controls, seconds: f32) {
    for _ in 0..(seconds * 60.0) as usize {
        game.tick(&input, 1.0 / 60.0);
    }
}

fn bench(surface: Surface, grade: f32) -> Game {
    Game::in_world(Arc::new(World::bench(surface, 0.0, grade)), Vec2::splat(1000.0), 0.0)
}

/// Something solid that lies three abreast in the bed.
fn block(at: Vec3, rot: Quat) -> Item {
    let mut it = Item::at(ItemKind::StockMotor, at, rot);
    (it.half, it.mass) = (Vec3::new(0.065, 0.06, 0.26), 4.0);
    it
}

fn load(game: &mut Game, blocks: usize) {
    let bed = &game.trailer.as_ref().unwrap().body;
    for k in 0..blocks {
        let at = Vec3::new((k % 3) as f32 * 0.135 - 0.135, (k / 3) as f32 * 0.122 + 0.062, 0.0);
        game.items.push(block(rack_centre(bed) + bed.rot * at, bed.rot));
    }
}

/// Heading north, with the trailer on. A negative grade rises ahead of the nose.
fn towing(surface: Surface, grade: f32, lengths: usize) -> Game {
    let mut game = bench(surface, grade);
    game.trailer = Some(Trailer::behind(&game.world, &game.rover));
    let own = game.items.len();
    load(&mut game, lengths);
    // The load goes by the first numbers.
    game.items.rotate_left(own);
    run(&mut game, IDLE, 0.4);
    game
}

fn trailer(game: &Game) -> &Trailer {
    game.trailer.as_ref().unwrap()
}

fn apart(game: &Game) -> f32 {
    trailer(game).cup().distance(ball(&game.rover))
}

fn aboard(game: &Game) -> usize {
    (0..game.items.len()).filter(|&i| game.on_trailer(i)).count()
}

fn upright(game: &Game) -> bool {
    game.rover.up().y > 0.8 && trailer(game).body.up().y > 0.8
}

/// Acceleration and climbing measurements for an empty trailer.
#[test]
fn empty_it_is_quicker_away_and_gets_up_what_the_rover_cannot() {
    let climbed = |mut game: Game, seconds: f32| {
        let from = game.rover.pos.z;
        run(&mut game, GO, seconds);
        from - game.rover.pos.z
    };
    for (surface, grade, seconds) in [(Surface::Asphalt, 0.0, 2.0), (Surface::Gravel, -0.2, 3.0), (Surface::Sand, -0.2, 3.0)] {
        let (alone, with) = (climbed(bench(surface, grade), seconds), climbed(towing(surface, grade, 0), seconds));
        assert!(with > alone * 1.08, "{surface:?} {grade}: {alone} m alone, {with} m with it");
    }
    for (surface, grade) in [(Surface::Grass, -0.45), (Surface::Mud, -0.18), (Surface::Snow, -0.15)] {
        let (alone, with) = (climbed(bench(surface, grade), 4.0), climbed(towing(surface, grade, 0), 4.0));
        assert!(alone < 1.0 && with > 3.0, "{surface:?} {grade}: {alone} m alone, {with} m with it");
    }
}

#[test]
fn a_full_load_is_slower_away_and_swings_out_further_on_a_bend_taken_flat_out() {
    let away = |lengths: usize| {
        let mut game = towing(Surface::Gravel, -0.2, lengths);
        run(&mut game, GO, 2.0);
        game.rover.speed()
    };
    let (empty, full) = (away(0), away(6));
    assert!(full > 1.5 && full < 0.7 * empty, "{empty} m/s empty, {full} m/s full");
    let folds = |lengths: usize| {
        let mut game = towing(Surface::Asphalt, 0.0, lengths);
        for _ in 0..60 * 15 {
            if game.rover.speed() >= 8.5 { break; }
            game.tick(&GO, 1.0 / 60.0);
        }
        assert!(game.rover.speed() >= 8.5);
        let mut most = 0.0f32;
        for _ in 0..60 {
            game.tick(&Controls { throttle: 0.6, steer: 1.0, ..IDLE }, 1.0 / 60.0);
            most = most.max(trailer(&game).folded(&game.rover).0.abs());
        }
        most.to_degrees()
    };
    let (empty, full) = (folds(0), folds(6));
    assert!(full > empty * 1.2 && full < 30.0, "{empty} degrees empty, {full} full");
}

/// Hard over with the pedal down it folds. With the wheel let go it comes
/// straight again, whatever is in it and whatever is underfoot, and nobody has
/// to lift their foot for that.
#[test]
fn folded_up_on_a_bend_it_pulls_straight_with_the_pedal_held_down() {
    for surface in [Surface::Asphalt, Surface::Gravel, Surface::Grass, Surface::Sand, Surface::Mud] {
        for (lengths, gone) in [(0, 0.4), (3, 0.4), (6, 0.4), (6, 3.0)] {
            let mut game = towing(surface, 0.0, lengths);
            run(&mut game, GO, gone);
            run(&mut game, Controls { steer: 1.0, ..GO }, 1.5);
            run(&mut game, GO, 1.5);
            let (fold, turning) = (trailer(&game).folded(&game.rover).0.to_degrees(), game.rover.ang.y);
            let speed = game.rover.speed();
            assert!(fold.abs() < 9.0 && turning.abs() < 0.6 && speed > 3.0, "{surface:?} with {lengths}, after {gone} s: {fold} degrees, {turning} rad/s, {speed} m/s");
        }
    }
}

#[test]
fn backed_up_to_it_goes_on_and_let_go_of_it_stays_there() {
    let mut game = bench(Surface::Asphalt, 0.0);
    // Its bar ends a good metre behind, and a hand's breadth to one side.
    game.trailer = Some(Trailer::parked(&game.world, Vec2::new(1000.08, 1002.4), 0.05));
    run(&mut game, IDLE, 1.0);
    assert!(!trailer(&game).hitched);
    let back = Controls { throttle: -0.3, ..IDLE };
    assert!((0..360).any(|_| {
        game.tick(&back, 1.0 / 60.0);
        trailer(&game).hitched
    }), "never caught: {} m apart", apart(&game));
    run(&mut game, IDLE, 0.5);
    let from = trailer(&game).body.pos;
    run(&mut game, GO, 2.0);
    assert!(trailer(&game).body.pos.distance(from) > 4.0 && apart(&game) < 0.03, "{} m apart", apart(&game));
    // Let go on the move, it stops by itself, and is not caught again at once.
    assert!(game.hitch());
    run(&mut game, GO, 4.0);
    assert!(!trailer(&game).hitched && trailer(&game).body.vel.length() < 0.05 && apart(&game) > 5.0 && upright(&game));
}

#[test]
fn backed_into_with_the_pedal_down_it_is_caught_all_the_same() {
    for (away, aside) in [(1.6, 0.0), (2.4, 0.06), (3.4, -0.06)] {
        let mut game = bench(Surface::Asphalt, 0.0);
        game.trailer = Some(Trailer::parked(&game.world, Vec2::new(1000.0 + aside, 1000.0 + away), 0.0));
        run(&mut game, IDLE, 0.5);
        run(&mut game, Controls { throttle: -1.0, ..IDLE }, 1.0);
        run(&mut game, Controls { handbrake: true, ..IDLE }, 1.5);
        assert!(trailer(&game).hitched && apart(&game) < 0.03, "from {away} m: {} m apart", apart(&game));
    }
}

/// Reversing compares steering with the trailer attached.
#[test]
fn it_backs_the_way_it_is_steered() {
    for lengths in [0, 6] {
        let backs = |steer: f32| {
            let mut game = towing(Surface::Gravel, 0.0, lengths);
            run(&mut game, Controls { throttle: -0.25, steer, ..IDLE }, 3.0);
            (game.rover.pos.xz() - Vec2::splat(1000.0), trailer(&game).folded(&game.rover).0)
        };
        let (off, fold) = backs(0.0);
        assert!(off.y > 3.0 && off.x.abs() < 0.2 && fold.abs() < 0.05, "{off} {fold}");
        for steer in [-0.4, 0.4] {
            let (off, fold) = backs(steer);
            assert!(off.x * steer > 0.0 && off.x.abs() > 0.4 && fold.abs() < 0.8, "steering {steer} with {lengths}: {off} {fold}");
        }
    }
}

#[test]
fn it_follows_round_a_bend_and_keeps_its_load() {
    let mut game = towing(Surface::Gravel, 0.0, 6);
    assert_eq!(aboard(&game), 6);
    run(&mut game, GO, 1.5);
    for steer in [0.4, -0.4, 0.4] {
        run(&mut game, Controls { throttle: 0.5, steer, ..IDLE }, 1.5);
        assert!(apart(&game) < 0.04 && upright(&game), "{} m apart", apart(&game));
    }
    run(&mut game, Controls { handbrake: true, ..IDLE }, 2.0);
    assert!(aboard(&game) >= 5, "{} left", aboard(&game));
}

#[test]
fn it_draws_up_close_when_they_stand_and_chompy_can_load_it() {
    let mut game = towing(Surface::Asphalt, 0.0, 0);
    run(&mut game, GO, 1.0);
    run(&mut game, Controls { handbrake: true, ..IDLE }, 4.0);
    assert!(trailer(&game).bar == IN && apart(&game) < 0.01, "bar out {}, {} m apart", trailer(&game).bar, apart(&game));
    let r = &game.rover;
    let by = r.pos.xz() + (r.rot * Vec3::new(0.65, 0.0, -0.2)).xz();
    let lies = block(Vec3::new(by.x, game.world.height(by.x, by.y) + 0.062, by.y), Quat::IDENTITY);
    game.items.insert(0, lies);
    run(&mut game, IDLE, 0.5);
    game.arm.chompy.start(Task::Fetch(0));
    run(&mut game, IDLE, 3.0);
    assert_eq!(game.arm.chompy.task, Task::Carry);
    let bed = &trailer(&game).body;
    let at = rack_centre(bed) + bed.rot * Vec3::new(0.0, 0.1, -0.085);
    assert_eq!(chompy::cannot_reach(&game.arm, &game.world, &game.rover, &game.items, Some(0), at), None);
    game.arm.chompy.start(Task::Lay(at));
    run(&mut game, IDLE, 3.0);
    assert!(game.arm.held.is_none() && aboard(&game) == 1 && game.aboard(0), "it is at {}, not at {at}", game.items[0].pos);
    // And off they go, with the bar out again.
    run(&mut game, GO, 2.0);
    assert!(trailer(&game).bar == OUT && aboard(&game) == 1 && apart(&game) < 0.03);
}

/// What it brought is had off it again from where the rover stands.
#[test]
fn chompy_can_unload_it_from_where_they_stand() {
    let mut game = towing(Surface::Asphalt, 0.0, 6);
    run(&mut game, GO, 1.0);
    run(&mut game, Controls { handbrake: true, ..IDLE }, 4.0);
    // Slid back a little on the way, the middles of the top ones are out of reach.
    let bed = trailer(&game).body.clone();
    for it in &mut game.items[3..] {
        let along = (bed.rot.inverse() * (it.pos - rack_centre(&bed))).z;
        it.pos += bed.rot * Vec3::Z * (0.11 - along);
    }
    for i in [4, 3, 5] {
        assert_eq!(trailer(&game).bar, IN);
        assert!(game.arm.solve(&game.rover, game.items[i].pos).is_none(), "{i} is {} m from the shoulder, ball {}", game.items[i].pos.distance(game.rover.pos + game.rover.rot * game.arm.spec.base), apart(&game));
        assert_eq!(chompy::would_balk(&game.arm, &game.world, &game.rover, &game.items, i), None, "length {i}");
        game.arm.chompy.start(Task::Fetch(i));
        run(&mut game, IDLE, 3.0);
        assert_eq!((game.arm.chompy.task, game.arm.held.map(|h| h.item)), (Task::Carry, Some(i)));
        // Down on the ground beside them.
        let r = &game.rover;
        let by = r.pos.xz() + (r.rot * Vec3::new(0.75, 0.0, -0.3 * (i as f32 - 3.0))).xz();
        let at = Vec3::new(by.x, game.world.ground(by.x, by.y).height + 0.08, by.y);
        game.arm.chompy.start(Task::Lay(at));
        run(&mut game, IDLE, 3.0);
        assert!(game.arm.held.is_none() && !game.on_trailer(i), "{:?}", game.arm.chompy.task);
    }
    assert_eq!(aboard(&game), 3);
    assert!(upright(&game) && trailer(&game).hitched);
}

/// Each holds the other up. Only with both of them over is it Chompy's to do.
#[test]
fn whichever_is_over_the_other_heaves_it_up() {
    let rolled = Quat::from_rotation_z(1.5);
    let mut game = towing(Surface::Grass, 0.0, 0);
    game.rover.rot *= rolled;
    game.rover.pos.y += 0.15;
    run(&mut game, IDLE, 3.0);
    assert!(upright(&game) && trailer(&game).hitched, "rover {} trailer {}", game.rover.up().y, trailer(&game).body.up().y);

    // Lying by itself, it is backed up to and taken hold of where it lies.
    let mut game = towing(Surface::Grass, 0.0, 0);
    game.hitch();
    let t = game.trailer.as_mut().unwrap();
    t.body.rot *= rolled;
    t.body.pos.y += 0.15;
    run(&mut game, IDLE, 1.5);
    assert!(trailer(&game).body.tipped());
    assert!(game.hitch(), "{} m apart", apart(&game));
    run(&mut game, IDLE, 3.0);
    assert!(upright(&game) && trailer(&game).hitched, "rover {} trailer {}", game.rover.up().y, trailer(&game).body.up().y);

    let mut game = towing(Surface::Grass, 0.0, 0);
    for it in [&mut game.rover, &mut game.trailer.as_mut().unwrap().body] {
        it.rot *= rolled;
        it.pos.y += 0.15;
    }
    run(&mut game, IDLE, 1.5);
    game.brace();
    run(&mut game, Controls { throttle: 0.5, ..IDLE }, 5.0);
    assert!(game.rover.up().y > 0.8, "still over: {}", game.rover.up());
}

#[test]
fn the_handbrake_holds_the_pair_of_them_on_a_hill() {
    let mut game = towing(Surface::Grass, -0.3, 6);
    let from = game.rover.pos;
    run(&mut game, Controls { handbrake: true, ..IDLE }, 5.0);
    assert!(game.rover.pos.distance(from) < 0.2 && aboard(&game) == 6, "{} m, {} left", game.rover.pos.distance(from), aboard(&game));
}

#[test]
fn stood_on_a_slope_on_its_own_it_stays_and_goes_to_sleep() {
    let mut game = towing(Surface::Grass, -0.2, 6);
    assert!(game.hitch());
    let from = trailer(&game).body.pos;
    run(&mut game, GO, 3.0);
    run(&mut game, IDLE, 5.0);
    let t = trailer(&game);
    assert!(t.body.pos.distance(from) < 0.1 && aboard(&game) == 6 && t.body.at_rest(), "went {} m, {} left", t.body.pos.distance(from), aboard(&game));
    assert!(game.items.iter().all(|it| it.asleep));
}

#[test]
fn left_standing_together_everything_comes_to_rest_and_drives_off_again() {
    let mut game = towing(Surface::Asphalt, 0.0, 6);
    run(&mut game, IDLE, 9.0);
    let t = trailer(&game);
    assert!(game.rover.at_rest() && t.body.at_rest() && game.items.iter().all(|it| it.asleep), "rover {:?} trailer {:?} {:?}", game.rover.vel, t.body.vel, t.body.ang);
    let from = t.body.pos;
    run(&mut game, IDLE, 5.0);
    assert!(trailer(&game).body.pos.distance(from) < 0.001);
    // One taken off the top wakes the rest: nothing is left hanging in the air.
    game.items[4].pos.x += 20.0;
    run(&mut game, IDLE, 0.1);
    assert!(!trailer(&game).body.at_rest());
    run(&mut game, GO, 1.5);
    assert!(trailer(&game).body.pos.distance(from) > 2.0 && aboard(&game) == 5);
}

#[test]
fn it_goes_with_the_rover_to_the_shoulder_and_back() {
    let mut game = super::new_game();
    game.place_rover(Vec2::new(2640.0, 2408.0), 0.7);
    game.trailer = Some(Trailer::behind(&game.world, &game.rover));
    let mut driver = Driver::to(&game.world, &game.rover, Vec2::new(2934.0, 2262.0), 6.0);
    for _ in 0..120 * 60 {
        let input = driver.controls(&game.rover);
        game.tick(&input, 1.0 / 60.0);
        if driver.arrived() {
            break;
        }
    }
    assert!(driver.arrived(), "stuck at {}", game.rover.pos);
    assert!(trailer(&game).hitched && upright(&game) && apart(&game) < 0.05);
}

/// A fair morning on the island, with everybody about.
fn morning(game: &mut Game) {
    game.clock = 5.0 * 86_400.0 + 11.0 * 3600.0;
    game.force_sky(Some(tango_core::weather::Sky::FAIR));
    game.gather();
}

/// With the rover still on it and the handbrake up, whichever way round the
/// two of them stand: nose to the door, tail to it, or side on.
#[test]
fn neighbours_empty_it_without_waiting_for_the_rover_to_let_go() {
    let island = super::shared_island();
    let unloaded = |heading: f32| {
        // So that what is in it is 4.5 m out from a front door.
        let mut game = super::new_game();
        let house = game.people.iter().find(|p| p.name == "Orla").unwrap().house.unwrap();
        let ob = &game.world.obstacles[house];
        let door = tango_core::homes::doorstep(ob);
        let there = door + (door - ob.centre.xz()).normalize() * 4.5;
        game = Game::in_world(island.clone(), there + Vec2::new(heading.sin(), -heading.cos()) * 1.1, heading);
        morning(&mut game);
        let new = Trailer::behind(&game.world, &game.rover);
        let fish: Vec<usize> = (0..game.items.len()).filter(|&i| game.items[i].kind == ItemKind::Fish).take(2).collect();
        for (k, &i) in fish.iter().enumerate() {
            let at = Vec3::new(k as f32 * 0.2 - 0.1, 0.07, 0.0);
            game.items[i].stand(rack_centre(&new.body) + new.body.rot * at, new.body.rot);
            game.items[i].carried = false;
        }
        game.trailer = Some(new);
        run(&mut game, Controls { handbrake: true, ..IDLE }, 3.0);
        let from = trailer(&game).body.pos;
        for _ in 0..100 * 60 {
            game.tick(&Controls { handbrake: true, ..IDLE }, 1.0 / 60.0);
            if fish.iter().all(|&i| !game.on_trailer(i)) {
                break;
            }
        }
        (aboard(&game), trailer(&game).body.pos.distance(from))
    };
    std::thread::scope(|s| {
        let all = [0.0, 1.57, 3.14, 4.71].map(|heading| (heading, s.spawn(move || unloaded(heading))));
        for (heading, it) in all {
            let (left, moved) = it.join().unwrap();
            assert!(left == 0 && moved < 0.3, "heading {heading}: {left} left in it, pushed {moved} m");
        }
    });
}

#[test]
fn a_floating_trailer_stays_at_sea_across_high_water() {
    let mut game = super::new_game();
    let sea = Vec2::new(2644.0, 2620.0);
    game.trailer = Some(Trailer::parked(&game.world, sea, 0.0));
    // Empty, it comes up again and floats, which is no better for whoever wants it back.
    run(&mut game, IDLE, 60.0);
    let out = trailer(&game).body.pos;
    assert!(out.y > game.world.tide() - 1.0 && out.y < game.world.tide(), "it is not afloat: {out}");
    assert!(out.xz().distance(sea) < 5.0, "it did not stay where it went in: {out}");
    game.clock = (0..9).map(tango_core::tide::high).find(|&t| t > game.clock).unwrap() - 5.0;
    run(&mut game, IDLE, 2.0);
    let t = trailer(&game);
    assert!(t.body.pos.xz().distance(sea) < 5.0, "at {}", t.body.pos);
}

#[test]
fn a_journey_with_it_is_picked_up_where_it_was_left() {
    let mut game = super::new_game();
    game.trailer = Some(Trailer::behind(&game.world, &game.rover));
    let drive = Controls { throttle: 0.7, steer: 0.2, ..IDLE };
    run(&mut game, drive, 1.0);
    let mut resumed = resume(&snapshot(&game).unwrap()).unwrap();
    run(&mut game, drive, 0.5);
    run(&mut resumed, drive, 0.5);
    assert!(trailer(&game).hitched && snapshot(&game).unwrap() == snapshot(&resumed).unwrap());
}
