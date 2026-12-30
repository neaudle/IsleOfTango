// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A rover that runs somebody down gets chased, picked up and thrown. One
//! that only bumps them does not.

use std::sync::{Arc, OnceLock};
use tango_core::game::events::PeopleEvent::{Floored, Threw};
use tango_core::game::{Event, Game};
use tango_core::glam::{Quat, Vec2, Vec3, Vec3Swizzles};
use tango_core::island;
use tango_core::people::{Act, Doing, Plan, Resident, Spot};
use tango_core::rover::Controls;
use tango_core::world::{Surface, World};

const HERE: Vec2 = Vec2::new(2600.0, 2400.0);
const GO: Controls = Controls { throttle: 1.0, steer: 0.0, handbrake: false, reach: 0.0, wrist: 0.0 };
const IDLE: Controls = Controls { throttle: 0.0, ..GO };

fn join(game: &mut Game, name: &str, at: Vec2) {
    static ALL: OnceLock<Vec<Resident>> = OnceLock::new();
    let mut p = ALL.get_or_init(|| island::people(&crate::shared_island()).0).iter().find(|p| p.name == name).unwrap().clone();
    p.door = at + Vec2::new(40.0, 0.0);
    p.day = vec![(0.0, Plan::Round { spots: vec![Spot { at, face: 0.0, act: Act::Stand }], dwell: 600.0 })];
    p.pos = Vec3::new(at.x, game.world.height(at.x, at.y), at.y);
    p.doing = Doing::At(Act::Stand);
    game.people.push(p);
    game.tasks.push(None);
    game.sore.push(None);
}

/// Somebody on open grass, facing a rover `off` metres north of them that is
/// pointed at them.
fn yard(name: &str, off: f32) -> Game {
    let mut game = Game::in_world(Arc::new(World::bench(Surface::Grass, 0.0, 0.0)), HERE - Vec2::Y * off, std::f32::consts::PI);
    join(&mut game, name, HERE);
    game
}

fn at_pace(game: &mut Game, pace: f32) {
    game.rover.vel = game.rover.forward() * pace;
    for w in &mut game.rover.wheels {
        w.spin = pace / game.rover.spec.wheel_radius;
    }
}

#[derive(Default, Debug)]
struct Tale {
    threw: bool,
    fell: bool,
    highest: f32,
    /// The fastest they ran.
    ran: f32,
    /// Where the rover was picked up from, if it was.
    from: Option<Vec2>,
}

/// Until it has left their hands, or for so many seconds.
fn watch(game: &mut Game, input: Controls, seconds: f32) -> Tale {
    let mut tale = Tale::default();
    for _ in 0..(seconds * 60.0) as usize {
        game.tick(&input, 1.0 / 60.0);
        for e in game.events.drain(..) {
            tale.threw |= e == Event::People(Threw(0));
            tale.fell |= e == Event::People(Floored(0));
        }
        let r = &game.rover;
        assert!(r.pos.is_finite() && r.rot.is_finite());
        tale.highest = tale.highest.max(r.pos.y - game.world.height(r.pos.x, r.pos.z));
        tale.ran = tale.ran.max(game.people[0].speed);
        if game.people[0].holding_rover() {
            tale.from.get_or_insert(r.pos.xz());
        }
        if tale.threw {
            break;
        }
    }
    tale
}

/// Somebody run down from the front at `pace`, by a rover that then does
/// `input`.
fn run_down(name: &str, pace: f32, input: Controls) -> (Tale, Game) {
    let mut game = yard(name, 2.0);
    game.people[0].doing = Doing::Thanking(0.0);
    at_pace(&mut game, pace);
    (watch(&mut game, input, 22.0), game)
}

/// Let it come down and lie there. How far that is from where it was picked up.
fn landed(tale: &Tale, game: &mut Game) -> f32 {
    for _ in 0..60 * 8 {
        game.tick(&IDLE, 1.0 / 60.0);
        assert!(game.rover.pos.is_finite() && game.rover.rot.is_finite());
    }
    tale.from.map_or(0.0, |from| from.distance(game.rover.pos.xz()))
}

#[test]
fn a_bump_is_let_go_however_many_there_are() {
    let mut game = yard("Toma", 2.0);
    for n in 0..3 {
        let at = game.people[0].at();
        game.place_rover(at - Vec2::Y * 2.0, std::f32::consts::PI);
        game.people[0].doing = Doing::Thanking(0.0);
        at_pace(&mut game, 3.6);
        let tale = watch(&mut game, IDLE, 10.0);
        assert!(!tale.threw && tale.from.is_none() && game.people[0].livid == 0.0, "bump {n}: {tale:?}");
    }
}

#[test]
fn once_it_is_thrown_that_is_the_end_of_it() {
    let (tale, mut game) = run_down("Toma", 8.0, IDLE);
    assert!(tale.threw, "{tale:?}");
    landed(&tale, &mut game);
    let after = watch(&mut game, IDLE, 20.0);
    let p = &game.people[0];
    assert!(!after.threw && after.from.is_none() && p.livid == 0.0 && p.cross == 0.0, "{after:?} {:?}", p.doing);
}

#[test]
fn run_down_once_they_come_running_and_throw_it() {
    for name in ["Toma", "Hedda", "Bram", "Jory", "Tamsin", "Maro", "Sorrel"] {
        let (tale, mut game) = run_down(name, 8.0, IDLE);
        let gone = landed(&tale, &mut game);
        println!("{name}: {gone:.1} m, {tale:?}");
        assert!(tale.fell && tale.threw && gone > 8.0, "{name}: {gone}, {tale:?} {:?}", game.people[0].doing);
    }
}

#[test]
fn seeing_it_coming_and_not_getting_clear_is_no_excuse() {
    let mut caught = 0;
    for name in ["Toma", "Hedda", "Bram", "Maro"] {
        for off in [1.3, 2.0, 2.6, 3.2] {
            let mut game = yard(name, off);
            // Long enough to have seen it standing there.
            watch(&mut game, IDLE, 1.0);
            at_pace(&mut game, 8.0);
            let tale = watch(&mut game, IDLE, 22.0);
            println!("{name} from {off}: {tale:?}");
            assert_eq!(tale.fell, tale.threw, "{name} from {off}: {tale:?} {:?}", game.people[0].doing);
            caught += tale.fell as u32;
        }
    }
    assert!(caught >= 4, "{caught}");
}

#[test]
fn up_against_the_depot_board_there_is_still_room_to_throw_it() {
    // Beside the notice board in the depot yard, where it fetches up after
    // running into Maro at his post.
    for at in [Vec2::new(2604.41, 2380.08), Vec2::new(2603.4, 2379.0), Vec2::new(2601.3, 2378.6)] {
        let mut game = crate::new_game();
        let who = game.people.iter().position(|p| p.name == "Maro").unwrap();
        game.people[who].livid = 60.0;
        game.place_rover(at, 0.85);
        let from = game.rover.pos;
        let threw = (0..60 * 15).any(|_| {
            game.tick(&IDLE, 1.0 / 60.0);
            game.events.drain(..).any(|e| e == Event::People(Threw(who)))
        });
        for _ in 0..60 * 5 {
            game.tick(&IDLE, 1.0 / 60.0);
        }
        let gone = from.distance(game.rover.pos);
        println!("from {at}: {gone:.1} m");
        assert!(threw && gone > 8.0 && !game.rover.flooded, "{at}: {gone} {:?}", game.people[who].doing);
    }
}

#[test]
fn lying_on_its_back_does_not_save_it() {
    for name in ["Toma", "Hedda", "Jory"] {
        let mut game = yard(name, 4.0);
        game.people[0].livid = 60.0;
        game.rover.rot = Quat::from_rotation_z(std::f32::consts::PI) * game.rover.rot;
        game.rover.pos.y += 0.5;
        let tale = watch(&mut game, IDLE, 15.0);
        let gone = landed(&tale, &mut game);
        assert!(tale.threw && gone > 8.0, "{name}: {gone}, {tale:?} {:?}", game.people[0].doing);
    }
}

#[test]
fn whichever_way_they_come_at_it_they_take_hold_at_once() {
    for name in ["Greta", "Toma", "Hedda", "Bram"] {
        for k in 0..12 {
            let mut game = yard(name, 2.0);
            let from = game.rover.pos.xz() + Vec2::from_angle(k as f32 * std::f32::consts::TAU / 12.0) * 8.1;
            (game.people.clear(), game.tasks.clear(), game.sore.clear());
            join(&mut game, name, from);
            game.people[0].livid = 60.0;
            let mut beside = 0;
            for _ in 0..60 * 8 {
                watch(&mut game, IDLE, 1.0 / 60.0);
                if game.people[0].holding_rover() {
                    break;
                }
                beside += (game.people[0].at().distance(game.rover.pos.xz()) < 1.0) as u32;
            }
            let p = &game.people[0];
            assert!(p.holding_rover() && beside < 24, "{name} from {k} stood over it for {beside} frames: {:?}", p.doing);
        }
    }
}

#[test]
fn creeping_off_does_not_get_it_away_and_flooring_it_does() {
    let (slow, _) = run_down("Toma", 8.0, Controls { throttle: 0.45, ..IDLE });
    assert!(slow.threw && slow.ran > 3.5, "{slow:?}");
    let (quick, _) = run_down("Toma", 8.0, GO);
    assert!(quick.fell && !quick.threw, "{quick:?}");
}

#[test]
fn an_errand_does_not_come_before_having_it_out() {
    let mut game = yard("Maro", 3.0);
    game.people[0].livid = 60.0;
    game.people[0].doing = Doing::Fetching;
    game.tick(&IDLE, 1.0 / 60.0);
    assert_eq!(game.people[0].doing, Doing::Confronting);
}

#[test]
fn a_neighbour_looking_on_finds_it_funny() {
    let mut game = yard("Maro", 3.0);
    join(&mut game, "Bram", HERE + Vec2::new(9.0, 3.0));
    game.people[0].livid = 60.0;
    let mut laughed = false;
    for _ in 0..60 * 20 {
        game.tick(&IDLE, 1.0 / 60.0);
        laughed |= game.people[1].merry();
        assert!(!game.people[0].merry());
    }
    assert!(laughed && !game.people[1].merry());
}

#[test]
fn whoever_sees_a_child_go_down_takes_it_up_with_the_rover() {
    let mut game = yard("Maro", 6.0);
    let child = HERE + Vec2::new(3.0, -3.0);
    join(&mut game, "Yrsa", child);
    let k = game.people.len() - 1;
    game.people[k].doing = Doing::Thanking(0.0);
    game.rover.pos.x = child.x;
    game.rover.pos.z = child.y - 1.2;
    at_pace(&mut game, 6.5);
    watch(&mut game, IDLE, 2.0);
    assert!(game.people[0].livid > 0.0, "{:?}", game.people[0].doing);
}

#[test]
fn out_on_the_jetty_nobody_throws_it_in_the_sea() {
    let mut game = crate::new_game();
    let who = game.people.iter().position(|p| p.name == "Jory").unwrap();
    let p = &mut game.people[who];
    let spot = p.at() - p.forward().xz() * 1.2;
    p.livid = 60.0;
    assert!(p.outdoors(), "he is about at midday");
    game.place_rover(spot, 0.0);
    let (mut held, mut done) = (false, false);
    for _ in 0..60 * 30 {
        game.tick(&IDLE, 1.0 / 60.0);
        held |= game.people[who].holding_rover();
        done |= held && !game.people[who].holding_rover();
        assert!(!game.rover.flooded, "{} {:?} {:?}", game.rover.pos, game.people[who].pos, game.people[who].doing);
    }
    assert!(done, "{:?}", game.people[who].doing);
}

#[test]
fn a_wheel_landed_on_hard_is_bent_until_somebody_trues_it() {
    let mut game = yard("Maro", 60.0);
    let ground = game.rover.pos.y;
    let drop = |game: &mut Game, high: f32| {
        game.rover.pos.y = ground + high;
        game.rover.vel = Vec3::ZERO;
        watch(game, IDLE, 3.0);
    };
    drop(&mut game, 0.8);
    assert_eq!(game.rover.worst_wheel(), None, "an ordinary bump");
    drop(&mut game, 5.0);
    let bent = game.rover.worst_wheel().expect("five metres straight down");
    let was = game.rover.wheels[bent].bent;
    let save = game.rover.save();
    game.rover.wheels[bent].bent = 0.0;
    game.rover.restore(&save);
    assert_eq!(game.rover.wheels[bent].bent, was, "it is still bent after a reload");
    watch(&mut game, IDLE, 5.0);
    assert!(game.rover.worst_wheel().is_some(), "nobody puts it right out here");
    for _ in 0..200 {
        game.rover.true_wheel(0.01);
    }
    assert_eq!(game.rover.worst_wheel(), None);
}

#[test]
fn a_bent_front_wheel_pulls_to_one_side() {
    let drift = |bent: f32| {
        let mut game = yard("Maro", 200.0);
        game.rover.wheels[0].bent = bent;
        let was = game.rover.pos;
        watch(&mut game, GO, 5.0);
        let gone = game.rover.pos - was;
        assert!(gone.z > 10.0, "it still drives");
        gone.x.abs()
    };
    let (straight, bent) = (drift(0.0), drift(0.08));
    assert!(straight < 0.5 && bent > 1.5, "{straight} against {bent}");
}

#[test]
fn a_post_trues_it() {
    let world = crate::shared_island();
    let post = world.places.iter().find(|p| p.charger).unwrap().pos;
    let mut game = Game::in_world(world, post, 0.0);
    for _ in 0..60 {
        game.tick(&IDLE, 1.0 / 60.0);
    }
    game.rover.wheels[2].bent = 0.1;
    assert!(game.at_post());
    for _ in 0..120 {
        game.tick(&IDLE, 1.0 / 60.0);
    }
    assert_eq!(game.rover.worst_wheel(), None);
}

#[test]
fn nobody_sits_on_a_moving_rover_for_long() {
    let mut game = yard("Toma", 2.0);
    game.people[0].doing = Doing::Thanking(0.0);
    at_pace(&mut game, 7.0);
    let mut ridden = 0.0f32;
    for _ in 0..60 * 15 {
        watch(&mut game, Controls { throttle: 0.5, ..IDLE }, 1.0 / 60.0);
        let p = &game.people[0];
        let on = matches!(p.doing, Doing::Sprawled(_)) && p.body.is_some_and(|b| b.pelvis().distance(game.rover.pos) < 0.7);
        ridden += if on { 1.0 / 60.0 } else { 0.0 };
    }
    assert!(ridden < 4.0, "{ridden} s");
}
