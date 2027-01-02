// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The sheep at Woolgather, driven and led with nothing but a rover's pedals and wheel, and the lamb
//! that Chompy has to go and get.

use crate::test_island::{game_at, new_world};
use tango_core::cargo::on_rack;
use tango_core::flock::{KEEPER, LAMB, STRAYS, Sort};
use tango_core::game::{Driver, Game};
use tango_core::glam::{Vec2, Vec3, Vec3Swizzles};
use tango_core::island::woolgather::{GRASS, mouth};
use tango_core::rover::Controls;

fn wait(game: &mut Game, seconds: f32) {
    for _ in 0..(seconds * 60.0) as usize {
        game.tick(&Controls::default(), 1.0 / 60.0);
    }
}

/// On the gas towards a spot, at no more than this, round anything that stands in the way.
fn steer(game: &mut Game, to: Vec2, cruise: f32) {
    let mut driver = Driver::along(vec![to], cruise);
    let input = driver.controls(&game.rover);
    game.tick(&input, 1.0 / 60.0);
}

fn rover(game: &Game) -> Vec2 {
    game.rover.pos.xz()
}

#[test]
fn the_old_ewe_follows_a_rover_that_creeps_away_and_the_rest_follow_her() {
    let mut game = game_at(GRASS + Vec2::new(0.0, 32.0), 0.0);
    let bell = game.flock.as_ref().unwrap().all[0].pos;
    game.place_rover(bell + Vec2::new(6.0, 0.0), 1.57);
    wait(&mut game, 8.0);
    let near = |game: &Game| game.flock.as_ref().unwrap().all[0].pos.distance(rover(game));
    println!("she came to {} m", near(&game));
    assert!(near(&game) < 3.0);
    let (from, were) = (rover(&game), game.flock.as_ref().unwrap().middle());
    for _ in 0..60 * 30 {
        steer(&mut game, from + Vec2::new(40.0, 4.0), 0.9);
    }
    let middle = game.flock.as_ref().unwrap().middle();
    println!("rover went {}, she is {} m off, flock went {}", rover(&game).distance(from), near(&game), middle.distance(were));
    assert!(near(&game) < 6.0 && middle.x > were.x + 8.0);
}

#[test]
fn the_ram_sees_off_a_rover_that_parks_by_him_once() {
    let mut game = game_at(GRASS + Vec2::new(0.0, 32.0), 0.0);
    let ram = game.flock.as_ref().unwrap().all[1];
    assert_eq!(ram.sort, Sort::Ram);
    game.place_rover(ram.pos + Vec2::new(4.0, 0.5), 0.0);
    let (at, mut shoved, mut knocks) = (rover(&game), 0.0_f32, 0);
    for _ in 0..60 * 40 {
        let was = game.rover.vel;
        wait(&mut game, 1.01 / 60.0);
        if game.rover.vel.distance(was) > 0.8 {
            println!("knock {} up {}", game.rover.vel - was, game.rover.up().y);
        }
        knocks += (game.rover.vel.distance(was) > 0.8) as u32;
        shoved = shoved.max(rover(&game).distance(at));
    }
    println!("shoved {shoved} m, {knocks} knocks, up {}", game.rover.up().y);
    assert!(game.rover.up().y > 0.7, "it turned the rover over");
    assert!(knocks >= 1 && shoved > 0.3 && shoved < 6.0, "{knocks} knocks, {shoved} m");
}

#[test]
fn hedda_asks_for_her_lamb_and_has_a_word_to_say_when_it_is_home() {
    use crate::asking::{call_by, until};
    let mut game = crate::new_game();
    game.force_sky(Some(tango_core::weather::Sky::FAIR));
    game.swing.hung = None;
    game.sitting.places.iter_mut().for_each(|p| p.seats.clear());
    game.clock = 5.0 * 86_400.0 + 10.0 * 3600.0;
    // Every wall sound: the lamb is all she could be short of, and she has no board to go for.
    game.siding.gaps.clear();
    game.gather();
    let who = game.people.iter().position(|p| p.name == KEEPER).unwrap();
    // Back from whatever she was carrying.
    wait(&mut game, 2.0);
    assert!(until(&mut game, 1200.0, |g| !g.people[who].outdoors()), "{:?} at {}", game.people[who].doing, game.people[who].at());
    println!("home at minute {}", game.minute_of_day());
    call_by(&mut game, who);
    crate::asking::ask(&mut game, who);
    let listed = |g: &Game| g.notebook().into_iter().find(|n| format!("{n:?}").contains("Biscuit"));
    assert!(until(&mut game, 60.0, |g| listed(g).is_some()), "{:?}, {:?}", game.asking.now, game.notebook());
    println!("{:?}", listed(&game));
    until(&mut game, 20.0, |g| g.asking.now.is_none());
    let lamb = game.stray_lamb().unwrap();
    let out = mouth() + Vec2::new(0.0, 9.0);
    game.place_rover(out, 0.0);
    let on = on_rack(&game.rover, game.items[lamb].half) + Vec3::Y * 0.01;
    game.items[lamb].stand(on, game.rover.rot);
    wait(&mut game, 1.5);
    assert!(game.aboard(lamb) && game.stray_lamb().is_some());
    let down = out + Vec2::new(1.2, 0.0);
    game.items[lamb].stand(Vec3::new(down.x, game.world.height(down.x, down.y) + 0.19, down.y), game.rover.rot);
    wait(&mut game, 3.0);
    assert!(game.stray_lamb().is_none());
    println!("{:?}", listed(&game));
    assert!(listed(&game).is_some_and(|n| n.2), "not crossed off");
    call_by(&mut game, who);
    assert!(until(&mut game, 60.0, |g| g.talk.now.as_ref().is_some_and(|s| s.text.contains("Biscuit's home"))), "she had nothing to say");
}

#[test]
fn every_place_a_lamb_gets_to_has_room_and_a_road_by_it() {
    let world = crate::shared_island();
    for at in STRAYS {
        assert!(world.dry(at.x, at.y) && world.slope_at(at.x, at.y) < 0.35, "{at} {}", world.slope_at(at.x, at.y));
        let off = world.roads.iter().flat_map(|r| &r.pts).map(|p| p.xz().distance(at)).fold(f32::MAX, f32::min);
        assert!(off < 30.0, "{at} is {off} m from any road");
        assert!(world.obstacles_near(at.x, at.y).all(|o| tango_core::touch::outside(o, Vec3::new(at.x, world.height(at.x, at.y) + 0.2, at.y)).0 > 0.3), "{at} is in something");
    }
}

#[test]
fn the_flock_is_kept_and_an_island_from_before_it_gets_one() {
    use tango_core::game::save;
    let mut game = game_at(GRASS + Vec2::new(0.0, 32.0), 0.0);
    wait(&mut game, 3.0);
    let data = save::snapshot(&game).unwrap();
    let (again, same) = save::reopen_with(&data, |_| new_world()).unwrap();
    assert!(same);
    let (a, b) = (game.flock.as_ref().unwrap(), again.flock.as_ref().unwrap());
    assert!(a.there().zip(b.there()).all(|((_, a), (_, b))| a.pos == b.pos && a.doing == b.doing));
    game.flock = None;
    game.items.retain(|i| i.tag != LAMB);
    let (old, _) = save::reopen_with(&save::snapshot(&game).unwrap(), |_| new_world()).unwrap();
    assert!(old.flock.is_some() && old.stray_lamb().is_some());
}
