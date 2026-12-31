// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Who drives where. `cargo run --release -p tango_core --example drays -- [HOURS]
//! [FROM] [EVERY]` leaves the island to itself for so many of its hours, from that hour
//! of the day, and tells of every journey by dray, and how each is going every so many
//! seconds if that is asked for. With `far` instead, it
//! stands somebody by each dray with a long way home, and follows them there;
//! `far 1` does that for one of them, to have several going at once.
//! `from X Z HEADING X Z [OFF]` has somebody this far off take one from there to
//! there, and tells it every second.

use std::sync::Arc;
use tango_core::game::Game;
use tango_core::glam::{Vec2, Vec3Swizzles};
use tango_core::island;
use tango_core::people::Doing;
use tango_core::rover::Controls;
use tango_core::world::World;

/// A journey as it is watched: who, from where, since when, and the fastest
/// and the furthest over it has been.
struct Seen {
    who: usize,
    from: Vec2,
    since: f32,
    fast: f32,
    leant: f32,
}

fn run(game: &mut Game, seconds: f32, every: usize) {
    let mut seen: Vec<Option<Seen>> = game.drays.iter().map(|_| None).collect();
    let mut riding = vec![false; game.people.len()];
    for k in 0..(seconds * 60.0) as usize {
        game.tick(&Controls::default(), 1.0 / 60.0);
        let t = k as f32 / 60.0;
        let minute = game.minute_of_day() as u32;
        let time = format!("{:02}:{:02}", minute / 60, minute % 60);
        for (d, seen) in game.drays.iter().zip(&mut seen) {
            let at = d.body.pos.xz();
            let Some(trip) = &d.trip else {
                if let Some(s) = seen.take() {
                    let p = &game.people[s.who];
                    println!("{time} {} leaves it at {at:.0?} after {:.0} s, up to {:.1} m/s, leant {:.2}; {:.0} m from where it was, {:.0} m from the door", p.name, t - s.since, s.fast, s.leant, at.distance(s.from), at.distance(p.door));
                }
                continue;
            };
            let s = seen.get_or_insert_with(|| {
                println!("{time} {} takes one at {at:.0?} for {:.0?}, {:.0} m of road", game.people[trip.driver].name, trip.to, trip.long());
                Seen { who: trip.driver, from: at, since: t, fast: 0.0, leant: 0.0 }
            });
            s.fast = s.fast.max(d.body.speed());
            s.leant = s.leant.max(1.0 - d.body.up().y);
            if every > 0 && k % every == 0 {
                for p in game.people.iter().filter(|p| p.outdoors() && p.doing != Doing::Riding && p.at().distance(at) < 12.0) {
                    println!("        {} at {:.1?} {:?} {:.1}", p.name, p.at(), p.doing, p.speed);
                }
                println!("      {at:.0?} facing {:.1}, {:.1} m/s, up {:.2}, {:?}", d.body.heading(), d.body.speed(), d.body.up().y, trip.how());
            }
        }
        for (p, was) in game.people.iter().zip(&mut riding) {
            let now = p.doing == Doing::Riding;
            if std::mem::replace(was, now) == now {
                continue;
            }
            match p.berth() {
                Some(b) if !b.drives() => println!("{time}   {} gets on dray {} at {:.0?}, for {:.0?}", p.name, b.dray, p.at(), b.to),
                None => println!("{time}   {} is down at {:.0?}, {:?}", p.name, p.at(), p.doing),
                _ => {}
            }
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let world = Arc::new(World::new(42));
    let fresh = || Game::in_world(world.clone(), island::START, island::START_HEADING);
    if args.first().is_some_and(|a| a == "far") {
        let game = fresh();
        let one = args.get(1).and_then(|a| a.parse::<usize>().ok());
        for (_, d) in game.drays.iter().enumerate().filter(|(k, _)| one.is_none_or(|one| one == *k)) {
            let at = d.stand.0;
            println!("\nOne stands at {at:.1?}, facing {:.1}", d.stand.1);
            let far = |i: &usize| game.people[*i].door.distance(at);
            let mut who: Vec<usize> = (0..game.people.len()).filter(|i| !game.people[*i].young && far(i) > 250.0).collect();
            who.sort_by(|a, b| far(b).total_cmp(&far(a)));
            who.dedup_by(|a, b| game.people[*a].door.distance(game.people[*b].door) < 150.0);
            for who in who {
                let mut game = fresh();
                game.force_sky(Some(tango_core::weather::Sky::FAIR));
                println!("\n{} at {at:.0?}, who lives at {:.0?}", game.people[who].name, game.people[who].door);
                let world = game.world.clone();
                game.people[who].stand_at(&world, at + Vec2::new(4.0, 3.0));
                run(&mut game, 330.0, 600);
            }
        }
        return;
    }
    if args.first().is_some_and(|a| a == "from") {
        let n: Vec<f32> = args[1..].iter().filter_map(|a| a.parse().ok()).collect();
        let (at, to) = (Vec2::new(n[0], n[1]), Vec2::new(n[3], n[4]));
        let mut game = fresh();
        game.force_sky(Some(tango_core::weather::Sky::FAIR));
        let world = game.world.clone();
        game.drays[0] = tango_core::dray::Dray::parked(&world, at, n[2]);
        let who = game.people.iter().position(|p| !p.young).unwrap();
        game.people[who].door = to;
        game.people[who].stand_at(&world, at + Vec2::new(n.get(5).copied().unwrap_or(2.0), 2.0));
        run(&mut game, 60.0, 60);
        return;
    }
    let hours = args.first().and_then(|a| a.parse::<f32>().ok()).unwrap_or(12.0);
    let mut game = fresh();
    if let Some(from) = args.get(1).and_then(|a| a.parse::<f64>().ok()) {
        game.clock = (3.0 * 24.0 + from) * 3600.0;
        game.look_up();
        game.gather();
    }
    let every = args.get(2).and_then(|a| a.parse::<f32>().ok()).unwrap_or(0.0);
    run(&mut game, hours * 120.0, (every * 60.0) as usize);
}
