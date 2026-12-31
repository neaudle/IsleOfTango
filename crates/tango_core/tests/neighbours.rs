// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The people of the settlements among themselves, with no rover about.

use tango_core::game::Game;
use tango_core::glam::Vec2;
use tango_core::people::Doing;
use tango_core::rover::Controls;

const DT: f32 = 1.0 / 20.0;

/// An island at this hour with everybody where it would have drawn them.
fn island(hour: f64) -> Game {
    let mut game = crate::new_game();
    game.place_rover(Vec2::new(2300.0, 2500.0), 0.0);
    game.clock = hour * 3600.0;
    game.gather();
    game
}

fn step(game: &mut Game) {
    game.tick(&Controls::default(), DT);
}

/// An evening: nobody is left pushing at a wall, no two of them stand in
/// the same place, and all are in by midnight.
#[test]
fn an_evening_among_the_neighbours_goes_smoothly() {
    let mut game = island(19.0);
    let mut still = vec![(Vec2::ZERO, 0.0f32); game.people.len()];
    let mut n = 0u32;
    while game.clock < 24.0 * 3600.0 {
        step(&mut game);
        let hour = game.clock / 3600.0;
        for (p, s) in game.people.iter().zip(&mut still) {
            if p.doing != Doing::Walking || p.talk.is_some() || p.at().distance(s.0) > 1.5 {
                *s = (p.at(), 0.0);
            } else {
                s.1 += DT;
                assert!(s.1 < 15.0, "{} is stuck at {} at {hour:.2}", p.name, p.at());
            }
        }
        n += 1;
        if n % 100 == 0 {
            let out: Vec<_> = game.people.iter().filter(|p| matches!(p.doing, Doing::At(_))).collect();
            for (i, a) in out.iter().enumerate() {
                for b in &out[i + 1..] {
                    assert!(a.at().distance(b.at()) > 0.4, "{} and {} share a spot at {hour:.2}", a.name, b.name);
                }
            }
        }
    }
    let late: Vec<_> = game.people.iter().filter(|p| p.outdoors()).map(|p| p.name).collect();
    assert!(late.is_empty(), "still out at midnight: {late:?}");
}

/// A talk is between two, who face each other, and it ends. Any three minutes
/// can go by with nobody meeting, so it looks in at three times of an evening.
#[test]
fn a_talk_takes_two_and_comes_to_an_end() {
    let met: Vec<bool> = std::thread::scope(|s| {
        let runs = [17.5, 18.0, 18.5].map(|hour| s.spawn(move || talks_from(hour)));
        runs.into_iter().map(|r| r.join().unwrap()).collect()
    });
    assert!(met.contains(&true), "nobody had a word for anybody");
}

/// Three minutes from this hour: whether anybody talked.
fn talks_from(hour: f64) -> bool {
    let mut game = island(hour);
    let mut talk = vec![(usize::MAX, 0.0f32); game.people.len()];
    let mut met = false;
    for _ in 0..(180.0 / DT) as u32 {
        step(&mut game);
        for (i, p) in game.people.iter().enumerate() {
            let Some(t) = p.talk else {
                talk[i].0 = usize::MAX;
                continue;
            };
            met = true;
            // They may turn straight from one to the next.
            talk[i] = if talk[i].0 == t.with { (t.with, talk[i].1 + DT) } else { (t.with, 0.0) };
            assert!(talk[i].1 < 45.0, "{} never lets {} go", p.name, game.people[t.with].name);
            assert_eq!(game.people[t.with].talk.map(|o| o.with), Some(i), "{} is talking to nobody", p.name);
        }
    }
    met
}
