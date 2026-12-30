// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Tove's skiff: it stays on the green until it has both its paint and
//! its paddle, then goes in the water, and she takes it round the bay.

use tango_core::game::{DAY, Game};
use tango_core::glam::Vec3Swizzles;
use tango_core::island::{self, TOVE};
use tango_core::people::Doing;
use tango_core::rover::Controls;
use tango_core::skiff::{PADDLE_TAG, Waters};
use tango_core::world::Look;

fn run(game: &mut Game, island_hours: f64, mut each: impl FnMut(&Game)) {
    let until = game.clock + island_hours * 3600.0;
    while game.clock < until {
        game.tick(&Controls::default(), 0.1);
        each(game);
    }
}

#[test]
fn the_way_round_the_bay_is_deep_water_clear_of_everything() {
    let world = crate::shared_island();
    let w = Waters::find(&world).expect("the island has a beach by the jetty");
    assert!((300.0..600.0).contains(&w.length()), "one lap is a few minutes' paddling: {} m", w.length());
    for p in &w.route {
        let depth = world.water_level(p.x, p.y) - world.land_height(p.x, p.y);
        assert!(depth > 0.45, "the line runs aground at {p:?}: {depth} m");
        for o in world.obstacles.iter().filter(|o| matches!(o.look, Look::Boat | Look::Pile)) {
            assert!(o.centre.xz().distance(*p) > 4.0, "the line fouls a {:?} at {p:?}", o.look);
        }
    }
    // She steps in from dry sand, within a stride of the boat.
    assert!(world.ground(w.stand.x, w.stand.y).water.is_none());
    assert!(w.stand.distance(w.berth) < 2.6, "{} m from the sand to the boat", w.stand.distance(w.berth));
    assert!(world.ground(w.watch.x, w.watch.y).water.is_none());
}

#[test]
fn she_paddles_it_round_the_bay_and_back_to_the_beach() {
    let mut game = crate::new_game();
    game.force_sky(Some(tango_core::weather::Sky::FAIR));
    run(&mut game, 0.1, |_| {});
    assert!(game.skiff.afloat() && !game.skiff.crewed);
    let paddle = island::tagged(&game.items, PADDLE_TAG).unwrap();
    assert!(game.items[paddle].pos.distance(game.skiff.pos) < 1.0, "the paddle lies in the boat");

    // Next morning she is out in it, and comes back to the same beach.
    let w = game.skiff.waters.clone().unwrap();
    let (mut out, mut far, mut wet_feet, mut gripped) = (false, 0.0f32, false, false);
    // (Nothing is being watched overnight: skip to seven the next morning.)
    game.clock = ((game.clock / DAY).floor() + 1.0) * DAY + 7.0 * 3600.0;
    run(&mut game, 6.0, |g| {
        let tove = &g.people[TOVE];
        if tove.doing == Doing::Rowing {
            out = true;
            far = far.max(g.skiff.pos.xz().distance(w.berth));
            // (Or on her way down the beach to it, when the sea is out.)
            let walk = w.ebb(g.world.tide()).length() + 0.2;
            assert!(tove.pos.distance(g.skiff.pos) < 2.4 + if tove.crouch < 0.01 { walk } else { 0.0 }, "she is where the boat is: {} from {}, crouch {}, walk {walk}", tove.pos, g.skiff.pos, tove.crouch);
            let deep = g.world.tide() - g.world.land_height(g.skiff.pos.x, g.skiff.pos.z);
            assert!(deep > 0.45, "aground with {deep} m under it");
            if let Some([top, low]) = g.skiff.grips {
                gripped = true;
                let sat = tove.pos.y - g.skiff.pos.y;
                assert!((0.0..0.15).contains(&sat) && tove.crouch > 0.99, "sat on the thwart, feet on the boards: {sat}");
                let it = &g.items[paddle];
                assert!(it.pos.distance(top.lerp(low, 0.5)) < 0.45, "the paddle is in her hands");
            }
        } else if tove.outdoors() {
            wet_feet |= g.world.ground(tove.pos.x, tove.pos.z).water.is_some_and(|l| l - tove.pos.y > 0.3);
        }
    });
    assert!(out && gripped, "she went out with the paddle");
    assert!(far > 100.0, "right out into the bay: {far} m");
    assert!(!wet_feet, "and never walked on the sea bed");
    assert!(!game.skiff.crewed && game.skiff.pos.xz().distance(w.berth + w.ebb(game.world.tide())) < 0.5, "the boat is back at the beach by one o'clock");
    assert!(game.people[TOVE].doing != Doing::Rowing);
}

#[test]
fn a_save_made_mid_outing_comes_back_with_her_still_in_the_boat() {
    let mut game = crate::new_game();
    game.force_sky(Some(tango_core::weather::Sky::FAIR));
    let mut saved = None;
    run(&mut game, 0.1, |_| {});
    game.clock = ((game.clock / DAY).floor() + 1.0) * DAY + 7.5 * 3600.0;
    run(&mut game, 3.5, |g| {
        if saved.is_none() && g.skiff.crewed && g.skiff.along > 120.0 {
            saved = Some((g.save(), g.skiff.along));
        }
    });
    let (text, along) = saved.expect("she went out the next morning");
    let mut back = crate::new_game();
    back.force_sky(Some(tango_core::weather::Sky::FAIR));
    back.load(&text).unwrap();
    assert!(back.skiff.afloat() && back.skiff.crewed);
    back.tick(&Controls::default(), 0.5);
    assert_eq!(back.people[TOVE].doing, Doing::Rowing);
    assert!((back.skiff.along - along).abs() < 3.0);
    assert!(back.people[TOVE].pos.distance(back.skiff.pos) < 2.2);
    // And a fresh save puts it back at the beach.
    let fresh = crate::new_game().save();
    back.load(&fresh).unwrap();
    back.tick(&Controls::default(), 0.1);
    assert!(back.skiff.afloat() && !back.skiff.crewed);
}
