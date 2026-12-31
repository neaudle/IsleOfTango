// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! How people get on in each other's way: `crowd FROM HOURS`, on a fair day
//! with the rover parked. Seconds that two of them were well inside one
//! another, by what they were doing, who was knocked off balance, and who
//! stood about when they meant to be walking.

use std::collections::BTreeMap;
use tango_core::game::Game;
use tango_core::people::Doing;
use tango_core::weather::Sky;

fn name(doing: Doing) -> String {
    format!("{doing:?}").split('(').next().unwrap_or_default().to_owned()
}

fn main() {
    let hours: Vec<f64> = std::env::args().skip(1).filter_map(|a| a.parse().ok()).collect();
    let [from, lasts] = hours[..] else { return println!("crowd FROM HOURS") };
    let mut game = Game::new(42);
    game.force_sky(Some(Sky::FAIR));
    game.clock = 5.0 * 86_400.0 + from * 3600.0;
    game.gather();
    let mut inside = BTreeMap::<String, f32>::new();
    let mut waits = BTreeMap::<&str, f32>::new();
    let (mut near, mut reeled, mut fell) = (0.0f32, 0, 0);
    let mut was = vec![Doing::Indoors; game.people.len()];
    let dt = 1.0 / 30.0;
    let end = game.clock + lasts * 3600.0;
    while game.clock < end {
        game.tick(&Default::default(), dt);
        for (i, p) in game.people.iter().enumerate() {
            let before = std::mem::replace(&mut was[i], p.doing);
            reeled += (matches!(p.doing, Doing::Reeling(_)) && !matches!(before, Doing::Reeling(_))) as u32;
            fell += (matches!(p.doing, Doing::Sprawled(_)) && !matches!(before, Doing::Sprawled(_))) as u32;
            if p.doing == Doing::Walking && p.speed < 0.05 && p.talk.is_none() {
                *waits.entry(p.name).or_default() += dt;
            }
            for q in game.people[i + 1..].iter().filter(|q| p.outdoors() && q.outdoors() && (p.pos.y - q.pos.y).abs() < 1.0) {
                let apart = p.at().distance(q.at());
                near += if apart < 3.0 { dt } else { 0.0 };
                if apart < 0.6 * 0.25 * (p.build.bulk + q.build.bulk) {
                    let mut both = [name(p.doing), name(q.doing)];
                    both.sort();
                    *inside.entry(both.join(" and ")).or_default() += dt;
                }
            }
        }
    }
    println!("{:.1} s inside one another, of {near:.0} s near. {reeled} off balance, {fell} down.", inside.values().sum::<f32>());
    let most = |all: Vec<(String, f32)>, what: &str| {
        let mut all = all;
        all.sort_by(|a, b| b.1.total_cmp(&a.1));
        all.iter().take(8).for_each(|(k, s)| println!("  {what} {s:6.2} s  {k}"));
    };
    most(inside.into_iter().collect(), "inside");
    most(waits.into_iter().map(|(k, s)| (k.to_owned(), s)).collect(), "stood");
}
