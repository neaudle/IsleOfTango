// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The land between the settlements: rock you cannot drive through, willows
//! only where there is shelter, signposts that tell the truth, and a hut
//! halfway up the hill that is worth stopping at.

use crate::shared_island as world;
use tango_core::game::events::ExplorationEvent::Signpost;
use tango_core::game::{Event, Game, SIGN_READ};
use tango_core::glam::{Vec2, Vec3, Vec3Swizzles};
use tango_core::island;
use tango_core::island::cover_in;
use tango_core::people::heading_to;
use tango_core::rover::Controls;
use tango_core::world::{Growth, Look, Surface};

fn run(game: &mut Game, input: Controls, seconds: f32) {
    for _ in 0..(seconds * 60.0) as usize {
        game.tick(&input, 1.0 / 60.0);
    }
}

const GO: Controls = Controls { throttle: 1.0, steer: 0.0, handbrake: false, reach: 0.0, wrist: 0.0 };
const IDLE: Controls = Controls { throttle: 0.0, steer: 0.0, handbrake: false, reach: 0.0, wrist: 0.0 };

#[test]
fn a_boulder_stops_the_rover() {
    let world = world();
    // A proper boulder on easy ground, with a clear run at it from the south.
    let rock = world
        .obstacles
        .iter()
        .filter(|o| o.look == Look::Rock && o.half.x.min(o.half.z) > 0.8 && o.half.y > 0.6)
        .find(|o| (0..8).all(|k| world.slope_at(o.centre.x, o.centre.z + k as f32) < 0.2))
        .expect("the island should have a boulder on gentle ground");
    let from = rock.centre.xz() + Vec2::new(0.0, rock.half.x.hypot(rock.half.z) + 3.0);
    let mut game = Game::in_world(world.clone(), from, heading_to(rock.centre.xz() - from));
    run(&mut game, IDLE, 1.0);
    // It may glance off a corner afterwards and drive on round, so what
    // counts is that it met the rock at speed and lost nearly all of it.
    let (mut fastest, mut after) = (0.0f32, f32::MAX);
    for _ in 0..60 * 3 {
        game.tick(&GO, 1.0 / 60.0);
        let v = game.rover.vel.length();
        fastest = fastest.max(v);
        after = if v == fastest { v } else { after.min(v) };
    }
    let q = rock.to_local(Vec3::new(game.rover.pos.x, rock.centre.y, game.rover.pos.z)).abs();
    assert!(q.x > rock.half.x || q.z > rock.half.z, "the rover is inside the rock: {q}");
    assert!(game.rover.pos.z > rock.centre.z - 0.2, "the rover went through the rock");
    assert!(fastest > 2.5 && after < 0.6, "met a boulder at {fastest} m/s and never dropped below {after} m/s");
}

#[test]
fn rock_and_willow_keep_clear_of_roads_and_yards() {
    let world = world();
    // (The two boulders the hot water runs between were there first.)
    let gap = |o: &tango_core::world::Obstacle| o.centre.xz().distance(island::SPRING.gap) < 3.0;
    let wild: Vec<_> = world.obstacles.iter().filter(|o| matches!(o.look, Look::Rock | Look::Willow) && !gap(o)).collect();
    assert!(wild.iter().filter(|o| o.look == Look::Rock).count() > 1500, "the island has lost its rock");
    assert!(wild.iter().filter(|o| o.look == Look::Willow).count() > 300, "the island has lost its willows");
    for o in &wild {
        let at = o.centre.xz();
        assert!(world.off_road(at.x, at.y, 2.5), "{:?} on the road at {at}", o.look);
        assert!(!world.settled(at), "{:?} in the village at {at}", o.look);
        if o.look == Look::Willow {
            assert!(world.habitat(at.x, at.y).lee > 0.35, "a willow out in the wind at {at}");
        }
    }
    // Low growth is everywhere there is turf, and never on a made road.
    let (min, max) = (Vec2::new(2500.0, 1900.0), Vec2::new(3000.0, 2400.0));
    let cover = cover_in(&world, min, max);
    assert!(cover.len() > 5_000);
    // Two halves of a patch hold exactly what the whole does.
    let mid = Vec2::new(2750.0, max.y);
    assert_eq!(cover_in(&world, min, mid).len() + cover_in(&world, Vec2::new(mid.x, min.y), max).len(), cover.len());
    assert!(cover.iter().any(|t| t.kind == Growth::Lupine) && cover.iter().any(|t| t.kind == Growth::Heath));
    // Nor does any of it come up through a floor.
    for o in world.obstacles.iter().filter(|o| o.look == Look::House) {
        let at = o.centre.xz();
        for t in cover_in(&world, at - 8.0, at + 8.0) {
            let p = o.to_local(t.pos).abs();
            assert!(p.x > o.half.x || p.z > o.half.z, "{:?} growing indoors at {}", t.kind, t.pos);
        }
    }
    for t in cover.iter().step_by(7) {
        assert!(world.off_road(t.pos.x, t.pos.z, 0.0), "{:?} growing on a road at {}", t.kind, t.pos);
    }
}

#[test]
fn water_and_wind_say_what_grows_where() {
    let world = world();
    // Bog lies in the low places, and nowhere anybody lives.
    let (mut bogs, mut above) = (0, 0.0);
    for iz in 0..200 {
        for ix in 0..400 {
            let p = Vec2::new(ix as f32 + 0.5, iz as f32 + 0.5) * 20.0;
            if world.ground(p.x, p.y).surface == Surface::Mud {
                bogs += 1;
                above += (0..8).map(|k| p + Vec2::from_angle(k as f32 * 0.785) * 60.0).map(|q| world.landform(q.x, q.y)).sum::<f32>() / 8.0 - world.landform(p.x, p.y);
                assert!(!world.settled(p), "a bog in the village at {p}");
            }
        }
    }
    assert!(bogs > 150, "only {bogs} spots of bog");
    assert!(above / bogs as f32 > 1.0, "the bogs lie {} m below what is round them", above / bogs as f32);
    // Trees stand in company, in the lee, clear of the road and the yards.
    let trees: Vec<_> = world.obstacles.iter().filter(|o| matches!(o.look, Look::Spruce | Look::Alder)).collect();
    assert!((3000..9000).contains(&trees.len()), "{} trees", trees.len());
    let mut alone = 0;
    for o in &trees {
        let at = o.centre.xz();
        assert!(world.off_road(at.x, at.y, 3.0) && !world.settled(at), "a tree in the way at {at}");
        assert!(world.habitat(at.x, at.y).lee > 0.2, "a tree out in the wind at {at}");
        alone += (world.obstacles_near(at.x, at.y).filter(|k| matches!(k.look, Look::Spruce | Look::Alder)).count() < 3) as usize;
    }
    assert!(alone * 5 < trees.len(), "{alone} of {} trees stand alone", trees.len());
}

#[test]
fn a_tree_is_as_solid_as_it_looks_and_no_wider() {
    let world = world();
    // One with a clear run to its south that does not steer you off it.
    let clear = |at: Vec2| {
        (world.landform(at.x + 1.0, at.y) - world.landform(at.x - 1.0, at.y)).abs() < 0.06
            && world.slope_at(at.x, at.y) < 0.1
            && world.obstacles_near(at.x, at.y).filter(|o| o.centre.xz().distance(at) < 1.5).count() == 0
    };
    let tree = world
        .obstacles
        .iter()
        .find(|o| o.look == Look::Spruce && o.half.y > 3.0 && (3..14).all(|k| clear(o.centre.xz() + Vec2::new(0.0, k as f32 * 0.5))))
        .expect("a big spruce on easy ground");
    let at = tree.centre.xz();
    let drive = |side: f32| {
        let mut game = Game::in_world(world.clone(), at + Vec2::new(side, 2.2), 0.0);
        run(&mut game, IDLE, 1.0);
        // The hardest it was stopped in any tenth of a second.
        let mut jolt = 0.0f32;
        for _ in 0..25 {
            let before = game.rover.vel.length();
            run(&mut game, GO, 0.1);
            jolt = jolt.max(before - game.rover.vel.length());
        }
        // How far ahead the trunk is along the rover's own nose, for it may
        // have swung round against the bark.
        let nose = (game.rover.rot * Vec3::NEG_Z).xz().normalize();
        (jolt, (at - game.rover.pos.xz()).dot(nose))
    };
    // The nose stops at the bark. A slim thing between the corners of the
    // tub used to be let in as far as the middle of the belly.
    let (jolt, past) = drive(0.0);
    assert!(jolt > 1.0 && past > 0.3 + tree.half.z, "a trunk in the bonnet: {jolt} {past}, trunk {} at {at}", tree.half.z);
    let (jolt, past) = drive(1.0);
    assert!(jolt < 1.0 && past < -0.5, "the boughs stopped the rover: {jolt} {past}");
}

#[test]
fn signposts_point_down_the_road_they_name() {
    let world = world();
    assert!(world.signs.len() >= 5);
    for sign in &world.signs {
        assert!(!sign.fingers.is_empty(), "a bare post at {}", sign.pos);
        assert!(world.off_road(sign.pos.x, sign.pos.y, 0.8), "a signpost in the road at {}", sign.pos);
        for f in &sign.fingers {
            // Follow the board for 40 m along the real route and see that
            // it was pointing that way, and that the distance is the road's.
            let route = world.route(sign.pos, world.places[f.place].pos);
            let length: f32 = route.windows(2).map(|w| w[0].distance(w[1])).sum();
            assert!((length - f.metres).abs() < 1.0);
            let mut gone = 0.0;
            let ahead = route.windows(2).find(|w| {
                gone += w[0].distance(w[1]);
                gone > 40.0
            });
            let ahead = ahead.map_or(*route.last().unwrap(), |w| w[1]);
            let pointing = Vec2::new(f.heading.sin(), -f.heading.cos());
            assert!(pointing.dot((ahead - sign.pos).normalize()) > 0.95, "the {} board at {} points the wrong way", world.places[f.place].name, sign.pos);
        }
    }
}

#[test]
fn reading_a_signpost_is_remembered() {
    let world = world();
    let sign = &world.signs[1];
    let hut = world.place_named(island::HUT).unwrap();
    assert!(sign.fingers.iter().any(|f| f.place == hut), "the post at the foot of the Saddle Road should name the hut");
    let mut game = Game::in_world(world.clone(), island::START, island::START_HEADING);
    run(&mut game, IDLE, 2.0);
    assert!(!game.heard[hut], "nobody has told the rover about the hut yet");
    // Stop on the road beside the post.
    let road = world.route(sign.pos, world.places[hut].pos)[0];
    assert!(road.distance(sign.pos) < SIGN_READ, "the post stands {} m from its road", road.distance(sign.pos));
    game.rover = tango_core::rover::Rover::parked(game.rover.spec.clone(), &world, road, 0.0);
    game.events.clear();
    run(&mut game, IDLE, 2.5);
    assert!(game.events.contains(&Event::Exploration(Signpost(1))), "{:?}", game.events);
    assert!(sign.fingers.iter().all(|f| game.heard[f.place]));
    assert!(game.found[hut].is_none(), "hearing of a place is not having been there");
    // Standing there longer says nothing new.
    game.events.clear();
    run(&mut game, IDLE, 2.5);
    assert!(!game.events.iter().any(|e| matches!(e, Event::Exploration(Signpost(_)))));
    let saved = game.save();
    let mut again = Game::in_world(world.clone(), island::START, island::START_HEADING);
    again.load(&saved).unwrap();
    assert!(again.heard[hut]);
}

#[test]
fn the_hut_yard_is_level_and_its_post_charges() {
    let world = world();
    let hut = world.place_named(island::HUT).unwrap();
    let place = &world.places[hut];
    assert!(place.charger);
    let shed = world.obstacles.iter().find(|o| o.look == Look::Hut).expect("a hut");
    assert!(shed.centre.xz().distance(place.pos) < 14.0);
    // Somewhere flat to stop, on a hill that has none.
    let door = shed.centre.xz() + shed.dir_to_world(Vec3::Z).xz() * (shed.half.z + 3.0);
    let fall = (world.height(door.x, door.y) - world.height(place.pos.x, place.pos.y)).abs();
    assert!(fall < 0.35, "the hut yard falls {fall} m between the door and the middle");
    let mut game = Game::in_world(world.clone(), place.pos, 0.0);
    game.rover.battery_wh = game.rover.spec.battery_wh * 0.4;
    run(&mut game, IDLE, 4.0);
    assert!(game.found[hut].is_some());
    assert!(game.charging, "parked in the hut yard and not charging");
    let before = game.rover.battery_wh;
    run(&mut game, IDLE, 4.0);
    assert!(game.rover.battery_wh > before);

    // Park on the side of the cabinet facing away from the yard.
    let post = world.obstacles.iter().find(|o| o.look == Look::Charger && o.centre.xz().distance(place.pos) < 15.0).unwrap().centre.xz();
    let outside = post + (post - place.pos).normalize();
    game.place_rover(outside, heading_to(post - outside));
    let before = game.rover.battery_wh;
    run(&mut game, IDLE, 2.0);
    assert!(game.charging_from(post));
    assert!(!game.charging_from(island::JETTY_CRADLE));
    assert!(game.rover.battery_wh > before);
}
