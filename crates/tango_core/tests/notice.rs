// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! People get out of the way of a rover they could have seen or heard, on
//! their own feet, and are taken by surprise by one they could not.

use std::sync::{Arc, OnceLock};
use tango_core::game::Game;
use tango_core::glam::{Vec2, Vec3, Vec3Swizzles};
use tango_core::island;
use tango_core::people::{Act, Doing, Resident, Spot, balance, heading_to};
use tango_core::rover::Controls;
use tango_core::world::{Look, Obstacle, Surface, World};

const HERE: Vec2 = Vec2::new(1000.0, 1000.0);
/// Flat out ahead of whoever is stood facing north, and behind them.
const AHEAD: Vec2 = Vec2::new(0.0, -1.0);
const BEHIND: Vec2 = Vec2::new(0.0, 1.0);

fn everybody() -> &'static [Resident] {
    static ALL: OnceLock<Vec<Resident>> = OnceLock::new();
    ALL.get_or_init(|| island::people(&crate::shared_island()))
}

/// Somebody at their work facing north, and the rover `off` from them with
/// its nose to them, rolling at `pace`.
fn meet_on(world: World, name: &str, act: Act, off: Vec2, pace: f32) -> Game {
    let mut p = everybody().iter().find(|p| p.name == name).unwrap().clone();
    let mut game = Game::in_world(Arc::new(world), HERE + off, heading_to(-off));
    p.door = HERE + Vec2::new(40.0, 0.0);
    p.drawn = Some(Spot { at: HERE, face: 0.0, act });
    p.pos = Vec3::new(HERE.x, game.world.height(HERE.x, HERE.y), HERE.y);
    p.heading = 0.0;
    p.doing = Doing::Walking;
    game.people.push(p);
    game.rover.vel = game.rover.forward() * pace;
    for w in &mut game.rover.wheels {
        w.spin = pace / game.rover.spec.wheel_radius();
    }
    game
}

fn meet(name: &str, off: Vec2, pace: f32) -> Game {
    meet_on(World::bench(Surface::Asphalt, 0.0, 0.0), name, Act::Stand, off, pace)
}

#[derive(Debug, Default)]
struct Tale {
    /// Off to one side before it touched them, and how far they went.
    stepped: bool,
    steps: u32,
    moved: f32,
    fell: bool,
    /// The most a foot with weight on it slid between two frames, m.
    slid: f32,
    /// How near the rover was when they first looked at it, m.
    looked: Option<f32>,
}

fn watch(game: &mut Game, input: Controls, seconds: f32) -> Tale {
    let mut tale = Tale::default();
    let mut feet: Option<[Vec3; 2]> = None;
    for _ in 0..(seconds * 60.0) as usize {
        game.tick(&input, 1.0 / 60.0);
        let p = &game.people[0];
        let far = p.at().distance(game.rover.pos.xz());
        if p.gaze.is_some() && tale.looked.is_none() {
            tale.looked = Some(far);
        }
        tale.moved = tale.moved.max(p.at().distance(HERE));
        tale.fell |= matches!(p.doing, Doing::Sprawled(_));
        let now = p.body.as_ref().map(|b| b.feet());
        if let (Some(was), Some(now), Some(body)) = (feet, now, &p.body) {
            tale.stepped = true;
            tale.steps = tale.steps.max(body.steps());
            let down = |v: Vec3| v.y - game.world.height(v.x, v.z) < 0.005;
            for (was, now) in was.into_iter().zip(now).filter(|(was, now)| down(*was) && down(*now)) {
                tale.slid = tale.slid.max(was.xz().distance(now.xz()));
            }
        }
        feet = now;
    }
    tale
}

const IDLE: Controls = Controls { throttle: 0.0, steer: 0.0, handbrake: false, jets: false };

#[test]
fn they_step_out_of_the_way_of_one_they_can_see_coming_with_their_feet_on_the_ground() {
    for name in ["Maro", "Kaede", "Tove", "Bram"] {
        for throttle in [0.4, 0.8] {
            let mut game = meet(name, AHEAD * 9.0, 2.5);
            let tale = watch(&mut game, Controls { throttle, ..IDLE }, 5.0);
            assert!(tale.stepped && !tale.fell, "{name} at {throttle}: {tale:?}");
            assert!(tale.steps >= 1 && tale.moved > 0.35 && tale.moved < 1.6, "{name} at {throttle}: {tale:?}");
            assert!(tale.slid < 0.02, "{name} at {throttle} slid along on a planted foot: {tale:?}");
            // And back to what they were doing once it has gone by.
            watch(&mut game, IDLE, 6.0);
            let p = &game.people[0];
            assert!(!balance::loose(p) && p.at().distance(HERE) < 0.5, "{name} is {:?} at {}", p.doing, p.at());
        }
    }
}

#[test]
fn nobody_has_eyes_in_the_back_of_their_head() {
    // Parked behind him with nothing running, it might as well not be there.
    let mut game = meet("Maro", BEHIND * 5.0, 0.0);
    let tale = watch(&mut game, IDLE, 6.0);
    assert!(tale.looked.is_none() && !game.people[0].noticed(), "{tale:?}");
    // In front of him it is seen at once.
    let mut game = meet("Maro", AHEAD * 5.0, 0.0);
    let tale = watch(&mut game, IDLE, 1.0);
    assert!(tale.looked.is_some(), "{tale:?}");
    // Rolled up on from behind with the motor off, he has no warning worth having.
    let ahead = watch(&mut meet("Maro", AHEAD * 6.0, 3.6), IDLE, 4.0);
    let behind = watch(&mut meet("Maro", BEHIND * 6.0, 3.6), IDLE, 4.0);
    assert!(ahead.looked.unwrap() > 5.0 && behind.looked.is_none_or(|far| far < 3.2), "ahead {ahead:?}, behind {behind:?}");
    // Flat out, the motor gives it away in time.
    let loud = watch(&mut meet("Maro", BEHIND * 9.0, 4.0), Controls { throttle: 1.0, ..IDLE }, 3.0);
    assert!(loud.looked.unwrap() > 3.5 && loud.stepped && !loud.fell, "{loud:?}");
}

#[test]
fn a_wall_between_them_hides_it() {
    let mut world = World::bench(Surface::Asphalt, 0.0, 0.0);
    let at = HERE + AHEAD * 3.0;
    let floor = world.height(at.x, at.y);
    world.add_obstacle(Obstacle { look: Look::House, centre: Vec3::new(at.x, floor + 1.5, at.y), half: Vec3::new(4.0, 1.5, 0.3), yaw: 0.0, tint: 0 });
    let mut game = meet_on(world, "Maro", Act::Stand, AHEAD * 7.0, 0.0);
    let tale = watch(&mut game, IDLE, 4.0);
    assert!(tale.looked.is_none(), "{tale:?}");
}

#[test]
fn crept_up_against_they_give_ground_a_step_at_a_time() {
    let mut game = meet("Maro", BEHIND * 1.1, 0.5);
    let tale = watch(&mut game, Controls { throttle: 0.06, ..IDLE }, 5.0);
    assert!(tale.steps >= 1 && tale.moved > 0.1 && !tale.fell, "{tale:?}");
    assert!(tale.slid < 0.05, "{tale:?}");
    assert!(game.people[0].at().distance(game.rover.pos.xz()) > 0.35, "it went through him");
}

#[test]
fn at_walking_speed_they_make_room_and_go_on_with_their_day() {
    // At work, coming the other way, and crossing our path.
    for goal in [Vec2::ZERO, AHEAD * 7.0, Vec2::X * 7.0] {
        for speed in [0.65, 1.5, 2.25] {
            let mut game = meet("Maro", AHEAD * 4.0, speed);
            game.people[0].drawn.as_mut().unwrap().at += goal;
            if goal.x > 0.0 {
                game.people[0].pos.x -= 3.0;
                game.people[0].heading = heading_to(goal);
            }
            let mut nearest = f32::MAX;
            for _ in 0..60 * 12 {
                // Feather the pedal to hold a steady speed.
                let throttle = ((speed - game.rover.vel.z) * 0.6 + 0.04).clamp(0.0, 0.5);
                game.tick(&Controls { throttle, ..IDLE }, 1.0 / 60.0);
                let p = &game.people[0];
                let gap = p.at().distance(game.rover.pos.xz());
                nearest = nearest.min(gap);
                assert!(!balance::loose(p), "towards {goal} at {speed}: {:?}", p.doing);
                if goal.y < 0.0 && gap < 0.9 {
                    assert!(p.speed > 0.5, "stopped head-on at {speed}");
                }
            }
            assert!(nearest > 0.63 && game.rover.pos.z > HERE.y + 2.0, "towards {goal} at {speed}: {nearest}");
            let p = &game.people[0];
            assert!(p.at().distance(HERE + goal) < 0.2 && p.doing == Doing::At(Act::Stand), "{goal} at {speed}: {p:?}");
        }
    }
}

#[test]
fn passing_close_but_clear_does_not_interrupt_work() {
    let mut game = meet("Maro", AHEAD * 3.0, 1.5);
    game.rover.pos.x += 0.84;
    let tale = watch(&mut game, Controls { throttle: 0.04, ..IDLE }, 4.0);
    assert!(game.rover.pos.z > HERE.y && tale.looked.is_some());
    assert!(!tale.stepped && tale.moved < 0.02, "{tale:?}");
}
