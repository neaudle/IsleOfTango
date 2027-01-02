// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Salmonberries, and the open baskets they go home in (`berries.rs`).

use crate::new_game;
use super::save::resume;
use tango_core::berries::{Basket, EMPTY, HEAPED, Leg, STOWED, Thicket, inside};
use tango_core::cargo::{ItemKind, on_rack};
use tango_core::game::Game;
use tango_core::game::save::snapshot;
use tango_core::glam::{Quat, Vec2, Vec3, Vec3Swizzles};
use tango_core::pasts::Event;
use tango_core::rover::Controls;

/// Ten in the morning, dry, nobody with a mind to go out for any, and the rover well out of the way.
fn content() -> Game {
    let mut game = new_game();
    game.place_rover(Vec2::new(2300.0, 2300.0), 0.0);
    game.force_sky(Some(tango_core::weather::Sky::FAIR));
    game.clock = (3.0 * 24.0 + 10.0) * 3600.0;
    game.berries.went = game.supper.kitchens.iter().map(|k| (k.house, game.clock)).collect();
    game.gather();
    game.look_up();
    game
}

/// Somebody grown up and at home where a basket hangs, that basket, and the thicket nearest them.
fn picker(game: &Game) -> (usize, usize, usize) {
    picker_of(game, |_| true)
}

/// The same, of the thickets that will do.
fn picker_of(game: &Game, good: impl Fn(usize) -> bool) -> (usize, usize, usize) {
    let one = |b: &Basket| {
        let who = game.people.iter().position(|p| p.house == Some(b.house) && !p.young && !p.outdoors())?;
        let far = |k: usize| game.berries.thickets[k].at.distance(game.people[who].door);
        let k = (0..game.berries.thickets.len()).filter(|k| good(*k)).min_by(|a, b| far(*a).total_cmp(&far(*b)))?;
        Some((far(k), (who, b.item, k)))
    };
    game.berries.baskets.iter().filter_map(one).min_by(|a, b| a.0.total_cmp(&b.0)).expect("somebody at home with a basket").1
}

/// Whether a basket has gone in at this house.
fn took_in(game: &Game, house: usize) -> bool {
    game.pasts.of_house(house).iter().any(|p| p.event == Event::TakenIn { kind: ItemKind::Basket })
}

fn wait(game: &mut Game, seconds: f32) {
    for _ in 0..(seconds * 20.0) as usize {
        game.tick(&Controls::default(), 0.05);
    }
}

fn until(game: &mut Game, most: f32, what: &str, so: impl Fn(&Game) -> bool) {
    for _ in 0..(most * 2.0) as usize {
        if so(game) {
            return;
        }
        wait(game, 0.5);
    }
    let busy: Vec<_> = game.people.iter().filter(|p| p.outdoors()).map(|p| (p.name, p.doing, p.at(), p.carrying)).collect();
    panic!("not {what} after {most} s: {:?} {busy:?}", game.berries.trips);
}

fn on_leg(game: &Game, leg: Leg) -> bool {
    game.berries.trips.first().is_some_and(|t| t.leg == leg)
}

#[test]
fn every_thicket_can_be_got_at_and_every_basket_has_a_house() {
    let game = new_game();
    let berries = &game.berries;
    assert!(berries.thickets.len() >= 20, "only {} thickets", berries.thickets.len());
    let walk = |t: &&Thicket| game.supper.kitchens.iter().any(|k| k.door.distance(t.at) < 300.0);
    assert!(berries.thickets.iter().filter(walk).count() >= 8);
    for t in berries.thickets.iter() {
        assert!(t.spots.len() >= 8 && t.bushes.len() >= 3, "{t:?}");
        for s in &t.spots {
            let stuck: Vec<_> = game.people.iter().filter(|p| !p.can_stand(&game.world, s.at)).map(|p| (p.name, p.build.bulk)).collect();
            assert!(stuck.is_empty(), "no room at {} for {} of them, on {:?}", s.at, stuck.len(), game.world.ground(s.at.x, s.at.y));
        }
    }
    let mut houses: Vec<_> = berries.baskets.iter().map(|b| b.house).collect();
    houses.sort();
    houses.dedup();
    assert_eq!((houses.len(), berries.baskets.len()), (9, 9));
}

#[test]
fn a_basket_goes_out_empty_and_comes_home_full() {
    let mut game = content();
    let (who, basket, k) = picker(&game);
    let house = game.people[who].house.unwrap();
    game.berries.ripe[k] = game.berries.thickets[k].holds();
    let ripe = game.berries.ripe[k];
    game.go_picking(who, basket, k);
    until(&mut game, 240.0, "at the bush", |g| on_leg(g, Leg::Picking));
    until(&mut game, 240.0, "full", |g| on_leg(g, Leg::Home));
    assert!(inside(&game.items[basket]) > HEAPED * 0.9);
    assert!(game.berries.ripe[k] < ripe - HEAPED * 0.9, "it came off no bush");
    until(&mut game, 240.0, "home", |g| g.items[basket].pos == STOWED);
    assert!(took_in(&game, house));
    assert!(game.berries.trips.is_empty() && inside(&game.items[basket]) == 0.0);
}

#[test]
fn a_basket_swings_from_the_hand_as_they_walk() {
    const DT: f32 = 1.0 / 60.0;
    let mut game = content();
    let (who, basket, k) = picker(&game);
    game.go_picking(who, basket, k);
    let (mut most, mut frames) = (0.0f32, 0);
    for _ in 0..(20.0 / DT) as usize {
        game.tick(&Controls::default(), DT);
        let (p, it) = (&game.people[who], &game.items[basket]);
        if p.carrying == Some(basket) && p.speed > 0.8 {
            let up = it.rot * Vec3::Y;
            let off = (it.pos + up * tango_core::people::HOOP).xz().distance(p.at());
            assert!(off < 0.4 * p.build.height, "the hoop is {off} m from them");
            most = most.max(up.angle_between(Vec3::Y));
            frames += 1;
        }
    }
    assert!(frames > 300, "only {frames} frames of walking");
    assert!(most > 0.05 && most < 0.5, "it swung {most} at the most");
}

#[test]
fn a_bare_thicket_sends_them_on_to_another() {
    let mut game = content();
    // One with another a short way off.
    let all = game.berries.thickets.clone();
    let company = |k: usize| all.iter().any(|o| (1.0..200.0).contains(&o.at.distance(all[k].at)));
    let (who, basket, k) = picker_of(&game, company);
    game.berries.ripe.iter_mut().for_each(|r| *r = 9.0);
    game.berries.ripe[k] = 0.0;
    game.go_picking(who, basket, k);
    until(&mut game, 300.0, "off to another", |g| g.berries.trips.first().is_some_and(|t| t.thicket != k));
}

#[test]
fn berries_brought_to_a_door_are_taken_in() {
    let mut game = content();
    let b = game.berries.baskets[0];
    let without = |h: usize| game.berries.baskets.iter().all(|o| o.house != h);
    let (other, door) = game.supper.kitchens.iter().find(|k| without(k.house)).map(|k| (k.house, k.door)).unwrap();
    let plot = *game.world.plots.all.iter().find(|p| p.centre.distance(game.world.obstacles[other].centre.xz()) < 0.5).unwrap();
    let at = door + (plot.gate() - door).normalize() * 2.0;
    let high = game.world.height(at.x, at.y);
    let it = &mut game.items[b.item];
    (it.carried, it.mass) = (false, EMPTY + 3.0);
    it.stand(Vec3::new(at.x, high + it.half.y, at.y), Quat::IDENTITY);
    until(&mut game, 120.0, "taken in", |g| g.items[b.item].pos == STOWED);
    assert!(took_in(&game, other));
    let pot = game.supper.pots[&other];
    assert!(pot.fruit > 2.5 && pot.seats() >= 2);
}

/// Six seconds of driving with a heaped basket on the rack: what is left in it, and what is on the ground.
fn after(throttle: f32, steer: f32) -> (f32, f32) {
    let mut game = content();
    game.place_rover(Vec2::new(2585.0, 2275.0), 0.0);
    wait(&mut game, 1.0);
    let basket = game.berries.baskets[0].item;
    let (at, rot) = (on_rack(&game.rover, game.items[basket].half), game.rover.rot);
    let it = &mut game.items[basket];
    (it.carried, it.mass) = (false, EMPTY + HEAPED);
    it.stand(at, rot);
    wait(&mut game, 2.0);
    assert!(inside(&game.items[basket]) > HEAPED * 0.98, "it spills stood still");
    for k in 0..120 {
        let way = if k / 20 % 2 == 0 { steer } else { -steer };
        game.tick(&Controls { throttle, steer: if k > 40 { way } else { 0.0 }, ..Controls::default() }, 0.05);
    }
    (inside(&game.items[basket]), game.berries.spilt.iter().map(|s| s.kg).sum())
}

#[test]
fn a_heaped_basket_wants_a_gentle_foot() {
    let (gentle, rough) = (after(0.25, 0.1), after(1.0, 1.0));
    assert!(gentle.0 > HEAPED * 0.85, "{gentle:?} left after going gently");
    assert!(rough.0 < gentle.0 - 0.6, "{rough:?} after going hard, {gentle:?} after going gently");
    assert!((rough.0 + rough.1 - HEAPED).abs() < 0.02, "some went nowhere: {rough:?}");
}

#[test]
fn a_trip_is_saved_half_way() {
    let mut game = content();
    let (who, basket, k) = picker(&game);
    game.go_picking(who, basket, k);
    until(&mut game, 240.0, "at the bush", |g| on_leg(g, Leg::Picking));
    wait(&mut game, 10.0);
    let mut opened = resume(&snapshot(&game).unwrap()).unwrap();
    assert_eq!((opened.berries.trips.len(), &opened.berries.ripe), (1, &game.berries.ripe));
    assert_eq!(inside(&opened.items[basket]), inside(&game.items[basket]));
    until(&mut opened, 480.0, "home", |g| g.items[basket].pos == STOWED);
}

#[test]
fn an_adult_picker_walks_without_requesting_the_bed() {
    let mut game = content();
    let (who, basket, k) = picker(&game);
    game.go_picking(who, basket, k);
    wait(&mut game, 5.0);
    let at = game.people[who].at();
    game.place_rover(at + Vec2::X * 5.0, 0.0);
    wait(&mut game, 0.5);
    assert_eq!(game.people[who].carrying, Some(basket));
    assert_eq!(game.picker_nearby(), None);
    assert!(!game.talk.now.as_ref().is_some_and(|line| line.text.contains("empty bed")));
}

#[test]
fn a_passing_driver_can_follow_the_invitation_and_take_the_load() {
    let mut game = new_game();
    until(&mut game, 10.0, "a neighbour sets off", |g| on_leg(g, Leg::Out));
    let trip = game.berries.trips[0];
    assert!(game.people[trip.who].young);
    let start = game.people[trip.who].at();
    let slope = game.berries.thickets[trip.thicket].at;
    let way = (slope - start).normalize();
    game.place_rover(start - way * 8.0, tango_core::people::heading_to(way));
    until(&mut game, 8.0, "invitation", |g| g.talk.now.as_ref().is_some_and(|s| s.who == trip.who && s.text.contains("salmonberries")));
    game.place_rover(slope - way * 8.0, tango_core::people::heading_to(way));
    until(&mut game, 260.0, "loading", |g| on_leg(g, Leg::Rack));
    until(&mut game, 35.0, "on the rack", |g| !g.items[trip.basket].carried && g.on_rover(trip.basket));
    wait(&mut game, 2.0);
    assert!(game.on_rover(trip.basket) && inside(&game.items[trip.basket]) > 2.0);
}

#[test]
fn a_lift_to_the_patch() {
    use tango_core::people::{Doing, heading_to};
    let mut game = new_game();
    until(&mut game, 10.0, "a neighbour sets off", |g| on_leg(g, Leg::Out));
    let trip = game.berries.trips[0];
    let (who, k) = (trip.who, trip.thicket);
    wait(&mut game, 9.0);
    let at = game.people[who].at();
    let patch = game.berries.thickets[k].at;
    let way = (patch - at).normalize();
    game.place_rover(at + way * 5.0 + way.perp() * 1.6, heading_to(way));
    wait(&mut game, 1.0);
    assert!(game.take_picker());
    until(&mut game, 15.0, "seated", |g| g.people[who].doing == Doing::Riding);
    wait(&mut game, 1.0);
    let (_, to) = game.berry_ride().unwrap();
    let pose = game.people[who].body.as_ref().unwrap();
    assert!(pose.front.dot(game.rover.forward()) > 0.99);
    let basket = &game.items[trip.basket];
    let to_local = |point| game.rover.rot.inverse() * (point - game.rover.pos);
    let on_deck = to_local(basket.pos);
    let [left, right] = pose.feet().map(to_local);
    let (middle, half) = game.rover.spec.hull();
    // Sat on the deck with the basket between the feet.
    assert!(basket.carried && left.x < on_deck.x - basket.half.x && right.x > on_deck.x + basket.half.x);
    for foot in [left, right] {
        assert!((foot.x - middle.x).abs() < half.x && (foot.y - (middle.y + half.y)).abs() < 0.02);
    }
    assert!(game.arm.swing.abs() < 0.05 && game.arm.len > game.arm.spec.min_len + 0.1);
    game = resume(&snapshot(&game).unwrap()).unwrap();
    assert_eq!(game.berry_ride(), Some((who, to)));
    // Cut across the grass and join the uphill road at its first bend.
    let road = game.world.route(at, patch).into_iter().skip_while(|p| p.x < 2712.0).collect();
    let mut driver = tango_core::game::Driver::along(road, 5.2);
    let mut stopped = false;
    for n in 0..60 * 75 {
        let d = game.rover.pos.xz().distance(to);
        // Restart partway up the climb with the picker and basket still aboard.
        if !stopped && game.rover.pos.x > 2735.0 {
            for _ in 0..120 {
                game.tick(&Controls { handbrake: true, ..Default::default() }, 1.0 / 60.0);
            }
            assert!(game.rover.vel.length() < 0.1);
            stopped = true;
        }
        if d < tango_core::berries::PARK_BY_PATCH { break; }
        assert!(game.berry_ride().is_some(), "lost the passenger at frame {n} at {:?}", game.rover.pos);
        game.tick(&driver.controls(&game.rover), 1.0 / 60.0);
    }
    assert!(stopped && game.rover.pos.xz().distance(to) < tango_core::berries::PARK_BY_PATCH);
    for _ in 0..120 {
        game.tick(&Controls { handbrake: true, ..Default::default() }, 1.0 / 60.0);
    }
    until(&mut game, 30.0, "picking", |g| on_leg(g, Leg::Picking));
    assert!(game.berry_ride().is_none());
    assert!(game.items[trip.basket].pos.xz().distance(patch) < 15.0);
    assert!(!game.on_rover(trip.basket));
    until(&mut game, 95.0, "loaded up", |g| g.on_rover(trip.basket));
}
