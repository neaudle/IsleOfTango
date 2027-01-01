// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Pulsejets (`rover/jets.rs`).

use crate::new_game;
use std::sync::Arc;
use tango_core::cargo::{Item, ItemKind};
use tango_core::game::Game;
use tango_core::glam::{Vec2, Vec3, Vec3Swizzles};
use tango_core::island;
use tango_core::people::{Doing, balance};
use tango_core::rover::parts::Slot;
use tango_core::rover::{Controls, RoverSpec};
use tango_core::world::{Surface, World};

const IDLE: Controls = Controls::IDLE;
const BURN: Controls = Controls { jets: true, ..IDLE };

fn run(game: &mut Game, input: Controls, seconds: f32) {
    for _ in 0..(seconds * 60.0) as usize {
        game.tick(&input, 1.0 / 60.0);
    }
}

fn put_on(game: &mut Game, slots: &[Slot]) {
    for &slot in slots {
        game.items.push(Item::on_ground(ItemKind::PulseJet, &game.world, 900.0, 900.0, 0.0));
        game.fit_at(game.items.len() - 1, slot);
    }
}

const PAIR: [Slot; 2] = [Slot::Left, Slot::Right];

/// On grass, facing -Z, with a pair of them on it.
fn bench() -> Game {
    bolted(&PAIR)
}

fn bolted(slots: &[Slot]) -> Game {
    let mut game = Game::in_world(Arc::new(World::bench(Surface::Grass, 0.0, 0.0)), Vec2::splat(1000.0), 0.0);
    put_on(&mut game, slots);
    run(&mut game, IDLE, 1.0);
    game
}

#[test]
fn they_push_until_they_are_too_hot_and_light_again_once_cool() {
    let mut game = bench();
    // From asleep, with no foot on the pedal.
    run(&mut game, IDLE, 2.0);
    assert!(game.rover.at_rest());
    run(&mut game, BURN, 3.0);
    assert!(game.rover.speed() > 12.0 && !game.rover.choked(), "{} m/s", game.rover.speed());
    run(&mut game, BURN, 2.0);
    assert!(game.rover.choked() && game.rover.alight() == 0.0);
    // Holding on does not light them, and they do not flicker on and off.
    run(&mut game, BURN, 1.0);
    assert_eq!(game.rover.alight(), 0.0);
    run(&mut game, IDLE, 10.0);
    assert!(!game.rover.choked() && game.rover.heat() < 0.35);
    run(&mut game, BURN, 0.5);
    assert_eq!(game.rover.alight(), 1.0);
    // Off the rover there is nothing left of any of it.
    for it in &mut game.items {
        it.fitted = None;
    }
    game.rover.spec = RoverSpec::runabout();
    run(&mut game, BURN, 0.5);
    assert_eq!((game.rover.heat(), game.rover.alight()), (0.0, 0.0));
}

#[test]
fn off_the_ground_they_carry_it_on_with_its_nose_where_it_was() {
    let far = |input: Controls| {
        let mut game = bench();
        game.rover.pos.y += 6.0;
        game.rover.vel = game.rover.forward() * 5.0;
        let from = game.rover.pos;
        run(&mut game, input, 0.9);
        assert_eq!(game.rover.grounded_wheels(), 0);
        (from.distance(game.rover.pos.with_y(from.y)), game.rover.up().y, game.rover.heading())
    };
    let (thrown, flown, turned) = (far(IDLE), far(BURN), far(Controls { steer: 1.0, ..BURN }));
    assert!(flown.0 > thrown.0 + 1.5, "{} m against {}", flown.0, thrown.0);
    assert!(flown.1 > 0.98 && flown.2.abs() < 0.05, "it does not pitch over: {flown:?}");
    assert!(turned.2 > 0.25, "and the wheel brings it round: {turned:?}");
}

/// Nobody wrote down what one on each place does. It is only where it pushes.
#[test]
fn where_one_is_bolted_is_what_it_does() {
    let off = |slot: Slot, steer: f32| {
        let mut game = bolted(&[slot]);
        game.rover.pos.y += 6.0;
        run(&mut game, Controls { steer, ..BURN }, 0.6);
        assert_eq!(game.rover.grounded_wheels(), 0);
        (game.rover.ang.y, game.rover.up().y)
    };
    // In the air one to a side spins it away from that side.
    let (left, right) = (off(Slot::Left, 0.0).0, off(Slot::Right, 0.0).0);
    assert!(left < -1.5 && right > 1.5, "{left} {right}");
    // Behind the middle it goes straight, does not pitch it over, and swings with the wheel.
    let (tail, turned) = (off(Slot::Tail, 0.0), off(Slot::Tail, 1.0));
    assert!(tail.0.abs() < 0.05 && tail.1 > 0.97, "{tail:?}");
    assert!(turned.0 < -0.8, "{turned:?}");
    // And it has the wheels pressed down, where the pair takes weight off them.
    let bears = |slots: &[Slot]| {
        let mut game = bolted(slots);
        let rests: f32 = game.rover.wheels.iter().map(|w| w.load).sum();
        run(&mut game, Controls { handbrake: true, ..BURN }, 0.6);
        game.rover.wheels.iter().map(|w| w.load).sum::<f32>() - rests
    };
    let (tail, pair) = (bears(&[Slot::Tail]), bears(&PAIR));
    assert!(tail > 15.0 && pair < -5.0, "{tail} N, {pair} N");
}

#[test]
fn a_ball_behind_goes_flying_and_one_in_front_does_not() {
    let mut game = bench();
    let from = game.rover.pos;
    for z in [1.6, -1.6] {
        game.items.push(Item::on_ground(ItemKind::Ball, &game.world, from.x + 0.4, from.z + z, 0.0));
    }
    run(&mut game, IDLE, 0.5);
    let (behind, before) = (game.items.len() - 2, game.items.len() - 1);
    let was = [behind, before].map(|i| game.items[i].pos);
    run(&mut game, Controls { handbrake: true, ..BURN }, 0.5);
    // Before the rover has rolled on into it.
    assert!(game.items[before].pos.distance(was[1]) < 0.05);
    run(&mut game, IDLE, 1.0);
    let went = game.items[behind].pos;
    assert!(went.xz().distance(was[0].xz()) > 2.0 && went.z > was[0].z, "{went:?}");
}

#[test]
fn whoever_is_behind_is_off_their_feet_and_up_again() {
    // Behind one of them, and behind the middle of the rover.
    for between in [0.0, 0.5] {
        bowled_over(between);
    }
}

fn bowled_over(between: f32) {
    let mut game = new_game();
    put_on(&mut game, &PAIR);
    game.place_rover(Vec2::new(2596.0, 2372.0), 0.0);
    let who = island::MARO;
    let [left, right] = game.rover.mouths().collect::<Vec<_>>()[..] else { panic!() };
    let at = (right.0.lerp(left.0, between) + right.1 * 1.3).xz();
    let p = &mut game.people[who];
    p.doing = Doing::Pause(5.0);
    p.pos = Vec3::new(at.x, game.world.height(at.x, at.y), at.y);
    game.tick(&IDLE, 1.0 / 60.0);
    assert!(!balance::loose(&game.people[who]));
    run(&mut game, Controls { handbrake: true, ..BURN }, 0.4);
    let p = &game.people[who];
    assert!(balance::loose(p) && p.body.is_some_and(|b| b.run_down()), "{:?}", p.doing);
    run(&mut game, IDLE, 12.0);
    assert!(!balance::loose(&game.people[who]));
}

#[test]
fn whoever_is_used_to_the_rover_looks_round_when_they_light() {
    let mut game = new_game();
    // Maro needs to be idle, without fallen siding to fetch.
    game.siding.gaps.clear();
    put_on(&mut game, &PAIR);
    game.place_rover(Vec2::new(2596.0, 2372.0), 0.0);
    let who = island::MARO;
    // Well off to one side of what comes out.
    let at = game.rover.pos.xz() + Vec2::new(5.0, 0.0);
    let stood = |game: &mut Game| {
        let y = game.world.height(at.x, at.y);
        let p = &mut game.people[who];
        (p.doing, p.pos) = (Doing::Pause(9.0), Vec3::new(at.x, y, at.y));
    };
    stood(&mut game);
    run(&mut game, IDLE, 5.0);
    stood(&mut game);
    run(&mut game, IDLE, 0.2);
    assert!(game.people[who].gaze.is_none(), "it has only been standing there");
    run(&mut game, Controls { handbrake: true, ..BURN }, 0.5);
    let p = &game.people[who];
    assert!(p.gaze.is_some_and(|g| g.distance(game.rover.pos) < 1.0), "{:?}", p.gaze);
}

/// Drive down the slip at the Nab with the throttle and both jets wide open.
/// The low pipe drinks first, while the one above the tail keeps pushing.
#[test]
fn a_dunking_puts_out_only_the_wet_pipe() {
    let mut game = new_game();
    put_on(&mut game, &[Slot::Left, Slot::Tail]);
    let [start, next, _] = island::sound::FROM;
    let way = next - start;
    game.place_rover(start, way.x.atan2(-way.y));
    let mut both = false;
    let mut split = false;
    for _ in 0..150 {
        game.tick(&Controls { throttle: 1.0, ..BURN }, 1.0 / 60.0);
        let r = &game.rover;
        let (side, tail) = (r.jet(Slot::Left), r.jet(Slot::Tail));
        both |= side.fire == 1.0 && tail.fire == 1.0;
        if both && side.fire == 0.0 && tail.fire == 1.0 && side.heat < tail.heat {
            let [(_, _, low), (_, _, high)] = r.exhausts().collect::<Vec<_>>()[..] else { panic!() };
            assert_eq!(low, 0.0);
            assert!(high > 0.9);
            split = true;
        }
        if split && r.swimming() && r.alight() == 0.0 {
            return;
        }
    }
    panic!("both lit {both}, tail alone {split}, ended at {:?}", game.rover.pos);
}

#[test]
fn a_grass_takeoff_and_a_second_burst_before_touchdown() {
    let mut game = bolted(&[Slot::Tail]);
    for slot in tango_core::rover::parts::WINGS {
        game.items.push(Item::on_ground(ItemKind::GullWing, &game.world, 900., 900., 0.));
        game.fit_at(game.items.len() - 1, slot);
    }
    let ground = game.rover.pos.y;
    let drive = Controls { throttle: 1., ..IDLE };
    let power = Controls { jets: true, ..drive };
    let glide = Controls { jets: true, ..IDLE };
    run(&mut game, drive, 3.);
    run(&mut game, power, 2.5);
    let hot = game.rover.heat();
    assert!(game.rover.pos.y > ground + 1. && hot < 0.8);

    run(&mut game, glide, 1.5);
    assert!(game.rover.heat() < hot && game.rover.vel.y < 0.);
    run(&mut game, power, 2.);
    assert!(game.rover.vel.y > 1. && !game.rover.choked());
    run(&mut game, glide, 3.);
    run(&mut game, Controls { throttle: -1., ..glide }, 1.);
    run(&mut game, IDLE, 1.);
    assert!(game.rover.grounded_wheels() >= 2 && game.rover.up().y > 0.95);
    assert_eq!(game.rover.alight(), 0.);
}

#[test]
fn split_throttle_catches_a_turn_in_free_fall() {
    for steer in [-1., 1.] {
        let mut game = bench();
        game.rover.pos.y += 12.;
        let brake = Controls { handbrake: true, ..BURN };
        run(&mut game, Controls { steer, ..brake }, 0.45);
        let r = &game.rover;
        let (inside, outside) = if steer > 0. { (Slot::Right, Slot::Left) } else { (Slot::Left, Slot::Right) };
        assert!(r.jet(outside).heat > r.jet(inside).heat + 0.05);
        assert!(r.heading() * steer > 0.8 && -r.ang.y * steer > 3.);
        run(&mut game, brake, 0.15);
        assert!(game.rover.jet(inside).fire > game.rover.jet(outside).fire);
        run(&mut game, brake, 0.5);
        let r = &game.rover;
        assert_eq!(r.grounded_wheels(), 0);
        assert!((1.4..1.8).contains(&(r.heading() * steer)) && r.ang.y.abs() < 0.5);
    }
}
