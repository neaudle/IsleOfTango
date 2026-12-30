// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! How the rover behaves flat out with the wheel hard over: on open ground
//! and slopes of every sort, and out of the depot's door as a new player
//! would leave it. Run it after changing tyres, springs, weight or motors.
//!
//! cargo run --release -p tango_core --example handling [feel [MOTORS]|corner|rash [DRIVE]|lie X Z]

use std::sync::Arc;
use tango_core::game::Game;
use tango_core::glam::{Vec2, Vec3, Vec3Swizzles};
use tango_core::rover::Controls;
use tango_core::world::{Surface, World};

#[derive(Default)]
struct Seen {
    /// The furthest it leaned from the ground under it, degrees.
    lean: f32,
    /// How long both wheels of a side were off the ground, s.
    light: f32,
    over: bool,
    knock: f32,
    /// Where it leaned furthest.
    at: Vec2,
}

/// Hold these controls for so long and watch what it does.
fn watch(game: &mut Game, seen: &mut Seen, input: Controls, seconds: f32) {
    let dt = 1.0 / 60.0;
    for _ in 0..(seconds / dt) as usize {
        game.tick(&input, dt);
        let r = &game.rover;
        let n = game.world.normal(r.pos.x, r.pos.z);
        let lean = r.up().angle_between(n).to_degrees();
        if lean > seen.lean {
            (seen.lean, seen.at) = (lean, r.pos.xz());
        }
        let up = |i: usize| !r.wheels[i].grounded;
        if (up(0) && up(2)) || (up(1) && up(3)) {
            seen.light += dt;
        }
        seen.over |= r.tipped();
        seen.knock = seen.knock.max(r.knock);
    }
}

fn go(throttle: f32, steer: f32) -> Controls {
    Controls { throttle, steer, ..Default::default() }
}

fn show(seen: &Seen) -> String {
    format!("{:>4.0}° {:>4.2} s {}", seen.lean, seen.light, if seen.over { "OVER" } else { "    " })
}

/// The lie of the land round a spot: how high it is every 20 cm, cm above
/// the middle, looking north.
fn lie() {
    let world = World::new(42);
    let at = |n: usize| std::env::args().nth(n).and_then(|a| a.parse::<f32>().ok()).expect("handling lie X Z");
    let (x, z) = (at(2), at(3));
    let middle = world.height(x, z);
    for row in -9..=9 {
        let cells: Vec<String> = (-12..=12).map(|k| format!("{:>5.0}", (world.height(x + k as f32 * 0.2, z + row as f32 * 0.2) - middle) * 100.0)).collect();
        println!("{:>8.1} {}", z + row as f32 * 0.2, cells.concat());
    }
}

fn main() {
    match std::env::args().nth(1).as_deref() {
        Some("feel") => feel(),
        Some("corner") => corner(),
        Some("rash") => rash(),
        Some("lie") => lie(),
        _ => open_ground(),
    }
}

/// What a driver feels in the first minute: how it gets away, tops out, stops,
/// answers the wheel, whether its tail stays behind it and what it climbs.
fn feel() {
    let motors: f32 = std::env::args().nth(2).map_or(1.0, |a| a.parse().expect("how many times as strong"));
    let start = |surface, grade: f32| {
        let mut game = Game::in_world(Arc::new(World::bench(surface, 0.0, -grade)), Vec2::splat(1000.0), 0.0);
        game.rover.drive.set_strength(motors);
        watch(&mut game, &mut Seen::default(), go(0.0, 0.0), 1.0);
        game
    };
    let dt = 1.0 / 60.0;
    println!("{:<14}{:>8}{:>9}{:>9}{:>9}{:>9}{:>11}{:>9}{:>9}", "", "0-10 s", "0-20 s", "top", "stop m", "hot s", "90 deg s", "drift", "lean");
    for surface in [Surface::Asphalt, Surface::Gravel, Surface::Dirt, Surface::Grass, Surface::Mud] {
        for boost in [false, true] {
            let mut game = start(surface, 0.0);
            let (mut to10, mut to20) = (f32::NAN, f32::NAN);
            for k in 0..60 * 8 {
                floor_it(&mut game, boost, 1.0, 0.0);
                let kmh = game.rover.speed() * 3.6;
                if to10.is_nan() && kmh > 10.0 {
                    to10 = k as f32 * dt;
                }
                if to20.is_nan() && kmh > 20.0 {
                    to20 = k as f32 * dt;
                }
            }
            let top = game.rover.speed() * 3.6;
            // Hard over with the foot still down: how long until it has gone
            // round by a right angle, and how far the nose gets ahead of where it is going.
            let (from, mut round, mut drift, mut lean) = (game.rover.heading(), f32::NAN, 0.0f32, 0.0f32);
            for k in 0..60 * 4 {
                floor_it(&mut game, boost, 1.0, 1.0);
                let r = &game.rover;
                let turned = (r.heading() - from).rem_euclid(std::f32::consts::TAU);
                if round.is_nan() && (1.57..4.0).contains(&turned) {
                    round = k as f32 * dt;
                }
                lean = lean.max(r.up().angle_between(Vec3::Y).to_degrees());
                if r.vel.length() > 1.0 {
                    drift = drift.max(r.vel.angle_between(r.forward()).to_degrees());
                }
            }
            let mut game = start(surface, 0.0);
            for _ in 0..240 {
                floor_it(&mut game, boost, 1.0, 0.0);
            }
            let from = game.rover.pos;
            for _ in 0..360 {
                if game.rover.speed() < 0.1 {
                    break;
                }
                floor_it(&mut game, boost, -1.0, 0.0);
            }
            let stop = from.distance(game.rover.pos);
            // How long it can be held flat out before the drive cuts back.
            let mut game = start(surface, 0.0);
            let hot = (0..60 * 60).find(|_| {
                floor_it(&mut game, boost, 1.0, 0.0);
                game.rover.drive.limited()
            });
            let hot = hot.map_or(f32::NAN, |k| k as f32 * dt);
            println!("{:<9}{:<5}{to10:>8.2}{to20:>9.2}{top:>9.1}{stop:>9.1}{hot:>9.1}{round:>11.2}{drift:>9.0}{lean:>9.0}", surface.name(), if boost { "boost" } else { "" });
        }
    }
    println!("\nMetres up in six seconds, from standing:");
    let grades = [0.1, 0.15, 0.2, 0.25, 0.3, 0.4];
    println!("{:<14}{}", "", grades.map(|g| format!("{g:>8.2}")).concat());
    for surface in [Surface::Asphalt, Surface::Gravel, Surface::Dirt, Surface::Grass] {
        for boost in [false, true] {
            let cells = grades.map(|grade| {
                let mut game = start(surface, grade);
                let from = game.rover.pos.y;
                for _ in 0..360 {
                    floor_it(&mut game, boost, 1.0, 0.0);
                }
                format!("{:>8.1}", game.rover.pos.y - from)
            });
            println!("{:<9}{:<5}{}", surface.name(), if boost { "boost" } else { "" }, cells.concat());
        }
    }
}

fn floor_it(game: &mut Game, boost: bool, throttle: f32, steer: f32) {
    game.rover.drive.boost = boost;
    game.tick(&go(throttle, steer), 1.0 / 60.0);
}

/// Every moment and every amount of lock there is to turn left by the door.
fn corner() {
    let world = Arc::new(World::new(42));
    println!("Flat out from the depot, with the crane on: the most it leaned, where");
    println!("{:<8}{}", "", [-0.25, -0.5, -0.75, -1.0].map(|s| format!("{s:>26}")).concat());
    std::thread::scope(|scope| {
        let rows: Vec<_> = (12..26)
            .map(|tenths| {
                let world = &world;
                scope.spawn(move || {
                    let after = tenths as f32 / 10.0;
                    let cells = [-0.25, -0.5, -0.75, -1.0].map(|steer| {
                        let mut game = outside(world, false);
                        let mut seen = Seen::default();
                        watch(&mut game, &mut seen, go(1.0, 0.0), after);
                        watch(&mut game, &mut seen, go(1.0, steer), 3.0);
                        format!("  {:>4.0}°{} {:>7.1},{:.1}", seen.lean, if seen.over { " OVER" } else { "     " }, seen.at.x, seen.at.y)
                    });
                    format!("  {after:.1} s{}", cells.concat())
                })
            })
            .collect();
        for row in rows {
            println!("{}", row.join().unwrap());
        }
    });
}

/// A great many people who will not lift off: flat out from the depot with
/// the wheel thrown about at random. Where they come to grief and on what.
fn rash() {
    const DRIVES: u32 = 320;
    let world = Arc::new(World::new(42));
    if let Some(k) = std::env::args().nth(2) {
        rash_drive(&world, k.parse().expect("which of the drives to follow"), true);
        return;
    }
    let threads = std::thread::available_parallelism().map_or(4, |n| (n.get() / 2).clamp(1, 12)) as u32;
    let mut ends: Vec<(u32, Option<String>, f32, f32)> = std::thread::scope(|scope| {
        let runs: Vec<_> = (0..threads)
            .map(|t| {
                let world = &world;
                scope.spawn(move || (t..DRIVES).step_by(threads as usize).map(|k| rash_drive(world, k, false)).collect::<Vec<_>>())
            })
            .collect();
        runs.into_iter().flat_map(|r| r.join().unwrap()).collect()
    });
    ends.sort_by_key(|e| e.0);
    for (k, end, ..) in &ends {
        if let Some(end) = end {
            println!("  {k:>3}  {end}");
        }
    }
    let over = ends.iter().filter(|e| e.1.is_some()).count();
    let (metres, fastest) = ends.iter().fold((0.0, 0.0f32), |(m, f), e| (m + e.2, f.max(e.3)));
    println!("{over} of {DRIVES} went over, in {:.1} km, one every {:.0} m. The fastest did {:.0} km/h.", metres / 1000.0, metres / over.max(1) as f32, fastest * 3.6);
}

fn rash_drive(world: &Arc<World>, k: u32, trace: bool) -> (u32, Option<String>, f32, f32) {
    let mut game = outside(world, k % 2 == 1);
    let mut dice = k.wrapping_mul(0x9e37_79b9) ^ 0x5bd1_e995;
    let mut roll = || {
        dice ^= dice << 13;
        dice ^= dice >> 17;
        dice ^= dice << 5;
        (dice >> 8) as f32 / (1 << 24) as f32
    };
    let from = game.rover.odometer;
    let (mut steer, mut hold, mut fastest) = (0.0, 0.8 + roll() * 1.4, 0.0f32);
    // The hardest blow lately, and how long all of it has been in the air.
    let (mut blow, mut flew, mut air) = (0.0f32, 0.0f32, 0.0);
    let dt = 1.0 / 60.0;
    for tick in 0..60 * 14 {
        hold -= dt;
        if hold <= 0.0 {
            (steer, hold) = ((roll() * 2.6 - 1.3).clamp(-1.0, 1.0), 0.25 + roll() * 1.1);
        }
        let speed = game.rover.vel.length();
        game.tick(&go(1.0, steer), dt);
        let r = &game.rover;
        if trace {
            let roll = (r.rot * Vec3::X).y.asin().to_degrees();
            let loads: Vec<String> = r.wheels.iter().map(|w| format!("{:>4.0}{}", w.load, if w.skid.is_some() { "s" } else { " " })).collect();
            let near: Vec<String> = world.solids_near(r.pos.x, r.pos.z).filter(|ob| ob.to_local(r.pos).abs().cmple(ob.half + 0.7).all()).map(|ob| format!("{:?} {:.2}", ob.look, ob.half)).collect();
            let who: Vec<String> = game.people.iter().filter(|p| p.at().distance(r.pos.xz()) < 2.5).map(|p| format!("{:?} {:.1}", p.doing, p.at().distance(r.pos.xz()))).collect();
            let what: Vec<String> = game.items.iter().filter(|i| i.pos.distance(r.pos) < 1.0 && !i.carried).map(|i| format!("{:?} {:.2} {:.2}", i.kind, i.pos - r.pos, i.half)).collect();
            println!("{:.2} at {:.2},{:.2} v {:>4.1} side {:>5.2} roll {roll:>6.1} spin {:>5.1} steer {:>5.2} knock {:.1} {} {} {near:?} push {:.0} twist {:.0} {what:?} {who:?}", tick as f32 * dt, r.pos.x, r.pos.z, r.speed() * 3.6, r.vel.dot(r.rot * Vec3::X), r.ang.dot(r.forward()).to_degrees(), r.steer, r.knock, loads.join(" "), if r.scraping { "SCRAPE" } else { "" }, r.push.length(), r.twist.length());
        }
        fastest = fastest.max(speed);
        blow = (blow * (1.0 - dt)).max(r.knock);
        air = if r.grounded_wheels() == 0 { air + dt } else { 0.0 };
        flew = (flew * (1.0 - dt)).max(air);
        if r.tipped() {
            let p = r.pos;
            let near = world.solids_near(p.x, p.z).filter(|ob| ob.to_local(p).abs().cmple(ob.half + 0.6).all()).map(|ob| format!("{:?}", ob.look)).next().unwrap_or_default();
            let end = format!("{:>4.1} s at {:.1},{:.1}  {:>4.1} km/h  steer {steer:>5.2}  blow {blow:.1}  air {flew:.2} s  slope {:.2}  {:?} {near}", tick as f32 * dt, p.x, p.z, speed * 3.6, world.slope_at(p.x, p.z), r.wheels[0].surface);
            return (k, Some(end), r.odometer - from, fastest);
        }
    }
    (k, None, game.rover.odometer - from, fastest)
}

fn open_ground() {
    println!("Two seconds flat out, two hard left, two hard right: the most it leaned");
    println!("from the ground, and how long it was on two wheels.");
    let slopes = [0.0, 0.15, 0.3, 0.45];
    println!("{:<10}{:>7}{}", "", "km/h", slopes.map(|s| format!("{:>20}", format!("across {s:.2}"))).concat());
    let surfaces = [Surface::Asphalt, Surface::Deck, Surface::Rock, Surface::Gravel, Surface::Dirt, Surface::Grass, Surface::Mud, Surface::Sand, Surface::Snow];
    for surface in surfaces {
        let mut kmh = 0.0;
        let cells = slopes.map(|slope| {
            let mut game = Game::in_world(Arc::new(World::bench(surface, slope, 0.0)), Vec2::splat(1000.0), 0.0);
            let mut seen = Seen::default();
            watch(&mut game, &mut Seen::default(), go(0.0, 0.0), 0.5);
            watch(&mut game, &mut seen, go(1.0, 0.0), 2.0);
            if slope == 0.0 {
                kmh = game.rover.speed() * 3.6;
            }
            watch(&mut game, &mut seen, go(1.0, -1.0), 2.0);
            watch(&mut game, &mut seen, go(1.0, 1.0), 2.0);
            format!("{:>20}", show(&seen))
        });
        println!("{:<10}{kmh:>7.1}{}", surface.name(), cells.concat());
    }
    println!("\nOut of the depot flat out, then hard left after so many seconds:");
    let world = Arc::new(World::new(42));
    std::thread::scope(|scope| {
        let rows: Vec<_> = (3..18)
            .map(|fifths| {
                let after = fifths as f32 / 5.0;
                let world = &world;
                scope.spawn(move || {
                    let cells = [false, true].map(|boost| leave(world, boost, after));
                    format!("  {after:.1} s{}", cells.concat())
                })
            })
            .collect();
        println!("{:<7}{:>42}{:>42}", "", "normal", "boost");
        for row in rows {
            println!("{}", row.join().unwrap());
        }
    });
}

/// Standing in the depot, nose to the door.
fn outside(world: &Arc<World>, boost: bool) -> Game {
    let mut game = Game::in_world(world.clone(), Vec2::ZERO, 0.0);
    let hall = world.plots.halls[0];
    let way = hall.door() - hall.centre;
    game.place_rover(hall.centre, way.x.atan2(-way.y));
    game.rover.drive.boost = boost;
    watch(&mut game, &mut Seen::default(), go(0.0, 0.0), 1.0);
    game
}

fn leave(world: &Arc<World>, boost: bool, after: f32) -> String {
    let mut game = outside(world, boost);
    let mut seen = Seen::default();
    watch(&mut game, &mut seen, go(1.0, 0.0), after);
    let (at, kmh) = (game.rover.pos.xz(), game.rover.vel.length() * 3.6);
    watch(&mut game, &mut seen, go(1.0, -1.0), 2.5);
    format!("  {:>4.0},{:.0} {kmh:>5.1} km/h {} {:>4.1}", at.x, at.y, show(&seen), seen.knock)
}
