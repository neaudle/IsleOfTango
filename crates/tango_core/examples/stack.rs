// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! How well a load stays where it was put: `cargo run --release -p tango_core --example stack`.
//! For each stack, how far (cm) the thing that moved most has gone over the bed after half
//! a minute parked on a slope, and after weaving about and a hard stop, taking it easy and not. OFF is
//! how many are no longer aboard. Run it after changing how things touch in `cargo.rs`.

use std::sync::Arc;
use tango_core::cargo::{Item, ItemKind, on_rack, rack_centre};
use tango_core::game::Game;
use tango_core::glam::{Quat, Vec2, Vec3};
use tango_core::rover::{Controls, Rover};
use tango_core::trailer::Trailer;
use tango_core::world::{Surface, World};

/// So many of a kind, one on another, each turned this far, on the rover or on the trailer.
struct Stack(&'static str, ItemKind, usize, f32, bool);

const ACROSS: f32 = std::f32::consts::FRAC_PI_2;
const STACKS: [Stack; 7] = [
    Stack("1 box", ItemKind::StockSprings, 1, 0.0, false),
    Stack("3 boxes", ItemKind::StockSprings, 3, 0.0, false),
    Stack("1 board", ItemKind::Plank, 1, ACROSS, false),
    Stack("4 boards", ItemKind::Plank, 4, ACROSS, false),
    Stack("1 timber, trailer", ItemKind::Timber, 1, 0.0, true),
    Stack("3 timbers, trailer", ItemKind::Timber, 3, 0.0, true),
    Stack("4 boards, trailer", ItemKind::Plank, 4, 0.0, true),
];

/// How far down the pedal is and how far the wheel swings to either side.
const DRIVES: [(f32, f32); 2] = [(0.35, 0.18), (0.6, 0.35)];

fn bed(game: &Game, trailer: bool) -> &Rover {
    if trailer { &game.trailer.as_ref().unwrap().body } else { &game.rover }
}

fn load(stack: &Stack, grade: Vec2) -> Game {
    let at = Vec2::new(1000.0, 1000.0);
    let mut game = Game::in_world(Arc::new(World::bench(Surface::Asphalt, grade.x, grade.y)), at, 0.0);
    if stack.4 {
        game.trailer = Some(Trailer::parked(&game.world, at + Vec2::Y * 1.05, 0.0));
    }
    run(&mut game, 1.5, |_| Controls { handbrake: true, ..Controls::default() });
    let half = stack.1.build().0;
    let on = bed(&game, stack.4);
    let first = if half.z > 0.3 { on_rack(on, half) } else { rack_centre(on) + on.up() * (half.y + 0.002) };
    let all: Vec<_> = (0..stack.2).map(|n| {
        Item::at(stack.1, first + on.up() * ((half.y * 2.0 + 0.002) * n as f32), on.rot * Quat::from_rotation_y(stack.3))
    }).collect();
    game.items = all;
    game
}

fn run(game: &mut Game, seconds: f32, mut hands: impl FnMut(f32) -> Controls) {
    for k in 0..(seconds * 60.0) as usize {
        game.tick(&hands(k as f32 / 60.0), 1.0 / 60.0);
    }
}

fn places(game: &Game, trailer: bool) -> Vec<Vec3> {
    let on = bed(game, trailer);
    game.items.iter().map(|it| on.rot.inverse() * (it.pos - on.pos)).collect()
}

fn verdict(game: &Game, trailer: bool, was: &[Vec3]) -> String {
    let on = bed(game, trailer);
    let now = places(game, trailer);
    let off = now.iter().filter(|p| !on.spec.over_lid(**p)).count();
    let far = now.iter().zip(was).map(|(a, b)| (*a - *b).with_y(0.0).length()).fold(0.0, f32::max);
    if off > 0 { format!("{off} OFF") } else { format!("{:.1}", far * 100.0) }
}

fn main() {
    let slopes = [("level", Vec2::ZERO), ("side 15%", Vec2::new(0.15, 0.0)), ("side 30%", Vec2::new(0.3, 0.0)), ("up 30%", Vec2::new(0.0, -0.3))];
    print!("{:20}", "");
    slopes.iter().for_each(|(name, _)| print!("{name:>10}"));
    println!("{:>10}{:>10}", "easy", "hard");
    let rows: Vec<String> = std::thread::scope(|s| {
        let work: Vec<_> = STACKS.iter().map(|stack| {
            s.spawn(move || {
                let still = Controls { handbrake: true, ..Controls::default() };
                let mut row = format!("{:20}", stack.0);
                for (_, grade) in slopes {
                    let mut game = load(stack, grade);
                    run(&mut game, 1.0, |_| still);
                    let was = places(&game, stack.4);
                    run(&mut game, 30.0, |_| still);
                    row += &format!("{:>10}", verdict(&game, stack.4, &was));
                }
                for (throttle, lock) in DRIVES {
                    let mut game = load(stack, Vec2::ZERO);
                    run(&mut game, 1.0, |_| still);
                    let was = places(&game, stack.4);
                    run(&mut game, 12.0, |t| Controls { throttle, steer: lock * (t * 1.3).sin(), ..Controls::default() });
                    run(&mut game, 3.0, |_| Controls { handbrake: true, ..Controls::default() });
                    row += &format!("{:>10}", verdict(&game, stack.4, &was));
                }
                row
            })
        }).collect();
        work.into_iter().map(|w| w.join().expect("a stack")).collect()
    });
    rows.iter().for_each(|r| println!("{r}"));
}
