// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What people are out of doors for, and what Cinema Tango shows of it, over
//! `whatfor DAYS` days with the rover parked out of everybody's way.

use std::collections::BTreeMap;
use tango_core::cinema::{Director, Subject};
use tango_core::game::{DAY, Game, TIME_RATE};
use tango_core::glam::Vec2;

type Tally = BTreeMap<String, f64>;

/// The hours of each day, a part to a thread.
const PARTS: usize = 5;
const HOURS: f64 = 4.0;

fn main() {
    let days: usize = std::env::args().nth(1).and_then(|a| a.parse().ok()).unwrap_or(4);
    let (mut out, mut air) = (Tally::new(), Tally::new());
    for day in 0..days {
        let parts: Vec<_> = (0..PARTS).map(|k| std::thread::spawn(move || watch(3.0 + day as f64, 5.0 + HOURS * k as f64))).collect();
        for part in parts {
            let (o, a) = part.join().unwrap();
            o.into_iter().for_each(|(k, v)| *out.entry(k).or_default() += v);
            a.into_iter().for_each(|(k, v)| *air.entry(k).or_default() += v);
        }
    }
    show("Out of doors", out);
    show("On Cinema Tango", air);
}

fn show(title: &str, tally: Tally) {
    let sum: f64 = tally.values().sum();
    let mut list: Vec<_> = tally.into_iter().collect();
    list.sort_by(|a, b| b.1.total_cmp(&a.1));
    println!("{title}, {sum:.0} hours");
    for (what, hours) in list {
        println!("  {what:24} {hours:6.1} h {:3.0}%", hours / sum * 100.0);
    }
}

fn what(game: &Game, i: usize) -> String {
    let p = &game.people[i];
    if p.chase.is_some() {
        return "After an umbrella".into();
    }
    if let Some(s) = p.drawn {
        return format!("{:?}", s.act);
    }
    if let Some(k) = p.carrying.or(p.after()) {
        return format!("With a {:?}", game.items[k].kind);
    }
    let doing = format!("{:?}", p.doing);
    doing.split('(').next().unwrap_or_default().to_string()
}

fn watch(day: f64, from: f64) -> (Tally, Tally) {
    let mut game = Game::new(42);
    game.clock = day * DAY + from * 3600.0;
    game.gather();
    game.place_rover(Vec2::new(2300.0, 2500.0), 0.0);
    let mut cinema = Director::new(&game);
    let (mut out, mut air) = (Tally::new(), Tally::new());
    let dt = 1.0 / 20.0;
    let step = dt as f64 * TIME_RATE / 3600.0;
    for _ in 0..(HOURS / step) as usize {
        game.tick(&Default::default(), dt);
        cinema.step(&game, dt);
        for i in (0..game.people.len()).filter(|&i| game.people[i].outdoors()) {
            *out.entry(what(&game, i)).or_default() += step;
        }
        if let Some(s) = &cinema.now {
            let who = match s.subject {
                Subject::Person(i) => what(&game, i),
                Subject::Otters => "Otters".into(),
                Subject::Rover => "Rover".into(),
                Subject::Place(_) => "Scenery".into(),
            };
            *air.entry(who).or_default() += step;
        }
    }
    (out, air)
}
