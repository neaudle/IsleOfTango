// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Everybody takes up room: neighbours go by one another without breaking
//! step, go round whoever is stood there, and run into each other for real.

use std::sync::Arc;
use tango_core::game::Game;
use tango_core::glam::{Vec2, Vec3};
use tango_core::people::{Act, Doing, Spot, heading_to};
use tango_core::world::{Surface, World};
use tango_core::island;

const MIDDLE: Vec2 = Vec2::new(1000.0, 1000.0);

/// These people on open grass, each walking from one place to another.
fn field(walks: &[(&str, Vec2, Vec2)]) -> Game {
    let world = Arc::new(World::bench(Surface::Grass, 0.0, 0.0));
    let mut game = Game::in_world(world, MIDDLE + Vec2::new(300.0, 0.0), 0.0);
    let everybody = island::people(&crate::shared_island());
    for &(name, from, to) in walks {
        let mut p = everybody.iter().find(|p| p.name == name).unwrap().clone();
        let (from, to) = (MIDDLE + from, MIDDLE + to);
        (p.house, p.door) = (None, from + Vec2::new(0.0, 60.0));
        p.pos = Vec3::new(from.x, game.world.height(from.x, from.y), from.y);
        p.heading = heading_to((to - from).normalize_or(Vec2::X));
        p.doing = Doing::Walking;
        p.drawn = Some(Spot { at: to, face: p.heading, act: Act::Stand });
        game.people.push(p);
    }
    game
}

/// Run until everybody is where they were going. How near the first two came,
/// as a share of the room they take up, and the slowest either went between
/// getting going and getting there.
fn meet(game: &mut Game, seconds: f32) -> (f32, f32) {
    let (mut near, mut slow) = (f32::MAX, f32::MAX);
    for step in 0..(seconds * 60.0) as usize {
        game.tick(&Default::default(), 1.0 / 60.0);
        let (a, b) = (&game.people[0], &game.people[1]);
        near = near.min(a.at().distance(b.at()) / (a.girth() + b.girth()));
        for p in [a, b].into_iter().filter(|p| step > 90 && p.doing == Doing::Walking && p.at().distance(p.drawn.unwrap().at) > 1.0) {
            slow = slow.min(p.speed / (0.66 * p.build.height));
        }
    }
    (near, slow)
}

fn arrived(game: &Game) -> bool {
    game.people.iter().all(|p| p.doing == Doing::At(Act::Stand))
}

#[test]
fn two_who_meet_go_by_on_the_right_without_breaking_step() {
    for aside in [0.0, 0.05, -0.05, 0.3, -0.3] {
        let (west, east) = (Vec2::new(-7.0, 0.0), Vec2::new(7.0, aside));
        let mut game = field(&[("Maro", west, east), ("Tove", east, west)]);
        let (near, slow) = meet(&mut game, 18.0);
        assert!(near > 0.95, "{aside}: they came within {near:.2} of the room they take up");
        assert!(slow > 0.75, "{aside}: one of them slowed to {slow:.2} of a walk");
        assert!(arrived(&game), "{aside}: {:?}", game.people.iter().map(|p| (p.doing, p.at() - MIDDLE)).collect::<Vec<_>>());
    }
}

#[test]
fn whoever_is_stood_still_is_gone_round_and_not_moved() {
    let mut game = field(&[("Maro", Vec2::ZERO, Vec2::ZERO), ("Tove", Vec2::new(-7.0, 0.0), Vec2::new(7.0, 0.0))]);
    let (near, slow) = meet(&mut game, 18.0);
    assert!(near > 0.95 && slow > 0.7, "within {near:.2}, at {slow:.2} of a walk");
    assert!(arrived(&game));
    assert!(game.people[0].at().distance(MIDDLE) < 0.2, "he was moved");
}

#[test]
fn nobody_is_kept_from_where_they_are_going_for_good() {
    // Three stood shoulder to shoulder on the very spot she is making for.
    let row = |x: f32| (Vec2::new(x, 0.0), Vec2::new(x, 0.0));
    let [a, b, c] = [row(-0.5), row(0.0), row(0.5)];
    let mut game = field(&[("Maro", b.0, b.1), ("Tove", Vec2::new(0.0, -6.0), Vec2::ZERO), ("Bram", a.0, a.1), ("Hesper", c.0, c.1)]);
    meet(&mut game, 30.0);
    assert_eq!(game.people[1].doing, Doing::At(Act::Stand), "left standing at {}", game.people[1].at() - MIDDLE);
}
