// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Chompy's grapnel out on its cable: what comes, what stays, and what the
//! cable and Chompy himself do on the way.

use std::sync::Arc;
use tango_core::cargo::{Item, ItemKind};
use tango_core::chompy::Task;
use tango_core::game::Game;
use tango_core::glam::{Vec2, Vec3, Vec3Swizzles};
use tango_core::line::End;
use tango_core::rover::Controls;
use tango_core::trailer::Trailer;
use tango_core::world::{Look, Obstacle, Surface, World};

const HERE: Vec2 = Vec2::new(1000.0, 1000.0);
const POST: Vec3 = Vec3::new(0.06, 0.6, 0.06);

fn post(world: &mut World, east: f32, north: f32, half: Vec3) -> Vec3 {
    let (x, z) = (HERE.x + east, HERE.y - north);
    let centre = Vec3::new(x, world.height(x, z) + half.y, z);
    world.add_obstacle(Obstacle { look: Look::Post, centre, half, yaw: 0.0, tint: 0 });
    centre
}

fn on(world: World) -> Game {
    let mut game = Game::in_world(Arc::new(world), HERE, 0.0);
    run(&mut game, 0.0, 1.0);
    game
}

fn run(game: &mut Game, throttle: f32, seconds: f32) {
    for _ in 0..(seconds * 60.0).round() as usize {
        game.tick(&Controls { throttle, ..Default::default() }, 1.0 / 60.0);
    }
}

#[test]
fn a_post_brings_the_rover_to_it_and_no_further() {
    for (east, north) in [(0.0, 10.0), (8.0, 0.0), (0.0, -9.0), (-6.0, 6.0)] {
        let mut world = World::bench(Surface::Asphalt, 0.0, 0.0);
        let at = post(&mut world, east, north, POST);
        let mut game = on(world);
        assert!(game.cast(at));
        let mut least = 1.0f32;
        for _ in 0..60 {
            run(&mut game, 0.0, 0.1);
            least = least.min(game.rover.up().y);
        }
        let left = game.rover.pos.xz().distance(at.xz());
        assert!(least > 0.8, "{east} {north}: leant to {least}");
        assert!(left < 1.3, "{east} {north}: {left} m short, {:?}", game.arm.line);
        assert!(game.rover.vel.length() < 0.3, "{east} {north}: still at {}", game.rover.vel);
        game.uncast();
        run(&mut game, 0.0, 1.0);
        assert!(game.arm.line.is_none() && game.arm.chompy.task == Task::Rest);
    }
}

#[test]
fn paving_and_the_sky_give_it_nothing() {
    let mut game = on(World::bench(Surface::Asphalt, 0.0, 0.0));
    for to in [Vec3::new(0.0, -1.5, -8.0), Vec3::new(0.0, 6.0, -8.0)] {
        assert!(game.cast(game.rover.pos + to));
        run(&mut game, 0.0, 1.5);
        assert!(game.arm.line.is_none() && game.rover.pos.xz().distance(HERE) < 0.05);
    }
}

/// How far up a slope it gets in five seconds with a foot down.
fn climbs(surface: Surface, grade: f32, line: bool) -> f32 {
    let mut game = on(World::bench(surface, 0.0, -grade));
    let from = game.rover.pos;
    for _ in 0..10 {
        if line {
            let to = Vec3::new(0.0, 8.0 * grade - 0.35, -8.0);
            game.cast(game.rover.pos + to);
        }
        run(&mut game, 1.0, 0.5);
    }
    from.z - game.rover.pos.z
}

#[test]
fn it_gets_the_rover_up_what_the_wheels_only_spin_on() {
    for surface in [Surface::Mud, Surface::Snow] {
        let (spun, pulled) = (climbs(surface, 0.4, false), climbs(surface, 0.4, true));
        assert!(spun < 1.0 && pulled > 2.5, "{surface:?}: {spun} m on the wheels, {pulled} m on the line");
    }
}

#[test]
fn it_hoists_the_rover_off_the_ground_and_lets_it_down_again() {
    let mut world = World::bench(Surface::Rock, 0.0, 0.0);
    // Something to hang from, with nothing under it.
    let beam = Vec3::new(HERE.x, 56.0, HERE.y - 1.0);
    world.add_obstacle(Obstacle { look: Look::Vault, centre: beam, half: Vec3::new(2.0, 0.1, 2.0), yaw: 0.0, tint: 0 });
    let mut game = on(world);
    game.cast(beam);
    run(&mut game, 0.0, 7.0);
    let high = game.rover.pos.y - 50.0;
    assert!(high > 3.5, "only {high} m up, {:?}", game.arm.line);
    assert_eq!(game.rover.grounded_wheels(), 0);
    run(&mut game, -1.0, 1.0);
    assert!(game.rover.vel.length() < 4.0, "dropped, not let down: {}", game.rover.vel);
    run(&mut game, -1.0, 4.0);
    let low = game.rover.pos.y - 50.0;
    assert!(low < 0.6, "still {low} m up");
}

#[test]
fn it_swings_the_rover_round_a_post_at_speed() {
    let mut world = World::bench(Surface::Asphalt, 0.0, 0.0);
    let at = post(&mut world, 5.0, 22.0, POST);
    let mut game = on(world);
    while game.rover.pos.z > at.z + 1.5 {
        run(&mut game, 1.0, 0.017);
    }
    let fast = game.rover.vel.length();
    game.cast(at);
    let mut turned = 0.0f32;
    for _ in 0..110 {
        run(&mut game, 1.0, 0.017);
        turned = turned.max(game.rover.vel.x.atan2(-game.rover.vel.z));
    }
    assert!(fast > 6.0 && turned > 1.4, "at {fast} m/s it came round {turned} rad");
    assert!(game.rover.up().y > 0.8, "and went over: {:?}", game.arm.line);
}

#[test]
fn a_loose_thing_comes_aboard_from_any_side() {
    for (kind, east, north) in [(ItemKind::Driftwood, 1.0, 9.0), (ItemKind::HardHat, -4.0, 6.0), (ItemKind::Plank, 5.0, 5.0), (ItemKind::Driftwood, 4.0, -6.0), (ItemKind::Driftwood, -7.0, 0.0), (ItemKind::Ball, -7.0, 3.0), (ItemKind::BushTyres, 3.0, 8.0), (ItemKind::Driftwood, 1.0, -7.0)] {
        let mut game = on(World::bench(Surface::Grass, 0.0, 0.0));
        game.items = vec![Item::on_ground(kind, &game.world, HERE.x + east, HERE.y - north, 0.6)];
        assert!(game.cast(game.items[0].pos));
        run(&mut game, 0.0, 6.0);
        let moved = game.rover.pos.xz().distance(HERE);
        assert!(game.aboard(0), "{kind:?} {east} {north}: {:?} balked {} {:?} at {}", game.arm.chompy.task, game.arm.chompy.balked, game.arm.line, game.items[0].pos - game.rover.pos);
        assert!(moved < 0.4, "{kind:?} pulled the rover {moved} m");
    }
}

#[test]
fn a_lost_trailer_is_hauled_back() {
    for (surface, load) in [(Surface::Grass, 0), (Surface::Asphalt, 0), (Surface::Asphalt, 6), (Surface::Grass, 6)] {
        let mut game = on(World::bench(surface, 0.0, 0.0));
        let trailer = Trailer::parked(&game.world, HERE - Vec2::new(0.0, 9.0), 1.2);
        let at = trailer.body.pos;
        let bed = trailer.body.spec.body_half.y + 0.12;
        game.items = (0..load)
            .map(|k| {
                let mut it = Item::on_ground(ItemKind::Driftwood, &game.world, HERE.x, HERE.y, 0.0);
                it.stand(at + Vec3::new((k % 3) as f32 * 0.13 - 0.13, bed + (k / 3) as f32 * 0.13, 0.0), trailer.body.rot);
                it
            })
            .collect();
        game.trailer = Some(trailer);
        game.cast(at);
        run(&mut game, 0.0, 0.6);
        assert!(matches!(game.on_line(), Some(End::Trailer { .. })), "{:?}", game.arm.line);
        run(&mut game, 0.0, 8.0);
        let left = game.trailer.as_ref().unwrap().body.pos.distance(game.rover.pos);
        let went = game.rover.pos.xz().distance(HERE);
        assert!(left < 3.0 && went < 0.6, "{surface:?} {load}: still {left} m off, and the rover went {went}");
    }
}

#[test]
fn it_lies_round_a_corner_and_pulls_from_there() {
    let mut world = World::bench(Surface::Asphalt, 0.0, 0.0);
    let at = post(&mut world, 0.0, 10.0, POST);
    // A wall whose end the way to it comes to lie across.
    post(&mut world, 2.75, 5.0, Vec3::new(2.5, 1.0, 0.1));
    let mut game = on(world);
    game.cast(at);
    run(&mut game, 0.0, 0.5);
    assert!(game.on_line().is_some());
    // Carried off to one side, as if it had been driven there.
    for _ in 1..=40 {
        game.rover.pos.x += 0.05;
        game.rover.vel = Vec3::ZERO;
        game.arm.line.as_mut().unwrap().paid += 0.05;
        run(&mut game, -1.0, 0.017);
    }
    let bends = game.arm.line.as_ref().unwrap().bends.clone();
    assert!(!bends.is_empty() && bends.iter().all(|b| (b.x - HERE.x - 0.25).abs() < 0.2), "{bends:?}");
    run(&mut game, 0.0, 5.0);
    let up_to_it = HERE.y - game.rover.pos.z;
    assert!(up_to_it > 3.8, "drawn up to the end of the wall, not {up_to_it} m along");
}

#[test]
fn what_is_looked_at_roughly_is_what_is_meant() {
    let mut world = World::bench(Surface::Asphalt, 0.0, 0.0);
    let at = post(&mut world, 0.6, 9.0, POST);
    let game = on(world);
    let from = tango_core::line::head(&game.arm, &game.rover);
    let eye = game.rover.pos + Vec3::new(0.0, 1.0, 2.2);
    let meant = |way: Vec3| game.around().meant((eye, way.normalize()), from);
    let hit = meant(Vec3::new(0.0, -0.19, -1.0)).expect("the post is close enough").0;
    assert!(hit.xz().distance(at.xz()) < 0.15);
    assert!(meant(Vec3::new(1.0, -0.19, -1.0)).is_none(), "nothing there but paving");
}

#[test]
fn he_faces_what_he_spits_at_and_shuts_his_mouth_on_the_cable() {
    for (east, north) in [(0.0, 8.0), (7.0, 0.0), (1.0, -8.0)] {
        let mut world = World::bench(Surface::Asphalt, 0.0, 0.0);
        let at = post(&mut world, east, north, POST);
        let mut game = on(world);
        assert!(game.cast(at));
        let way = |game: &Game| (game.rover.rot.inverse() * (at - game.rover.pos)).normalize();
        let mut waited = 0;
        while game.shown_line().is_none() {
            run(&mut game, 0.0, 0.017);
            waited += 1;
            assert!(waited < 28,"{east} {north}: it never left");
        }
        let d = way(&game);
        let off = d.x.atan2(-d.z) - game.arm.swing;
        assert!(off.sin().atan2(off.cos()).abs() < 0.8, "{east} {north}: spat over his shoulder, {off} rad off");
        assert!(game.arm.gap > 0.03, "{east} {north}: through his teeth");
        run(&mut game, 0.0, 0.7);
        assert!(game.on_line().is_some() && game.arm.gap < 0.02, "{east} {north}: his mouth is {} m open", game.arm.gap);
        let regard = game.arm.regard.angle_between(way(&game));
        assert!(regard < 0.5, "{east} {north}: looking {regard} rad away from what he is hauling on");
    }
}

#[test]
fn it_is_lobbed_over_what_is_in_the_way() {
    let mut world = World::bench(Surface::Asphalt, 0.0, 0.0);
    let at = post(&mut world, 0.0, 10.0, POST);
    // A low wall right across, with only the top of the post to be seen over it.
    let wall = post(&mut world, 0.0, 6.0, Vec3::new(4.0, 0.45, 0.1));
    let mut game = on(world);
    let foot = at - Vec3::Y * 0.3;
    assert!(game.cast(foot));
    run(&mut game, 0.0, 0.8);
    let Some(End::Island { at: bit, .. }) = game.on_line() else { panic!("{:?}", game.arm.line) };
    assert!(bit.xz().distance(at.xz()) < 0.2, "at {bit}");
    // And the cable lies over the wall, not through it.
    run(&mut game, 0.0, 0.5);
    let line = game.arm.line.as_ref().unwrap();
    assert!(line.bends.iter().any(|b| b.y > wall.y + 0.4), "{line:?}");
}
