// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Every check on the game core, as one program. They run side by side and
//! share one landscape per seed. Run one file's worth with `cargo test tides::`.

#[path = "../../test_island.rs"]
mod test_island;
use test_island::{new_game, shared_island};
use tango_core::{game::Game, glam::Vec2, rover::Controls, weather::Sky};

fn run(game: &mut Game, input: Controls, seconds: f32) {
    for _ in 0..(seconds * 60.0) as usize {
        game.tick(&input, 1.0 / 60.0);
    }
}

fn drive(game: &mut Game, throttle: f32, seconds: f32) {
    run(game, Controls { throttle, ..Default::default() }, seconds);
}

fn wait(game: &mut Game, seconds: f32) {
    run(game, Controls::default(), seconds);
}

fn wait_20hz(game: &mut Game, seconds: f32) {
    for _ in 0..(seconds * 20.0) as usize {
        game.tick(&Controls::default(), 0.05);
    }
}

/// Check before each group of ticks, excluding the timeout itself.
fn poll_20hz(game: &mut Game, seconds: f32, checks_per_second: f32, mut done: impl FnMut(&Game) -> bool) -> bool {
    for _ in 0..(seconds * checks_per_second) as usize {
        if done(game) {
            return true;
        }
        wait_20hz(game, 1.0 / checks_per_second);
    }
    false
}

/// Fair weather on day four, with the rover out of the way.
fn at_hour(hour: f64) -> Game {
    let mut game = new_game();
    game.place_rover(Vec2::new(2300.0, 2300.0), 0.0);
    game.force_sky(Some(Sky::FAIR));
    game.clock = (3.0 * 24.0 + hour) * 3600.0;
    game.gather();
    game.look_up();
    game
}

test_modules::discover!();

/// Generate only the seeds a check visits. Each copy has its own water,
/// tracks and construction state, just like a fresh game.
fn islands() -> impl Iterator<Item = tango_core::world::World> {
    use std::sync::OnceLock;
    use tango_core::world::World;
    static SECOND: OnceLock<World> = OnceLock::new();
    static THIRD: OnceLock<World> = OnceLock::new();
    std::iter::once_with(test_island::new_world).chain(
        [(7, &SECOND), (1234, &THIRD)].into_iter()
            .map(|(seed, land)| land.get_or_init(|| World::new(seed)).apart())
    )
}

#[test]
fn a_second_game_shares_the_land_but_has_its_own_water_and_tracks() {
    let first = test_island::new_world();
    let view = first.clone();
    let at = Vec2::new(2585.0, 2275.0);
    first.set_tide(-0.7);
    first.marks.stroke(at, at + Vec2::Y, 0.12, 0.3, 1.0);
    let second = first.apart();
    assert!(std::ptr::eq(&*first, &*second));
    assert_eq!(view.tide(), -0.7);
    assert!(view.marks.at(at.x, at.y) > 0.0);
    assert_eq!(second.tide(), 0.0);
    assert_eq!(second.marks.at(at.x, at.y), 0.0);
}

/// The short way of asking what is underfoot is the same ground: on a road,
/// a porch and the sands as on the open hill.
#[test]
fn a_wheel_feels_the_ground_that_is_there() {
    let world = shared_island();
    let around = |at: tango_core::glam::Vec2| (0..400).map(move |k| at + tango_core::glam::Vec2::new((k % 20) as f32, (k / 20) as f32) * 1.7 - 16.0);
    let places = world.places.iter().map(|p| p.pos).chain(world.plots.all.iter().take(20).map(|p| p.centre));
    for p in places.flat_map(around) {
        let g = world.ground(p.x, p.y);
        assert_eq!(world.footing(p.x, p.y), (g.hard, g.surface, g.worn), "at {p}");
    }
}
