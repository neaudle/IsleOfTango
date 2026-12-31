// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! How the rover drives, in numbers: getting away, stopping, turning, sliding
//! and gathering it up again, on each surface.
//!
//! `cargo run -p tango_core --example feel`
//! `cargo run -p tango_core --example feel road "Saddle Road" [CRUISE]` drives one
//! road, or `road all` every one, and says how that went. `feel way X,Z X,Z [X,Z ...]`
//! plans a way across country for each lot of parts and drives it.
//! `feel bends` is how eagerly it turns in, swaps locks and lets its tail out.
//! `feel pedal X,Z HEADING` holds the pedal down there with nobody steering.
//! Put `with BushTyres,RallyMotor` first to do the others on those (`rover/parts.rs`).

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use tango_core::cargo::ItemKind;
use tango_core::game::{Driver, Game};
use tango_core::glam::{Vec2, Vec3Swizzles};
use tango_core::rover::{Controls, Rover, RoverSpec};
use tango_core::world::{Surface, World};

const FRAME: f32 = 1.0 / 60.0;

static PARTS: OnceLock<Vec<ItemKind>> = OnceLock::new();

fn asked() -> &'static [ItemKind] {
    PARTS.get().map_or(&[], |p| p)
}

/// Put these on it.
fn dress(game: &mut Game, parts: &[ItemKind]) {
    let r = &game.rover;
    game.rover = Rover::parked(RoverSpec::with(parts.iter().copied()), &game.world, Vec2::new(r.pos.x, r.pos.z), r.heading());
}

fn bench(surface: Surface, grade: f32) -> Game {
    let mut game = Game::in_world(Arc::new(World::bench(surface, 0.0, -grade)), Vec2::splat(1000.0), 0.0);
    dress(&mut game, asked());
    hold(&mut game, Controls::default(), 1.0);
    game
}

fn hold(game: &mut Game, input: Controls, seconds: f32) {
    for _ in 0..(seconds / FRAME) as usize {
        game.tick(&input, FRAME);
    }
}

/// The angle between where it points and where it is going, degrees.
fn slide(game: &Game) -> f32 {
    let v = game.rover.rot.inverse() * game.rover.vel;
    if v.length() < 0.5 { 0.0 } else { v.x.atan2(-v.z).to_degrees() }
}

fn surfaces() {
    println!("surface   0-5 m/s  top  stop from 8  bend at 8: g  slide  lean | lever: turned  worst  caught  | climbs");
    use Surface::{Asphalt, Dirt, Grass, Gravel, Mud, Rock, Sand, Snow};
    each([Asphalt, Gravel, Dirt, Grass, Sand, Mud, Snow, Rock], surface_row);
}

/// A few lines about each surface, worked out side by side.
fn each<const N: usize>(surfaces: [Surface; N], about: fn(Surface) -> String) {
    std::thread::scope(|s| {
        let runs = surfaces.map(|surface| s.spawn(move || about(surface)));
        runs.into_iter().for_each(|run| print!("{}", run.join().unwrap()));
    });
}

fn surface_row(surface: Surface) -> String {
    let go = Controls { throttle: 1.0, ..Default::default() };
    let mut game = bench(surface, 0.0);
    let mut away = 0.0;
    while game.rover.speed() < 5.0 && away < 9.0 {
        game.tick(&go, FRAME);
        away += FRAME;
    }
    hold(&mut game, go, 8.0);
    let top = game.rover.speed();

    let at_eight = || {
        let mut game = bench(surface, 0.0);
        let mut driver = 0.0;
        while game.rover.speed() < 8.0f32.min(top * 0.9) && driver < 9.0 {
            game.tick(&go, FRAME);
            driver += FRAME;
        }
        game
    };
    let mut game = at_eight();
    let from = game.rover.pos;
    while game.rover.speed() > 0.1 {
        game.tick(&Controls { throttle: -1.0, ..Default::default() }, FRAME);
    }
    let stop = game.rover.pos.distance(from);

    let mut game = at_eight();
    let (mut worst, mut lean) = (0.0f32, 1.0f32);
    let mut turned = 0.0;
    for _ in 0..90 {
        let before = game.rover.heading();
        game.tick(&Controls { throttle: 0.6, steer: 1.0, ..Default::default() }, FRAME);
        turned += (game.rover.heading() - before + 9.42477).rem_euclid(6.28319) - std::f32::consts::PI;
        worst = worst.max(slide(&game).abs());
        lean = lean.min(game.rover.up().y);
    }
    let pull = turned / 1.5 * game.rover.vel.length() / 9.81;

    let mut game = at_eight();
    let before = game.rover.heading();
    let mut out = 0.0f32;
    for _ in 0..30 {
        game.tick(&Controls { throttle: 0.0, steer: 1.0, handbrake: true, ..Default::default() }, FRAME);
        out = out.max(slide(&game).abs());
    }
    let round = (game.rover.heading() - before).to_degrees().rem_euclid(360.0);
    let mut caught = 0.0;
    while slide(&game).abs() > 5.0 && caught < 5.0 {
        game.tick(&Controls { throttle: 0.5, ..Default::default() }, FRAME);
        out = out.max(slide(&game).abs());
        caught += FRAME;
    }

    let climbs = (1..=16)
        .map(|k| k as f32 * 0.05)
        .take_while(|&grade| {
            let mut game = bench(surface, grade);
            let from = game.rover.pos.y;
            hold(&mut game, go, 3.0);
            game.rover.pos.y - from > 0.6 * grade && !game.rover.tipped()
        })
        .last()
        .unwrap_or(0.0);
    format!(
        "{:<9} {away:>6.2}  {top:>5.1}  {stop:>8.1}  {pull:>12.2}  {worst:>6.0}  {:>4.0} | {round:>12.0}  {out:>5.0}  {caught:>6.2}  | {:>4.0}%\n",
        surface.name(),
        lean.acos().to_degrees(),
        climbs * 100.0
    )
}

/// Full lock from a straight run: how far round the nose is a little later, and
/// how far it slides. Then flicked over to the other lock, and, on another go,
/// the pedal let up half way round.
fn bends() {
    println!("surface   m/s pedal | nose round after 0.25 s  0.5 s  1 s | radius  slide | flick: s to swap | let up: slide");
    each([Surface::Asphalt, Surface::Gravel, Surface::Dirt, Surface::Grass, Surface::Mud, Surface::Snow], bend);
}

fn bend(surface: Surface) -> String {
    let mut lines = String::new();
    for (speed, throttle) in [(3.0, 0.6), (6.0, 0.6), (6.0, 1.0), (10.0, 0.0), (10.0, 0.6), (10.0, 1.0)] {
        // A second on full lock, and what it was doing by then.
        let entered = || {
            let mut game = bench(surface, 0.0);
            let mut t = 0.0;
            while game.rover.speed() < speed {
                game.tick(&Controls { throttle: 1.0, ..Default::default() }, FRAME);
                t += FRAME;
                if t > 9.0 {
                    return None;
                }
            }
            let (mut turned, mut at, mut worst, mut rate) = (0.0, [0.0; 3], 0.0f32, 0.0);
            for k in 1..=60 {
                rate = turn(&mut game, throttle, 1.0);
                turned += rate * FRAME;
                worst = worst.max(slide(&game).abs());
                if let Some(n) = [15, 30, 60].iter().position(|&when| when == k) {
                    at[n] = turned.to_degrees();
                }
            }
            Some((game, at, worst, rate))
        };
        let (Some((mut game, at, worst, rate)), Some((mut lifted, ..))) = (entered(), entered()) else { continue };
        let radius = game.rover.vel.length() / rate.abs().max(0.01);
        let mut swap = 0.0;
        while swap < 3.0 && turn(&mut game, throttle, -1.0) > -0.7 * rate {
            swap += FRAME;
        }
        let mut off = 0.0f32;
        for _ in 0..45 {
            turn(&mut lifted, 0.0, 1.0);
            off = off.max(slide(&lifted).abs());
        }
        lines += &format!(
            "{:<9} {speed:>3} {throttle:>5} | {:>22.0} {:>6.0} {:>4.0} | {radius:>6.1} {worst:>6.0} | {swap:>16.2} | {off:>6.0}\n",
            surface.name(),
            at[0],
            at[1],
            at[2]
        );
    }
    lines
}

/// One frame of this, and how fast the nose came round to the right, rad/s.
fn turn(game: &mut Game, throttle: f32, steer: f32) -> f32 {
    let before = game.rover.heading();
    game.tick(&Controls { throttle, steer, ..Default::default() }, FRAME);
    ((game.rover.heading() - before + 9.42477).rem_euclid(6.28319) - std::f32::consts::PI) / FRAME
}

/// One way through these points. It gives up after 15 s without getting anywhere.
fn run(world: &Arc<World>, name: &str, way: Vec<Vec2>, cruise: f32, parts: &[ItemKind]) -> String {
    let to = way[1.min(way.len() - 1)] - way[0];
    let long = way.windows(2).map(|w| w[0].distance(w[1])).sum::<f32>();
    let mut game = Game::in_world(world.clone(), way[0], to.x.atan2(-to.y));
    dress(&mut game, parts);
    hold(&mut game, Controls::default(), 0.5);
    let mut driver = Driver::along(way, cruise);
    let (mut t, mut top, mut over, mut knock) = (0.0, 0.0f32, 0, 0.0f32);
    let (mut was, mut mark, mut since) = (false, game.rover.pos, 0.0);
    // Allow for the length of the trip, even at a leisurely cruise.
    let deadline = 200.0_f32.max(2.0 * long / cruise.max(0.5));
    while !driver.arrived() && since < 15.0 && t < deadline {
        let input = driver.controls(&game.rover);
        game.tick(&input, FRAME);
        t += FRAME;
        since += FRAME;
        if game.rover.pos.distance(mark) > 4.0 {
            (mark, since) = (game.rover.pos, 0.0);
        }
        top = top.max(game.rover.vel.length());
        knock = knock.max(game.rover.knock);
        over += (game.rover.tipped() && !was) as i32;
        was = game.rover.tipped();
    }
    let end = if driver.arrived() {
        "there".into()
    } else {
        let r = &game.rover;
        let on: Vec<_> = r.wheels.iter().map(|w| if w.grounded { w.surface.name() } else { "AIR" }).collect();
        let slip = r.wheels.iter().fold(0.0f32, |s, w| s.max(w.slip));
        let reason = if since >= 15.0 { "stuck" } else { "timed out" };
        format!("{reason} at {:.0},{:.0} on {} nose up {:.0}%, pedal {:.1}, slip {slip:.1}, scraping {}", r.pos.x, r.pos.z, on.join("/"), r.forward().y * 100.0, r.throttle, r.scraping)
    };
    let pace = if driver.arrived() && t > 0.0 { format!("{:>4.1} m/s", long / t) } else { "    ----".into() };
    format!("{name:<36} {long:>5.0} m in {t:>4.0} s, {pace}, top {top:>4.1}, over {over}, knock {knock:.1}: {end}")
}

/// Every road by that name, both ways, a few at a time.
fn road(name: &str, cruise: f32) {
    let world = Arc::new(World::new(42));
    let runs: Vec<(usize, bool)> = (0..world.roads.len())
        .filter(|&k| name == "all" || world.roads[k].name == name)
        .flat_map(|k| [(k, false), (k, true)])
        .collect();
    let next = AtomicUsize::new(0);
    let lines = Mutex::new(vec![String::new(); runs.len()]);
    std::thread::scope(|s| {
        for _ in 0..runs.len().min(16) {
            s.spawn(|| {
                loop {
                    let n = next.fetch_add(1, Ordering::Relaxed);
                    let Some(&(k, back)) = runs.get(n) else { break };
                    let road = &world.roads[k];
                    let mut way: Vec<Vec2> = road.pts.iter().map(|p| Vec2::new(p.x, p.z)).collect();
                    if back {
                        way.reverse();
                    }
                    let name = format!("{k:>3} {:<24} {}", road.name, if back { "back" } else { "out" });
                    let line = run(&world, &name, way, cruise, asked());
                    lines.lock().unwrap()[n] = line;
                }
            });
        }
    });
    for line in lines.into_inner().unwrap() {
        println!("{line}");
    }
}

/// How far apart the squares are that a way across country is planned on, m.
const SQUARE: f32 = 4.0;

/// The quickest way a sensible driver would pick between two spots on these
/// parts, never up more than they climb. `None` if there is no such way.
fn plan(world: &World, from: Vec2, to: Vec2, spec: &RoverSpec) -> Option<Vec<Vec2>> {
    let low = from.min(to) - 300.0;
    let (w, h) = (((from.max(to) - low) + 300.0) / SQUARE).as_uvec2().into();
    let spot = |i: usize| low + Vec2::new((i % w as usize) as f32, (i / w as usize) as f32) * SQUARE;
    let cell = |p: Vec2| { let q = ((p - low) / SQUARE).round().as_uvec2(); (q.y * w + q.x) as usize };
    let land: Vec<(f32, f32)> = (0..(w * h) as usize)
        .map(|i| {
            let p = spot(i);
            let g = world.ground(p.x, p.y);
            // It climbs a little less than what its tyres hold.
            let most = if g.water.is_some() { 0.0 } else { (spec.holds(g.surface) * 0.75).min(spec.pull / spec.mass / 9.81) * 0.85 };
            (g.height, if world.solids_near(p.x, p.y).any(|o| o.centre.distance(p.extend(g.height).xzy()) < o.half.length() + 0.8) { 0.0 } else { most })
        })
        .collect();
    let (start, end) = (cell(from), cell(to));
    let mut best = vec![(f32::INFINITY, usize::MAX); land.len()];
    let mut open = std::collections::BinaryHeap::from([(std::cmp::Reverse(0u32), start)]);
    best[start].0 = 0.0;
    while let Some((_, i)) = open.pop() {
        if i == end {
            let mut way = vec![to];
            let mut k = best[i].1;
            while k != usize::MAX {
                way.push(spot(k));
                k = best[k].1;
            }
            way.reverse();
            return Some(way);
        }
        let (x, z) = ((i % w as usize) as i32, (i / w as usize) as i32);
        for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)] {
            let (nx, nz) = (x + dx, z + dz);
            if nx < 0 || nz < 0 || nx >= w as i32 || nz >= h as i32 {
                continue;
            }
            let n = (nz * w as i32 + nx) as usize;
            let run = SQUARE * ((dx * dx + dz * dz) as f32).sqrt();
            let grade = (land[n].0 - land[i].0) / run;
            let most = land[i].1.min(land[n].1);
            if grade > most || grade < -0.6 || (most == 0.0 && n != end && i != start) {
                continue;
            }
            let cost = best[i].0 + run * (1.0 + 3.0 * (grade.abs() / most.max(0.1)).powi(2));
            if cost < best[n].0 {
                best[n] = (cost, i);
                open.push((std::cmp::Reverse((cost * 16.0) as u32), n));
            }
        }
    }
    None
}

const KITS: [&[ItemKind]; 6] = {
    use ItemKind::{BushTyres, LongSprings, RallyMotor};
    [&[], &[LongSprings], &[RallyMotor], &[BushTyres], &[BushTyres, LongSprings], &[BushTyres, LongSprings, RallyMotor]]
};

/// Foot down and hands off: how far round the ground takes it, on each lot of parts.
fn pedal(at: Vec2, heading: f32) {
    let world = Arc::new(World::new(42));
    for parts in KITS {
        let mut game = Game::in_world(world.clone(), at, heading.to_radians());
        dress(&mut game, parts);
        hold(&mut game, Controls::default(), 1.0);
        print!("{:<36}", format!("{parts:?}"));
        for _ in 0..6 {
            hold(&mut game, Controls { throttle: 1.0, ..Default::default() }, 1.0);
            let r = &game.rover;
            print!(" | {:>4.0} deg {:>4.1} m/s slide {:>4.0}", r.heading().to_degrees(), r.speed(), slide(&game));
        }
        println!();
    }
}

/// Whether each lot of parts gets there across country, planned for it and
/// then driven. Each from the end of the one before.
/// With `straight`, driven through the points as they are, all in one go.
fn way(points: &[String], straight: bool) {
    let world = Arc::new(World::new(42));
    let corners: Vec<Vec2> = points.iter().map(|p| spot(p)).collect();
    std::thread::scope(|s| {
        for leg in corners.windows(if straight { corners.len() } else { 2 }) {
            for parts in KITS {
                let world = &world;
                s.spawn(move || {
                    let name = format!("{} to {} {parts:?}", leg[0], leg[leg.len() - 1]);
                    if straight {
                        return println!("{}", run(world, &name, leg.to_vec(), 7.0, parts));
                    }
                    match plan(world, leg[0], leg[1], &RoverSpec::with(parts.iter().copied())) {
                        Some(way) => println!("{}", run(world, &name, way, 7.0, parts)),
                        None => println!("{name}: no way up"),
                    }
                });
            }
        }
    });
}

fn spot(text: &str) -> Vec2 {
    let (x, z) = text.split_once(',').expect("X,Z");
    Vec2::new(x.parse().expect("X,Z"), z.parse().expect("X,Z"))
}

fn main() {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().is_some_and(|a| a == "with") {
        let called = |name: &str| *ItemKind::ALL.iter().find(|k| format!("{k:?}") == name).unwrap_or_else(|| panic!("no part called {name}"));
        PARTS.set(args[1].split(',').map(called).collect()).unwrap();
        args.drain(..2);
    }
    match args.first().map(String::as_str) {
        Some("pedal") => pedal(spot(&args[1]), args.get(2).and_then(|a| a.parse().ok()).unwrap_or(0.0)),
        Some("way") => way(&args[1..], false),
        Some("line") => way(&args[1..], true),
        Some("road") => road(args.get(1).map_or("all", String::as_str), args.get(2).and_then(|a| a.parse().ok()).unwrap_or(6.0)),
        Some("bends") => bends(),
        _ => surfaces(),
    }
}
