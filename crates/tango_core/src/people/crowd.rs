// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A measuring tool: more people than live here yet, to find out what the
//! island can carry before anybody designs them. The extra ones share the
//! homes and rounds of those already here, a step or two to one side. They
//! are nobody in particular and never belong in a journey anyone keeps.

use super::{Plan, settle};
use crate::game::Game;
use glam::Vec2;

/// Make up the number to `n`, with everybody where this minute has them.
pub fn fill(game: &mut Game, n: usize) {
    let today = game.people.len();
    // Only one skipper can stand at the wheel, and only one driver sit at
    // the truck's: a second would run after it all day long.
    let ashore: Vec<_> = (0..today).filter(|&i| game.people[i].station.is_none() && !game.people[i].drives).collect();
    if ashore.is_empty() || n <= today {
        return;
    }
    for i in today..n {
        let mut p = game.people[ashore[(i - today) % ashore.len()]].clone();
        let a = i as f32 * 2.4;
        let radius = 1.0 + (i / today) as f32;
        p.keeps_bar = false;
        let mut day = std::mem::take(&mut p.day);
        for (_, plan) in &mut day {
            if let Plan::Round { spots, .. } = plan {
                for s in spots {
                    // An arbitrary offset can start a walker inside a building.
                    let options = (0..16).map(|k| s.at + Vec2::from_angle(a + k as f32 * 2.4) * radius);
                    s.at = options.into_iter().find(|&at| p.can_stand(&game.world, at)).unwrap_or(s.at);
                }
            }
        }
        p.day = day;
        game.people.push(p);
    }
    settle(&mut game.people, &game.errands, &game.world, game.clock);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_crowd_leaves_those_already_here_alone_and_has_one_skipper_and_one_driver() {
        let mut game = Game::new(42);
        let names: Vec<_> = game.people.iter().map(|p| p.name).collect();
        let jobs = |game: &Game| (game.people.iter().filter(|p| p.station.is_some()).count(), game.people.iter().filter(|p| p.drives).count());
        let before = jobs(&game);
        fill(&mut game, 3);
        assert_eq!(game.people.len(), names.len(), "nobody is ever sent away");
        fill(&mut game, 300);
        assert_eq!(game.people.len(), 300);
        assert!(game.people.iter().zip(&names).all(|(p, name)| p.name == *name));
        assert_eq!(jobs(&game), before);
        assert!(game.people.iter().all(|p| p.pos.is_finite()));
    }
}
