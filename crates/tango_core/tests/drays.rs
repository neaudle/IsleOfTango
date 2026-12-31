// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! People going about by dray: who takes one, what they stop for, who gets a
//! lift, and what becomes of it afterwards.

use crate::shared_island;
use tango_core::dray::Dray;
use tango_core::game::Game;
use tango_core::game::save::{resume, snapshot};
use tango_core::glam::{Quat, Vec2, Vec3, Vec3Swizzles};
use tango_core::island;
use tango_core::people::{Doing, heading_to};
use tango_core::rover::Controls;

fn run(game: &mut Game, seconds: f32) {
    for _ in 0..(seconds * 60.0) as usize {
        game.tick(&Controls::default(), 1.0 / 60.0);
    }
}

/// On until this is so. Whether it ever was.
fn until(game: &mut Game, seconds: f32, so: impl Fn(&Game) -> bool) -> bool {
    (0..(seconds * 60.0) as usize).any(|_| {
        game.tick(&Controls::default(), 1.0 / 60.0);
        so(game)
    })
}

/// The end of the bay road, a dray standing in it, and somebody next to that
/// who lives in the village. That is the first of the drays, and the rest are
/// where they live. The way home comes with it.
fn a_long_way_from_home() -> (Game, usize, Vec<Vec2>) {
    let mut game = Game::in_world(shared_island(), island::START, island::START_HEADING);
    game.force_sky(Some(tango_core::weather::Sky::FAIR));
    // Nor is there anything to see to at the house.
    game.siding.gaps.clear();
    let who = island::MARO;
    let way = game.world.route(Vec2::new(2946.0, 2269.0), game.people[who].door);
    let long: f32 = way.windows(2).map(|w| w[0].distance(w[1])).sum();
    assert!(long > 200.0, "{long}");
    let (at, ahead) = (way[1], (way[2] - way[1]).normalize());
    let world = game.world.clone();
    game.drays[0] = Dray::parked(&world, at, heading_to(ahead));
    game.people[who].stand_at(&world, at + ahead.perp() * 2.5);
    (game, who, way)
}

/// The spot this many metres along the way, and which way it goes there.
fn along(way: &[Vec2], mut m: f32) -> (Vec2, Vec2) {
    for w in way.windows(2) {
        let long = w[0].distance(w[1]);
        if m < long {
            return (w[0].lerp(w[1], m / long), (w[1] - w[0]) / long);
        }
        m -= long;
    }
    panic!("not that long");
}

#[test]
fn somebody_with_a_long_way_home_drives_there() {
    let (mut game, who, _) = a_long_way_from_home();
    let door = game.people[who].door;
    assert!(until(&mut game, 12.0, |g| g.people[who].driving()), "{:?}", game.people[who].doing);
    assert!(until(&mut game, 180.0, |g| g.people[who].berth().is_none()), "still at it");
    let d = &game.drays[0];
    assert!(d.trip.is_none() && d.body.up().y > 0.9);
    assert!(game.people[who].at().distance(door) < 60.0, "{:?}", game.people[who].at());
    // It is left there, with the brake on.
    let left = d.body.pos;
    run(&mut game, 5.0);
    assert!(game.drays[0].body.pos.distance(left) < 0.3);
    // A trip at the wheel is never remembered as a lift on the player's trailer.
    assert!(!game.pasts.of_person(who).iter().any(|p| matches!(p.event, tango_core::pasts::Event::Rode { .. })));
}

#[test]
fn a_child_does_not_drive_and_nobody_drives_next_door() {
    let (mut game, who, way) = a_long_way_from_home();
    game.people[who].young = true;
    assert!(!until(&mut game, 8.0, |g| g.drays[0].trip.is_some()));
    game.people[who].young = false;
    game.people[who].door = along(&way, 60.0).0;
    let world = game.world.clone();
    game.people[who].stand_at(&world, way[1] + Vec2::new(3.0, 3.0));
    assert!(!until(&mut game, 8.0, |g| g.drays[0].trip.is_some()));
}

#[test]
fn a_neighbour_on_the_road_is_given_a_lift() {
    let (mut game, who, way) = a_long_way_from_home();
    let home = game.people[who].door;
    let near = |i: &usize| *i != who && game.people[*i].door.distance(home) < 90.0;
    let other = (0..game.people.len()).find(near).unwrap();
    let (at, ahead) = along(&way, 70.0);
    let world = game.world.clone();
    game.people[other].stand_at(&world, at + ahead.perp() * 2.0);
    let on = |g: &Game| g.people[other].doing == Doing::Riding;
    assert!(until(&mut game, 60.0, on), "{:?}", game.people[other].at());
    let b = game.people[other].berth().unwrap();
    assert!(!b.drives() && b.dray == 0);
    let from = game.people[other].at();
    run(&mut game, 1.5);
    // It weighs what the pair of them weigh as well.
    let plain = tango_core::dray::spec().mass;
    assert!(game.drays[0].body.spec.mass > plain + 60.0, "{}", game.drays[0].body.spec.mass);
    assert!(until(&mut game, 180.0, |g| g.people[other].berth().is_none()));
    let p = &game.people[other];
    assert!(p.at().distance(from) > 100.0 && p.at().distance(p.door) < 90.0, "{:?} from {from:?} for {:?}", p.at(), p.door);
}

#[test]
fn a_rover_left_across_the_road_is_gone_round() {
    let (mut game, who, way) = a_long_way_from_home();
    let (at, ahead) = along(&way, 50.0);
    game.place_rover(at, heading_to(ahead.perp()));
    game.trailer = None;
    run(&mut game, 1.0);
    let stood = game.rover.pos;
    let past = |g: &Game| (g.drays[0].body.pos.xz() - at).dot(ahead) > 6.0;
    let went = until(&mut game, 90.0, past);
    assert!(went, "stuck at {:?}: {:?}", game.drays[0].body.pos, game.drays[0].trip.as_ref().map(|t| t.how()));
    assert!(game.people[who].driving());
    assert!(game.rover.pos.distance(stood) < 0.1, "pushed {}", game.rover.pos.distance(stood));
}

/// One each way along the same lane, which is not much wider than the pair of them.
#[test]
fn two_that_meet_on_the_road_get_by_each_other() {
    let (mut game, who, way) = a_long_way_from_home();
    let world = game.world.clone();
    let other = (0..game.people.len()).find(|&i| i != who && !game.people[i].young).unwrap();
    let (at, ahead) = along(&way, 170.0);
    game.drays[1] = Dray::parked(&world, at, heading_to(-ahead));
    game.people[other].door = way[0];
    game.people[other].stand_at(&world, at + ahead.perp() * 2.5);
    assert!(until(&mut game, 15.0, |g| g.people[who].driving() && g.people[other].driving()));
    let gap = |g: &Game| (g.drays[0].body.pos.xz() - g.drays[1].body.pos.xz()).dot(ahead);
    assert!(gap(&game) < -60.0);
    let mut by = false;
    for _ in 0..90 * 60 {
        game.tick(&Controls::default(), 1.0 / 60.0);
        assert!([who, other].iter().all(|&i| !matches!(game.people[i].doing, Doing::Sprawled(_))), "somebody came off");
        by |= gap(&game) > 4.0;
    }
    assert!(by, "{:?}", [0, 1].map(|k| game.drays[k].trip.as_ref().map(|t| t.how())));
}

#[test]
fn leaving_in_the_middle_of_a_drive_keeps_it_going() {
    let (mut game, who, _) = a_long_way_from_home();
    assert!(until(&mut game, 12.0, |g| g.people[who].driving()));
    run(&mut game, 8.0);
    assert!(game.drays[0].body.vel.length() > 2.0);
    let mut again = resume(&snapshot(&game).unwrap()).unwrap();
    assert!(again.people[who].driving());
    run(&mut game, 6.0);
    run(&mut again, 6.0);
    assert!(snapshot(&game).unwrap() == snapshot(&again).unwrap(), "they went different ways");
}

/// Called back at full speed they pull up and turn in the road, and do not
/// swing round over whatever is beside it.
#[test]
fn a_change_of_mind_is_turned_round_for_in_the_road() {
    let (mut game, who, way) = a_long_way_from_home();
    assert!(until(&mut game, 40.0, |g| g.drays[0].body.vel.length() > 6.5));
    run(&mut game, 8.0);
    let back = game.world.route(way[1], Vec2::new(2969.0, 1181.0));
    game.people[who].door = back[back.len() - 1];
    let at = game.drays[0].body.pos.xz();
    for _ in 0..45 {
        run(&mut game, 1.0);
        let here = game.drays[0].body.pos.xz();
        let off = game.world.roads.iter().flat_map(|r| &r.pts).map(|p| p.xz().distance(here)).fold(f32::MAX, f32::min);
        assert!(off < 7.0, "{off} m off the road at {here}");
    }
    assert!(game.people[who].driving());
    assert!(game.drays[0].body.pos.xz().distance(at) > 30.0, "{:?}", game.drays[0].trip.as_ref().map(|t| t.how()));
}

/// On the lane above the depot, with the hill going down on one side.
#[test]
fn turning_round_beside_a_bank_does_not_put_it_over() {
    let (mut game, who, _) = a_long_way_from_home();
    let world = game.world.clone();
    let at = Vec2::new(2599.0, 2347.0);
    game.drays[0] = Dray::parked(&world, at, 0.0);
    game.people[who].door = Vec2::new(2895.0, 2566.0);
    game.people[who].stand_at(&world, at + Vec2::new(2.0, 2.0));
    for _ in 0..40 * 60 {
        game.tick(&Controls::default(), 1.0 / 60.0);
        assert!(game.drays[0].body.up().y > 0.9, "leaning {} at {}", game.drays[0].body.up().y, game.drays[0].body.pos);
    }
    assert!(game.people[who].driving() && game.drays[0].body.pos.xz().distance(at) > 60.0);
}

/// With no drays in it, as it was saved before there were any.
#[test]
fn an_island_from_before_the_drays_has_them() {
    let mut game = super::new_game();
    game.drays.clear();
    let saved = snapshot(&game).unwrap();
    let body = saved.splitn(3, '\n').nth(2).unwrap();
    assert!(body.contains("drays:[],"));
    let body = body.replace("drays:[],", "");
    let old = format!("Tango island 28\n{:08x}\n{body}", crc32fast::hash(body.as_bytes()));
    let mut again = resume(&old).unwrap();
    assert_eq!(again.drays.len(), island::STANDS.len());
    run(&mut again, 0.5);
    for d in &again.drays {
        assert!(d.free() && again.world.dry(d.body.pos.x, d.body.pos.z), "{:?}", d.body.pos);
    }
}

#[test]
fn one_on_its_back_is_no_use_and_is_fetched_home_unseen() {
    let (mut game, who, way) = a_long_way_from_home();
    let world = game.world.clone();
    let lies = game.drays[0].body.pos.xz();
    let home = along(&way, 90.0).0;
    game.drays[0].stand = (home, 0.0);
    game.drays[0].body.rot = Quat::from_rotation_z(3.0);
    game.drays[0].body.pos += Vec3::Y * 0.6;
    run(&mut game, 6.0);
    assert!(!game.people[who].driving());
    // While somebody is by it, it lies there.
    game.drays[0].stand = (home, 0.0);
    game.place_rover(lies + Vec2::new(8.0, 0.0), 0.0);
    run(&mut game, 100.0);
    assert!(game.drays[0].body.pos.xz().distance(lies) < 6.0 && game.drays[0].body.up().y < 0.5);
    let door = game.people[who].door;
    game.people[who].stand_at(&world, door);
    game.place_rover(island::START, island::START_HEADING);
    let fetched = |g: &Game| g.drays[0].body.pos.xz().distance(home) < 3.0;
    assert!(until(&mut game, 120.0, fetched), "{:?}", game.drays[0].body.pos);
    assert!(game.drays[0].body.up().y > 0.9);
}
