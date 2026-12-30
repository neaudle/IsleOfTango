// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! An evening at the Slack Tide: people walk to it, find a place each, hear
//! a story or two and are all home in bed by midnight.

use tango_core::game::{DAY, Game};
use tango_core::glam::Vec2;
use tango_core::people::{self, taproom};
use tango_core::rover::Controls;

#[test]
fn it_fills_up_after_the_fire_and_empties_before_midnight() {
    let mut game = crate::new_game();
    let house = taproom::find(&game.world).expect("Saltgrass has a pub");
    game.clock = 2.0 * DAY + 19.7 * 3600.0;
    crate::mend_the_dish(&mut game);
    people::settle(&mut game.people, &game.errands, &game.world, game.clock);
    game.place_rover(Vec2::new(2300.0, 2500.0), 0.0);
    assert!(!game.people.iter().any(|p| p.out_for_the_evening()), "nobody before their time");
    let mut went_home = 0;
    let (mut most, mut stories, mut telling, mut walked_in, mut closest) = (0, 0, false, 0, f32::MAX);
    while game.clock < 2.0 * DAY + 23.75 * 3600.0 {
        let before: Vec<bool> = game.people.iter().map(|p| p.out_for_the_evening()).collect();
        game.tick(&Controls::default(), 1.0 / 60.0);
        let inside: Vec<_> = game.people.iter().filter(|p| p.out_for_the_evening()).collect();
        for (p, was) in game.people.iter().zip(before) {
            if p.out_for_the_evening() && !was {
                walked_in += 1;
                assert_eq!(p.under(), Some(house));
            }
            if was && !p.out_for_the_evening() {
                let near = game.people.iter().filter(|q| q.name != p.name && q.outdoors()).map(|q| q.pos.distance(p.pos)).fold(f32::MAX, f32::min);
                assert!(near > 0.7, "{} comes out into somebody {near} m away", p.name);
                went_home += 1;
            }
        }
        most = most.max(inside.len());
        let settled: Vec<_> = inside.iter().filter(|p| p.act().is_some()).collect();
        for (k, a) in settled.iter().enumerate() {
            for b in &settled[..k] {
                closest = closest.min(a.pos.distance(b.pos));
            }
        }
        let now = game.people.iter().any(|p| p.telling());
        stories += (now && !telling) as usize;
        telling = now;
    }
    assert!(walked_in >= 10 && most >= 10, "a good crowd: {walked_in} came, {most} at once");
    assert!(closest > 0.45, "a place each: two were {closest} m apart");
    assert!(stories >= 3, "somebody gets up every so often: {stories}");
    assert_eq!(went_home, walked_in, "everybody who came in goes home");
    let late: Vec<_> = game.people.iter().filter(|p| p.out_for_the_evening() || (p.outdoors() && p.station.is_none())).map(|p| (p.name, p.at())).collect();
    assert!(late.is_empty(), "everybody is home by a quarter to twelve: {late:?}");
}

#[test]
fn a_save_from_the_middle_of_the_evening_puts_everybody_back_in_their_seats() {
    let mut game = crate::new_game();
    game.clock = 2.0 * DAY + 21.5 * 3600.0;
    people::settle(&mut game.people, &game.errands, &game.world, game.clock);
    let count = |game: &Game| game.people.iter().filter(|p| p.out_for_the_evening()).count();
    let was = count(&game);
    let mut back = crate::new_game();
    back.load(&game.save()).expect("it loads");
    assert_eq!(count(&back), was);
    assert!(was >= 10);
}
