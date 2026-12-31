// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A yawn goes from one to the next for as long as there is somebody to see it.

use std::sync::Arc;
use tango_core::game::Game;
use tango_core::glam::{Vec2, Vec3};
use tango_core::island;
use tango_core::people::{Act, Doing, Spot};
use tango_core::world::{Surface, World};

const HERE: Vec2 = Vec2::new(1000.0, 1000.0);

/// A row of people four metres apart, all facing the way of the first, and
/// the rover `off` from them. Each can see two of the others.
fn row(off: Vec2) -> Game {
    let mut game = Game::in_world(Arc::new(World::bench(Surface::Asphalt, 0.0, 0.0)), HERE + off, 0.0);
    // The middle of the day: hardly anybody would by themselves.
    game.clock = 12.0 * 3600.0;
    for (n, p) in island::people(&crate::shared_island()).iter().filter(|p| !p.young).take(8).enumerate() {
        let mut p = p.clone();
        let at = HERE + Vec2::new(0.0, 4.0 * n as f32);
        p.door = at + Vec2::new(60.0, 0.0);
        p.drawn = Some(Spot { at, face: 0.0, act: Act::Stand });
        p.pos = Vec3::new(at.x, game.world.height(at.x, at.y), at.y);
        p.heading = 0.0;
        p.doing = Doing::Walking;
        game.people.push(p);
    }
    for _ in 0..60 {
        game.tick(&Default::default(), 1.0 / 60.0);
    }
    game
}

/// Who yawned within this many seconds of the first of them doing it, and when.
fn spread(game: &mut Game, first: usize, within: u32) -> Vec<(usize, f32)> {
    assert!(game.people[first].yawn());
    let mut seen: Vec<(usize, f32)> = Vec::new();
    for step in 0..within * 60 {
        game.tick(&Default::default(), 1.0 / 60.0);
        for (i, p) in game.people.iter().enumerate() {
            if p.yawning().is_some() && !seen.iter().any(|s| s.0 == i) {
                seen.push((i, step as f32 / 60.0));
            }
        }
    }
    seen
}

#[test]
fn a_yawn_goes_down_the_row_and_dies_out() {
    let mut game = row(Vec2::new(300.0, 0.0));
    let caught = spread(&mut game, 0, 30);
    assert!(caught.len() >= 3, "{caught:?}");
    // One after another and not all at once.
    assert!(caught[1].1 > 1.0 && caught.last().unwrap().1 > caught[1].1 + 1.0, "{caught:?}");
    assert!(game.people.iter().all(|p| p.yawning().is_none()), "still at it");
}

#[test]
fn nobody_catches_one_behind_their_back() {
    let mut game = row(Vec2::new(300.0, 0.0));
    let caught = spread(&mut game, 7, 8);
    assert!(caught.iter().all(|&(i, _)| i == 7), "{caught:?}");
}

#[test]
fn chompy_catches_it_and_a_wave_puts_a_stop_to_it() {
    let mut game = row(Vec2::new(3.0, -2.0));
    assert!(game.people[0].yawn());
    let (mut yawned, mut wide) = (false, 0.0f32);
    for _ in 0..6 * 60 {
        game.tick(&Default::default(), 1.0 / 60.0);
        if game.arm.chompy.yawn.is_some() {
            yawned = true;
            wide = wide.max(game.arm.gap);
        }
    }
    assert!(yawned && wide > 0.15, "{yawned} {wide}");
    assert!(game.people[0].yawn());
    game.people[0].wave = 1.0;
    for _ in 0..3 {
        game.tick(&Default::default(), 1.0 / 60.0);
    }
    assert!(game.people[0].yawning().is_none());
}
