// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Hagg End, over the sound.

use crate::new_game;
use tango_core::glam::Vec3Swizzles;
use tango_core::island::{moor, sound};
use tango_core::rover::Controls;
use tango_core::world::Look;

#[test]
fn every_house_has_a_stack_and_somebody_in_it() {
    let game = new_game();
    let stacks: Vec<_> = game.world.obstacles.iter().filter(|o| o.look == Look::Woodpile && o.centre.z > sound::SHORE).collect();
    let houses: std::collections::BTreeSet<usize> = game.people.iter().filter(|p| p.door.y > sound::SHORE).map(|p| p.house.unwrap()).collect();
    assert_eq!((stacks.len(), houses.len()), (6, 6));
    for h in houses {
        let at = game.world.obstacles[h].centre.xz();
        assert!(!game.house_name(h).is_empty() && stacks.iter().any(|s| s.centre.xz().distance(at) < 8.0), "{}", game.house_name(h));
    }
}

/// Two days on their own, with weather: nobody tries to walk to Tango.
#[test]
fn they_keep_to_themselves() {
    let mut game = new_game();
    for n in 0..36 * 60 * 20 {
        game.tick(&Controls::default(), 0.05);
        if n % 1200 != 0 {
            continue;
        }
        for p in game.people.iter() {
            assert!(moor::same_shore(p.at(), p.door), "{} has got to {}", p.name, p.at());
            assert!(p.drawn.is_none_or(|d| moor::same_shore(d.at, p.door)), "{} is off to {:?}", p.name, p.drawn);
        }
    }
}
