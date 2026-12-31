// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What a wind-up motor (`rover/clockwork.rs`) is good for: how far and how
//! long it is backed up to wind it, how it gets away after that next to the
//! runabout's own motor, how steep a hill it gets how far up, and how far it
//! flies off the heap by the jetty.

use std::sync::Arc;
use tango_core::cargo::ItemKind::{self, BushWheel, Clockwork, RallyMotor, StockMotor};
use tango_core::game::{Driver, Game};
use tango_core::glam::{Vec2, Vec3Swizzles};
use tango_core::people::heading_to;
use tango_core::rover::{Controls, Rover, RoverSpec};
use tango_core::world::{Surface, World};

const FRAME: f32 = 1.0 / 60.0;

fn pedal(throttle: f32) -> Controls {
    Controls { throttle, ..Default::default() }
}

fn set(world: Arc<World>, at: Vec2, heading: f32, parts: &[ItemKind]) -> Game {
    let mut game = Game::in_world(world, at, heading);
    game.rover = Rover::parked(RoverSpec::with(parts.iter().copied()), &game.world, at, heading);
    (0..60).for_each(|_| game.tick(&pedal(0.0), FRAME));
    game
}

/// Back up until it is this tight, or gets no tighter: metres and seconds.
fn wind(game: &mut Game, to: f32) -> (f32, f32) {
    let (from, mut t) = (game.rover.pos, 0.0);
    while game.rover.tightness() < to && game.rover.spec.winds > 0.0 && t < 15.0 {
        game.tick(&pedal(-1.0), FRAME);
        t += FRAME;
    }
    let went = (game.rover.pos.distance(from), t);
    // And stand, so that getting away is from nothing.
    (0..60).for_each(|_| game.tick(&Controls { handbrake: true, ..Default::default() }, FRAME));
    went
}

fn launch(surface: Surface, parts: &[ItemKind], to: f32) -> String {
    let mut game = set(Arc::new(World::bench(surface, 0.0, 0.0)), Vec2::splat(1000.0), 0.0, parts);
    let (back, took) = wind(&mut game, to);
    let tight = game.rover.tightness();
    let (mut t, mut eight, mut top, mut ran, mut nose) = (0.0, None, 0.0f32, None, 1.0f32);
    let from = game.rover.pos;
    while t < 6.0 {
        game.tick(&pedal(1.0), FRAME);
        t += FRAME;
        let r = &game.rover;
        top = top.max(r.speed());
        nose = nose.min(r.up().y);
        if r.speed() > 8.0 && eight.is_none() {
            eight = Some(t);
        }
        if r.tightness() == 0.0 && ran.is_none() {
            ran = Some((t, r.pos.distance(from), r.speed()));
        }
    }
    let (ran_t, ran_m, ran_v) = ran.unwrap_or_default();
    format!("{:<8} {parts:<26} back {back:4.1} m {took:4.1} s  tight {tight:4.2} | to 8 m/s {:4.2} s  best {top:4.1}  ran down {ran_t:4.1} s {ran_m:4.1} m at {ran_v:4.1}  leant {:2.0}", surface.name(), eight.unwrap_or(9.0), nose.acos().to_degrees(), parts = format!("{parts:?}"))
}

fn climb(surface: Surface, grade: f32, parts: &[ItemKind]) -> String {
    let mut game = set(Arc::new(World::bench(surface, 0.0, -grade)), Vec2::splat(1000.0), 0.0, parts);
    game.rover.wind();
    let (low, mut best, mut over) = (game.rover.pos.y, 0.0f32, false);
    for _ in 0..360 {
        game.tick(&pedal(1.0), FRAME);
        best = best.max(game.rover.pos.y - low);
        over |= game.rover.tipped();
    }
    format!("{:<8} {:<26} on {:2.0}%  up {best:4.1} m{}", surface.name(), format!("{parts:?}"), grade * 100.0, if over { "  and over" } else { "" })
}

fn leap(world: &Arc<World>, run: f32, parts: &[ItemKind]) -> String {
    let heap = world.heaps[0];
    let mut game = set(world.clone(), heap.top - heap.way * run, heading_to(heap.way), parts);
    // Wound up beforehand, so that all of them start from the same place.
    game.rover.wind();
    let mut driver = Driver::along(vec![heap.top - heap.way * 4.0, heap.top + heap.way * 60.0], 20.0);
    let mut pace = 0.0;
    for _ in 0..60 * 12 {
        let input = Controls { throttle: 1.0, ..driver.controls(&game.rover) };
        game.tick(&input, FRAME);
        if (game.rover.pos.xz() - heap.top).dot(heap.way) < 0.3 {
            pace = game.rover.vel.length();
        }
        if game.leaps.last.is_some() {
            break;
        }
    }
    let how = game.leaps.last.map_or("nothing".into(), |l| format!("{:4.1} m{}", l.long, if l.flop { "  and over" } else { "" }));
    format!("run {run:2.0} m {:<14} {pace:4.1} m/s  {how}", format!("{parts:?}"))
}

fn main() {
    let island = Arc::new(World::new(42));
    std::thread::scope(|s| {
        use Surface::{Asphalt, Grass};
        let mut rows = Vec::new();
        for surface in [Asphalt, Grass] {
            for (parts, to) in [(&[StockMotor][..], 0.0), (&[RallyMotor], 0.0), (&[Clockwork], 0.0), (&[Clockwork], 0.3), (&[Clockwork], 1.0), (&[Clockwork, BushWheel], 1.0)] {
                rows.push(s.spawn(move || launch(surface, parts, to)));
            }
        }
        for grade in [0.4, 0.5, 0.6] {
            for parts in [&[BushWheel][..], &[Clockwork, BushWheel]] {
                rows.push(s.spawn(move || climb(Grass, grade, parts)));
            }
        }
        for run in [10.0, 15.0, 20.0, 25.0, 28.0, 30.0, 32.0, 35.0] {
            for parts in [&[StockMotor][..], &[RallyMotor], &[Clockwork]] {
                let island = &island;
                rows.push(s.spawn(move || leap(island, run, parts)));
            }
        }
        rows.into_iter().for_each(|row| println!("{}", row.join().unwrap()));
    });
}
