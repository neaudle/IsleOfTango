// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The Kettle: a crater to climb to, and the Lid that sits in the mouth of it
//! until somebody gives it a nudge.

use tango_core::game::Game;
use tango_core::glam::{Vec2, Vec3, Vec3Swizzles};
use tango_core::island::{self, kettle};
use tango_core::kit;
use tango_core::ledger::Deed;
use tango_core::rover::Controls;
use tango_core::weather::Sky;

const IDLE: Controls = Controls { throttle: 0.0, steer: 0.0, handbrake: false, reach: 0.0, wrist: 0.0 };

fn lid(game: &Game) -> usize {
    island::tagged(&game.items, "kettle-lid").expect("the Lid")
}

#[test]
fn the_lid_is_seen_from_the_village() {
    let game = crate::new_game();
    let top = game.items[lid(&game)].pos + Vec3::Y * 0.6;
    let world = &game.world;
    let seen = |from: Vec2| {
        let eye = Vec3::new(from.x, world.height(from.x, from.y) + 1.2, from.y);
        (1..400).map(|k| eye.lerp(top, k as f32 / 400.0)).filter(|p| p.xz().distance(top.xz()) > 3.0).find(|p| world.height(p.x, p.z) > p.y)
    };
    for from in [island::START, Vec2::new(2640.0, 2500.0), Vec2::new(2700.0, 2430.0)] {
        assert_eq!(seen(from), None, "the hill hides {top} from {from}");
    }
}

#[test]
fn a_nudge_sends_the_lid_down_the_mountain_and_people_talk() {
    let mut game = crate::all_wheels(crate::new_game());
    game.force_sky(Some(Sky::FAIR));
    let i = lid(&game);
    let seat = game.items[i].pos;
    // In from the lip, on the level, facing the drop.
    let from = kettle::LID + Vec2::new(-4.4, -3.3);
    let way = kettle::LID - from;
    game.place_rover(from, way.x.atan2(-way.y));
    for _ in 0..60 * 6 {
        game.tick(&IDLE, 1.0 / 60.0);
    }
    assert!(game.items[i].pos.distance(seat) < 0.3, "it would not stay put: {}", game.items[i].pos);
    let (mut fast, mut t) = (0.0f32, 0.0);
    while !game.lid.down && t < 240.0 {
        let push = Controls { throttle: if t < 9.0 { 0.6 } else { 0.0 }, handbrake: t >= 9.0, ..IDLE };
        game.tick(&push, 1.0 / 60.0);
        fast = fast.max(game.items[i].vel.length());
        t += 1.0 / 60.0;
    }
    let at = game.items[i].pos;
    println!("it stopped at {at} after {t:.0} s, {:.0} m away, never faster than {fast:.1} m/s", at.xz().distance(seat.xz()));
    assert!(game.lid.down, "still going, or never went: {at}");
    assert!(at.y < seat.y - 100.0, "it only got to {at}");
    assert!(fast < 25.0, "nothing that light falls that fast: {fast}");
    assert!(game.gossip.news.iter().any(|n| matches!(n.entry.deed, Deed::LidLanded(_)) && !n.knows.is_empty()), "nobody noticed");
    // It lies there tomorrow too.
    let mut again = crate::new_game();
    again.load(&game.save()).unwrap();
    assert!(again.lid.down && again.items[lid(&again)].pos.distance(at) < 0.01);
}

#[test]
fn the_crag_track_wants_all_four_wheels() {
    let world = crate::shared_island();
    let climbs = |parts: &[&str]| {
        let road = world.roads.iter().find(|r| r.name == "Crag Track").unwrap();
        let path: Vec<Vec2> = road.pts.iter().skip(8).take(14).map(|p| p.xz()).collect();
        let d = path[2] - path[0];
        let mut game = Game::in_world(world.clone(), path[1], d.x.atan2(-d.y));
        game.force_sky(Some(Sky::FAIR));
        game.rig(&parts.iter().map(|k| kit::part(k).unwrap()).collect::<Vec<_>>());
        let mut driver = tango_core::game::Driver::along(path, 3.0);
        for _ in 0..60 * 40 {
            let input = driver.controls(&game.rover);
            game.tick(&input, 1.0 / 60.0);
            if driver.arrived() {
                return true;
            }
        }
        false
    };
    assert!(climbs(&["front-shafts"]), "nothing gets up there at all");
    assert!(!climbs(&[]), "a rover straight from the depot walks up it");
}

/// A long fall is a tumble, and nothing in the air can make it spin faster.
#[test]
fn a_tumble_does_not_wind_itself_up() {
    let mut game = crate::new_game();
    game.rover.pos.y += 400.0;
    game.rover.ang = Vec3::new(50.0, 8.0, 15.0);
    let spin = game.rover.ang.length();
    for _ in 0..60 * 5 {
        game.tick(&IDLE, 1.0 / 60.0);
        assert!(game.rover.ang.length() < spin * 1.6, "{} from {spin}", game.rover.ang.length());
    }
}
