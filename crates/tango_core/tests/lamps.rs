// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Street lamps (`lamps.rs`), and what people do by them.

use crate::new_game;
use tango_core::game::Game;
use tango_core::people::Act;
use tango_core::rover::Controls;
use tango_core::weather::Sky;
use tango_core::world::Look;

/// A new island a couple of seconds into this hour of a fair day.
fn at(hour: f64) -> Game {
    let mut game = new_game();
    game.clock = 5.0 * 86_400.0 + hour * 3600.0;
    game.force_sky(Some(Sky::FAIR));
    game.gather();
    for _ in 0..120 {
        game.tick(&Controls::default(), 1.0 / 60.0);
    }
    game
}

#[test]
fn every_street_lamp_burns_at_night_and_none_by_day() {
    let night = at(23.0);
    let poles = night.world.obstacles.iter().filter(|o| o.look == Look::StreetLamp).count();
    assert!(poles > 0);
    assert_eq!((night.lamplight.len(), at(12.0).lamplight.len()), (poles, 0));
}

#[test]
fn the_lamps_by_the_green_keep_the_football_going_after_dark() {
    let playing = |hour: f64| at(hour).people.iter().filter(|p| p.drawn.is_some_and(|s| s.act == Act::Football)).count();
    assert!(playing(12.0) >= 2 && playing(20.7) >= 2);
    assert_eq!(playing(22.0), 0);
}
