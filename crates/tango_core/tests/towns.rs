// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What every settlement has, and what only Stavewick has.

use tango_core::glam::Vec3Swizzles;
use tango_core::island::{SAW_REACH, Town};
use tango_core::people::{self, Act};
use tango_core::world::Look;

#[test]
fn every_settlement_has_houses_people_a_board_and_a_fire() {
    let game = crate::new_game();
    for (k, town) in Town::ALL.into_iter().enumerate() {
        assert_eq!(Town::numbered(k as u8), town);
        let stands = |look: Look| game.world.obstacles.iter().filter(|o| o.look == look && Town::at(o.centre.xz()) == town).count();
        assert!(stands(Look::House) >= 8, "{} has {} houses", town.name(), stands(Look::House));
        assert_eq!((stands(Look::JobBoard), stands(Look::Brazier)), (1, 1), "{}", town.name());
        let people = game.people.iter().filter(|p| Town::at(p.door) == town).count();
        assert!(people >= 10, "{people} live at {}", town.name());
    }
}

/// Both of them are at it for most of the morning, one at each end.
#[test]
fn the_long_saw_has_somebody_on_each_end() {
    let mut game = crate::new_game();
    let saw = game.world.obstacles.iter().find(|o| o.look == Look::Sawhorse).unwrap().clone();
    let mut both = 0;
    let hours = [8.5, 9.5, 10.5, 14.0, 15.0, 16.0];
    for hour in hours {
        game.clock = hour * 3600.0;
        game.sail();
        people::settle(&mut game.people, &game.errands, &game.world, game.clock);
        let ends: Vec<_> = game.people.iter().filter(|p| p.act() == Some(Act::Saw)).collect();
        for p in &ends {
            let off = saw.to_local(p.pos);
            assert!((off.x.abs() - SAW_REACH).abs() < 0.15 && off.z.abs() < 0.3, "{} is at {off} from the log", p.name);
        }
        if let [a, b] = ends[..] {
            assert!(saw.to_local(a.pos).x * saw.to_local(b.pos).x < 0.0, "both on one end");
            both += 1;
        } else {
            for p in game.people.iter().filter(|p| ["Torgny", "Una"].contains(&p.name)) {
                println!("{hour}: {} {:?} at {}", p.name, p.doing, p.at());
            }
        }
    }
    assert!(both >= 5, "sawing at {both} of {} hours", hours.len());
}
