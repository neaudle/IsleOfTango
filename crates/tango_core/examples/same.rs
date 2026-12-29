// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Whether taking the people apart and putting them back together changed
//! anything they do. A clumsy driver pesters one resident after another, and
//! every turn of it goes into one number a scene. Run it before and after a
//! change that should alter nothing, and compare:
//!
//! `cargo run -p tango_core --example same -- [SCENES] > before.txt`
//!
//! The last lines count how often each thing somebody can be doing came up,
//! so it is plain what the comparison covers.

use std::collections::BTreeMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use tango_core::cargo::rack_centre;
use tango_core::face::Sign;
use tango_core::game::Game;
use tango_core::gesture::Gesture;
use tango_core::glam::{Quat, Vec2, Vec3};
use tango_core::people::{self, heading_to};
use tango_core::rover::Controls;
use tango_core::world::World;

/// The same run of numbers every time.
struct Dice(u64);

impl Dice {
    fn roll(&mut self, sides: u64) -> u64 {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 33) % sides
    }
}

type Seen = BTreeMap<String, usize>;

fn main() {
    let scenes: u64 = std::env::args().nth(1).and_then(|n| n.parse().ok()).unwrap_or(120);
    // Every scene has an island to itself, so they can go side by side.
    let next = AtomicU64::new(0);
    let hands = std::thread::available_parallelism().map_or(1, |n| (n.get() / 2).clamp(1, 32));
    let mut done: Vec<(u64, String, Seen)> = std::thread::scope(|s| {
        let work = || {
            let mine = std::iter::from_fn(|| Some(next.fetch_add(1, Ordering::Relaxed)).filter(|n| *n < scenes));
            mine.filter_map(play).collect::<Vec<_>>()
        };
        let all: Vec<_> = (0..hands).map(|_| s.spawn(work)).collect();
        all.into_iter().flat_map(|t| t.join().unwrap()).collect()
    });
    done.sort_by_key(|d| d.0);
    let mut seen = Seen::new();
    for (_, line, some) in done {
        println!("{line}");
        for (doing, n) in some {
            *seen.entry(doing).or_default() += n;
        }
    }
    for (doing, n) in seen {
        println!("{doing:12} {n}");
    }
}

/// One scene: which, what came of it, and what was done in it.
fn play(scene: u64) -> Option<(u64, String, Seen)> {
    let mut seen = Seen::new();
    let mut dice = Dice(scene * 7919 + 17);
    let mut game = Game::in_world(Arc::new(World::new(42)), Vec2::new(2300.0, 2500.0), 0.0);
    game.clock = (7.0 + dice.roll(14) as f64) * 3600.0;
    game.sail();
    people::settle(&mut game.people, &game.errands, &game.world, game.clock);
    let out: Vec<usize> = (0..game.people.len()).filter(|&i| game.people[i].outdoors()).collect();
    if out.is_empty() {
        return None;
    }
    // In turn, not at random, so that a longer run gets round everybody.
    let who = out[scene as usize % out.len()];
    let off = Vec2::from_angle(dice.roll(628) as f32 / 100.0) * (2.5 + dice.roll(4) as f32);
    let at = game.people[who].at() + off;
    game.place_rover(at, heading_to(-off));
    // One time in three it comes with whatever they are waiting for.
    if let Some(e) = game.errands.iter().find(|e| e.who == who).filter(|_| dice.roll(3) == 0) {
        let item = e.item;
        game.items[item].carried = false;
        game.items[item].pos = rack_centre(&game.rover) + Vec3::Y * 0.1;
        game.items[item].wake();
    }
    // Or has already brought it, and is owed something.
    if dice.roll(4) == 0 {
        let clock = game.clock;
        for e in game.errands.iter_mut().filter(|e| e.who == who) {
            e.stage = people::Stage::Done;
            (e.delivered, e.finished) = (Some(clock), Some(clock));
        }
    }
    let manner = dice.roll(6);
    if manner == 0 {
        game.rover.rot *= Quat::from_rotation_z(1.7);
    }
    if manner == 1 {
        game.rover.battery_wh *= 0.1;
    }
    let mut hash = DefaultHasher::new();
    let mut hands = Controls::default();
    let mut gesture: Option<(Gesture, f32)> = None;
    for tick in 0..60 * 40 {
        if tick % 90 == 0 {
            let toward = game.people[who].at() - Vec2::new(game.rover.pos.x, game.rover.pos.z);
            hands = match (manner, dice.roll(6)) {
                // Straight at them, over and over.
                (2 | 3, _) => {
                    let far = toward.length() > 6.0 && !game.people[who].holding_rover();
                    if far || dice.roll(3) == 0 {
                        let at = game.people[who].at() - toward.normalize_or_zero() * 3.5;
                        game.place_rover(at, heading_to(toward));
                    }
                    Controls { throttle: 1.0, ..Default::default() }
                }
                // Not going anywhere, however hard it tries.
                (4, _) => {
                    game.bogged = 6.0;
                    Controls { throttle: if dice.roll(5) == 0 { -0.9 } else { 0.9 }, handbrake: true, ..Default::default() }
                }
                (_, 0) => Controls { throttle: 1.0, steer: dice.roll(3) as f32 - 1.0, ..Default::default() },
                (_, 1) => {
                    game.face.set([Sign::Hello, Sign::Thanks, Sign::Ask, Sign::Low][dice.roll(4) as usize]);
                    Controls::default()
                }
                (_, 2) => {
                    gesture = Some(([Gesture::Wiggle, Gesture::Nod][dice.roll(2) as usize], 0.0));
                    Controls::default()
                }
                _ => Controls::default(),
            };
        }
        if manner == 4 {
            game.bogged = game.bogged.max(4.0);
        }
        let mut input = hands;
        if let Some((what, t)) = &mut gesture {
            match what.hands(*t) {
                Some(moves) => input = moves,
                None => gesture = None,
            }
            if let Some((_, t)) = &mut gesture {
                *t += 1.0 / 60.0;
            }
        }
        game.tick(&input, 1.0 / 60.0);
        for p in &game.people {
            (p.pos.to_array().map(f32::to_bits), p.heading.to_bits(), p.crouch.to_bits(), p.wave.to_bits(), p.grudge.to_bits()).hash(&mut hash);
            (p.gaze.map(|g| g.to_array().map(f32::to_bits)), p.reach.map(|g| g.to_array().map(f32::to_bits)), p.arm_out().to_bits()).hash(&mut hash);
            let doing = format!("{:?}", p.doing);
            doing.hash(&mut hash);
            let name = if matches!(p.doing, people::Doing::At(_)) { "At" } else { doing.split('(').next().unwrap() };
            match seen.get_mut(name) {
                Some(n) => *n += 1,
                None => _ = seen.insert(name.to_string(), 1),
            }
        }
        format!("{:?}", game.events).hash(&mut hash);
        game.events.clear();
        (game.rover.pos.to_array().map(f32::to_bits), game.rover.battery_wh.to_bits()).hash(&mut hash);
    }
    let line = format!("{scene:3} {:<10} {manner} {:016x}", game.people[who].name, hash.finish());
    Some((scene, line, seen))
}
