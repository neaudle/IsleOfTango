// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Sitting down together out of doors (`sitting.rs`): round the hot bath, at the long table and
//! on a bench by the road.

use super::save::resume;
use crate::new_game;
use tango_core::game::Game;
use tango_core::game::save::snapshot;
use tango_core::glam::{Vec2, Vec3Swizzles};
use tango_core::island::plans::PLANS;
use tango_core::island::simmer::{BATH, Flume, SEATS, seat};
use tango_core::people::news::Deed;
use tango_core::rover::Controls;
use tango_core::sitting::{Kind, Place, seated};
use tango_core::weather::Sky;

/// The rover well out of it, and the weather holding.
fn at_hour(hour: f64) -> Game {
    let mut game = new_game();
    game.place_rover(Vec2::new(2300.0, 2300.0), 0.0);
    game.force_sky(Some(Sky::FAIR));
    game.clock = (3.0 * 24.0 + hour) * 3600.0;
    game.gather();
    game.look_up();
    game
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
    let all = game.sitting.places.iter().flat_map(|p| p.sitters.iter().map(move |s| (p.kind, s)));
    let going: Vec<_> = all.map(|(kind, s)| (kind, game.people[s.who].name, game.people[s.who].doing, game.people[s.who].at(), s.since)).collect();
    panic!("not {what} after {most} s: {going:?}");
}

fn the(game: &Game, kind: Kind) -> &Place {
    &game.sitting.places[game.sitting.find(kind).unwrap()]
}

fn late(game: &Game) -> bool {
    !(330.0..1385.0).contains(&game.minute_of_day())
}

/// Two grown-ups with nothing on, and a bench for both of them that is out of sight of the bath and the swing.
fn bench_for_two(game: &Game) -> (usize, [usize; 2]) {
    let n = game.sitting.near(Vec2::new(2185.0, 3284.0)).unwrap();
    assert!(game.sitting.places[n].kind == Kind::Bench && game.sitting.places[n].seats.len() == 3);
    // Neither of them has anything lying about to go and fetch.
    let called = |name: &str| (0..game.people.len()).find(|&i| game.people[i].name == name && !game.engaged(i)).unwrap();
    (n, [called("Odde"), called("Greta")])
}

fn stand(game: &mut Game, who: usize, at: Vec2) {
    let world = game.world.clone();
    game.people[who].stand_at(&world, at);
}

#[test]
fn neighbours_who_see_the_steam_come_up_and_sit_round_it_and_tell_the_rest() {
    let mut game = at_hour(17.5);
    until(&mut game, 480.0, "company", |g| the(g, Kind::Bath).sat().count() >= 2);
    let sat: Vec<usize> = the(&game, Kind::Bath).sat().collect();
    for &i in &sat {
        let p = &game.people[i];
        let body = p.sat(0.0).unwrap();
        assert!((1.2..1.75).contains(&p.at().distance(BATH)), "{} sits at {}", p.name, p.at());
        assert!(body.head().y > game.world.height(BATH.x, BATH.y) + 0.6, "{}", p.name);
    }
    until(&mut game, 200.0, "told", |g| {
        let by = |i: usize| g.people[i].news.iter().any(|n| n.deed == Deed::Soaked && sat.contains(&n.who) && n.who != i);
        (0..g.people.len()).any(by)
    });
    // They go home in the end, and not one of them stays the night.
    until(&mut game, 700.0, "gone home", |g| the(g, Kind::Bath).sitters.is_empty() && late(g));
    assert!(sat.iter().all(|i| the(&game, Kind::Bath).mind.been.contains(i)));
}

#[test]
fn hot_water_does_tired_feet_good() {
    let mut game = at_hour(14.0);
    let who = game.people.iter().position(|p| !p.young && p.house.is_some()).unwrap();
    let bath = game.sitting.find(Kind::Bath).unwrap();
    assert!(game.go_and_sit(bath, who));
    let at = game.people[who].drawn.unwrap().at;
    stand(&mut game, who, at + (at - BATH).normalize() * 0.4);
    game.sitting.weary[who] = 1.0;
    until(&mut game, 12.0, "in it", |g| seated(&g.people[who]));
    wait(&mut game, 30.0);
    assert!(game.sitting.weary[who] < 0.75, "{}", game.sitting.weary[who]);
    // Half way through, it is all still there after a night's sleep of ours.
    let back = resume(&snapshot(&game).unwrap()).unwrap();
    assert!(seated(&back.people[who]) && back.sitting.of(who).unwrap().kind == Kind::Bath);
    until(&mut game, 200.0, "done", |g| !g.sitting.busy(who));
    until(&mut game, 5.0, "out of it", |g| !g.people[who].perched());
}

#[test]
fn nobody_shares_a_seat_or_sits_under_the_spout() {
    let mut game = at_hour(15.0);
    let bath = game.sitting.find(Kind::Bath).unwrap();
    let grown: Vec<usize> = (0..game.people.len()).filter(|&i| !game.people[i].young).take(SEATS + 1).collect();
    assert_eq!(grown.iter().filter(|&&i| game.go_and_sit(bath, i)).count(), SEATS);
    let flume = Flume::of(&game.world).unwrap();
    let spout = flume.at(flume.long, 0.0, 0.0);
    for k in 0..SEATS {
        assert!(seat(k).1.distance(Vec2::new(spout.x, spout.z)) > 0.7, "seat {k}");
        assert!((0..k).all(|j| seat(k).1.distance(seat(j).1) > 0.9));
        let stand = seat(k).0;
        assert!(!game.world.obstacles.iter().any(|o| o.centre.xz().distance(stand) < 0.5), "seat {k}");
    }
}

#[test]
fn a_finished_table_gets_neighbours_out_to_talk_and_they_all_go_home() {
    let mut game = at_hour(16.0);
    let table = Kind::Table(0);
    wait(&mut game, 6.0);
    assert!(the(&game, table).sitters.is_empty(), "there is no table yet");
    game.get_made(0, 5);
    until(&mut game, 400.0, "company", |g| the(g, table).sat().count() >= 2);
    let sat: Vec<usize> = the(&game, table).sat().collect();
    let floor = game.world.height(PLANS[0].at.x, PLANS[0].at.y);
    for &i in &sat {
        let p = &game.people[i];
        assert!(seated(p) && p.sat(0.0).unwrap().head().y > floor + 1.1, "{}", p.name);
        assert!((0.7..1.3).contains(&(p.at().y - PLANS[0].at.y).abs()), "{} at {}", p.name, p.at());
    }
    let back = resume(&snapshot(&game).unwrap()).unwrap();
    assert!(back.sitting.busy(sat[0]) && seated(&back.people[sat[0]]));
    until(&mut game, 900.0, "gone home", |g| the(g, table).sitters.is_empty() && late(g));
    assert!(the(&game, table).mind.been.len() >= 3, "{:?}", the(&game, table).mind.been);
}

#[test]
fn nobody_sits_out_in_the_rain() {
    let mut game = at_hour(17.0);
    let (n, [who, _]) = bench_for_two(&game);
    assert!(game.go_and_sit(n, who));
    let at = game.people[who].drawn.unwrap().at;
    stand(&mut game, who, at);
    until(&mut game, 10.0, "sat down", |g| seated(&g.people[who]));
    game.force_sky(Some(Sky { rain: 0.8, ..Sky::FAIR }));
    until(&mut game, 60.0, "in out of it", |g| g.sitting.places.iter().all(|p| p.sitters.is_empty()));
}

/// Nobody sends them: worn out and passing one, down they sit. Rested, they get up and go on home.
#[test]
fn somebody_with_tired_legs_stops_at_the_bench_they_are_passing() {
    let mut game = at_hour(14.0);
    let (n, [who, fresh]) = bench_for_two(&game);
    let place = &game.sitting.places[n];
    let (at, by) = (place.at, place.seats[0].stand);
    let past = by + (by - at) * 4.0;
    stand(&mut game, fresh, past);
    wait(&mut game, 6.0);
    assert!(!game.sitting.busy(fresh), "there is nothing the matter with their legs");
    stand(&mut game, fresh, Vec2::new(2596.0, 2380.0));
    stand(&mut game, who, past);
    game.sitting.weary[who] = 0.6;
    until(&mut game, 25.0, "sat down", |g| seated(&g.people[who]));
    assert_eq!(game.sitting.of(who).unwrap().at, at);
    // Alone, they have the middle of it.
    assert!(game.people[who].sat(0.0).unwrap().pelvis().xz().distance(at) < 0.2);
    until(&mut game, 200.0, "up again", |g| !g.sitting.busy(who));
    assert!(game.sitting.weary[who] < 0.2, "{}", game.sitting.weary[who]);
    until(&mut game, 5.0, "on the way home", |g| g.people[who].bound_for().is_some_and(|b| b.1.is_none()));
}

#[test]
fn whoever_is_on_a_bench_makes_room_for_somebody_else() {
    let mut game = at_hour(14.0);
    let (n, [first, second]) = bench_for_two(&game);
    let (at, front) = (game.sitting.places[n].at, game.sitting.places[n].seats[0].stand);
    assert!(game.go_and_sit(n, first));
    stand(&mut game, first, front);
    game.sitting.weary[first] = 1.0;
    until(&mut game, 10.0, "sat down", |g| seated(&g.people[first]));
    assert!(game.go_and_sit(n, second));
    stand(&mut game, second, front + (front - at) * 6.0);
    game.sitting.weary[second] = 1.0;
    // Along, and not up and down again or there in one go.
    let mut was = game.people[first].at();
    for _ in 0..400 {
        game.tick(&Controls::default(), 0.05);
        let now = game.people[first].at();
        assert!(now.distance(was) < 0.08 && game.people[first].crouch > 0.9, "from {was} to {now}");
        was = now;
    }
    until(&mut game, 20.0, "both sat down", |g| seated(&g.people[second]));
    let [a, b] = [first, second].map(|i| game.people[i].sat(0.0).unwrap().pelvis());
    assert!((0.8..1.1).contains(&a.distance(b)) && a.xz().midpoint(b.xz()).distance(at) < 0.2, "{a} and {b} on the bench at {at}");
    // And there is no third.
    let third = (0..game.people.len()).find(|&i| i != first && i != second).unwrap();
    assert!(!game.go_and_sit(n, third));
}

#[test]
fn a_party_coming_up_simmer_lane_can_fill_the_bath_without_queueing_at_the_spout() {
    let mut game = at_hour(14.0);
    let bath = game.sitting.find(Kind::Bath).unwrap();
    let lane = Vec2::new(2748.0, 2312.5);
    let party: Vec<_> = game.people.iter().enumerate().filter(|(_, p)| !p.young && p.house.is_some()).take(SEATS).map(|(i, _)| i).collect();
    for (n, &who) in party.iter().enumerate() {
        stand(&mut game, who, lane + Vec2::Y * n as f32);
        assert!(game.go_and_sit(bath, who));
    }
    until(&mut game, 50.0, "all round the rim", |g| the(g, Kind::Bath).sat().count() == SEATS);
    // Closing time sends everyone back out through the same crowded yard.
    game.clock = (3.0 * 24.0 + 23.5) * 3600.0;
    until(&mut game, 25.0, "clear of the yard", |g| party.iter().all(|&i| g.people[i].at().distance(BATH) > 8.0));
}
