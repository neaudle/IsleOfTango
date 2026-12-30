// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! People take turns (`people/pace.rs`): somebody with no rover near them
//! lives several physics steps at once. Nobody watching should be able to
//! tell, and anybody a rover reaches has to be there for every step of it.

use tango_core::game::Game;
use tango_core::glam::{Vec2, Vec3Swizzles};
use tango_core::people::Doing;
use tango_core::rover::Controls;

/// Late morning, with the rover out of everybody's way.
fn island() -> Game {
    let mut game = crate::new_game();
    game.place_rover(Vec2::new(2300.0, 2500.0), 0.0);
    game.clock = 5.0 * 86_400.0 + 9.4 * 3600.0;
    game.gather();
    game
}

/// Frames of a 144 Hz display, each a little early or late.
fn frame(i: usize) -> f32 {
    (1.0 + 0.08 * ((i * 37 % 11) as f32 / 5.0 - 1.0)) / 144.0
}

#[test]
fn a_walk_is_drawn_evenly_though_it_is_lived_a_few_steps_at_a_time() {
    let mut game = island();
    let still = Controls::default();
    let n = game.people.len();
    let (mut frames, mut idle, mut uneven, mut worst) = (0, 0, 0, 0.0f32);
    let mut last: Vec<_> = game.people.iter().map(|p| game.shown_person(p)).collect();
    let mut steady = vec![0; n];
    for i in 0..144 * 25 {
        let dt = frame(i);
        let raw: Vec<(Vec2, f32)> = game.people.iter().map(|p| (p.at(), p.speed)).collect();
        game.tick(&still, dt);
        for (k, p) in game.people.iter().enumerate() {
            let now = game.shown_person(p);
            let gone = now.pos.xz().distance(last[k].pos.xz());
            let turned = (now.heading - last[k].heading).abs();
            last[k] = now;
            // Well into their stride, in a straight line, with nobody to step round.
            let striding = p.doing == Doing::Walking && p.talk.is_none() && p.speed > 1.0 && turned < 2e-3 && (p.speed - raw[k].1).abs() < 0.01;
            steady[k] = if striding { steady[k] + 1 } else { 0 };
            if steady[k] > 12 {
                frames += 1;
                idle += (p.at() == raw[k].0) as u32;
                let off = (gone - p.speed * dt).abs();
                uneven += (off > 0.12 * p.speed * dt) as u32;
                worst = worst.max(off);
            }
        }
    }
    assert!(frames > 500, "only {frames} frames of anybody walking");
    assert!(idle * 2 > frames, "they had a turn on nearly every frame: {idle} of {frames} without");
    // Brushing by the corner of something puts them a hair to one side.
    assert!(uneven * 50 < frames, "{uneven} of {frames} frames cover uneven ground");
    assert!(worst < 0.015, "drawn {worst} m out of place in one frame");
}

/// Whoever the rover is up against has to feel every step of it.
#[test]
fn a_rover_beside_them_has_their_whole_attention() {
    let mut game = island();
    // Not on the doorstep: there has to be room for a rover next to them.
    let clear = |game: &Game, at: Vec2| game.world.obstacles.iter().all(|o| o.centre.xz().distance(at) > o.half.xz().length() + 5.0);
    let off = |game: &Game| game.people.iter().position(|p| clear(game, p.at()) && p.doing == Doing::Walking && p.talk.is_none() && p.speed > 1.0 && p.way().first().is_some_and(|w| w.distance(p.at()) > 4.0));
    let who = (0..60 * 60)
        .find_map(|_| {
            game.tick(&Controls::default(), 1.0 / 60.0);
            off(&game)
        })
        .expect("somebody on their way somewhere");
    let turns = |game: &mut Game| {
        (0..48)
            .filter(|_| {
                let was = game.people[who].stride;
                game.tick(&Controls::default(), 1.0 / 240.0);
                game.people[who].stride != was
            })
            .count()
    };
    let alone = turns(&mut game);
    assert!((4..=8).contains(&alone), "{alone} turns in 48 steps with nobody near");
    let p = &game.people[who];
    let beside = p.at() + Vec2::new(-p.heading.cos(), -p.heading.sin()) * 2.4;
    game.place_rover(beside, p.heading);
    let near = turns(&mut game);
    assert!(near > 40, "{near} turns in 48 steps beside the rover");
}
