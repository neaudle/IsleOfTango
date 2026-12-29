// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Chompy fetching, setting down, throwing, and what stops it.

use std::sync::Arc;
use tango_core::cargo::{self, Item, ItemKind};
use tango_core::chompy::{Balk, ROCK, Task, would_balk};
use tango_core::game::Game;
use tango_core::glam::{Quat, Vec2, Vec3, Vec3Swizzles};
use tango_core::rover::Controls;
use tango_core::world::{Look, Obstacle, Surface, World};

const HERE: Vec2 = Vec2::new(1000.0, 1000.0);

/// A flat yard with posts standing round the rover.
fn yard(posts: &[Vec2]) -> Game {
    let mut world = World::bench(Surface::Asphalt, 0.0, 0.0);
    let floor = world.height(HERE.x, HERE.y);
    for p in posts {
        let at = HERE + *p;
        world.add_obstacle(Obstacle { look: Look::Post, centre: Vec3::new(at.x, floor + 0.5, at.y), half: Vec3::new(0.04, 0.5, 0.04), yaw: 0.0, tint: 0 });
    }
    let mut game = Game::in_world(Arc::new(world), HERE, 0.0);
    game.arm.chompy.on = true;
    run(&mut game, 0.0, 1.0);
    game
}

fn run(game: &mut Game, throttle: f32, seconds: f32) {
    for _ in 0..(seconds * 60.0) as usize {
        game.tick(&Controls { throttle, ..Default::default() }, 1.0 / 60.0);
    }
}

fn shoulder(game: &Game) -> Vec3 {
    game.rover.pos + game.rover.rot * game.arm.spec.base
}

/// Lay something on the ground, so far right and ahead of the shoulder.
fn put(game: &mut Game, kind: ItemKind, right: f32, ahead: f32, yaw: f32) -> usize {
    let p = shoulder(game);
    let it = Item::on_ground(kind, &game.world, p.x + right, p.z - ahead, yaw);
    game.items.push(it);
    game.items.len() - 1
}

/// Seconds until it is holding this over the rack.
fn fetch(game: &mut Game, i: usize) -> Option<f32> {
    game.arm.chompy.start(Task::Fetch(i));
    (1..180).find_map(|k| {
        run(game, 0.0, 1.01 / 60.0);
        (game.arm.held.is_some_and(|h| h.item == i) && game.arm.chompy.task == Task::Carry).then_some(k as f32 / 60.0)
    })
}

fn balk(game: &Game, i: usize) -> Option<Balk> {
    would_balk(&game.arm, &game.world, &game.rover, &game.items, i)
}

#[test]
fn a_parcel_anywhere_in_reach_comes_back_in_one_quick_motion() {
    for (right, ahead) in [(0.0, 0.6), (0.7, 0.2), (-0.7, 0.1), (0.6, -0.4), (-0.6, -0.4)] {
        for yaw in [0.0, 0.8] {
            let mut game = yard(&[]);
            let i = put(&mut game, ItemKind::Parcel, right, ahead, yaw);
            assert_eq!(balk(&game, i), None, "{right} {ahead}");
            let took = fetch(&mut game, i);
            assert!(took.is_some_and(|s| s < 1.5), "{right} {ahead} {yaw}: {took:?} {:?}", game.arm.chompy);
            assert!(game.aboard(i) && game.rover.up().y > 0.98);
            let at = cargo::on_rack(&game.rover, game.items[i].half) + Vec3::Y * 0.02;
            game.arm.chompy.start(Task::Lay(at));
            run(&mut game, 0.0, 1.5);
            assert!(game.arm.held.is_none() && game.aboard(i), "{right} {ahead} {yaw}: {:?}", game.arm.chompy);
        }
    }
}

#[test]
fn it_bends_round_a_post_but_not_through_a_fence_or_past_its_reach() {
    let mut open = yard(&[]);
    let from = shoulder(&open).xz() - HERE;
    let mut post = yard(&[from + Vec2::new(0.42, 0.0)]);
    let i = put(&mut post, ItemKind::Cabbage, 0.75, 0.0, 0.0);
    post.arm.chompy.start(Task::Fetch(i));
    let mut bent = 0.0_f32;
    for _ in 0..120 {
        run(&mut post, 0.0, 1.01 / 60.0);
        bent = bent.max(post.arm.bow[0].abs());
    }
    assert!(bent > 0.04 && post.arm.held.is_some_and(|h| h.item == i), "bent {bent} {:?}", post.arm.chompy);

    // A row of posts is a fence.
    let row: Vec<Vec2> = (-6..=6).map(|k| from + Vec2::new(0.45, k as f32 * 0.085)).collect();
    let mut fenced = yard(&row);
    let i = put(&mut fenced, ItemKind::Cabbage, 0.75, 0.0, 0.0);
    assert_eq!(balk(&fenced, i), Some(Balk::Blocked));
    assert_eq!(fetch(&mut fenced, i), None);
    assert!(fenced.arm.chompy.task == Task::Rest && fenced.arm.held.is_none());

    let i = put(&mut open, ItemKind::Parcel, 1.5, 0.0, 0.0);
    let was = open.items[i].pos;
    assert_eq!(balk(&open, i), Some(Balk::Far));
    assert_eq!(fetch(&mut open, i), None);
    assert!(open.items[i].pos.distance(was) < 0.05);
}

#[test]
fn when_a_swung_cabbage_is_let_go_decides_where_it_lands() {
    let mut landed = Vec::new();
    for late in [0.0, 0.06, 0.12, 0.18] {
        let mut game = yard(&[]);
        let i = put(&mut game, ItemKind::Cabbage, 0.6, 0.3, 0.0);
        assert!(fetch(&mut game, i).is_some());
        game.arm.chompy.start(Task::Swing(std::f32::consts::FRAC_PI_2));
        // Part-way up the second rock, once it has turned that way.
        run(&mut game, 0.0, ROCK * 1.5 + late);
        assert_eq!(game.claw_open(), Some(i));
        let from = game.items[i].pos;
        let speed = game.items[i].vel.length();
        let mut top = from.y;
        for _ in 0..60 {
            run(&mut game, 0.0, 1.01 / 60.0);
            top = top.max(game.items[i].pos.y);
        }
        landed.push(((game.items[i].pos - game.rover.pos).x, top - from.y, speed));
        assert!(!game.rover.tipped());
    }
    println!("{landed:?}");
    let far = landed.iter().map(|l| l.0).fold(0.0, f32::max);
    let near = landed.iter().map(|l| l.0).fold(9.0, f32::min);
    assert!(far > 1.4 && far - near > 0.3, "{landed:?}");
}

#[test]
fn either_crane_takes_a_dinner_tin_off_its_shelf() {
    // The full one on the depot's crate, and the empty at the relay.
    for (tin, chompy) in [(0, true), (1, true), (0, false), (1, false)] {
        let mut game = Game::new(42);
        let i = game.tins[tin].item;
        let shelf = game.items[i].pos;
        // Up to the crate from whichever side has the better footing.
        let near = [0.95_f32, 0.85, 0.75].into_iter().flat_map(|far| (0..8).map(move |k| (far, k as f32 * std::f32::consts::FRAC_PI_4)));
        let stood = { near }.any(|(far, heading)| {
            game.place_rover(shelf.xz() - Vec2::new(heading.sin(), -heading.cos()) * far, heading);
            game.arm.chompy.on = chompy;
            run(&mut game, 0.0, 0.6);
            game.tin_waits(i) && game.rover.up().y > 0.95 && balk(&game, i).is_none()
        });
        assert!(stood, "tin {tin} is out of reach from everywhere");
        if chompy {
            assert!(fetch(&mut game, i).is_some(), "tin {tin}: {:?}", game.arm.chompy);
        } else {
            // By hand: up, out over the edge of the crate, then down.
            for step in 0..200 {
                assert!(game.tin_waits(i), "somebody else took tin {tin} at step {step}");
                let at = tango_core::chompy::grip_on(&game.arm, &game.rover, &game.items[i]);
                let (swing, elev, len) = game.arm.solve(&game.rover, at).expect("still in reach");
                game.arm.aim(swing, if step < 145 { 1.15 } else { elev });
                let reach = if step < 45 { 0.0 } else { ((len - game.arm.len) * 25.0).clamp(-1.0, 1.0) };
                game.tick(&Controls { reach, ..Default::default() }, 1.0 / 60.0);
            }
            assert_eq!(game.claw_close(), Some(i), "tin {tin}: grip {} tin {}", game.arm.grip(&game.rover), game.items[i].pos);
            game.arm.aim(game.arm.want_swing, 1.0);
            run(&mut game, 0.0, 1.0);
        }
        assert!(game.arm.held.is_some_and(|h| h.item == i), "tin {tin} was not held");
        assert!(game.items[i].pos.distance(shelf) > 0.1, "tin {tin} was not lifted");
    }
}

#[test]
fn it_takes_one_thing_out_of_a_load_while_the_rover_rolls() {
    let mut game = yard(&[]);
    let deck = cargo::rack_centre(&game.rover);
    for z in [-0.1, 0.13] {
        game.items.push(Item::at(ItemKind::Cabbage, deck + Vec3::new(0.0, 0.12, z), Quat::IDENTITY));
    }
    let (a, b) = (game.items.len() - 2, game.items.len() - 1);
    run(&mut game, 0.2, 1.0);
    assert!(game.aboard(a) && game.aboard(b), "they rolled off by themselves");
    game.arm.chompy.start(Task::Fetch(b));
    run(&mut game, 0.2, 1.6);
    assert_eq!(game.arm.held.map(|h| h.item), Some(b), "{:?}", game.arm.chompy);
    assert!(game.aboard(a));
}
