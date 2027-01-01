// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The residents, lived alongside as a rover would: what
//! happens when the rover gets in their way or ends up on its side.

use crate::shared_island as island;
use tango_core::game::Game;
use tango_core::glam::{Quat, Vec2, Vec3, Vec3Swizzles};
use tango_core::island;
use tango_core::people::{self, Act, Doing, Spot};
use tango_core::rover::Controls;
use tango_core::world::Look;

/// Midday, with Maro out in the depot yard.
fn game_at(at: Vec2, heading: f32) -> Game {
    let mut game = Game::in_world(island(), at, heading);
    let maro = who(&game, "Maro");
    game.people[maro].drawn = Some(Spot { at: Vec2::new(2589.3, 2377.4), face: 0.0, act: Act::Stand });
    people::settle(&mut game.people, &game.world);
    game
}

fn run(game: &mut Game, input: Controls, seconds: f32) {
    for _ in 0..(seconds * 60.0) as usize {
        game.tick(&input, 1.0 / 60.0);
    }
}

fn who(game: &Game, name: &str) -> usize {
    game.people.iter().position(|p| p.name == name).unwrap()
}

#[test]
fn nobody_out_for_a_reason_of_their_own_walks_through_anything() {
    // From when the first of them go out for a ball or a fish, with the
    // rover parked far away, on dry ground and outside every wall.
    let mut game = Game::in_world(crate::shared_island(), Vec2::new(2300.0, 2500.0), 0.0);
    game.force_sky(Some(tango_core::weather::Sky::FAIR));
    game.clock = 8.5 * 3600.0;
    // Exercise both teams' walks. The far ball normally needs bringing back first.
    let ball = island::tagged(&game.items, "hagg-end-ball").unwrap();
    let at = island::moor::GREEN;
    let centre = at.extend(game.world.height(at.x, at.y) + game.items[ball].half.y).xzy();
    game.items[ball].stand(centre, Quat::IDENTITY);
    game.gather();
    assert!(game.people.iter().all(|p| p.doing == Doing::Indoors), "everyone is at home before there is anything to go out for");
    let mut played = vec![false; game.people.len()];
    let dt = 1.0 / 20.0;
    // Seconds anybody was well inside a neighbour.
    let mut merged = 0.0;
    while game.clock < 13.0 * 3600.0 {
        game.tick(&Default::default(), dt);
        for (i, p) in game.people.iter().enumerate() {
            played[i] |= p.doing == Doing::Football;
            if !p.outdoors() {
                continue;
            }
            let inside = |q: &&people::Resident| q.outdoors() && p.pos.distance(q.pos) < 0.45 * (p.girth() + q.girth());
            merged += dt * game.people[i + 1..].iter().filter(inside).count() as f32;
            assert!(game.world.ground(p.pos.x, p.pos.z).water.is_none(), "{} walked into the water at {}", p.name, p.at());
            for ob in game.world.obstacles_near(p.pos.x, p.pos.z) {
                // A porch is under them when they come out, and the lowest of
                // its steps can be stepped onto from beside them. So can the
                // whole of one too low to have rails.
                let open = || game.world.plots.all.iter().min_by(|a, b| a.centre.distance(p.at()).total_cmp(&b.centre.distance(p.at()))).is_some_and(|plot| !plot.railed());
                if ob.look == Look::Porch && (ob.centre.y + ob.half.y < p.pos.y + 0.2 || open()) {
                    continue;
                }
                // The rim of the bath is what they sit on, and so is a bench.
                if p.crouch > 0.0 && matches!((p.act(), ob.look), (Some(Act::Soak), Look::Kerb) | (Some(Act::Bench), Look::Bench)) {
                    continue;
                }
                let q = ob.to_local(Vec3::new(p.pos.x, ob.centre.y, p.pos.z)).abs();
                assert!(q.x > ob.half.x + 0.05 || q.z > ob.half.z + 0.05, "{} is inside a {:?} at {}", p.name, ob.look, p.at());
            }
        }
    }
    assert!(merged < 1.0, "neighbours were inside one another for {merged} s");
    let went = played.iter().filter(|p| **p).count();
    assert!(went >= 4, "{went} went out to the ball");
}

#[test]
fn an_islander_stops_a_rover_and_is_none_the_worse() {
    let mut game = game_at(island::START, 0.0);
    // Nothing for him to be getting on with but the yard.
    game.works.clear();
    game.siding.gaps.clear();
    let maro = who(&game, "Maro");
    let stood = game.people[maro].at();
    // Straight at him from six metres, flat out.
    let from = stood + Vec2::new(-6.0, 0.0);
    game.place_rover(from, std::f32::consts::FRAC_PI_2);
    game.rover.vel = Vec3::new(5.0, 0.0, 0.0);
    let mut closest = f32::MAX;
    for _ in 0..60 * 4 {
        game.tick(&Controls { throttle: 1.0, ..Default::default() }, 1.0 / 60.0);
        closest = closest.min(game.rover.pos.xz().distance(game.people[maro].at()));
    }
    assert!(closest > 0.2, "the rover went through him ({closest:.2} m)");
    let p = &game.people[maro];
    assert!(p.outdoors() && p.at().distance(stood) < 4.0, "he was carried off to {}", p.at());
    assert!(p.pos.is_finite() && game.rover.pos.is_finite());
}

#[test]
fn a_rover_parked_across_the_path_is_walked_round() {
    let mut game = game_at(island::START, 0.0);
    let maro = who(&game, "Maro");
    // On his way home, with it stood square across the way.
    let from = game.people[maro].at();
    game.people[maro].drawn = None;
    let way = (game.people[maro].door - from).normalize();
    game.place_rover(from + way * 3.0, people::heading_to(way.perp()));
    run(&mut game, Controls::default(), 0.5);
    let was = game.rover.pos;
    run(&mut game, Controls::default(), 45.0);
    let p = &game.people[maro];
    assert!(!p.outdoors() || (p.at() - from).dot(way) > 6.0, "he got no further than {}", p.at());
    let moved = game.rover.pos.distance(was);
    assert!(moved < 0.15, "he pushed it {moved} m along in front of him");
}

#[test]
fn a_neighbour_tips_a_fallen_rover_back_onto_its_wheels() {
    let mut game = game_at(island::START, 0.0);
    // Nothing for him to be getting on with but the yard.
    game.works.clear();
    game.siding.gaps.clear();
    let maro = who(&game, "Maro");
    let at = game.people[maro].at() + Vec2::new(-5.0, 1.0);
    game.place_rover(at, 0.0);
    // On its side.
    game.rover.rot = Quat::from_rotation_z(1.5) * game.rover.rot;
    game.rover.pos.y += 0.1;
    run(&mut game, Controls::default(), 1.0);
    assert!(game.rover.tipped());
    run(&mut game, Controls::default(), 18.0);
    assert!(!game.rover.tipped() && game.rover.grounded_wheels() >= 3);
    // And then he goes back to what he was doing.
    run(&mut game, Controls::default(), 12.0);
    assert!(matches!(game.people[maro].doing, Doing::At(_) | Doing::Walking), "{:?}", game.people[maro].doing);
}
