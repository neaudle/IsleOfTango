// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Waiting is living through it, only quicker: the same things happen to the
//! same people, and nothing happens to the rover that would not have.

use std::f32::consts::FRAC_PI_2;
use tango_core::game::{DAY, Game};
use tango_core::glam::{Vec2, Vec3Swizzles};
use tango_core::rover::Controls;
use tango_core::{island, tide};

const IDLE: Controls = Controls { throttle: 0.0, steer: 0.0, handbrake: false, reach: 0.0, wrist: 0.0 };

fn at(place: Vec2, hour: f64) -> Game {
    let mut game = Game::in_world(crate::shared_island(), place, island::START_HEADING);
    game.clock = 4.0 * DAY + hour * 3600.0;
    game.sail();
    game.look_up();
    for _ in 0..180 {
        game.tick(&IDLE, 1.0 / 60.0);
    }
    game
}

fn wait_until(game: &mut Game, clock: f64) {
    while game.clock + tango_core::game::waiting::TURN < clock {
        game.wait_turn();
    }
    game.wait_out(clock);
}

#[test]
fn half_an_hour_waited_is_half_an_hour_lived() {
    let (mut lived, mut waited) = (at(island::START, 9.0), at(island::START, 9.0));
    let until = lived.clock + 1800.0;
    while lived.clock < until - 0.06 {
        lived.tick(&IDLE, 1.0 / 60.0);
    }
    wait_until(&mut waited, until);
    assert!((lived.clock - waited.clock).abs() < 0.6, "{} {}", lived.clock, waited.clock);
    let slid = lived.rover.pos.distance(waited.rover.pos);
    assert!(slid < 0.02, "the rover is {slid} m from where it would be");
    let (a, b) = (lived.rover.battery_wh, waited.rover.battery_wh);
    assert!((a - b).abs() < 0.3, "{a} Wh lived, {b} Wh waited");
    // Meetings on the road fall out differently, but the day is the same day.
    let same = lived.people.iter().zip(&waited.people).filter(|(p, q)| p.outdoors() == q.outdoors() && p.at().distance(q.at()) < 12.0).count();
    let all = lived.people.len();
    assert!(same * 10 >= all * 8, "{same} of {all} are where they would have been");
}

#[test]
fn waiting_for_a_crossing_comes_ashore_with_the_boat() {
    let mut game = at(island::START, 6.4);
    let world = game.world.clone();
    let deck = world.deck.as_ref().unwrap();
    game.place_rover(deck.centre(), FRAC_PI_2);
    for _ in 0..90 {
        game.tick(&IDLE, 1.0 / 60.0);
    }
    let stood = deck.local(game.rover.pos.xz());
    let (due, landing) = game.ferry_due().unwrap();
    assert!(landing && (due - game.clock) < 70.0 * 60.0);
    wait_until(&mut game, due);
    assert_eq!(game.ferry.berth, Some(true));
    assert!(game.ferry.ramps[1] < 0.05, "the ramp is down: {:?}", game.ferry.ramps);
    assert!(game.on_ferry() && game.parked());
    let moved = deck.local(game.rover.pos.xz()).distance(stood);
    assert!(moved < 0.05, "it went {moved} m about the deck");
}

#[test]
fn the_tide_still_comes_in_on_whoever_waits_below_it() {
    let world = crate::shared_island();
    // Dead low water, and firm level sand that will be well under by the next high.
    let k = 2;
    let low = (tide::high(k) + tide::high(k + 1)) * 0.5;
    let (ebb, flood) = (tide::level(low), tide::level(tide::high(k + 1)));
    assert!(flood - ebb > 1.0, "{ebb} to {flood}");
    let spot = (0..400 * 400)
        .map(|i| Vec2::new((i % 400) as f32, (i / 400) as f32) * 10.0)
        .find(|p| {
            let h = |q: Vec2| world.land_height(q.x, q.y);
            (ebb + 0.25..flood - 0.75).contains(&h(*p)) && [Vec2::X, Vec2::Y, -Vec2::X, -Vec2::Y].iter().all(|d| (h(*p + *d) - h(*p)).abs() < 0.08)
        })
        .expect("a beach that dries");
    let mut game = at(island::START, 12.0);
    game.clock = low;
    game.sail();
    game.place_rover(spot, 0.0);
    for _ in 0..180 {
        game.tick(&IDLE, 1.0 / 60.0);
    }
    assert!(game.parked() && !game.rover.flooded, "it starts on dry sand");
    let until = tide::high(k + 1);
    while game.clock < until && !game.rover.flooded {
        game.wait_turn();
    }
    assert!(game.rover.flooded, "the water came up round it");
}

#[test]
fn a_rover_that_is_moving_is_not_waited_for() {
    let mut game = at(island::START, 9.0);
    let go = Controls { throttle: 1.0, ..IDLE };
    for _ in 0..60 {
        game.tick(&go, 1.0 / 60.0);
    }
    let (from, speed) = (game.rover.pos, game.rover.vel.length());
    assert!(speed > 1.0);
    game.wait_turn();
    let rolled = game.rover.pos.distance(from);
    assert!(rolled > 0.5 * speed / 30.0, "it rolls to a stop by the ordinary rules: {rolled} m");
}
