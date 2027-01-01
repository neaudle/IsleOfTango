// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use tango_core::cargo::{Item, ItemKind};
use tango_core::game::Game;
use tango_core::island::START;
use tango_core::island::mantel::POOL;
use tango_core::rover::Controls;
use tango_core::weather::Sky;

/// What is dropped in the pool comes down past the village, through the pipes, and out at the bay.
#[test]
fn a_duck_goes_from_the_pool_to_the_bay() {
    let mut game = Game::in_world(crate::shared_island(), START, 0.0);
    game.force_sky(Some(Sky::FAIR));
    let mut duck = Item::on_ground(ItemKind::Duck, &game.world, POOL.x, POOL.y + 6.0, 0.0);
    duck.pos.y += 1.0;
    game.items.push(duck);
    let i = game.items.len() - 1;
    let mut at = Vec::new();
    for s in 0..60 * 8 {
        for _ in 0..60 {
            game.tick(&Controls::default(), 1.0 / 60.0);
        }
        if s % 10 == 0 {
            at.push(game.items[i].pos.round());
        }
        if game.items[i].pos.y < 1.0 && game.items[i].pos.z > 2490.0 {
            println!("{s} s");
            return;
        }
    }
    panic!("it got as far as {at:?}");
}
