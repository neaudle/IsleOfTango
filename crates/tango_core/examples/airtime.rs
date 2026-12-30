// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What Cinema Tango shows when left to itself: `airtime 4` watches four
//! real minutes from every other hour of a day, and says how the time went.

use std::collections::BTreeMap;
use tango_core::cinema::{Director, Framing, Scene, Subject};
use tango_core::game::{DAY, Game};
use tango_core::glam::Vec2;
use tango_core::people;
use tango_core::rover::Controls;

type Tally = BTreeMap<String, usize>;

fn main() {
    let minutes: f32 = std::env::args().nth(1).and_then(|a| a.parse().ok()).unwrap_or(4.0);
    let mut all = Tally::new();
    let hours: Vec<_> = (5..25).step_by(2).map(|hour| (hour, std::thread::spawn(move || watch(hour, minutes)))).collect();
    for (hour, watched) in hours {
        let (subjects, here) = watched.join().unwrap();
        println!("{:02}:00  {subjects:2} subjects  {}", hour % 24, shares(&here));
        for (what, n) in here {
            *all.entry(what).or_default() += n;
        }
    }
    println!("all day  {}", shares(&all));
}

/// How many subjects it showed from that hour on, and for how many frames each sort.
fn watch(hour: u32, minutes: f32) -> (usize, Tally) {
    let mut game = Game::new(42);
    game.clock = 2.0 * DAY + hour as f64 * 3600.0;
    people::settle(&mut game.people, &game.errands, &game.world, game.clock);
    // Out of the way, so nobody is waving at it.
    game.place_rover(Vec2::new(2300.0, 2500.0), 0.0);
    let mut cinema = Director::new(&game);
    let (mut here, mut subjects) = (Tally::new(), Vec::new());
    for _ in 0..(minutes * 60.0 * 30.0) as usize {
        game.tick(&Controls::default(), 1.0 / 30.0);
        cinema.step(&game, 1.0 / 30.0);
        let Some(s) = &cinema.now else { continue };
        if !subjects.contains(&s.subject) {
            subjects.push(s.subject);
        }
        let what = match (s.scene, s.subject) {
            (Scene::Room, Subject::Person(i)) => {
                let place = if game.people[i].out_for_the_evening() { "pub" } else { "home" };
                format!("{place}{}", if cinema.framing() == Some(Framing::Wide) { ", from outside" } else { "" })
            }
            (Scene::Vista, _) => "scenery".into(),
            (_, Subject::Person(_)) => "people outdoors".into(),
            (_, other) => format!("{other:?}"),
        };
        *here.entry(what).or_default() += 1;
    }
    (subjects.len(), here)
}

fn shares(of: &Tally) -> String {
    let sum = of.values().sum::<usize>().max(1);
    let mut list: Vec<_> = of.iter().collect();
    list.sort_by_key(|(_, n)| std::cmp::Reverse(**n));
    list.into_iter().map(|(what, n)| format!("{what} {}%", (n * 100 + sum / 2) / sum)).collect::<Vec<_>>().join(" | ")
}
