// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What the trailer does for the rover, next to the rover by itself: getting
//! away, the steepest hill it gets up, stopping, turning, straightening out
//! after a bend, and backing up. Give words from the titles to see only those
//! tables: `tow -- straightens`.

use std::sync::Arc;
use tango_core::cargo::{Item, ItemKind, rack_centre};
use tango_core::game::Game;
use tango_core::glam::{Vec2, Vec3, Vec3Swizzles};
use tango_core::rover::Controls;
use tango_core::trailer::Trailer;
use tango_core::world::{Surface, World};

/// The rover alone, with the trailer on and nothing in it, and with so many blocks of 4 kg.
const LOADS: [Option<usize>; 4] = [None, Some(0), Some(3), Some(6)];
const IDLE: Controls = Controls { throttle: 0.0, steer: 0.0, handbrake: false, jets: false };

fn with(surface: Surface, grade: f32, load: Option<usize>) -> Game {
    let mut game = Game::in_world(Arc::new(World::bench(surface, 0.0, grade)), Vec2::splat(1000.0), 0.0);
    if let Some(lengths) = load {
        let trailer = Trailer::behind(&game.world, &game.rover);
        for k in 0..lengths {
            let at = Vec3::new((k % 3) as f32 * 0.135 - 0.135, (k / 3) as f32 * 0.122 + 0.062, 0.0);
            let mut block = Item::at(ItemKind::StockMotor, rack_centre(&trailer.body) + trailer.body.rot * at, trailer.body.rot);
            (block.half, block.mass) = (Vec3::new(0.065, 0.06, 0.26), 4.0);
            game.items.push(block);
        }
        game.trailer = Some(trailer);
    }
    run(&mut game, IDLE, 0.4);
    game
}

fn run(game: &mut Game, input: Controls, seconds: f32) {
    for _ in 0..(seconds * 60.0) as usize {
        game.tick(&input, 1.0 / 60.0);
    }
}

fn state(game: &Game) -> String {
    let t = game.trailer.as_ref();
    let left = (0..game.items.len()).filter(|&i| game.on_trailer(i)).count();
    let on = if t.is_none_or(|t| t.hitched) { "" } else { " OFF" };
    let over = if game.rover.tipped() || t.is_some_and(|t| t.body.tipped()) { " OVER" } else { "" };
    format!("{left}{on}{over}")
}

/// Every cell of a table at once.
fn table<T: Copy + Send + Sync>(title: &str, rows: &[(String, T)], cell: impl Fn(T, Option<usize>) -> String + Sync) {
    let asked: Vec<String> = std::env::args().skip(1).collect();
    if !asked.is_empty() && !asked.iter().any(|word| title.contains(word.as_str())) {
        return;
    }
    println!("\n{title}\n{:12}{:>26}{:>26}{:>26}{:>26}", "", "alone", "empty", "3 lengths", "6 lengths");
    let cell = &cell;
    std::thread::scope(|s| {
        let rows: Vec<_> = rows.iter().map(|(name, row)| (name, LOADS.map(|load| s.spawn(move || cell(*row, load))))).collect();
        for (name, cells) in rows {
            println!("{name:12}{}", cells.map(|c| format!("{:>26}", c.join().unwrap())).concat());
        }
    });
}

fn main() {
    let go = Controls { throttle: 1.0, ..IDLE };
    use Surface::{Asphalt, Grass, Gravel, Mud, Sand, Snow};
    let grounds: Vec<_> = [Asphalt, Gravel, Grass, Sand, Mud, Snow].into_iter().flat_map(|s| [0.0, 0.2].map(|g| (format!("{} {:.0}%", s.name(), g * 100.0), (s, g)))).collect();
    table("m/s after 1.5 s and after 6 s, m to stop on the pedal, and what is left in it", &grounds, |(surface, grade), load| {
        let mut game = with(surface, -grade, load);
        run(&mut game, go, 1.5);
        let away = game.rover.speed();
        run(&mut game, go, 4.5);
        let (speed, from) = (game.rover.speed(), game.rover.pos);
        for _ in 0..240 {
            if game.rover.speed() < 0.1 {
                break;
            }
            game.tick(&Controls { throttle: -1.0, ..IDLE }, 1.0 / 60.0);
        }
        format!("{away:.1} {speed:.1} {:.1}m {}", game.rover.pos.distance(from), state(&game))
    });
    let grounds: Vec<_> = [Gravel, Grass, Mud, Snow].map(|s| (s.name().to_string(), s)).into();
    table("the steepest it gets 3 m up from standing, %", &grounds, |surface, load| {
        let gets_up = |grade: &f32| {
            let mut game = with(surface, -grade, load);
            let from = game.rover.pos.z;
            run(&mut game, go, 3.0);
            from - game.rover.pos.z > 3.0
        };
        format!("{:.0}", (1..18).map(|k| k as f32 * 0.05).take_while(gets_up).last().unwrap_or(0.0) * 100.0)
    });
    let ways: Vec<_> = [Asphalt, Gravel, Grass].into_iter().flat_map(|s| [false, true].map(|l| (format!("{}{}", s.name(), if l { " lever" } else { "" }), (s, l)))).collect();
    table("hard over from flat out for 1.2 s: how far round it got and the most it folded, degrees, and what is left", &ways, |(surface, handbrake), load| {
        let mut game = with(surface, 0.0, load);
        run(&mut game, go, 3.0);
        let (mut most, mut round) = (0.0f32, 0.0);
        for _ in 0..72 {
            game.tick(&Controls { throttle: 0.6, steer: 1.0, handbrake, jets: false }, 1.0 / 60.0);
            round -= game.rover.ang.y / 60.0;
            most = most.max(game.trailer.as_ref().map_or(0.0, |t| t.folded(&game.rover).0.abs()));
        }
        format!("{:.0} {:.0} {}", f32::to_degrees(round), most.to_degrees(), state(&game))
    });
    let ways: Vec<_> = [Asphalt, Gravel, Grass, Sand, Mud, Snow].into_iter().flat_map(|s| [false, true].map(|l| (format!("{}{}", s.name(), if l { " crawl" } else { "" }), (s, l)))).collect();
    table("straightens out: pedal down and hard over for 1.5 s, then the wheel let go and the pedal kept down. Most folded, how folded 1 s and 3 s on, degrees, m/s by then, and what is left", &ways, |(surface, crawl), load| {
        let mut game = with(surface, 0.0, load);
        run(&mut game, go, if crawl { 0.4 } else { 3.0 });
        let fold = |game: &Game| game.trailer.as_ref().map_or(0.0, |t| t.folded(&game.rover).0.to_degrees().abs());
        let mut most = 0.0f32;
        for _ in 0..90 {
            game.tick(&Controls { throttle: 1.0, steer: 1.0, ..IDLE }, 1.0 / 60.0);
            most = most.max(fold(&game));
        }
        run(&mut game, go, 1.0);
        let one = fold(&game);
        run(&mut game, go, 2.0);
        format!("{most:.0} {one:.0} {:.0} {:.1} {}", fold(&game), game.rover.vel.length(), state(&game))
    });
    let wheel: Vec<_> = [0.0, 0.25, 0.6, 1.0].map(|s| (format!("wheel {s}"), s)).into();
    table("backing up for 3 s: how far back and across, m, how far round and how folded, degrees", &wheel, |steer, load| {
        let mut game = with(Gravel, 0.0, load);
        let from = game.rover.pos.xz();
        run(&mut game, Controls { throttle: -0.25, steer, ..IDLE }, 3.0);
        let off = game.rover.pos.xz() - from;
        let fold = game.trailer.as_ref().map_or(0.0, |t| t.folded(&game.rover).0.to_degrees());
        format!("{:.1} {:.1} {:.0} {fold:.0}", off.y, off.x, game.rover.heading().to_degrees())
    });
}
