// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! How the rover drives, in numbers: getting away, stopping, turning, sliding
//! and gathering it up again, on each surface.
//!
//! `cargo run -p tango_core --example feel`
//! `cargo run -p tango_core --example feel road "Saddle Road" [CRUISE]` drives one
//! road, or `road all` every one, and says how that went.
//! `feel line X,Z X,Z ...` drives through the given points with each kit.
//! `feel bends` is how eagerly it turns in, swaps locks and lets its tail out.
//! `feel pedal X,Z HEADING` holds the pedal down there with nobody steering.
//! Put `with BushWheel,RallyMotor` first to do the others on those (`rover/parts.rs`).

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use tango_core::cargo::ItemKind;
use tango_core::game::{Driver, Game};
use tango_core::glam::Vec2;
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

const KITS: [&[ItemKind]; 4] = {
    use ItemKind::{BushWheel, RallyMotor};
    [&[], &[RallyMotor], &[BushWheel], &[BushWheel, RallyMotor]]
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
        Some("line") => {
            let world = Arc::new(World::new(42));
            let way: Vec<_> = args[1..].iter().map(|p| spot(p)).collect();
            assert!(way.len() >= 2, "line X,Z X,Z ...");
            std::thread::scope(|s| {
                for parts in KITS {
                    let (world, way) = (&world, &way);
                    s.spawn(move || {
                        let name = format!("{} to {} {parts:?}", way[0], way[way.len() - 1]);
                        println!("{}", run(world, &name, way.clone(), 7.0, parts));
                    });
                }
            });
        }
        Some("road") => road(args.get(1).map_or("all", String::as_str), args.get(2).and_then(|a| a.parse().ok()).unwrap_or(6.0)),
        Some("bends") => bends(),
        None => surfaces(),
        Some(other) => panic!("unknown drive {other}, expected bends, pedal, line or road"),
    }
}
