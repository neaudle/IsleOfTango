// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Running into things. Low ones go under the wheels, tall ones stop the
//! rover without slinging it back, and a loose one goes the way it was hit.

use std::sync::Arc;
use tango_core::cargo::{Item, ItemKind};
use tango_core::game::Game;
use tango_core::glam::{Vec2, Vec3};
use tango_core::rover::Controls;
use tango_core::world::{Look, Obstacle, Surface, World};

const START: Vec2 = Vec2::new(1000.0, 1000.0);
/// How far ahead of the rover's middle the near face of it stands, m.
const AHEAD: f32 = 1.4;

/// What came of one run north at something.
#[derive(Debug, Default)]
struct Run {
    /// The highest the rover's middle got above where it rides, m.
    rose: f32,
    /// The fastest it was sent back the way it came, m/s.
    back: f32,
    /// How far it got, m, and how fast it was going as it got that far.
    made: f32,
    left: f32,
    over: bool,
    /// How high the loose thing went, m, and its best speed up and along, m/s.
    item_rose: f32,
    item_up: f32,
    item_along: f32,
}

fn run(fixed: Option<Obstacle>, loose: Option<(ItemKind, f32, f32)>, speed: f32) -> Run {
    let mut world = World::bench(Surface::Asphalt, 0.0, 0.0);
    let pinned = fixed.is_some();
    if let Some(ob) = fixed {
        world.add_obstacle(ob);
    }
    let world = Arc::new(world);
    let mut game = Game::in_world(world.clone(), START, 0.0);
    game.items.clear();
    if pinned && loose.is_some() {
        game.items.push(heavy(&world));
    } else if let Some((kind, side, yaw)) = loose {
        game.items.push(Item::on_ground(kind, &world, START.x + side, START.y - AHEAD, yaw));
    }
    for _ in 0..40 {
        game.tick(&Controls::default(), 1.0 / 60.0);
    }
    let (level, lay) = (game.rover.pos.y, game.items.first().map(|it| it.pos.y));
    game.rover.vel = Vec3::NEG_Z * speed;
    for w in &mut game.rover.wheels {
        w.spin = speed / game.rover.spec.wheel_radius;
    }
    let mut out = Run::default();
    for _ in 0..90 {
        game.tick(&Controls { throttle: 0.4, ..Default::default() }, 1.0 / 60.0);
        let r = &game.rover;
        out.rose = out.rose.max(r.pos.y - level);
        out.back = out.back.max(r.vel.z);
        out.over |= r.up().y < 0.3;
        if START.y - r.pos.z > out.made {
            (out.made, out.left) = (START.y - r.pos.z, -r.vel.z);
        }
        if let (Some(it), Some(lay)) = (game.items.first(), lay) {
            out.item_rose = out.item_rose.max(it.pos.y - lay);
            out.item_up = out.item_up.max(it.vel.y);
            out.item_along = out.item_along.max(-it.vel.z);
        }
    }
    out
}

/// A squat, heavy box, too tall to get under the bumper.
fn heavy(world: &World) -> Item {
    let mut it = Item::on_ground(ItemKind::StockSprings, world, START.x, START.y - AHEAD, 0.0);
    (it.mass, it.half) = (7.0, Vec3::new(0.08, 0.075, 0.13));
    it.pos.y += 0.015;
    it
}

/// Something `tall` over the ground and straight-sided.
fn slab(tall: f32, half: Vec2, side: f32) -> Option<Obstacle> {
    let high = 0.3;
    Some(Obstacle { look: Look::Workbench, centre: Vec3::new(START.x + side, 50.0 + tall - high, START.y - AHEAD - half.y), half: Vec3::new(half.x, high, half.y), yaw: 0.0, tint: 0 })
}

/// A stone lying as the island's do, a little under half of it in the ground.
fn stone(tall: f32, side: f32) -> Option<Obstacle> {
    let high = tall * 0.69;
    Some(Obstacle { look: Look::Rock, centre: Vec3::new(START.x + side, 50.0 + tall - high, START.y - AHEAD - tall), half: Vec3::new(tall, high, tall), yaw: 0.4, tint: 0 })
}

#[test]
fn a_kerb_is_a_bump() {
    for speed in [2.5, 6.0] {
        for (half, side) in [(Vec2::new(1.5, 0.1), 0.0), (Vec2::new(0.05, 0.05), 0.25)] {
            let r = run(slab(0.04, half, side), None, speed);
            // This much pedal asks for 3.4 m/s, whatever it arrives at.
            assert!(r.made > 2.4 && r.left > speed.min(3.4) * 0.6, "{speed} m/s at a 4 cm kerb: {r:?}");
            assert!(r.rose < 0.09 && !r.over && r.back <= 0.0, "it was thrown by a 4 cm kerb at {speed} m/s: {r:?}");
        }
    }
}

#[test]
fn a_stone_lower_than_the_hubs_can_be_driven_over_at_a_walk() {
    for tall in [0.06, 0.1] {
        for side in [0.25, -0.25] {
            let r = run(stone(tall, side), None, 1.5);
            assert!(r.made > 1.9 && !r.over, "a {tall} m stone under one wheel: {r:?}");
            assert!(r.rose > 0.005 && r.rose < 0.12, "it should feel the stone and no more: {r:?}");
        }
    }
}

#[test]
fn a_wall_stops_it_dead() {
    let r = run(slab(0.8, Vec2::new(1.5, 0.1), 0.0), None, 6.0);
    assert!(r.made < AHEAD, "it went into the wall: {r:?}");
    assert!(r.back < 0.9 && r.rose < 0.06 && !r.over, "it was slung back off the wall: {r:?}");
}

#[test]
fn loose_things_go_the_way_they_are_hit() {
    for kind in [ItemKind::RallyMotor, ItemKind::StockMotor] {
        for (side, yaw) in [(0.0, 0.0), (0.15, 0.6)] {
            let r = run(None, Some((kind, side, yaw)), 6.0);
            assert!(r.item_along > 1.5 && r.item_along > r.item_up * 1.5, "{kind:?} went up, not along: {r:?}");
            assert!(r.item_rose < 0.2, "{kind:?} was launched: {r:?}");
        }
    }
}

#[test]
fn a_heavy_box_pinned_against_a_wall_stops_the_bumper() {
    let mut wall = slab(0.55, Vec2::new(1.5, 0.2), 0.0).unwrap();
    wall.centre.z -= 0.45;
    for speed in [3.0, 6.0] {
        let r = run(Some(wall.clone()), Some((ItemKind::StockSprings, 0.0, 0.0)), speed);
        // Wall at 1.85 m, box 26 cm deep, bumper 32 cm ahead of centre.
        assert!((1.23..1.34).contains(&r.made), "the bumper should stop against the box: {r:?}");
        assert!(r.item_rose < 0.11 && r.back < speed * 0.27, "a pinned box should settle: {r:?}");
    }
}

#[test]
fn back_away_from_a_pinned_load() {
    let mut world = World::bench(Surface::Asphalt, 0.0, 0.0);
    let mut wall = slab(0.55, Vec2::new(1.5, 0.2), 0.0).unwrap();
    wall.centre.z -= 0.45;
    world.add_obstacle(wall);
    let mut game = Game::in_world(Arc::new(world), START, 0.0);
    game.items = vec![heavy(&game.world)];
    let mut drive = |throttle, frames| {
        for _ in 0..frames {
            game.tick(&Controls { throttle, ..Default::default() }, 1.0 / 60.0);
        }
        (START.y - game.rover.pos.z, START.y - game.items[0].pos.z)
    };
    let (stopped, load) = drive(0.4, 240);
    assert!((1.22..1.32).contains(&stopped) && (1.68..1.75).contains(&load), "{stopped} {load}");
    let (away, left) = drive(-0.5, 90);
    assert!(away < stopped - 0.5 && (left - load).abs() < 0.05, "{away} {left}");
}

#[test]
fn a_trapped_umbrella_can_pop_free_without_being_fired_skyward() {
    let mut world = World::bench(Surface::Asphalt, 0.0, 0.0);
    let mut wall = slab(0.6, Vec2::new(1.5, 0.2), 0.0).unwrap();
    let ahead = 12.0;
    wall.centre.z -= ahead + 0.45 - AHEAD;
    world.add_obstacle(wall);
    let world = Arc::new(world);
    for side in [0.0, 0.14] {
        let mut game = Game::in_world(world.clone(), START, 0.0);
        game.items = vec![Item::on_ground(ItemKind::Umbrella, &world, START.x + side, START.y - ahead, 0.0)];
        let lay = game.items[0].pos.y;
        for frame in 0..260 {
            let throttle = if frame < 40 { 0.0 } else { 1.0 };
            game.tick(&Controls { throttle, ..Default::default() }, 1.0 / 60.0);
            let rise = game.items[0].pos.y - lay;
            assert!(rise < 2.0, "the canopy rose {rise} m at offset {side}");
        }
        let made = START.y - game.rover.pos.z;
        assert!(made > 9.5, "it never got to the wall: {made} m, the umbrella at {}", START.y - game.items[0].pos.z);
    }
}

#[test]
fn driving_one_ball_into_another_sends_both_straight_ahead() {
    let world = Arc::new(World::bench(Surface::Asphalt, 0.0, 0.0));
    for reverse in [false, true] {
        let mut game = Game::in_world(world.clone(), START, 0.0);
        game.items = vec![
            Item::on_ground(ItemKind::Ball, &world, START.x, START.y - 12.0, 0.0),
            Item::on_ground(ItemKind::Ball, &world, START.x, START.y - 12.6, 0.45),
        ];
        if reverse { game.items.reverse(); }
        for _ in 0..220 {
            game.tick(&Controls { throttle: 1.0, ..Default::default() }, 1.0 / 60.0);
        }
        for ball in &game.items {
            assert!(START.y - ball.pos.z > 14.0 && (ball.pos.x - START.x).abs() < 0.05, "{:?}", ball.pos);
        }
    }
}
