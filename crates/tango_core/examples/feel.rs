// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! How the rover drives, in numbers: getting away, stopping, turning, sliding
//! and gathering it up again, on each surface.
//!
//! `cargo run -p tango_core --example feel`
//! `cargo run -p tango_core --example feel road "Saddle Road" [CRUISE]` drives one
//! road, or `road all` every one, and says how that went.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use tango_core::game::{Driver, Game};
use tango_core::glam::Vec2;
use tango_core::rover::Controls;
use tango_core::world::{Surface, World};

const FRAME: f32 = 1.0 / 60.0;

fn bench(surface: Surface, grade: f32) -> Game {
    let mut game = Game::in_world(Arc::new(World::bench(surface, 0.0, -grade)), Vec2::splat(1000.0), 0.0);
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
    let go = Controls { throttle: 1.0, ..Default::default() };
    println!("surface   0-5 m/s  top  stop from 8  bend at 8: g  slide  lean | lever: turned  worst  caught  | climbs");
    for surface in [Surface::Asphalt, Surface::Gravel, Surface::Dirt, Surface::Grass, Surface::Sand, Surface::Mud, Surface::Snow, Surface::Rock] {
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
        println!(
            "{:<9} {away:>6.2}  {top:>5.1}  {stop:>8.1}  {pull:>12.2}  {worst:>6.0}  {:>4.0} | {round:>12.0}  {out:>5.0}  {caught:>6.2}  | {:>4.0}%",
            surface.name(),
            lean.acos().to_degrees(),
            climbs * 100.0
        );
    }
}

/// One road, one way. It gives up after 15 s without getting anywhere.
fn run(world: &Arc<World>, k: usize, back: bool, cruise: f32) -> String {
    let road = &world.roads[k];
    let mut way: Vec<Vec2> = road.pts.iter().map(|p| Vec2::new(p.x, p.z)).collect();
    if back {
        way.reverse();
    }
    let to = way[1.min(way.len() - 1)] - way[0];
    let long = way.windows(2).map(|w| w[0].distance(w[1])).sum::<f32>();
    let mut game = Game::in_world(world.clone(), way[0], to.x.atan2(-to.y));
    hold(&mut game, Controls::default(), 0.5);
    let mut driver = Driver::along(way, cruise);
    let (mut t, mut top, mut over, mut knock) = (0.0, 0.0f32, 0, 0.0f32);
    let (mut was, mut mark, mut since) = (false, game.rover.pos, 0.0);
    while !driver.arrived() && since < 15.0 {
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
        format!("stuck at {:.0},{:.0} on {} nose up {:.0}%, pedal {:.1}, slip {slip:.1}, scraping {}", r.pos.x, r.pos.z, on.join("/"), r.forward().y * 100.0, r.throttle, r.scraping)
    };
    let way = if back { "back" } else { "out " };
    format!("{k:>3} {:<24} {way} {long:>5.0} m in {t:>4.0} s, {:>4.1} m/s, top {top:>4.1}, over {over}, knock {knock:.1}: {end}", road.name, long / t)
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
                    let line = run(&world, k, back, cruise);
                    lines.lock().unwrap()[n] = line;
                }
            });
        }
    });
    for line in lines.into_inner().unwrap() {
        println!("{line}");
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("road") => road(args.get(1).map_or("all", String::as_str), args.get(2).and_then(|a| a.parse().ok()).unwrap_or(6.0)),
        _ => surfaces(),
    }
}
