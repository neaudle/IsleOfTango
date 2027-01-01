// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Spring legs (`rover/legs.rs`).

use std::sync::Arc;
use tango_core::cargo::{Item, ItemKind};
use tango_core::game::Game;
use tango_core::glam::Vec2;
use tango_core::rover::Controls;
use tango_core::rover::parts::Slot;
use tango_core::world::{Surface, World};

const TICK: f32 = 1.0 / 60.0;
const PAIR: [Slot; 2] = [Slot::Left, Slot::Right];

fn bolted(slots: &[Slot], kit: &[ItemKind]) -> Game {
    let mut game = Game::in_world(Arc::new(World::bench(Surface::Grass, 0.0, 0.0)), Vec2::splat(1000.0), 0.0);
    for &kind in kit {
        for _ in 0..if kind.is_wheel() { 4 } else { 1 } {
            game.items.push(Item::on_ground(kind, &game.world, 900.0, 900.0, 0.0));
            game.fit(game.items.len() - 1);
        }
    }
    for &slot in slots {
        game.items.push(Item::on_ground(ItemKind::SpringLeg, &game.world, 900.0, 900.0, 0.0));
        game.fit_at(game.items.len() - 1, slot);
    }
    drive(&mut game, 0.0, false, 3.0);
    game
}

fn drive(game: &mut Game, throttle: f32, legs: bool, seconds: f32) {
    for _ in 0..(seconds / TICK) as usize {
        game.tick(&Controls { throttle, legs, ..Default::default() }, TICK);
    }
}

/// What came of one: how much higher it got, how far over it went, and how it ended up.
#[derive(Debug)]
struct Went {
    high: f32,
    /// Turned about its own long axis and across it, radians.
    rolled: f32,
    pitched: f32,
    up: f32,
}

fn leap(game: &mut Game, held: f32, throttle: f32) -> Went {
    drive(game, throttle, true, held);
    let from = game.rover.pos;
    let mut went = Went { high: 0.0, rolled: 0.0, pitched: 0.0, up: 0.0 };
    for n in 0..360 {
        // Off the pedal by the time it comes down.
        drive(game, if n < 40 { throttle } else { 0.0 }, false, TICK * 1.01);
        let r = &game.rover;
        went.high = went.high.max(r.pos.y - from.y);
        let about = r.rot.inverse() * r.ang * TICK;
        went.rolled += about.z;
        went.pitched += about.x;
    }
    went.up = game.rover.up().y;
    went
}

#[test]
fn a_pair_leaps_as_high_as_it_was_wound_and_lands_on_its_wheels() {
    let mut game = bolted(&PAIR, &[]);
    assert!(game.rover.at_rest());
    let (tap, tight) = (leap(&mut game, 0.07, 0.0), leap(&mut game, 1.0, 0.0));
    assert!((0.03..0.5).contains(&tap.high), "{tap:?}");
    assert!((1.0..2.2).contains(&tight.high), "{tight:?}");
    assert!(tight.up > 0.99 && tight.rolled.abs() < 0.1 && tight.pitched.abs() < 0.5, "{tight:?}");
    assert!(game.rover.at_rest(), "and it goes back to sleep after");
}

/// Nobody wrote down what one on each place does. It is only where it shoves.
#[test]
fn where_a_leg_is_bolted_is_what_it_does() {
    let [left, right, tail] = [Slot::Left, Slot::Right, Slot::Tail].map(|slot| leap(&mut bolted(&[slot], &[]), 1.0, 0.0));
    assert!(left.rolled < -1.0 && right.rolled > 1.0, "{left:?} {right:?}");
    assert!(tail.pitched < -1.0 && tail.rolled.abs() < 1.0, "over its own nose: {tail:?}");
    // All three go right round, but only wound tight. Half a flip ends on the roof.
    let [half, whole] = [0.3, 1.0].map(|held| leap(&mut bolted(&[Slot::Left, Slot::Right, Slot::Tail], &[]), held, 0.0));
    assert!(half.up < -0.9 && half.pitched < -2.5, "{half:?}");
    assert!(whole.up > 0.9 && whole.pitched < -5.5, "{whole:?}");
}

#[test]
fn a_running_leap_comes_down_on_its_wheels_whatever_else_is_on() {
    use ItemKind::*;
    for kit in [&[][..], &[RallyMotor], &[BushWheel], &[LadderFrame], &[Clockwork]] {
        let mut game = bolted(&PAIR, kit);
        drive(&mut game, 1.0, false, 2.2);
        let went = leap(&mut game, 0.7, 1.0);
        assert!(went.high > 0.6 && went.up > 0.95 && went.pitched.abs() < 1.0, "{kit:?} {went:?}");
    }
}

#[test]
fn a_foot_in_the_air_does_nothing() {
    let falls = |legs: bool| {
        let mut game = bolted(&PAIR, &[]);
        game.rover.pos.y += 9.0;
        drive(&mut game, 0.0, legs, 0.4);
        drive(&mut game, 0.0, false, 0.6);
        assert_eq!(game.rover.grounded_wheels(), 0);
        game.rover.pos.y
    };
    assert!((falls(true) - falls(false)).abs() < 1e-3);
}

#[test]
fn a_fresh_press_in_the_air_turns_the_rover_and_the_other_pedal_catches_it() {
    let jump = |kit: &[ItemKind], pedal: f32, catch: bool| {
        let mut g = bolted(&PAIR, kit);
        drive(&mut g, 0., true, 0.8);
        drive(&mut g, 0., false, 0.2);
        assert_eq!(g.rover.grounded_wheels(), 0);
        drive(&mut g, pedal, false, 0.12);
        drive(&mut g, if catch { -pedal } else { 0. }, false, 0.07);
        drive(&mut g, 0., false, 0.22);
        let r = &g.rover;
        assert_eq!(r.grounded_wheels(), 0);
        (r.forward().y, r.ang.x)
    };
    let up = jump(&[], 1., false);
    let down = jump(&[], -1., false);
    let caught = jump(&[], 1., true);
    let long = jump(&[ItemKind::LadderFrame], 1., false);
    assert!(up.0 > 0.25 && down.0 < -0.2, "{up:?} {down:?}");
    assert!(caught.1.abs() < up.1 * 0.35 && caught.0 < up.0, "{caught:?} {up:?}");
    assert!(long.1 < up.1 * 0.6, "{long:?} {up:?}");
}

#[test]
fn wind_again_on_the_way_up_and_release_on_the_way_down() {
    let rebound = |throttle, release| {
        let mut g = bolted(&PAIR, &[]);
        drive(&mut g, throttle, false, 1.8);
        drive(&mut g, throttle, true, 0.8);
        let y = g.rover.pos.y;
        let mut peak = 0.0_f32;
        let mut cue = None;
        for n in 0..110 {
            g.tick(&Controls { throttle, legs: (10..release).contains(&n), ..Default::default() }, TICK);
            let r = &g.rover;
            if r.bounce_in_reach(&g.world) {
                cue.get_or_insert(n);
            }
            if n > 70 {
                peak = peak.max(r.pos.y - y);
            }
        }
        assert!(g.rover.up().y > 0.95);
        (peak, cue)
    };
    let early = rebound(1.0, 35);
    assert!(early.0 < 0.2 && early.1.is_none(), "{early:?}");
    for throttle in [0.0, 1.0] {
        let (peak, cue) = rebound(throttle, 55);
        assert!(peak > 1.5 && cue.is_some_and(|n| n <= 45), "{peak} {cue:?}");
    }
}
