// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use tango_core::cargo::{Item, ItemKind};
use tango_core::game::Game;
use tango_core::glam::{Vec2, Vec3Swizzles};
use tango_core::island::START;
use tango_core::island::mantel::{BANISTER, CREST, LIP, MANTEL, POOL};
use tango_core::rover::Controls;
use tango_core::weather::Sky;

#[test]
fn the_banister_drops_steeply_towards_the_village() {
    let world = crate::shared_island();
    for w in CREST[1..7].windows(2) {
        let (a, b) = (Vec2::new(w[0].0, w[0].1), Vec2::new(w[1].0, w[1].1));
        let p = a.midpoint(b);
        let q = p - (b - a).perp().normalize() * 18.0;
        let drop = world.landform(p.x, p.y) - world.landform(q.x, q.y);
        assert!(drop > 8.0, "only {drop:.1} m down from {p} to {q}");
    }
}

/// The top half of it is the first thing on the hill that anybody sees from the water.
#[test]
fn the_falls_show_from_the_jetty() {
    let world = crate::shared_island();
    let from = Vec2::new(2643.0, 2560.0).extend(world.height(2643.0, 2560.0) + 1.5).xzy();
    let to = LIP.lerp(POOL, 0.3);
    let to = to.extend(world.water_level(to.x, to.y) + 0.5).xzy();
    let steps = (from.distance(to) / 2.0) as usize;
    for k in 1..steps - 4 {
        let p = from.lerp(to, k as f32 / steps as f32);
        assert!(world.height(p.x, p.z) < p.y, "the hill is in the way at {p}");
    }
}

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

#[test]
fn the_names_on_the_signs_are_places_there() {
    let world = crate::shared_island();
    for name in [MANTEL, BANISTER] {
        let at = world.places[world.place_named(name).unwrap()].pos;
        assert!(world.dry(at.x, at.y) && world.landform(at.x, at.y) > 100.0, "{name} is at {at}");
    }
}
