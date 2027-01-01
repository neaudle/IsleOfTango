// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! On the other side of the sound. Both jobs can be done with one trip each.

use tango_core::game::{Game, save::{snapshot, reopen}};
use tango_core::glam::{Vec2, Vec3Swizzles};
use tango_core::island::{moor, tagged};
use tango_core::rover::Controls;
use tango_core::weather::Sky;

fn wait(game: &mut Game, seconds: usize) {
    for _ in 0..seconds * 20 {
        game.tick(&Controls { handbrake: true, ..Controls::IDLE }, 0.05);
    }
}

#[test]
fn the_ball_stays_in_the_yard_until_somebody_brings_it_up() {
    for world in crate::islands() {
        let mut g = Game::in_world(world.into(), moor::BALL + Vec2::Y, 0.0);
        g.force_sky(Some(Sky::FAIR));
        let yard = g.world.place_named(moor::CREEL).unwrap();
        let points_to_it = |at: Vec2| g.world.signs.iter().any(|s| s.pos.distance(at) < 24.0 && s.fingers.iter().any(|f| f.place == yard));
        assert!(points_to_it(moor::GREEN) && points_to_it(tango_core::island::sound::PUT_IN));
        let b = tagged(&g.items, "hagg-end-ball").unwrap();
        assert!(g.kickabouts.with(&g.items, b).unwrap().lost());
        wait(&mut g, 12);
        assert!(g.items[b].pos.xz().distance(moor::BALL) < 0.3);
        assert!(tango_core::chompy::would_balk(&g.arm, &g.world, &g.rover, &g.items, b).is_none());
    }
}

#[test]
fn the_bench_first_then_a_board_down_the_hill() {
    let mut g = crate::new_game();
    g.force_sky(Some(Sky::FAIR));
    g.clock = (3.0 * 24.0 + 9.5) * 3600.0;
    g.gather();
    g.look_up();
    let timber = tagged(&g.items, "creel-timber").unwrap();
    let board = tagged(&g.items, "green-board").unwrap();
    assert!(g.items[timber].pos.xz().distance(moor::BOAT) < 5.0);
    assert!(g.items[board].pos.xz().distance(moor::TABLE) < 5.0);

    // Leave a timber at the missing seat, then do the same at the hull.
    let leave = |g: &mut Game, i: usize, by: Vec2| {
        g.place_rover(by + Vec2::Y * 2.0, 0.0);
        let it = &mut g.items[i];
        let at = by.extend(g.world.height(by.x, by.y) + it.half.y + 0.02).xzy();
        it.stand(at, it.rot);
        it.brought = true;
        wait(g, 80);
    };
    leave(&mut g, timber, moor::TABLE + Vec2::X * 4.0);
    assert!(g.makings.all[1].done() && g.makings.has(timber));
    assert!(g.notebook().iter().any(|(_, s, over)| !over && s.contains(moor::CREEL) && s.contains(moor::HAGG)), "{:?}", g.notebook());
    assert!(g.atlas.knows(moor::CREEL));
    let (mut g, exact) = reopen(&snapshot(&g).unwrap()).unwrap();
    assert!(exact && g.makings.has(timber));
    leave(&mut g, board, moor::BOAT + Vec2::X * 5.0);
    assert!(g.boats.all[1].boards.contains(&Some(board)));
    assert!(g.boats.all[0].boards.iter().all(Option::is_none));
    assert!(g.atlas.knows("Bill Saddle"));
}
