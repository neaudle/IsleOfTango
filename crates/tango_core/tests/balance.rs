// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Islanders keep their feet when they can, land on something when they
//! cannot, and always get up again.

use std::sync::{Arc, OnceLock};
use tango_core::cargo::{Item, ItemKind};
use tango_core::game::events::PeopleEvent::{Bumped, Floored};
use tango_core::game::{Event, Game};
use tango_core::glam::{Quat, Vec2, Vec3, Vec3Swizzles};
use tango_core::island;
use tango_core::ledger::Deed;
use tango_core::people::{Act, Doing, Plan, Resident, Spot, balance};
use tango_core::rover::Controls;
use tango_core::world::{Surface, World};

/// As far out as people live, where a coordinate is at its coarsest.
const HERE: Vec2 = Vec2::new(5400.0, 2400.0);

fn everybody() -> &'static [Resident] {
    static ALL: OnceLock<Vec<Resident>> = OnceLock::new();
    ALL.get_or_init(|| island::people(&crate::shared_island()).0)
}

/// Somebody stood on open ground, and the rover 1.2 m off with its nose to
/// them, coming from `from` (radians round from in front of them) at `pace`.
fn run_at(name: &str, surface: Surface, grade: f32, from: f32, pace: f32) -> Game {
    let world = Arc::new(World::bench(surface, grade, 0.0));
    let mut p = everybody().iter().cloned().find(|p| p.name == name).unwrap();
    let way = Vec2::new(from.sin(), -from.cos());
    let mut game = Game::in_world(world, HERE + way * 1.2, from + std::f32::consts::PI);
    p.door = HERE + Vec2::new(40.0, 0.0);
    p.day = vec![(0.0, Plan::Round { spots: vec![Spot { at: HERE, face: 0.0, act: Act::Sand }], dwell: 600.0 })];
    p.pos = Vec3::new(HERE.x, game.world.height(HERE.x, HERE.y), HERE.y);
    p.heading = 0.0;
    // Busy with both hands: not looking, and not stepping aside.
    p.doing = Doing::Lifting(0.0);
    game.people.push(p);
    game.tasks.push(None);
    game.sore.push(None);
    game.rover.vel = game.rover.forward() * pace;
    for w in &mut game.rover.wheels {
        w.spin = pace / game.rover.spec.wheel_radius;
    }
    game.people[0].doing = Doing::Thanking(0.0);
    game
}

#[derive(Default, Debug)]
struct Tale {
    steps: u32,
    fell: bool,
    /// Lowest the hips and the head got above the ground, m.
    hips: f32,
    head: f32,
    /// Seconds until they were their own again.
    took: f32,
    bumped: bool,
    furthest: f32,
    sat_on_it: bool,
    /// Nearest the rover's middle got to their hips while they were still up, m.
    through: f32,
}

fn watch(game: &mut Game) -> Tale {
    let mut tale = Tale { hips: 9.0, head: 9.0, through: 9.0, ..Default::default() };
    let h = game.people[0].build.height;
    for frame in 0..60 * 25 {
        game.tick(&Controls::default(), 1.0 / 60.0);
        for e in game.events.drain(..) {
            tale.bumped |= e == Event::People(Bumped(0));
            tale.fell |= e == Event::People(Floored(0));
        }
        let p = &game.people[0];
        if frame > 90 && !balance::loose(p) {
            break;
        }
        assert!(p.pos.is_finite() && game.rover.pos.is_finite());
        tale.furthest = tale.furthest.max(p.at().distance(HERE));
        if let Some(b) = &p.body {
            assert!(b.is_finite(), "a body flew apart: {b:?}");
            let up = |v: Vec3| v.y - game.world.height(v.x, v.z);
            tale.steps = tale.steps.max(b.steps());
            tale.hips = tale.hips.min(up(b.pelvis()));
            tale.head = tale.head.min(up(b.head()));
            tale.took = frame as f32 / 60.0;
            if frame > 720 { panic!("still going: {:?} {b:?}", p.doing); }
            // Nobody comes apart or sinks in.
            assert!((b.chest().distance(b.pelvis()) / h - 0.32).abs() < 0.06, "back {} at {frame}", b.chest().distance(b.pelvis()) / h);
            assert!(up(b.pelvis()) > 0.04 * h && up(b.head()) > 0.0, "sunk in at {frame}: {b:?}");
            if matches!(p.doing, Doing::Reeling(_)) {
                tale.through = tale.through.min(b.pelvis().xz().distance(game.rover.pos.xz()));
            }
            tale.sat_on_it |= matches!(p.doing, Doing::Sprawled(_)) && b.pelvis().xz().distance(game.rover.pos.xz()) < 0.4 && b.pelvis().y > game.rover.pos.y + 0.1;
        }
    }
    let p = &game.people[0];
    assert!(p.body.is_none() && !balance::loose(p), "still down after 25 s: {:?}", p.doing);
    tale
}

const ALL_ROUND: [f32; 3] = [0.0, 1.57, 3.14];

#[test]
fn a_tap_costs_a_step_and_nobody_falls_for_it() {
    for from in ALL_ROUND {
        for pace in [2.0, 3.0, 4.2] {
            let tale = watch(&mut run_at("Maro", Surface::Asphalt, 0.0, from, pace));
            assert!(!tale.fell && tale.hips > 0.8, "{pace} m/s from {from}: {tale:?}");
            assert!(tale.furthest > 0.03 && tale.furthest < 0.8, "{pace} m/s should shift him a little: {tale:?}");
        }
    }
}

#[test]
fn a_real_knock_sits_a_grown_islander_down_on_the_lid_and_they_get_up_again() {
    for from in ALL_ROUND {
        for pace in [6.5, 9.0] {
            let mut game = run_at("Kaede", Surface::Asphalt, 0.0, from, pace);
            let tale = watch(&mut game);
            assert!(tale.fell && tale.bumped && tale.sat_on_it, "{pace} m/s from {from}: {tale:?}");
            assert!(tale.took < 9.0, "a long time to lie about: {tale:?}");
            // The rover does not come out the other side of anybody still stood up.
            assert!(tale.through > 0.2, "{tale:?}");
            let p = &game.people[0];
            assert!(p.cross > 0.0, "and not a word about it");
            assert!(p.at().distance(game.rover.pos.xz()) > 0.4, "got up in the middle of the machine");
            assert_eq!(game.ledger.count(|d| matches!(d, Deed::Floored(0))), 1);
        }
    }
}

#[test]
fn a_child_is_bowled_over_by_less() {
    let small = watch(&mut run_at("Yrsa", Surface::Asphalt, 0.0, 0.0, 4.5));
    let big = watch(&mut run_at("Bram", Surface::Asphalt, 0.0, 0.0, 4.5));
    assert!(small.fell && !big.fell, "small {small:?}, big {big:?}");
}

#[test]
fn they_get_up_from_a_fall_on_a_steep_wet_bank_too() {
    for grade in [0.25, 0.5] {
        let tale = watch(&mut run_at("Maro", Surface::Mud, grade, 1.57, 8.0));
        // On the steeper one the rover slews off him, and he may well save it.
        assert!((tale.fell || grade > 0.4) && tale.furthest < 25.0, "{grade}: {tale:?}");
    }
}

#[test]
fn what_they_were_carrying_goes_flying_and_is_only_dropped() {
    let mut game = run_at("Kaede", Surface::Asphalt, 0.0, 0.0, 8.0);
    let parcel = Item::on_ground(ItemKind::Parcel, &game.world, HERE.x, HERE.y - 0.5, 0.0);
    game.items.push(parcel);
    let i = game.items.len() - 1;
    game.items[i].carried = true;
    game.people[0].carrying = Some(i);
    let tale = watch(&mut game);
    assert!(tale.fell && game.people[0].carrying.is_none() && !game.items[i].carried, "{tale:?}");
    for _ in 0..240 {
        game.tick(&Controls::default(), 1.0 / 60.0);
    }
    let it = &game.items[i];
    assert!((it.pos.y - game.world.height(it.pos.x, it.pos.z)).abs() < 1.0 && it.vel.length() < 0.3, "it never landed: {:?}", it.pos);
}

#[test]
fn a_wiggle_afterwards_is_as_good_as_an_apology() {
    // Enough to put somebody patient down, and no more than that.
    let mut game = run_at("Sorrel", Surface::Asphalt, 0.0, 0.0, 4.8);
    let tale = watch(&mut game);
    assert!(tale.fell && game.people[0].cross > 5.0 && game.people[0].livid == 0.0);
    // Back off a little, nose to them, and wag.
    let at = game.people[0].at();
    game.place_rover(at + Vec2::new(0.0, -2.5), std::f32::consts::PI);
    for frame in 0..60 * 10 {
        let steer = if (frame / 14) % 2 == 0 { 1.0 } else { -1.0 };
        game.tick(&Controls { steer, ..Default::default() }, 1.0 / 60.0);
        if game.people[0].cross == 0.0 {
            break;
        }
    }
    let p = &game.people[0];
    assert!(p.cross == 0.0 && p.grudge == 0.0 && p.excused > 0.0, "still cross: {}, {}, {}", p.cross, p.grudge, p.excused);
}

/// However they land on it, the pair of them settle: it does not spin or buzz
/// under them, and nobody is flung over again by the rover getting up.
#[test]
fn whoever_lands_on_a_rover_settles_and_gets_off_it_once() {
    let check = |name: &str, surface: Surface, from: f32, pace: f32| {
        let mut game = run_at(name, surface, 0.0, from, pace);
        let (mut was, mut turned, mut falls, mut up_at) = (game.rover.forward().xz(), 0.0f32, 0, 0.0);
        for frame in 0..60 * 12 {
            game.tick(&Controls::default(), 1.0 / 60.0);
            falls += game.events.drain(..).filter(|e| *e == Event::People(Floored(0))).count();
            let now = game.rover.forward().xz();
            // One that has gone over on its side with them is another matter.
            if matches!(game.people[0].doing, Doing::Sprawled(t) if t > 1.2) && game.rover.up().y > 0.7 {
                turned += was.angle_to(now).abs();
            }
            was = now;
            let p = &game.people[0];
            if let (Doing::Sprawled(t), Some(b)) = (p.doing, &p.body) && t > 2.0 && game.rover.up().y > 0.7 {
                let lean = (b.chest() - b.pelvis()).normalize().y;
                assert!(lean > 0.6, "{name} on {surface:?} from {from} at {pace} m/s: folded up {lean:.2} at {t:.1} s");
            }
            if balance::loose(p) {
                up_at = frame as f32 / 60.0;
            } else {
                assert!(game.rover.ang.length() < 10.0, "{name} on {surface:?} from {from} at {pace} m/s: kicked");
            }
        }
        let tale = format!("{name} on {surface:?} from {from} at {pace} m/s: turned {turned:.2}, fell {falls} times, up at {up_at:.1} s");
        assert!(turned < 0.8 && falls <= 1 && up_at < 6.0, "{tale}");
    };
    std::thread::scope(|all| {
        for name in ["Kaede", "Tove", "Yrsa"] {
            for surface in [Surface::Asphalt, Surface::Grass] {
                all.spawn(move || {
                    for from in [0.0, 0.8, 1.57, 2.4, 3.14, 4.7] {
                        for pace in [5.5, 6.9, 9.4] {
                            check(name, surface, from, pace);
                        }
                    }
                });
            }
        }
    });
}

/// A big islander, lying across an upturned rover that weighs far less than
/// they do, used to spin it like a top when all they meant was to lie still.
#[test]
fn somebody_lying_on_an_upturned_rover_does_not_set_it_spinning() {
    let mut game = run_at("Bram", Surface::Asphalt, 0.0, 0.0, 6.5);
    let mut down = 0;
    for tick in 0..60 * 8 {
        let throttle = if (tick / 90) % 2 == 0 { 1.0 } else { -1.0 };
        game.tick(&Controls { throttle, steer: 1.0, ..Default::default() }, 1.0 / 60.0);
        if !matches!(game.people[0].doing, Doing::Sprawled(_)) {
            continue;
        }
        down += 1;
        if down == 1 {
            game.rover.rot = Quat::from_rotation_z(3.1) * game.rover.rot;
        } else if down > 40 {
            let spin = game.rover.ang.length();
            assert!(spin < 20.0, "turning at {spin:.0} rad/s, {tick} ticks in");
        }
    }
    assert!(down > 40, "Bram never went down");
}
