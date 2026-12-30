// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The cart, through the driver's own controls: getting it on the ball, what
//! it is like to pull, and what becomes of what is in it.

use std::sync::Arc;
use tango_core::cargo::{Item, ItemKind};
use tango_core::cart::{Cart, ball};
use tango_core::game::save::{resume, snapshot};
use tango_core::game::{Driver, Game};
use tango_core::glam::{Quat, Vec2, Vec3, Vec3Swizzles};
use tango_core::rover::Controls;
use tango_core::world::{Surface, World};

const IDLE: Controls = Controls { throttle: 0.0, steer: 0.0, handbrake: false };
const GO: Controls = Controls { throttle: 1.0, ..IDLE };

fn run(game: &mut Game, input: Controls, seconds: f32) {
    for _ in 0..(seconds * 60.0) as usize {
        game.tick(&input, 1.0 / 60.0);
    }
}

/// Heading north, with the cart on. A negative grade rises ahead of the nose.
fn towing(surface: Surface, grade: f32, lengths: usize) -> Game {
    let mut game = Game::in_world(Arc::new(World::bench(surface, 0.0, grade)), Vec2::splat(1000.0), 0.0);
    let cart = Cart::behind(&game.world, &game.rover);
    for k in 0..lengths {
        // Four abreast, and then another layer.
        let at = Vec3::new((k % 4) as f32 * 0.135 - 0.2025, (k / 4) as f32 * 0.125, 0.0);
        game.items.push(Item::at(ItemKind::Driftwood, cart.floor() + cart.rot * (at + Vec3::Y * 0.065), cart.rot));
    }
    game.cart = Some(cart);
    run(&mut game, IDLE, 1.5);
    game
}

fn cart(game: &Game) -> &Cart {
    game.cart.as_ref().unwrap()
}

fn apart(game: &Game) -> f32 {
    cart(game).cup().distance(ball(&game.rover))
}

fn aboard(game: &Game) -> usize {
    (0..game.items.len()).filter(|&i| game.in_cart(i)).count()
}

#[test]
fn backed_up_to_it_goes_on_the_ball_and_let_go_of_it_stays_there() {
    let mut game = Game::in_world(Arc::new(World::bench(Surface::Asphalt, 0.0, 0.0)), Vec2::splat(1000.0), 0.0);
    // Its bar ends a good metre behind, and a hand's breadth to one side.
    game.cart = Some(Cart::parked(&game.world, Vec2::new(1000.08, 1002.4), 0.05));
    run(&mut game, IDLE, 1.0);
    assert!(!cart(&game).hitched);
    let back = Controls { throttle: -0.3, ..IDLE };
    assert!((0..360).any(|_| {
        game.tick(&back, 1.0 / 60.0);
        cart(&game).hitched
    }), "never caught: {} m apart", apart(&game));
    run(&mut game, IDLE, 0.5);
    let from = cart(&game).pos;
    run(&mut game, GO, 2.0);
    assert!(cart(&game).pos.distance(from) > 4.0 && apart(&game) < 0.03, "{} m apart", apart(&game));
    // Let go on the move, it stops by itself, and is not caught again at once.
    assert!(game.hitch());
    run(&mut game, GO, 4.0);
    assert!(!cart(&game).hitched && cart(&game).vel.length() < 0.05 && apart(&game) > 5.0);
    assert!(!cart(&game).over());
}

#[test]
fn backed_into_with_the_pedal_down_it_is_caught_all_the_same() {
    for (away, aside) in [(1.6, 0.0), (2.4, 0.06), (3.4, -0.06)] {
        let mut game = Game::in_world(Arc::new(World::bench(Surface::Asphalt, 0.0, 0.0)), Vec2::splat(1000.0), 0.0);
        game.cart = Some(Cart::parked(&game.world, Vec2::new(1000.0 + aside, 1000.0 + away), 0.0));
        run(&mut game, IDLE, 0.5);
        run(&mut game, Controls { throttle: -1.0, ..IDLE }, 1.0);
        run(&mut game, Controls { handbrake: true, ..IDLE }, 1.5);
        assert!(cart(&game).hitched && apart(&game) < 0.03, "from {away} m: {} m apart", apart(&game));
    }
}

#[test]
fn it_follows_round_a_bend_and_keeps_its_load() {
    let mut game = towing(Surface::Gravel, 0.0, 8);
    assert_eq!(aboard(&game), 8);
    run(&mut game, GO, 2.0);
    for steer in [0.5, -0.5, 0.5] {
        run(&mut game, Controls { throttle: 0.6, steer, ..IDLE }, 1.5);
        assert!(apart(&game) < 0.04 && !cart(&game).over() && !game.rover.tipped(), "{} m apart", apart(&game));
    }
    run(&mut game, Controls { handbrake: true, ..IDLE }, 3.0);
    assert!(aboard(&game) >= 7,"{} left", aboard(&game));
}

#[test]
fn a_heavy_load_is_felt_on_a_hill() {
    let climbed = |lengths: usize| {
        let mut game = towing(Surface::Gravel, -0.14, lengths);
        let from = game.rover.pos;
        run(&mut game, GO, 5.0);
        game.rover.pos.distance(from) * (from.z - game.rover.pos.z).signum()
    };
    let (empty, full) = (climbed(0), climbed(8));
    assert!(empty > 14.0 && full < 0.75 * empty && full > 2.0, "{empty} m empty, {full} m full");
}

#[test]
fn the_handbrake_holds_a_load_on_a_hill_that_would_drag_the_rover_down() {
    let rolled = |handbrake: bool| {
        let mut game = towing(Surface::Grass, -0.3, 8);
        let from = game.rover.pos;
        run(&mut game, Controls { handbrake, ..IDLE }, 5.0);
        game.rover.pos.distance(from)
    };
    let (held, let_go) = (rolled(true), rolled(false));
    assert!(held < 0.2 && let_go > 3.0, "{held} m with it on, {let_go} m without");
}

#[test]
fn stood_on_a_slope_on_its_own_it_stays() {
    let mut game = towing(Surface::Grass, -0.2, 6);
    assert!(game.hitch());
    let from = cart(&game).pos;
    run(&mut game, GO, 3.0);
    run(&mut game, IDLE, 4.0);
    let lie: Vec<Vec3> = game.items.iter().map(|it| cart(&game).rot.inverse() * (it.pos - cart(&game).pos)).collect();
    assert!(cart(&game).pos.distance(from) < 0.15 && aboard(&game) == 6, "went {} m, load at {lie:?}", cart(&game).pos.distance(from));
    assert!(cart(&game).at_rest());
}

#[test]
fn left_standing_on_the_ball_everything_comes_to_rest() {
    let mut game = towing(Surface::Asphalt, -0.05, 6);
    run(&mut game, IDLE, 8.0);
    assert!(game.rover.at_rest() && cart(&game).at_rest(), "rover {:?} cart {:?} {:?}", game.rover.vel, cart(&game).vel, cart(&game).ang);
    let from = cart(&game).pos;
    run(&mut game, IDLE, 5.0);
    assert!(cart(&game).pos.distance(from) < 0.002);
    // And it is all still there to be driven off with.
    run(&mut game, GO, 1.5);
    assert!(cart(&game).pos.distance(from) > 2.0 && aboard(&game) == 6);
}

#[test]
fn it_goes_with_the_rover_to_the_shoulder_and_back() {
    let mut game = super::new_game();
    game.place_rover(Vec2::new(2640.0, 2408.0), 0.7);
    game.cart = Some(Cart::behind(&game.world, &game.rover));
    let there = Vec2::new(2934.0, 2262.0);
    let mut driver = Driver::to(&game.world, &game.rover, there, 6.0);
    for _ in 0..120 * 60 {
        let input = driver.controls(&game.rover);
        game.tick(&input, 1.0 / 60.0);
        if driver.arrived() {
            break;
        }
    }
    assert!(driver.arrived(), "stuck at {}", game.rover.pos);
    assert!(cart(&game).hitched && !cart(&game).over() && apart(&game) < 0.05);
}

#[test]
fn neighbours_unload_what_is_brought_to_their_door() {
    let mut game = super::new_game();
    game.clock = 5.0 * 86_400.0 + 11.0 * 3600.0;
    game.force_sky(Some(tango_core::weather::Sky::FAIR));
    game.gather();
    let yards = game.woodpiles.yards.clone();
    let at = |k: usize| yards[k].onto.stand;
    // Somewhere there is room to stand a cart, with somebody at home.
    let k = (0..yards.len())
        .find(|&k| game.people.iter().any(|p| p.house == Some(yards[k].house) && !p.young) && !game.world.solids_near(at(k).x, at(k).y).any(|o| o.centre.xz().distance(at(k)) < 1.0))
        .unwrap_or(0);
    game.woodpiles.piles[k].wood = 0.5;
    let out = (at(k) - yards[k].onto.at.xz()).normalize_or_zero();
    let stand = at(k) + out * 1.2;
    game.place_rover(stand + out * 30.0, 0.0);
    let mut cart = Cart::parked(&game.world, stand, 0.0);
    cart.taken = true;
    let i = game.item_of(ItemKind::Driftwood).unwrap();
    game.items[i].stand(cart.floor() + Vec3::Y * 0.08, Quat::IDENTITY);
    game.cart = Some(cart);
    for _ in 0..90 * 60 {
        game.tick(&IDLE, 1.0 / 60.0);
        if game.woodpiles.piles[k].wood > 1.0 {
            return;
        }
    }
    panic!("nobody took it: {:?} in cart {}", game.items[i].pos, game.in_cart(i));
}

/// With the rover still on it and the handbrake up, whichever way round the
/// two of them stand: nose to the door, tail to it, or side on.
#[test]
fn they_empty_it_without_waiting_for_the_rover_to_let_go() {
    let island = super::shared_island();
    let unloaded = |heading: f32| {
        let mut game = Game::in_world(island.clone(), Vec2::new(2544.5, 2413.5), heading);
        game.clock = 5.0 * 86_400.0 + 11.0 * 3600.0;
        game.force_sky(Some(tango_core::weather::Sky::FAIR));
        game.gather();
        let load: Vec<usize> = (0..game.items.len()).filter(|&i| game.in_cart(i)).collect();
        let near = |k: &usize| game.woodpiles.yards[*k].onto.at.xz().distance(game.rover.pos.xz());
        let k = (0..game.woodpiles.yards.len()).min_by(|a, b| near(a).total_cmp(&near(b))).unwrap();
        game.woodpiles.piles[k].wood = 0.5;
        let old = cart(&game).clone();
        let mut new = Cart::behind(&game.world, &game.rover);
        new.taken = true;
        for &i in &load {
            let it = &mut game.items[i];
            let (at, lie) = (old.rot.inverse() * (it.pos - old.pos), old.rot.inverse() * it.rot);
            it.stand(new.pos + new.rot * (at + Vec3::Y * 0.02), new.rot * lie);
        }
        let from = new.pos;
        game.cart = Some(new);
        for _ in 0..100 * 60 {
            game.tick(&Controls { handbrake: true, ..IDLE }, 1.0 / 60.0);
            if load.iter().all(|&i| !game.in_cart(i)) {
                break;
            }
        }
        (aboard(&game), cart(&game).pos.distance(from))
    };
    std::thread::scope(|s| {
        let all = [0.0, 1.57, 3.14, 4.71].map(|heading| (heading, s.spawn(move || unloaded(heading))));
        for (heading, it) in all {
            let (left, moved) = it.join().unwrap();
            assert!(left == 0 && moved < 0.2, "heading {heading}: {left} left in it, pushed {moved} m");
        }
    });
}

#[test]
fn whoever_has_set_off_for_the_shore_turns_back_for_a_load_at_the_door() {
    let mut game = super::new_game();
    game.clock = 5.0 * 86_400.0 + 11.0 * 3600.0;
    game.force_sky(Some(tango_core::weather::Sky::FAIR));
    game.gather();
    let yards = game.woodpiles.yards.clone();
    // Nobody has anything left, so before long somebody is on the way.
    for pile in &mut game.woodpiles.piles {
        pile.wood = 0.0;
    }
    let sent = |game: &Game| {
        game.chores.iter().find_map(|c| {
            let k = yards.iter().position(|y| y.onto == c.to)?;
            let p = &game.people[c.who];
            let far = game.items[c.item].pos.xz().distance(p.at()) > 40.0;
            (p.outdoors() && p.carrying.is_none() && far).then_some((k, c.who))
        })
    };
    let (k, who) = (0..120 * 60)
        .find_map(|_| {
            game.tick(&IDLE, 1.0 / 60.0);
            sent(&game)
        })
        .expect("nobody went for any");
    let i = (0..game.items.len()).find(|&i| game.in_cart(i)).unwrap();
    let stand = yards[k].onto.stand + (yards[k].onto.stand - yards[k].onto.at.xz()).normalize_or_zero() * 1.2;
    let mut cart = Cart::parked(&game.world, stand, 0.0);
    cart.taken = true;
    game.items[i].stand(cart.floor() + Vec3::Y * 0.08, Quat::IDENTITY);
    game.cart = Some(cart);
    run(&mut game, IDLE, 1.0);
    assert!(game.chores.iter().any(|c| c.who == who && c.item == i), "walked on past it");
    for _ in 0..90 * 60 {
        game.tick(&IDLE, 1.0 / 60.0);
        if game.woodpiles.piles[k].wood > 0.5 {
            return;
        }
    }
    panic!("it is still at {:?}", game.items[i].pos);
}

#[test]
fn what_is_put_by_in_it_is_there_until_somebody_takes_it_out() {
    let mut game = super::new_game();
    assert_eq!(aboard(&game), 6);
    let from = cart(&game).pos;
    // Out of the way, from noon until well after the fire is lit.
    game.place_rover(Vec2::new(2300.0, 2500.0), 0.0);
    while game.clock < 3.0 * 86_400.0 + 19.0 * 3600.0 {
        game.tick(&IDLE, 0.1);
    }
    assert!(aboard(&game) == 6 && cart(&game).pos.distance(from) < 0.3, "{} left, {} m off", aboard(&game), cart(&game).pos.distance(from));
}

#[test]
fn a_journey_with_it_is_picked_up_where_it_was_left() {
    let mut game = super::new_game();
    game.cart = Some(Cart::behind(&game.world, &game.rover));
    let drive = Controls { throttle: 0.7, steer: 0.2, ..IDLE };
    run(&mut game, drive, 1.0);
    let mut resumed = resume(&snapshot(&game).unwrap()).unwrap();
    run(&mut game, drive, 0.5);
    run(&mut resumed, drive, 0.5);
    assert!(cart(&game).hitched && snapshot(&game).unwrap() == snapshot(&resumed).unwrap());
}
