// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What everybody costs to run, for as many people as the islands might
//! have one day: `cargo run -p tango_core --example crowd [HOUR]`.
//! Extra people share existing homes and follow slightly offset rounds.
//! This stresses the simulation, not housing capacity or rendering.

use std::time::Instant;
use tango_core::game::{Game, TIME_RATE};
use tango_core::glam::{Vec2, Vec3Swizzles};
use tango_core::people::{self, Plan};
use tango_core::rover::STEP;

fn main() {
    let hour: f64 = std::env::args().nth(1).and_then(|h| h.parse().ok()).unwrap_or(18.0);
    println!("a minute from {hour}:00, in ms of one core");
    let today = Game::new(42).people.len();
    for n in [today, 100, 300] {
        let mut game = Game::new(42);
        game.bot = None;
        // Only one skipper can stand at the wheel.
        let ashore: Vec<_> = (0..today).filter(|&i| game.people[i].station.is_none()).collect();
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
        game.clock = hour * 3600.0;
        game.sail();
        people::settle(&mut game.people, &game.errands, &game.world, game.clock);
        let out = game.people.iter().filter(|p| p.outdoors()).count();
        let riders: Vec<_> = game.people.iter().filter(|p| p.riding()).collect();
        let shared = riders.iter().enumerate().filter(|(i, p)| riders[..*i].iter().any(|q| p.at().distance(q.at()) < 0.4)).count();
        println!("{} passengers, {shared} sharing a place", riders.len());
        let world = game.world.clone();
        let deck = world.deck.as_ref().unwrap();
        let sample = |game: &Game, p: &people::Resident| {
            let pos = game.shown_person(p).pos;
            (pos, deck.local(pos.xz()), p.room.is_none(), p.riding())
        };
        let mut previous: Vec<_> = game.people.iter().map(|p| sample(&game, p)).collect();
        let mut ashore = [0.0f32; 2];
        let mut doors = 0;
        let mut longest = 0.0f32;
        let mut events = Vec::new();
        let mut took = Vec::new();
        for k in 0..(60.0 / STEP) as u32 {
            game.clock += STEP as f64 * TIME_RATE;
            game.sail();
            game.step_truck(&Default::default(), STEP);
            let around = people::Around { words: &[], world: &game.world, rover: &mut game.rover, arm: &mut game.arm, items: &mut game.items, clock: game.clock, over: 0.0, shown: None, gesture: None, bot: None, bot_over: 0.0, chores: &[], owed: &[], tasks: &[], sore: &[], bogged: 0.0, sights: &[], towing: None, found: &[] };
            let start = Instant::now();
            people::step(&mut game.people, &mut game.errands, around, STEP, &mut events);
            took.push(start.elapsed().as_secs_f64() * 1000.0);
            // Sample the picture at 60 Hz, outside the timed section.
            if k % 4 == 3 {
                for (p, last) in game.people.iter().zip(&mut previous) {
                    let now = sample(&game, p);
                    let (pos, local, outside, aboard) = std::mem::replace(last, now);
                    if outside != now.2 {
                        // The closed door separates two distinct positions.
                        doors += 1;
                    } else if aboard && p.riding() && game.ferry.berth.is_none() {
                        longest = longest.max(now.1.distance(local));
                    } else if !aboard && !p.riding() && p.station.is_none() {
                        let max = &mut ashore[outside as usize];
                        *max = max.max(now.0.distance(pos));
                    }
                }
            }
        }
        println!("longest passenger movement relative to the deck in a 60 Hz frame: {:.1} cm", longest * 100.0);
        let frame = took.chunks_exact(4).map(|steps| steps.iter().sum::<f64>()).fold(0.0, f64::max);
        println!("longest 60 Hz movement indoors {:.1} cm, outside {:.1} cm, door crossings {doors}, worst frame {frame:.2} ms", ashore[0] * 100.0, ashore[1] * 100.0);
        let all: f64 = took.iter().sum();
        took.sort_by(f64::total_cmp);
        let most = |k: usize| took[took.len() - k];
        println!("{n:4} people, {out:3} out: {all:7.1}, of which the slowest hundred steps {:7.1}, the slowest {:.2}, p99 {:.4}, median {:.4}", (1..=100).map(most).sum::<f64>(), most(1), most(took.len() / 100), most(took.len() / 2));
    }
}
