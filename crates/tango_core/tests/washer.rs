// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The pressure washer, and the dirt there is for it.

use tango_core::game::events::GrimeEvent;
use tango_core::game::washer::TANK;
use tango_core::game::{Event, Game};
use tango_core::glam::{Vec2, Vec3, Vec3Swizzles};
use tango_core::grime::{self, Coat, On, Wall};
use tango_core::inspect;
use tango_core::loom::{Feed, Wire};
use tango_core::people::heading_to;
use tango_core::rover::Controls;

const IDLE: Controls = Controls { throttle: 0.0, steer: 0.0, handbrake: true, reach: 0.0, wrist: 0.0 };

fn run(game: &mut Game, seconds: f32) {
    for _ in 0..(seconds * 60.0) as usize {
        game.tick(&IDLE, 1.0 / 60.0);
    }
}

/// In front of the nearest filthy wall, with the wand out.
fn at_a_wall() -> (Game, Wall) {
    let mut game = crate::new_game();
    assert!(game.fit_tagged("kit-washer"));
    game.arm.chompy.on = true;
    let wall = game.go_to_dirt().expect("a dirty wall");
    run(&mut game, 1.0);
    game.toggle_wand().unwrap();
    (game, wall)
}

fn on_wall(game: &Game, wall: Wall, at: Vec2) -> Vec3 {
    let ob = &game.world.obstacles[wall.ob];
    ob.centre + ob.dir_to_world(wall.local(ob, at))
}

/// Up and down the whole wall, the way anybody would.
fn wash(game: &mut Game, wall: Wall, (middle, half): (Vec2, Vec2)) {
    let rows = (half.y * 2.0 / 0.25).ceil() as usize;
    for row in 0..=rows {
        let y = middle.y - half.y + row as f32 * 2.0 * half.y / rows as f32;
        let steps = (half.x * 2.0 / 0.05) as usize;
        for k in 0..=steps {
            let k = if row % 2 == 0 { k } else { steps - k };
            let at = Vec2::new(middle.x - half.x + k as f32 * 0.05, y);
            // Whatever it takes: the tank is not what is being tried here.
            game.washer.water = TANK;
            game.rover.battery_wh = game.rover.spec.battery_wh;
            game.spray(Some(on_wall(game, wall, at)), true);
            run(game, 0.035);
        }
    }
    game.spray(None, false);
}

#[test]
fn the_jet_cleans_just_where_it_lands() {
    let (mut game, wall) = at_a_wall();
    let coat = Coat::of(&game.world, wall).unwrap();
    let at = (0..40).map(|k| Vec2::new(k as f32 * 0.1 - 2.0, 1.9)).find(|at| (-2..=2).all(|d| coat.at(*at + Vec2::X * 0.1 * d as f32) > 0.5)).unwrap();
    game.spray(Some(on_wall(&game, wall, at)), true);
    run(&mut game, 2.5);
    let hit = game.washer.hit.expect("the jet lands somewhere");
    let On::Wall(on, spot) = hit.on else { panic!("{hit:?}") };
    assert!(on == wall && spot.distance(at) < 0.12, "aimed at {at}, landed at {spot}");
    assert!(game.grime.left(&coat, wall, at) < 0.05);
    let beside = at + Vec2::X * 0.9;
    assert_eq!(game.grime.left(&coat, wall, beside), coat.at(beside));
    assert!(game.washer.shifted > 0.02 && game.washer.water < TANK - 0.15);
}

#[test]
fn it_wants_water_and_power_and_an_empty_beak() {
    let (mut game, wall) = at_a_wall();
    let spray = |game: &mut Game| {
        game.spray(Some(on_wall(game, wall, Vec2::new(0.8, 1.9))), true);
        run(game, 1.0);
        game.washer.jet
    };
    assert!(spray(&mut game) > 0.8);
    assert!(game.rover.washing > 0.0);
    game.washer.water = 0.0;
    game.sky.rain = 0.0;
    game.force_sky(Some(tango_core::weather::Sky::FAIR));
    assert_eq!(spray(&mut game), 0.0);
    game.washer.water = TANK;
    game.kit.loom.wire(Wire::Washer, None).unwrap();
    assert_eq!(spray(&mut game), 0.0);
    assert!(game.wire_trouble(Wire::Washer).is_some());
    game.kit.loom.wire(Wire::Washer, Some(Feed::Battery)).unwrap();
    assert!(spray(&mut game) > 0.8);
    game.arm.chompy.on = false;
    run(&mut game, 0.1);
    assert!(!game.washer.out && game.washer.jet == 0.0);
    assert!(game.toggle_wand().is_err());
}

#[test]
fn a_ford_fills_the_tank() {
    let mut game = crate::new_game();
    assert!(game.fit_tagged("kit-washer"));
    let ford = game.world.roads.iter().flat_map(|r| &r.pts).map(|p| p.xz()).find(|p| {
        let g = game.world.ground(p.x, p.y);
        game.world.deck.as_ref().is_none_or(|d| d.centre().distance(*p) > 40.0) && g.water.is_some_and(|w| (0.08..0.2).contains(&(w - g.height)))
    });
    game.place_rover(ford.expect("a ford"), 0.0);
    game.washer.water = 0.0;
    run(&mut game, 6.0);
    assert!(game.washer.water > 4.0, "{} l", game.washer.water);
}

#[test]
fn whoever_lives_there_pays_once_for_a_filthy_wall() {
    let mut game = crate::new_game();
    assert!(game.fit_tagged("kit-washer"));
    game.arm.chompy.on = true;
    // Any filthy house somebody lives in.
    let (wall, who, at) = (0..game.world.obstacles.len())
        .filter_map(|ob| Some((ob, inspect::tenant(&game, &game.world.obstacles[ob])?)))
        .find_map(|(ob, who)| {
            let (wall, at) = grime::worst_near(&game.world, game.world.obstacles[ob].centre.xz())?;
            (wall.ob == ob).then_some((wall, who, at))
        })
        .expect("a house worth washing with somebody in it");
    let ob = &game.world.obstacles[wall.ob];
    let (centre, size) = (ob.centre.xz(), wall.size(ob));
    game.place_rover(at, heading_to(centre - at));
    run(&mut game, 1.0);
    let had = game.stores.credit;
    game.toggle_wand().unwrap();
    wash(&mut game, wall, (Vec2::new(0.0, size.y * 0.5), Vec2::new(size.x, size.y * 0.5)));
    let coat = Coat::of(&game.world, wall).unwrap();
    let left = game.grime.share(&coat, wall, false);
    let paid = game.events.iter().filter(|e| **e == Event::Grime(GrimeEvent::Washed(who, wall.ob))).count();
    assert_eq!(paid, 1, "{:.0}% of the dirt left on {wall:?}", left * 100.0);
    assert!(game.stores.credit > had);

    // It is still clean, and still paid for, another day.
    let mut kept = crate::new_game();
    kept.load(&game.save()).unwrap();
    assert!((kept.grime.share(&coat, wall, false) - left).abs() < 0.05);
    assert!(kept.grime.washed(wall).unwrap().settled);
    assert_eq!((kept.washer.water, kept.washer.out), (game.washer.water, false));
}

#[test]
fn there_is_a_sign_under_the_dirt_on_the_bunker() {
    let mut game = crate::new_game();
    assert!(game.fit_tagged("kit-washer"));
    game.arm.chompy.on = true;
    let wall = grime::sign_wall(&game.world).unwrap();
    let ob = &game.world.obstacles[wall.ob];
    let (at, _) = grime::stand(&game.world, wall).expect("somewhere to stop beside it");
    // None of it is under the turf.
    let (middle, half) = grime::sign();
    for corner in [Vec2::new(-1.0, 1.0), Vec2::ONE] {
        let p = ob.centre + ob.dir_to_world(wall.local(ob, middle + half * corner) + wall.out() * 0.1);
        assert!(p.y >= game.world.height(p.x, p.z), "{corner} is {:.2} m under", game.world.height(p.x, p.z) - p.y);
    }
    let to = ob.centre.xz() - at;
    let place = game.world.place_named(grime::SIGN_TO).unwrap();
    game.heard[place] = false;
    game.place_rover(at, heading_to(to));
    run(&mut game, 1.0);
    game.toggle_wand().unwrap();
    wash(&mut game, wall, grime::sign());
    assert!(game.heard[place], "{:.2} left", game.grime.share(&Coat::of(&game.world, wall).unwrap(), wall, true));
    assert!(game.events.contains(&Event::Grime(GrimeEvent::Uncovered(place, wall.ob))));
}

#[test]
fn hosing_somebody_down_makes_an_enemy() {
    let mut game = crate::new_game();
    assert!(game.fit_tagged("kit-washer"));
    game.arm.chompy.on = true;
    run(&mut game, 1.0);
    let ahead = game.rover.pos + game.rover.forward() * 2.0;
    let who = (0..game.people.len()).find(|&i| !game.people[i].young && game.people[i].outdoors() && game.people[i].station.is_none()).unwrap();
    game.people[who].pos = Vec3::new(ahead.x, game.world.height(ahead.x, ahead.z), ahead.z);
    game.toggle_wand().unwrap();
    for _ in 0..90 {
        let chest = game.people[who].pos + Vec3::Y;
        game.spray(Some(chest), true);
        game.tick(&IDLE, 1.0 / 60.0);
    }
    let p = &game.people[who];
    assert!(p.temper > 0.2 && p.cross > 0.0, "temper {}, cross {}", p.temper, p.cross);
}

#[test]
fn it_washes_the_rover_as_well() {
    let (mut game, _) = at_a_wall();
    game.wear.mud = 0.9;
    let down = game.rover.pos + game.rover.rot * Vec3::new(0.0, 0.1, 0.2);
    game.spray(Some(down), true);
    run(&mut game, 2.5);
    assert!(game.washer.own && game.wear.mud < 0.4, "{} mud, {:?}", game.wear.mud, game.washer.hit);
}

#[test]
fn most_houses_are_only_weathered_and_some_are_a_disgrace() {
    let world = crate::shared_island();
    let walls: Vec<_> = (0..world.obstacles.len()).filter_map(|ob| Coat::of(&world, Wall { ob, side: 0 })).collect();
    let bad = walls.iter().filter(|c| c.shameful()).count();
    assert!(bad * 6 > walls.len() && bad * 2 < walls.len(), "{bad} of {}", walls.len());
    // Nothing on the glass or the door.
    let (wall, _) = grime::worst_near(&world, tango_core::island::START).unwrap();
    let front = Coat::of(&world, Wall { side: 0, ..wall }).unwrap();
    assert_eq!(front.at(Vec2::new(0.0, 2.0)), 0.0);
}
