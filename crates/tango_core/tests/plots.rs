// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The ground houses stand on (`world/plots.rs`) and the houses on it
//! (`homes.rs`), on more islands than the one everybody plays.

use std::sync::OnceLock;
use tango_core::glam::{Vec2, Vec3, Vec3Swizzles};
use tango_core::homes::{Home, Roof};
use tango_core::people::heading_to;
use tango_core::rover::Controls;
use tango_core::world::plots::{Plot, CLIMB, LANDING, STEPS};
use tango_core::world::{Look, Surface, World};

fn islands() -> &'static [World] {
    static ALL: OnceLock<Vec<World>> = OnceLock::new();
    ALL.get_or_init(|| [42, 7, 1234].map(World::new).into())
}

#[test]
fn every_front_door_can_be_walked_up_to() {
    for world in islands() {
        assert!(world.plots.all.len() > 20, "only {} houses", world.plots.all.len());
        for plot in &world.plots.all {
            let at = |x: f32, z: f32| plot.out(Vec2::new(x, plot.half.y + z));
            let height = |p: Vec2| world.height(p.x, p.y);
            assert!(plot.rise() < CLIMB + 0.01, "a door {} m up at {}", plot.rise(), plot.centre);
            // Down the middle of the landing and the steps, and off the end.
            let mut last = height(at(0.0, 0.3));
            assert!((last - plot.floor).abs() < 0.02, "the landing is at {last} and the floor at {}", plot.floor);
            let mut z = 0.3;
            while z < LANDING + plot.run + 0.6 {
                z += 0.1;
                let h = height(at(0.0, z));
                assert!((h - last).abs() < 0.26, "a drop of {} m, {z} m out from {}", last - h, plot.centre);
                last = h;
            }
            // Nobody's floor is under the hill.
            for (x, z) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0), (0.0, -1.0), (1.0, 0.0), (-1.0, 0.0)] {
                let p = plot.out(plot.half * Vec2::new(x, z) * 1.02);
                assert!(world.land_height(p.x, p.y) < plot.floor + 0.02, "earth over the floor at {p}");
            }
        }
    }
}

#[test]
fn a_path_is_worn_from_every_door_to_the_road() {
    for world in islands() {
        let near_road = |p: Vec2| world.roads.iter().any(|r| r.pts.iter().any(|q| q.xz().distance(p) < r.half_width + 6.0));
        for plot in &world.plots.all {
            let gate = plot.gate();
            let Some(way) = world.plots.paths.iter().find(|w| w[0].distance(gate) < 0.1) else {
                // The steps of some come straight down onto the road.
                let paved = [Surface::Asphalt, Surface::Gravel].contains(&world.ground(gate.x, gate.y).surface);
                assert!(paved, "no path from {gate}");
                continue;
            };
            let end = way[way.len() - 1];
            let joins = world.plots.paths.iter().any(|o| o[0] != way[0] && o.windows(2).any(|l| (0..=10).any(|k| l[0].lerp(l[1], k as f32 / 10.0).distance(end) < 1.5)));
            assert!(near_road(end) || joins, "the path from {gate} peters out at {end}");
            for leg in way.windows(2) {
                let mid = (leg[0] + leg[1]) * 0.5;
                assert!(world.ground(mid.x, mid.y).water.is_none(), "the path from {gate} goes through water at {mid}");
                assert!(!world.plots.rail_between(leg[0], leg[1]), "the path from {gate} goes over a rail at {mid}");
            }
        }
    }
}

#[test]
fn a_porch_is_open_at_its_steps_and_railed_everywhere_else() {
    let mut railed = 0;
    for world in islands() {
        for plot in world.plots.all.iter().filter(|p| p.railed()) {
            railed += 1;
            let at = |x: f32, z: f32| plot.out(Vec2::new(x, plot.half.y + z));
            let over = |a: Vec2, b: Vec2| world.plots.rail_between(a, b);
            let foot = LANDING + plot.run;
            for side in [-1.0, 1.0] {
                assert!(over(at(side * (plot.wide - 0.2), 0.8), at(side * (plot.wide + 0.2), 0.8)), "off the side of the landing");
                assert!(over(at(side * (STEPS - 0.2), LANDING + 0.1), at(side * (STEPS + 0.2), LANDING + 0.1)), "off the side of the steps");
                // Against it, on either side, is moved back the way they came.
                for (x, out) in [(plot.wide + 0.1, 1.0), (plot.wide - 0.1, -1.0)] {
                    let p = at(side * x, 0.6);
                    let q = plot.local(p + world.plots.aside(p, 0.25).expect("held off the rail"));
                    assert!((q.x.abs() - x) * out > 0.0, "pushed through the rail from {x} to {}", q.x.abs());
                }
            }
            let mut z = 0.5;
            while z < foot + 0.5 {
                assert!(!over(at(0.0, z), at(0.0, z + 0.3)) && !world.plots.railing(at(0.0, z), 0.5), "a rail across the steps {z} m out");
                z += 0.3;
            }
        }
    }
    assert!(railed > 5, "only {railed} porches to look at");
}

/// Up a low flight and in front of the door, on its wheels.
#[test]
fn a_rover_can_be_driven_up_to_a_low_front_door() {
    let world = &islands()[0];
    // Off a street, that is. A house on the steps between is for feet.
    let level = |p: &Plot| [-1.0, 1.0].iter().all(|side| {
        let at = p.out(Vec2::new(side * 1.5, p.half.y + LANDING + p.run + 2.0));
        (world.height(at.x, at.y) - p.foot).abs() < 0.25
    });
    let low = world.plots.all.iter().filter(|p| p.railed() && p.run > p.rise() * 1.8 && level(p)).min_by(|a, b| a.rise().total_cmp(&b.rise())).expect("a low porch");
    let mut game = crate::new_game();
    // Whoever lives there would be stood on the step.
    (game.people, game.tasks) = (Vec::new(), Vec::new());
    let out = low.out(Vec2::Y) - low.centre;
    game.place_rover(low.out(Vec2::new(0.0, low.half.y + LANDING + low.run + 1.2)), heading_to(-out));
    for i in 0..60 * 6 {
        game.tick(&Controls { throttle: if i < 60 { 0.0 } else { 1.0 }, ..Default::default() }, 1.0 / 60.0);
    }
    let q = low.local(game.rover.pos.xz());
    assert!(q.x.abs() < STEPS && (0.0..LANDING).contains(&(q.y - low.half.y)), "it got to {q} at {}, which is {} m up", low.name, low.rise());
    assert!((game.rover.rot * Vec3::Y).y > 0.95 && game.rover.pos.y > low.floor, "not up on the boards");
}

#[test]
fn a_rover_does_not_go_in_under_a_porch_from_the_side() {
    let world = &islands()[0];
    let tall = world.plots.all.iter().max_by(|a, b| a.rise().total_cmp(&b.rise())).expect("a porch");
    for side in [-1.0, 1.0] {
        let mut game = crate::new_game();
        let from = tall.out(Vec2::new(side * (tall.wide + 2.5), tall.half.y + 0.75));
        game.place_rover(from, heading_to(tall.out(Vec2::new(0.0, tall.half.y + 0.75)) - from));
        for i in 0..60 * 5 {
            game.tick(&Controls { throttle: if i < 60 { 0.0 } else { 1.0 }, ..Default::default() }, 1.0 / 60.0);
            let q = tall.local(game.rover.pos.xz());
            let under = q.x.abs() < tall.wide - 0.05 && (0.0..LANDING).contains(&(q.y - tall.half.y)) && game.rover.pos.y < tall.floor - 0.1;
            assert!(!under, "it went in under the boards at {q}");
        }
    }
}

#[test]
fn the_two_villages_do_not_look_alike() {
    for world in islands() {
        let roofs = |east: bool| {
            let of: Vec<Roof> = world.obstacles.iter().filter(|o| o.look == Look::House && (o.centre.x > 5000.0) == east).map(|o| Home::of(world, o).roof).collect();
            [Roof::Gable, Roof::Long, Roof::Saltbox, Roof::Hipped, Roof::Round].map(|r| of.iter().filter(|&&o| o == r).count() as f32 / of.len().max(1) as f32)
        };
        let (west, east) = (roofs(false), roofs(true));
        for of in [west, east] {
            assert!(of.iter().filter(|&&n| n > 0.0).count() >= 3 && of.iter().all(|&n| n < 0.75), "one sort of roof has the whole village: {of:?}");
        }
        assert!(west.iter().zip(&east).map(|(a, b)| (a - b).abs()).sum::<f32>() > 0.3, "{west:?} and {east:?}");
    }
}
