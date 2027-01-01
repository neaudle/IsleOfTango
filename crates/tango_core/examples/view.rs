// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! How comfortable the outside driving view is, in numbers, over real drives.
//!
//! `cargo run --release -p tango_core --example view`
//! `cargo run --release -p tango_core --example view -- "Saddle Road" [CRUISE]`
//!
//! `view trace` prints the nose, the way it is going and the view four times a second
//! through the stunts.
//!
//! `turn` is how fast the picture swings round, deg/s: what 19 frames in 20 are
//! under, and the worst. `extra` is how far it swung there and back again for
//! nothing, degrees a minute. `jerk` is how sharply that starts and stops, deg/s².
//! `bob` is the eye being thrown up and down, m/s². `tilt` is the horizon going
//! up and down, deg/s. `hop` is how far the eye moved in one frame
//! that the rover did not, cm: what 99 frames in 100 are under, and the worst. `ahead` is how much of the time where it is going
//! is well inside the picture, and `late` how far off that way the view looks,
//! degrees: what 19 frames in 20 are under.

use std::sync::Arc;
use tango_core::chase::{Chase, wrap};
use tango_core::game::{Driver, Game};
use tango_core::glam::{Vec2, Vec3, Vec3Swizzles};
use tango_core::rover::Controls;
use tango_core::world::{Surface, World};

const FRAME: f32 = 1.0 / 60.0;

struct Seen {
    chase: Chase,
    eyes: Vec<Vec3>,
    yaws: Vec<f32>,
    pitches: Vec<f32>,
    rovers: Vec<Vec3>,
    ahead: (usize, usize),
    late: Vec<f32>,
    trace: bool,
}

impl Seen {
    fn of(game: &Game) -> Self {
        Self { chase: Chase::behind(&game.rover), eyes: vec![], yaws: vec![], pitches: vec![], rovers: vec![], ahead: (0, 0), late: vec![], trace: false }
    }

    fn frame(&mut self, game: &mut Game, input: Controls) {
        game.tick(&input, FRAME);
        self.chase.follow(game, FRAME);
        let (eye, look) = self.chase.view(game, FRAME);
        let to = look - eye;
        let yaw = to.x.atan2(-to.z);
        self.eyes.push(eye);
        self.yaws.push(yaw);
        self.pitches.push(to.y.atan2(to.xz().length()));
        self.rovers.push(game.shown_rover().0);
        let v = game.rover.vel;
        if self.trace && self.eyes.len() % 15 == 0 {
            let deg = |a: f32| a.to_degrees();
            println!("{:>6.2} s  nose {:>5.0}  going {:>5.0} at {:>4.1}  view {:>5.0}", self.eyes.len() as f32 * FRAME, deg(game.rover.heading()), deg(v.x.atan2(-v.z)), v.length(), deg(yaw));
        }
        if game.rover.speed() > 2.0 {
            self.ahead.1 += 1;
            self.late.push(wrap(v.x.atan2(-v.z) - yaw).to_degrees());
            self.ahead.0 += (wrap(v.x.atan2(-v.z) - yaw).abs() < 0.5) as usize;
        }
    }

    fn row(&self, name: &str) {
        let rate = |a: &[f32]| -> Vec<f32> { a.windows(2).map(|w| wrap(w[1] - w[0]).to_degrees() / FRAME).collect() };
        let most = |a: &mut Vec<f32>, part: f32| {
            a.iter_mut().for_each(|x| *x = x.abs());
            a.sort_by(f32::total_cmp);
            a[((a.len() - 1) as f32 * part) as usize]
        };
        let rms = |a: &[f32]| (a.iter().map(|x| x * x).sum::<f32>() / a.len() as f32).sqrt();
        let turn = rate(&self.yaws);
        let jerk: Vec<f32> = turn.windows(2).map(|w| (w[1] - w[0]) / FRAME).collect();
        // Swinging that came to nothing within two seconds.
        let extra: f32 = turn.chunks(120).map(|c| (c.iter().map(|x| x.abs()).sum::<f32>() - c.iter().sum::<f32>().abs()) * FRAME).sum();
        let minutes = turn.len() as f32 * FRAME / 60.0;
        let bob: Vec<f32> = self.eyes.windows(3).map(|w| (w[2].y - 2.0 * w[1].y + w[0].y) / FRAME / FRAME).collect();
        let mut hops: Vec<f32> = (1..self.eyes.len()).map(|k| ((self.eyes[k] - self.eyes[k - 1]) - (self.rovers[k] - self.rovers[k - 1])).length()).collect();
        println!(
            "{name:<30} {:>5.0} {:>5.0} {:>6.0} {:>6.0} {:>6.1} {:>6.1} {:>6.0} {:>6.0} {:>5.0}% {:>5.0}",
            most(&mut turn.clone(), 0.95),
            most(&mut turn.clone(), 1.0),
            extra / minutes,
            rms(&jerk),
            rms(&bob),
            rms(&rate(&self.pitches)),
            most(&mut hops, 0.99) * 100.0,
            hops[hops.len() - 1] * 100.0,
            100.0 * self.ahead.0 as f32 / self.ahead.1.max(1) as f32,
            if self.late.is_empty() { 0.0 } else { most(&mut self.late.clone(), 0.95) }
        );
    }
}

fn road(world: &Arc<World>, name: &str, cruise: f32) {
    let Some(road) = world.roads.iter().find(|r| r.name == name) else {
        return println!("no road called {name}");
    };
    let way: Vec<Vec2> = road.pts.iter().map(|p| p.xz()).collect();
    let to = way[1] - way[0];
    let mut game = Game::in_world(world.clone(), way[0], to.x.atan2(-to.y));
    let mut driver = Driver::along(way, cruise);
    let mut seen = Seen::of(&game);
    for _ in 0..60 * 90 {
        if driver.arrived() {
            break;
        }
        let input = driver.controls(&game.rover);
        seen.frame(&mut game, input);
    }
    seen.row(&format!("{name} at {cruise}"));
}

/// Somebody who keeps changing their mind, in and out among the houses of the harbour.
fn houses(world: &Arc<World>, x: f32, mut dice: u32) {
    let road = world.roads.iter().find(|r| r.name == "Bay Road").unwrap();
    let from = road.pts.iter().map(|p| p.xz()).min_by(|a, b| (a.x - x).abs().total_cmp(&(b.x - x).abs())).unwrap();
    let mut game = Game::in_world(world.clone(), from, dice as f32);
    let mut seen = Seen::of(&game);
    for k in 0..60 {
        dice = dice.wrapping_mul(1664525).wrapping_add(1013904223);
        let steer = ((dice >> 16) % 3) as f32 - 1.0;
        let throttle = if (k / 5) % 4 == 3 { -1.0 } else { 0.6 };
        for _ in 0..30 {
            seen.frame(&mut game, Controls { throttle, steer, ..Default::default() });
        }
    }
    seen.row(&format!("houses from {:.0}, {:.0}", from.x, from.y));
}

/// Throttle, steering and handbrake, each for so many seconds.
fn stunt(name: &str, surface: Surface, moves: &[(f32, f32, bool, f32)]) {
    let mut game = Game::in_world(Arc::new(World::bench(surface, 0.0, 0.0)), Vec2::splat(1000.0), 0.0);
    let mut seen = Seen::of(&game);
    seen.trace = std::env::args().nth(1).as_deref() == Some("trace");
    for &(throttle, steer, handbrake, seconds) in moves {
        for _ in 0..(seconds / FRAME) as usize {
            seen.frame(&mut game, Controls { throttle, steer, handbrake, ..Controls::IDLE });
        }
    }
    seen.row(name);
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    println!("{:<30} {:>5} {:>5} {:>6} {:>6} {:>6} {:>6} {:>6} {:>6} {:>6} {:>5}", "", "turn", "worst", "extra", "jerk", "bob", "tilt", "hop", "worst", "ahead", "late");
    if args.first().is_none_or(|a| a != "trace") {
        let world = Arc::new(World::new(42));
        if let Some(name) = args.first() {
            return road(&world, name, args.get(1).and_then(|a| a.parse().ok()).unwrap_or(8.0));
        }
        std::thread::scope(|s| {
            for name in ["Bay Road", "Saddle Road", "Rim Track", "Hook Road", "Kelp Brae", "Cove Brae"] {
                for cruise in [6.0, 11.0] {
                    let world = &world;
                    s.spawn(move || road(world, name, cruise));
                }
            }
            for (n, from) in [2508.0, 2541.0, 2600.0, 2632.0, 2697.0].into_iter().enumerate() {
                let world = &world;
                s.spawn(move || houses(world, from, n as u32));
            }
        });
    }
    stunt("a bend each way", Surface::Gravel, &[(1.0, 0.0, false, 2.0), (0.6, 0.6, false, 1.2), (0.6, -0.6, false, 2.4), (0.6, 0.0, false, 1.0)]);
    stunt("small corrections", Surface::Gravel, &[(0.8, 0.0, false, 2.0), (0.6, 0.3, false, 0.2), (0.6, -0.3, false, 0.4), (0.6, 0.3, false, 0.4), (0.6, -0.3, false, 0.4), (0.6, 0.3, false, 0.4), (0.6, 0.0, false, 1.0)]);
    stunt("lever, and caught", Surface::Gravel, &[(1.0, 0.0, false, 3.0), (0.0, 1.0, true, 0.6), (0.6, -0.3, false, 0.8), (0.6, 0.0, false, 2.0)]);
    stunt("lever, right round", Surface::Grass, &[(1.0, 0.0, false, 3.5), (0.0, 1.0, true, 2.5), (0.0, 0.0, false, 3.0)]);
    stunt("circles, foot down", Surface::Grass, &[(1.0, 0.0, false, 1.0), (1.0, 1.0, false, 8.0), (0.0, 0.0, false, 3.0)]);
    stunt("back, round and away", Surface::Asphalt, &[(-1.0, 0.0, false, 2.5), (0.0, 1.0, true, 0.8), (1.0, 0.0, false, 3.0)]);
}
