//! Chompy's line with a loose thing at the end of it, from all round: how
//! often it comes aboard, and where it was left if not.
//!
//! `cargo run -p tango_core --example fetch`

use std::sync::Arc;
use tango_core::cargo::{Item, ItemKind};
use tango_core::game::Game;
use tango_core::glam::Vec2;
use tango_core::rover::Controls;
use tango_core::world::{Surface, World};

fn main() {
    use ItemKind::*;
    let world = Arc::new(World::bench(Surface::Grass, 0.0, 0.0));
    let here = Vec2::splat(1000.0);
    for kind in [Driftwood, Plank, HardHat, Ball, BushTyres, LongSprings, Umbrella] {
        let mut lost = Vec::new();
        for k in 0..36 {
            let (round, far) = (k as f32 * 0.5236 + 0.1, [2.5, 6.0, 11.0][k / 12]);
            let mut game = Game::in_world(world.clone(), here, 0.0);
            let at = here + Vec2::new(round.sin(), -round.cos()) * far;
            game.items = vec![Item::on_ground(kind, &game.world, at.x, at.y, k as f32 * 1.3)];
            game.cast(game.items[0].pos);
            for _ in 0..480 {
                game.tick(&Controls::default(), 1.0 / 60.0);
            }
            if !game.aboard(0) {
                let off = game.rover.rot.inverse() * (game.items[0].pos - game.rover.pos);
                lost.push(format!("  {:.0} degrees round, {far} m off: {:?}, left at {off:.1}", round.to_degrees(), game.arm.chompy.task));
            }
        }
        println!("{kind:?}: {} of 36 aboard", 36 - lost.len());
        lost.iter().for_each(|l| println!("{l}"));
    }
}
