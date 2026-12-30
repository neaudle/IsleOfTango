// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Parts for the rover: found, brought home, fitted, and felt on the road.

use std::sync::Arc;
use tango_core::game::Game;
use tango_core::glam::{Vec2, Vec3Swizzles};
use tango_core::kit::{PARTS, Part, Slot, part};
use tango_core::ledger::Deed;
use tango_core::rover::{Build, Controls};
use tango_core::world::{Surface, World};

const IDLE: Controls = Controls { throttle: 0.0, steer: 0.0, handbrake: false, reach: 0.0, wrist: 0.0 };
const FLAT_OUT: Controls = Controls { throttle: 1.0, ..IDLE };

fn run(game: &mut Game, input: Controls, seconds: f32) {
    for _ in 0..(seconds * 60.0) as usize {
        game.tick(&input, 1.0 / 60.0);
    }
}

/// On the depot's floor.
fn in_the_depot() -> Game {
    let mut game = crate::new_game();
    let hall = game.world.plots.halls[0];
    game.place_rover(hall.out(Vec2::new(0.0, 1.5)), 0.0);
    run(&mut game, IDLE, 1.0);
    assert!(game.in_bay());
    game
}

/// Everything there is, stood on the depot's floor as if it had been hauled.
fn with_all_of_it_home() -> Game {
    let mut game = in_the_depot();
    game.rig(&PARTS.iter().collect::<Vec<_>>());
    game.rig(&[]);
    run(&mut game, IDLE, 1.5);
    game
}

fn bench(surface: Surface, grade: f32, parts: &[&str]) -> Game {
    let mut game = Game::in_world(Arc::new(World::bench(surface, 0.0, -grade)), Vec2::splat(1000.0), 0.0);
    game.rig(&parts.iter().map(|k| part(k).unwrap()).collect::<Vec<_>>());
    run(&mut game, IDLE, 1.0);
    game
}

/// How far it gets in this long, flat out.
fn run_out(surface: Surface, grade: f32, parts: &[&str], seconds: f32) -> f32 {
    let mut game = bench(surface, grade, parts);
    let from = game.rover.pos;
    run(&mut game, FLAT_OUT, seconds);
    game.rover.pos.distance(from)
}

#[test]
fn a_part_lying_in_the_depot_goes_on_and_comes_off_again() {
    let rails = part("long-rails").unwrap();
    let mut game = in_the_depot();
    let i = game.part_item(rails).unwrap();
    let stock = game.rover.spec.mass;
    assert!(game.on_hand(rails) && game.fit(rails) && !game.fit(rails));
    assert!(game.rover.spec.mass > stock);
    assert!(game.items[i].carried && game.world.hall_at(game.items[i].pos.xz()).is_none(), "it is on the floor as well");
    run(&mut game, IDLE, 1.5);
    assert!(game.take_off(rails) && !game.take_off(rails));
    assert_eq!(game.rover.spec.build, Build::default());
    assert!(!game.items[i].carried && game.on_hand(rails), "it went missing");
}

#[test]
fn a_part_out_on_the_island_is_no_use_until_it_is_brought_in() {
    let shafts = part("front-shafts").unwrap();
    let mut game = in_the_depot();
    assert!(!game.on_hand(shafts) && !game.fit(shafts) && !game.parts.known(shafts));
    let hall = game.world.plots.halls[0];
    let (at, i) = (hall.out(Vec2::new(-0.9, -1.0)), game.part_item(shafts).unwrap());
    game.items[i].pos = tango_core::glam::Vec3::new(at.x, hall.floor + 0.05, at.y);
    run(&mut game, IDLE, 2.5);
    assert!(game.parts.known(shafts));
    assert!(game.ledger.entries.iter().any(|e| e.deed == Deed::PartsHome(i)));
    assert!(game.fit(shafts) && game.rover.spec.all_driven());
}

/// One in each place: what was there comes off and stands by the wall.
#[test]
fn a_part_takes_the_place_of_the_one_before() {
    let mut game = with_all_of_it_home();
    let [hot, winch] = ["hot-motor", "winch-motor"].map(|k| part(k).unwrap());
    assert!(game.fit(hot) && game.fit(winch));
    assert!(!game.parts.has(hot) && game.on_hand(hot));
    assert_eq!(game.parts.at(Slot::Motor).unwrap().key, "winch-motor");
}

/// The rover hops as each part goes on. That must not stop the work, nor
/// carry it off the floor.
#[test]
fn quick_hands_can_change_everything_at_once() {
    let mut game = with_all_of_it_home();
    let floor = game.rover.pos.y;
    for _ in 0..4 {
        for p in PARTS {
            assert!(game.in_bay() && game.fit(p), "{}", p.key);
            run(&mut game, IDLE, 0.05);
        }
        for slot in Slot::ALL {
            let on = game.parts.at(slot).unwrap();
            assert!(game.in_bay() && game.take_off(on), "{}", on.key);
            run(&mut game, IDLE, 0.05);
        }
        assert!(game.rover.pos.y < floor + 0.3, "{} from {floor}", game.rover.pos.y);
    }
    run(&mut game, IDLE, 2.0);
    assert!(game.parked() && (game.rover.pos.y - floor).abs() < 0.03);
}

#[test]
fn nothing_is_fitted_out_on_the_road() {
    let mut game = crate::new_game();
    run(&mut game, IDLE, 1.0);
    assert!(!game.in_bay() && !game.fit(&PARTS[0]));
}

#[test]
fn a_build_is_the_same_machine_after_a_save() {
    let mut game = with_all_of_it_home();
    for p in PARTS {
        assert!(game.fit(p), "{}", p.key);
        run(&mut game, IDLE, 0.5);
    }
    let mut again = crate::new_game();
    again.load(&game.save()).unwrap();
    assert_eq!(again.rover.spec.build, game.rover.spec.build);
    assert_eq!(again.arm.spec.base, game.arm.spec.base);
    for p in PARTS {
        assert_eq!((again.parts.has(p), again.on_hand(p)), (game.parts.has(p), true), "{}", p.key);
    }
    // And loading an older one into it leaves nothing of this one behind.
    again.load(&crate::new_game().save()).unwrap();
    assert_eq!(again.rover.spec.build, Build::default());
}

/// They used to be signed out for a price, and a save had that beside each.
#[test]
fn a_save_from_when_parts_were_signed_out_keeps_what_was_on() {
    let mut save: serde_json::Value = serde_json::from_str(&in_the_depot().save()).unwrap();
    save["parts"] = serde_json::json!({ "steam-whistle": 8, "front-shafts": 4 });
    let mut game = crate::new_game();
    game.load(&save.to_string()).unwrap();
    let shafts = part("front-shafts").unwrap();
    assert!(game.parts.has(shafts) && game.rover.spec.all_driven());
    // The one on the rover is not lying on the mountain as well.
    let i = game.part_item(shafts).unwrap();
    assert!(game.items[i].carried);
    run(&mut game, IDLE, 1.0);
    assert!(game.take_off(shafts) && game.on_hand(shafts));
}

/// Every way of filling every slot.
fn builds() -> Vec<Vec<&'static Part>> {
    let mut all = vec![Vec::new()];
    for slot in Slot::ALL {
        let more: Vec<_> = PARTS.iter().filter(|p| p.slot == slot).flat_map(|p| all.iter().map(move |b: &Vec<&Part>| b.iter().copied().chain([p]).collect())).collect();
        all.extend(more);
    }
    all
}

/// Whatever is on it, it has to stand, drive off, corner and pull up.
#[test]
fn every_build_there_can_be_is_a_rover_that_drives() {
    let all = builds();
    assert_eq!(all.len(), Slot::ALL.map(|s| 1 + PARTS.iter().filter(|p| p.slot == s).count()).iter().product::<usize>());
    std::thread::scope(|scope| {
        for some in all.chunks(all.len().div_ceil(6)) {
            scope.spawn(move || {
                for parts in some {
                    let name: Vec<_> = parts.iter().map(|p| p.key).collect();
                    let mut game = bench(Surface::Asphalt, 0.0, &name);
                    assert!(game.parked(), "{name:?} does not settle");
                    let belly = game.rover.pos.y - game.rover.spec.body_half.y - game.world.height(1000.0, 1000.0);
                    assert!(belly > 0.05, "{name:?} drags its belly at {belly}");
                    run(&mut game, FLAT_OUT, 3.0);
                    run(&mut game, Controls { throttle: 1.0, steer: 1.0, ..IDLE }, 2.0);
                    assert!(!game.rover.tipped(), "{name:?} goes over in a bend");
                    run(&mut game, Controls { handbrake: true, ..IDLE }, 6.0);
                    assert!(!game.rover.tipped() && game.rover.vel.length() < 0.3, "{name:?} does not stop: {}", game.rover.vel.length());
                }
            });
        }
    });
}

#[test]
fn each_part_can_be_felt_where_it_should_be() {
    let table = |surface, grade, seconds| {
        let all = PARTS.iter().map(|p| (p.key, run_out(surface, grade, &[p.key], seconds)));
        let all: Vec<_> = std::iter::once(("", run_out(surface, grade, &[], seconds))).chain(all).collect();
        println!("{surface:?} at {grade}: {all:.1?}");
        move |key: &str| all.iter().find(|r| r.0 == key).unwrap().1
    };
    let bank = table(Surface::Grass, 0.25, 5.0);
    assert!(bank("front-shafts") > bank("") * 2.0, "the front pair helps up a wet bank");
    let mud = table(Surface::Mud, 0.0, 5.0);
    assert!(mud("balloon-tyres") > mud("") * 1.5, "wide tyres roll over mud");
    let road = table(Surface::Asphalt, 0.0, 5.0);
    assert!(road("hot-motor") > road("") * 1.15, "a strong motor is quicker on the road");
    assert!(road("winch-motor") < road("") * 0.8, "and a winch is not");
    let track = table(Surface::Dirt, 0.1, 5.0);
    assert!(track("knobblies") > track("") * 1.08 && road("knobblies") < road(""), "knobblies are for tracks");
    // How warm each motor is after a long steep climb.
    let warm = |p: &[&str]| {
        let mut game = bench(Surface::Asphalt, 0.35, p);
        run(&mut game, FLAT_OUT, 25.0);
        game.rover.drive.temperature()
    };
    let [stock, hot, winch] = [warm(&[]), warm(&["hot-motor", "front-shafts"]), warm(&["winch-motor", "front-shafts"])];
    println!("after a climb: {stock:.0}, {hot:.0} and {winch:.0} C");
    assert!(hot > stock + 15.0 && winch < stock);
    // How wide a circle it takes at a walk.
    let circle = |p: &[&str]| {
        let mut game = bench(Surface::Asphalt, 0.0, p);
        run(&mut game, Controls { throttle: 0.12, steer: 1.0, ..IDLE }, 1.5);
        game.rover.vel.length() / game.rover.ang.length()
    };
    let (short, long) = (circle(&[]), circle(&["long-rails"]));
    println!("turning circle {short:.2} and {long:.2} m");
    assert!(long > short * 1.2);
    // And how high the belly stands.
    let high = |p: &[&str]| bench(Surface::Asphalt, 0.0, p).rover.spec.clearance();
    assert!(high(&["long-legs"]) > high(&[]) + 0.03 && high(&["balloon-tyres"]) > high(&[]) + 0.015);
}

/// A light heavy enough to feel, and nothing the arm cannot lift.
#[test]
fn every_part_lies_somewhere_it_can_be_picked_up() {
    let game = crate::new_game();
    let world = &game.world;
    for p in PARTS {
        let it = &game.items[game.part_item(p).unwrap_or_else(|| panic!("no {}", p.key))];
        let at = it.pos.xz();
        println!("{:<14} {at:.0} on {:?}, {:.2} from the ground, slope {:.2}, road {:.1} m off", p.key, world.ground(at.x, at.y).surface, it.pos.y - world.height(at.x, at.y), world.slope_at(at.x, at.y), world.roads.iter().flat_map(|r| &r.pts).map(|q| q.xz().distance(at)).fold(f32::MAX, f32::min));
        assert_eq!(world.hall_at(at).is_some(), p.at_home, "{}", p.key);
        assert!(it.mass < 9.0 && it.half.min_element() < 0.14, "{} is too much for the claw", p.key);
        if !p.at_home {
            assert!(world.ground(at.x, at.y).height > 0.4 && world.slope_at(at.x, at.y) < 0.4, "{} lies badly", p.key);
            assert!(world.solids_near(at.x, at.y).all(|ob| !ob.to_local(it.pos).abs().cmple(ob.half).all()), "{} is inside something", p.key);
        }
    }
}
