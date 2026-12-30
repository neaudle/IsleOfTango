// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What the cart is like to pull: how fast it gets up a hill with so many
//! lengths of driftwood in it, on what surface, how it stops at the bottom, and
//! on what hill it can be left.

use std::sync::Arc;
use tango_core::cargo::{Item, ItemKind};
use tango_core::cart::Cart;
use tango_core::game::Game;
use tango_core::glam::{Vec2, Vec3};
use tango_core::rover::Controls;
use tango_core::world::{Surface, World};

fn towing(surface: Surface, grade: f32, lengths: usize) -> Game {
    let mut game = Game::in_world(Arc::new(World::bench(surface, 0.0, grade)), Vec2::splat(1000.0), 0.0);
    let cart = Cart::behind(&game.world, &game.rover);
    for k in 0..lengths {
        let at = Vec3::new((k % 4) as f32 * 0.135 - 0.2025, (k / 4) as f32 * 0.125 + 0.065, 0.0);
        game.items.push(Item::at(ItemKind::Driftwood, cart.floor() + cart.rot * at, cart.rot));
    }
    game.cart = Some(cart);
    run(&mut game, Controls::default(), 1.5);
    game
}

fn run(game: &mut Game, input: Controls, seconds: f32) {
    for _ in 0..(seconds * 60.0) as usize {
        game.tick(&input, 1.0 / 60.0);
    }
}

fn main() {
    println!("speed after 6 s with the pedal down, m/s, and how far it takes to stop from there on the pedal, m");
    println!("{:>8} {:>6} {:>14} {:>14} {:>14} {:>14}", "", "rises", "empty", "4 lengths", "8 lengths", "12 lengths");
    for surface in [Surface::Asphalt, Surface::Gravel, Surface::Grass, Surface::Sand] {
        for grade in [0.0, 0.08, 0.14, 0.2] {
            print!("{:>8} {:>5.0}%", surface.name(), grade * 100.0);
            for lengths in [0, 4, 8, 12] {
                let mut game = towing(surface, -grade, lengths);
                run(&mut game, Controls { throttle: 1.0, ..Default::default() }, 6.0);
                let (speed, from) = (game.rover.speed(), game.rover.pos);
                let mut time = 0;
                while game.rover.speed() > 0.1 && time < 600 {
                    game.tick(&Controls { throttle: -1.0, ..Default::default() }, 1.0 / 60.0);
                    time += 1;
                }
                let left = (0..lengths).filter(|&i| game.in_cart(i)).count();
                print!("  {speed:5.1} {:4.1}m {left:2}", game.rover.pos.distance(from));
            }
            println!();
        }
    }
    println!("\nleft on a hill for 6 s with the handbrake on, and with nothing on: how far it rolls, m");
    println!("{:>8} {:>6} {:>14} {:>14} {:>14} {:>14}", "", "rises", "no cart", "empty", "4 lengths", "8 lengths");
    let lever = Controls { handbrake: true, ..Default::default() };
    for surface in [Surface::Asphalt, Surface::Gravel, Surface::Grass] {
        for grade in [0.1, 0.15, 0.2, 0.25, 0.3] {
            print!("{:>8} {:>5.0}%", surface.name(), grade * 100.0);
            for lengths in [None, Some(0), Some(4), Some(8)] {
                let rolls = |input: Controls| {
                    let mut game = towing(surface, -grade, lengths.unwrap_or(0));
                    if lengths.is_none() {
                        game.cart = None;
                    }
                    let from = game.rover.pos;
                    run(&mut game, input, 6.0);
                    game.rover.pos.distance(from)
                };
                print!("   {:5.2} {:5.2}", rolls(lever), rolls(Controls::default()));
            }
            println!();
        }
    }
    println!("\nstood on a slope of grass and then let go of, every quarter of a second: cm gone, how its nose points, and how far back in it the load is, m");
    let mut game = towing(Surface::Grass, -0.2, 6);
    let from = game.cart.as_ref().unwrap().pos;
    for k in 0..12 {
        if k == 4 {
            game.hitch();
        }
        run(&mut game, Controls::default(), 0.25);
        let c = game.cart.as_ref().unwrap();
        let back: Vec<String> = game.items.iter().map(|it| format!("{:.2}", (c.rot.inverse() * (it.pos - c.pos)).z)).collect();
        println!("{:5.1} {:.3} {}", c.pos.distance(from) * 100.0, c.forward().y, back.join(" "));
    }
}
