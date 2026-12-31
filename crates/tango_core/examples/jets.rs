// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What pulsejets (`rover/jets.rs`) are good for: getting away on each
//! surface, how steep a hill they get how far up, how far they fly off the
//! heap by the jetty and which way up they land, and how long they take to cool.

use std::sync::Arc;
use tango_core::cargo::ItemKind::{self, BushTyres, PulseJet, RallyMotor, StockMotor};
use tango_core::game::{Driver, Game};
use tango_core::glam::{Vec2, Vec3Swizzles};
use tango_core::people::heading_to;
use tango_core::rover::{Controls, Rover, RoverSpec};
use tango_core::world::{Surface, World};

const FRAME: f32 = 1.0 / 60.0;

fn set(world: Arc<World>, at: Vec2, heading: f32, parts: &[ItemKind]) -> Game {
    let mut game = Game::in_world(world, at, heading);
    game.rover = Rover::parked(RoverSpec::with(parts.iter().copied()), &game.world, at, heading);
    (0..60).for_each(|_| game.tick(&Controls::default(), FRAME));
    game
}

fn launch(surface: Surface, parts: &[ItemKind], throttle: f32) -> String {
    let mut game = set(Arc::new(World::bench(surface, 0.0, 0.0)), Vec2::splat(1000.0), 0.0, parts);
    let from = game.rover.pos;
    let mut out = format!("{:<8} {:<24} pedal {throttle:3.1} ", surface.name(), format!("{parts:?}"));
    for k in 1..=60 * 6 {
        game.tick(&Controls { throttle, jets: true, ..Default::default() }, FRAME);
        if k % 60 == 0 {
            let r = &game.rover;
            out += &format!("| {:4.1} m/s {:3.0} m {:3.0}% ", r.speed(), r.pos.distance(from), r.heat() * 100.0);
        }
    }
    out
}

fn climb(surface: Surface, grade: f32, parts: &[ItemKind]) -> String {
    let mut game = set(Arc::new(World::bench(surface, 0.0, -grade)), Vec2::splat(1000.0), 0.0, parts);
    let (low, mut best, mut over) = (game.rover.pos.y, 0.0f32, false);
    for _ in 0..360 {
        game.tick(&Controls { throttle: 1.0, jets: true, ..Default::default() }, FRAME);
        best = best.max(game.rover.pos.y - low);
        over |= game.rover.tipped();
    }
    format!("{:<8} {:<24} on {:2.0}%  up {best:4.1} m{}", surface.name(), format!("{parts:?}"), grade * 100.0, if over { "  and over" } else { "" })
}

/// `lights` is how far before the lip they are lit, m: less than nothing is after it.
fn leap(world: &Arc<World>, run: f32, parts: &[ItemKind], lights: f32) -> String {
    let heap = world.heaps[0];
    let mut game = set(world.clone(), heap.top - heap.way * run, heading_to(heap.way), parts);
    let mut driver = Driver::along(vec![heap.top - heap.way * 4.0, heap.top + heap.way * 60.0], 20.0);
    let (mut pace, mut high, mut least) = (0.0, 0.0f32, 1.0f32);
    for _ in 0..60 * 14 {
        let on = (game.rover.pos.xz() - heap.top).dot(heap.way);
        let input = Controls { throttle: 1.0, jets: on > -lights && game.leaps.last.is_none(), ..driver.controls(&game.rover) };
        game.tick(&input, FRAME);
        if on < 0.3 {
            pace = game.rover.vel.length();
        }
        high = high.max(game.rover.pos.y - game.world.height(game.rover.pos.x, game.rover.pos.z));
        least = least.min(game.rover.up().y);
        if game.leaps.last.is_some() {
            break;
        }
    }
    let how = game.leaps.last.map_or("nothing".into(), |l| format!("{:4.1} m, {:3.1} s{}", l.long, l.air, if l.flop { "  and over" } else { "" }));
    format!("run {run:2.0} m lit {lights:4.0} m before  {:<24} {pace:4.1} m/s  {how}  high {high:3.1} leant {:3.0}", format!("{parts:?}"), least.acos().to_degrees())
}

fn cools(vel: f32, wet: bool) -> f32 {
    let mut game = set(Arc::new(World::bench(Surface::Asphalt, 0.0, 0.0)), Vec2::splat(1000.0), 0.0, &[PulseJet, PulseJet]);
    if wet {
        game.force_sky(Some(tango_core::weather::Sky { rain: 1.0, wet: 1.0, ..tango_core::weather::Sky::FAIR }));
    }
    while !game.rover.choked() {
        game.tick(&Controls { jets: true, handbrake: true, ..Default::default() }, FRAME);
    }
    let mut t = 0.0;
    while game.rover.choked() && t < 60.0 {
        let throttle = if game.rover.speed() < vel { 1.0 } else { 0.0 };
        game.tick(&Controls { throttle, ..Default::default() }, FRAME);
        t += FRAME;
    }
    t
}

fn main() {
    for surface in [Surface::Asphalt, Surface::Grass, Surface::Mud, Surface::Snow] {
        for (parts, throttle) in [(&[StockMotor][..], 1.0), (&[PulseJet, PulseJet], 0.0), (&[PulseJet, PulseJet], 1.0), (&[PulseJet, PulseJet, RallyMotor], 1.0)] {
            println!("{}", launch(surface, parts, throttle));
        }
    }
    for (surface, grade) in [(Surface::Grass, 0.5), (Surface::Grass, 0.8), (Surface::Rock, 0.9), (Surface::Snow, 0.6), (Surface::Mud, 0.4)] {
        for parts in [&[StockMotor][..], &[BushTyres], &[PulseJet, PulseJet], &[PulseJet, PulseJet, BushTyres]] {
            println!("{}", climb(surface, grade, parts));
        }
    }
    println!("cools: stood {:.1} s, at 10 m/s {:.1} s, stood in the rain {:.1} s", cools(0.0, false), cools(10.0, false), cools(0.0, true));
    let world = Arc::new(World::new(42));
    for run in [10.0, 25.0, 45.0] {
        println!("{}", leap(&world, run, &[StockMotor], 0.0));
        for lights in [30.0, 8.0, -0.5] {
            println!("{}", leap(&world, run, &[PulseJet, PulseJet], lights));
        }
    }
}
