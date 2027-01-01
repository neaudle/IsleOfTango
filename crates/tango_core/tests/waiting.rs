// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A rover left standing, while the island goes on round it.

use tango_core::game::Game;
use tango_core::game::wait::Call;
use tango_core::glam::{Vec2, Vec3};
use tango_core::rover::Controls;

fn run(game: &mut Game, seconds: f32, input: Controls) {
    for _ in 0..(seconds * 60.0) as usize {
        game.tick(&input, 1.0 / 60.0);
    }
}

fn parked() -> Game {
    let mut game = crate::new_game();
    run(&mut game, 4.0, Controls::default());
    assert!(game.rover.at_rest(), "it never settles");
    game
}

#[test]
fn a_parked_rover_stays_put_and_wakes_to_the_pedal() {
    let mut game = parked();
    let at = game.rover.pos;
    run(&mut game, 20.0, Controls::default());
    assert!(game.rover.at_rest() && game.rover.pos == at);
    run(&mut game, 1.5, Controls { throttle: 1.0, ..Default::default() });
    assert!(!game.rover.at_rest() && game.rover.speed() > 3.0, "{} m/s", game.rover.speed());
}

#[test]
fn a_push_or_being_picked_up_wakes_it() {
    let mut game = parked();
    let panel = game.rover.pos;
    game.rover.shove(panel, Vec3::X * 400.0);
    game.tick(&Controls::default(), 1.0 / 60.0);
    assert!(!game.rover.at_rest());

    let mut game = parked();
    game.rover.pos.y += 0.5;
    run(&mut game, 0.2, Controls::default());
    assert!(!game.rover.at_rest() && game.rover.vel.y < -0.5, "it hangs in the air");
}

#[test]
fn the_tide_wakes_whoever_parks_on_the_strand() {
    let mut game = crate::new_game();
    let strand = game.world.roads.iter().find(|r| r.name == tango_core::island::lamp::STRAND).unwrap();
    let low = strand.pts.iter().map(|p| Vec2::new(p.x, p.z)).min_by(|a, b| game.world.height(a.x, a.y).total_cmp(&game.world.height(b.x, b.y))).unwrap();
    // Half an island hour short of low water, with the sand bare.
    game.clock = tango_core::tide::high(0) - 0.55 * tango_core::tide::TURN;
    game.place_rover(low, 0.0);
    game.tick(&Controls::default(), 1.0 / 60.0);
    assert_eq!(game.call(), None, "{} m of water already", game.world.water_level(low.x, low.y) - game.rover.pos.y);
    let mut hours = 0.0;
    while game.call().is_none() {
        run(&mut game, 10.0, Controls::default());
        hours += 10.0 * 30.0 / 3600.0;
        assert!(hours < 5.0, "the tide never came");
    }
    assert_eq!(game.call(), Some(Call::Water));
    assert!(hours > 0.5 && !game.rover.swimming(), "there is time to drive off");
    // And the almanac had it coming.
    let ahead = game.ahead(game.clock + 3600.0);
    assert!(!ahead.strand && ahead.tide > game.world.tide());
}

#[test]
fn the_forecast_turns_over_at_the_selected_moment() {
    use tango_core::game::wait::Event::*;
    let mut game = crate::new_game();
    game.clock = tango_core::tide::high(-1);
    let mut after = game.clock;
    let mut events = Vec::new();
    while let Some(stop) = game.next_stop(after) {
        assert!(stop.clock > after && stop.clock <= game.clock + tango_core::game::DAY);
        after = stop.clock;
        let (before, now) = (game.ahead(after - 1.0), game.ahead(after));
        match stop.event {
            StrandDry => assert!(!before.strand && now.strand),
            LowWater => assert_eq!(now.tide, -tango_core::tide::RANGE),
            Sunrise => assert!(before.sun <= 0.0 && now.sun > 0.0),
            Sunset => assert!(before.sun > 0.0 && now.sun <= 0.0),
            GaleOver => assert!(before.gale > 0.0 && now.gale == 0.0),
        }
        events.push(stop.event);
        assert!(events.len() < 12);
    }
    assert_eq!(events, [StrandDry, LowWater, Sunset, GaleOver, StrandDry, LowWater, Sunrise]);
}
