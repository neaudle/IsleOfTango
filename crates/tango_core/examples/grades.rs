// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The steepest straight bank each drive gets up, by what it is made of and
//! whether the rover goes up it nose first or backwards. Then how far each
//! gets on the flat in its first four seconds flat out.
//!
//! cargo run -p tango_core --example grades

use std::sync::Arc;
use tango_core::cargo::{Item, ItemKind};
use tango_core::game::Game;
use tango_core::glam::{Vec2, Vec3, Vec3Swizzles};
use tango_core::kit::{End, Fitting};
use tango_core::rover::{Controls, DriveMode};
use tango_core::world::{Surface, World};

type Part = (ItemKind, &'static str, Fitting);
/// Which axle the main drive is on, and what else is.
type Build<'a> = (End, &'a [Part]);

fn built(surface: Surface, rise: f32, (end, parts): Build) -> Game {
    let world = Arc::new(World::bench(surface, 0.0, rise));
    let mut game = Game::in_world(world, Vec2::splat(1000.0), 0.0);
    game.kit.layout.drive = end;
    for &(kind, tag, fitting) in parts {
        let at = game.rover.pos + Vec3::X * 3.0;
        game.items.push(Item::at(kind, at, game.rover.rot).tagged(tag));
        game.fit(fitting);
    }
    game.rover.drive.mode = DriveMode::Normal;
    drive(&mut game, 0.0, 0.5);
    game
}

fn drive(game: &mut Game, throttle: f32, seconds: f32) {
    for _ in 0..(seconds * 60.0) as usize {
        game.tick(&Controls { throttle, ..Default::default() }, 1.0 / 60.0);
    }
}

fn climbs(surface: Surface, grade: f32, parts: Build, back: bool) -> bool {
    let mut game = built(surface, if back { grade } else { -grade }, parts);
    let from = game.rover.pos.xz();
    drive(&mut game, if back { -0.7 } else { 0.7 }, 5.0);
    let gone = game.rover.pos.xz() - from;
    if back { gone.y > 1.5 } else { gone.y < -1.5 }
}

fn dash(surface: Surface, parts: Build) -> f32 {
    let mut game = built(surface, 0.0, parts);
    let from = game.rover.pos;
    drive(&mut game, 1.0, 4.0);
    game.rover.pos.distance(from)
}

fn main() {
    let rear = (ItemKind::RearDrive, "kit-rear", Fitting::Rear);
    let motor = (ItemKind::HaulMotors, "kit-motors", Fitting::Motors);
    let axle = (ItemKind::Axle, "kit-axle", Fitting::Axle);
    let nose = End::Nose;
    let tracks = (ItemKind::Tracks, "kit-tracks", Fitting::Tracks);
    let builds: [(&str, Build); 8] = [
        ("tracks", (nose, &[tracks])),
        ("tracks + haul", (nose, &[tracks, motor])),
        ("front", (nose, &[])),
        ("back", (End::Tail, &[])),
        ("second drive", (nose, &[rear])),
        ("haul motor", (nose, &[motor])),
        ("second + haul", (nose, &[rear, motor])),
        ("axle", (nose, &[axle])),
    ];
    let surfaces = [Surface::Asphalt, Surface::Gravel, Surface::Dirt, Surface::Grass, Surface::Mud, Surface::Sand, Surface::Snow];
    println!("{:<14}{}", "", surfaces.map(|s| format!("{:>14}", s.name())).concat());
    std::thread::scope(|scope| {
        let rows: Vec<_> = builds
            .iter()
            .map(|&(name, parts)| {
                let cells = surfaces.map(|surface| {
                    scope.spawn(move || {
                        let best = |back| {
                            let (mut low, mut high) = (0.0, 0.8);
                            for _ in 0..5 {
                                let mid = (low + high) * 0.5;
                                if climbs(surface, mid, parts, back) { low = mid } else { high = mid }
                            }
                            low
                        };
                        format!("{:>8.2} /{:.2}", best(false), best(true))
                    })
                });
                (name, cells)
            })
            .collect();
        for (name, cells) in rows {
            println!("{name:<14}{}", cells.map(|c| c.join().unwrap()).concat());
        }
    });
    println!();
    for (name, parts) in builds {
        println!("{name:<14}{}", surfaces.map(|s| format!("{:>12.1} m", dash(s, parts))).concat());
    }
}
