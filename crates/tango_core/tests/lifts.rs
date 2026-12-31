// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Getting a lift on the trailer, out on the island: who gets on, what they
//! weigh, where they get down and what throws them off.

use crate::shared_island;
use super::save::resume;
use tango_core::cargo::{Item, ItemKind};
use tango_core::game::save::snapshot;
use tango_core::game::{Driver, Game};
use tango_core::glam::{Vec2, Vec3Swizzles};
use tango_core::island;
use tango_core::people::Doing;
use tango_core::people::news::Deed;
use tango_core::rover::Controls;
use tango_core::trailer::Trailer;

const IDLE: Controls = Controls { throttle: 0.0, steer: 0.0, handbrake: false, jets: false };

fn run(game: &mut Game, input: Controls, seconds: f32) {
    for _ in 0..(seconds * 60.0) as usize {
        game.tick(&input, 1.0 / 60.0);
    }
}

/// Somebody a good way down the road from their door, and the rover pulled up
/// beside them with an empty trailer on. Everybody else is at home.
fn pulled_up(who: usize) -> (Game, Vec<Vec2>) {
    let mut game = Game::in_world(shared_island(), island::START, island::START_HEADING);
    game.force_sky(Some(tango_core::weather::Sky::FAIR));
    // From the far end of the bay road.
    let door = game.people[who].door;
    let way = game.world.route(Vec2::new(2946.0, 2269.0), door);
    let long: f32 = way.windows(2).map(|w| w[0].distance(w[1])).sum();
    assert!(long > 150.0, "{long}");
    let (at, next) = (way[1], way[2]);
    let ahead = (next - at).normalize();
    game.place_rover(at, tango_core::people::heading_to(ahead));
    game.trailer = Some(Trailer::behind(&game.world, &game.rover));
    let world = game.world.clone();
    game.people[who].stand_at(&world, at - ahead * 1.0 + ahead.perp() * 2.5);
    (game, way)
}

fn climbs_on(game: &mut Game, who: usize) -> bool {
    for _ in 0..40 {
        run(game, IDLE, 0.25);
        if game.people[who].doing == Doing::Riding {
            run(game, IDLE, 1.0);
            return true;
        }
    }
    false
}

/// Home along the road, stopping there.
fn drive(game: &mut Game, way: &[Vec2], cruise: f32, until: impl Fn(&Game) -> bool) {
    let mut driver = Driver::along(way.to_vec(), cruise);
    driver.next = 2;
    // Wagging along at a walk with the pedal down does not get there in time.
    for _ in 0..60 * 120 {
        if driver.arrived() || until(game) {
            return;
        }
        let input = driver.controls(&game.rover);
        game.tick(&input, 1.0 / 60.0);
    }
    panic!("never got there: {:?}", game.rover.pos);
}

#[test]
fn somebody_with_a_long_walk_gets_a_lift_home() {
    let who = island::MARO;
    let (mut game, way) = pulled_up(who);
    let empty = game.trailer.as_ref().unwrap().body.spec.mass;
    assert!(climbs_on(&mut game, who), "{:?}", game.people[who].doing);
    let laden = game.trailer.as_ref().unwrap().body.spec.mass;
    assert!(laden > empty + 60.0, "{empty} kg with nobody on it, {laden} with");

    let door = game.people[who].door;
    let from = game.people[who].at().distance(door);
    drive(&mut game, &way, 5.0, |g| g.people[who].doing != Doing::Riding || g.rover.pos.xz().distance(door) < 16.0);
    assert_eq!(game.people[who].doing, Doing::Riding, "came off at {:?}, {:?}", game.rover.pos, game.people[who].lift());
    run(&mut game, IDLE, 4.0);
    let p = &game.people[who];
    assert!(p.lift().is_none() && p.at().distance(door) < from * 0.3, "{:?} at {:?}", p.doing, p.pos);
    assert!(p.news.iter().any(|n| n.who == who && n.deed == Deed::Helped), "{:?}", p.news);
    let spec = &game.trailer.as_ref().unwrap().body.spec;
    assert!((spec.mass - empty).abs() < 0.01, "it still weighs {}", spec.mass);
}

#[test]
fn nobody_gets_on_a_full_trailer_or_one_that_will_not_stop() {
    let who = island::MARO;
    let (mut game, _) = pulled_up(who);
    let bed = game.trailer.as_ref().unwrap().body.clone();
    game.items.push(Item::at(ItemKind::Plank, tango_core::cargo::rack_centre(&bed) + bed.rot * tango_core::glam::Vec3::Y * 0.06, bed.rot));
    assert!(!climbs_on(&mut game, who));

    let (mut game, _) = pulled_up(who);
    run(&mut game, Controls { throttle: 1.0, ..IDLE }, 4.0);
    assert!(game.people[who].lift().is_none());
}

#[test]
fn thrown_about_they_come_off_and_remember_it() {
    let who = island::MARO;
    let (mut game, way) = pulled_up(who);
    assert!(climbs_on(&mut game, who));
    // Up to a good speed where the road drops to the village, and then thrown
    // from side to side.
    let going = |g: &Game| g.rover.speed() > 9.5 && g.rover.pos.y < 36.0;
    drive(&mut game, &way, 12.0, |g| going(g) || g.people[who].doing != Doing::Riding);
    assert!(going(&game) && game.people[who].doing == Doing::Riding);
    let mut off = false;
    for n in 0..360 {
        let steer = if n / 35 % 2 == 0 { 1.0 } else { -1.0 };
        run(&mut game, Controls { throttle: 1.0, steer, handbrake: n % 35 < 8, jets: false }, 1.0 / 60.0);
        off |= matches!(game.people[who].doing, Doing::Sprawled(_));
    }
    assert!(off, "{:?} {:?}", game.people[who].doing, game.people[who].lift());
    run(&mut game, Controls { handbrake: true, ..IDLE }, 12.0);
    let p = &game.people[who];
    assert!(p.pos.is_finite() && p.body.is_none(), "{:?}", p.doing);
    assert_eq!(p.news.rover(), Some(false));
}

#[test]
fn a_lift_goes_on_where_it_was_saved() {
    let who = island::MARO;
    let (mut game, _) = pulled_up(who);
    assert!(climbs_on(&mut game, who));
    run(&mut game, Controls { throttle: 0.6, ..IDLE }, 1.0);
    let mut again = resume(&snapshot(&game).unwrap()).unwrap();
    assert_eq!(again.people[who].doing, Doing::Riding);
    for g in [&mut game, &mut again] {
        run(g, Controls { throttle: 0.6, ..IDLE }, 1.0);
    }
    assert_eq!(game.people[who].pos, again.people[who].pos);
}
