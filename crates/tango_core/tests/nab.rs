// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Over the Gut to the Nab, on as much bridge as there is, and across the
//! water from it (`island/nab.rs`).

use crate::new_game;
use tango_core::cargo::{Item, ItemKind};
use tango_core::chompy::Task;
use tango_core::game::{Driver, Game, save};
use tango_core::glam::{Vec2, Vec3Swizzles};
use tango_core::island::{nab, tagged};
use tango_core::rover::Controls;
use tango_core::rover::parts::Slot;

const FRAME: f32 = 1.0 / 60.0;

fn at_the_bridge(laid: &[usize], parts: &[&str]) -> Game {
    let mut game = new_game();
    for tag in parts {
        let i = tagged(&game.items, tag).unwrap();
        game.fit(i);
    }
    let boards: Vec<usize> = (0..game.items.len()).filter(|&i| game.items[i].kind == ItemKind::Plank && !game.items[i].carried).collect();
    let work = game.works.iter().position(|w| w.wants == ItemKind::Plank).unwrap();
    for (&k, i) in laid.iter().zip(boards) {
        let put = game.works[work].places[k];
        game.items[i].stand(put.at, put.lie);
        game.items[i].carried = true;
    }
    game.place_rover(Vec2::new(3093.5, 2870.0), 0.0);
    game
}

#[test]
fn the_floats_can_launch_and_come_back_up_the_beach_at_either_tide() {
    let high = tango_core::tide::high(0);
    for clock in [high, high - tango_core::tide::TURN / 2.0] {
        let mut game = at_the_bridge(&[], &["float-a", "float-b"]);
        game.clock = clock;
        let hat = tagged(&game.items, "hard-hat").unwrap();
        game.fit(hat);
        let brae = game.world.roads.iter().find(|r| r.name == "Button Brae").unwrap();
        let mut path: Vec<_> = brae.pts.iter().map(|p| p.xz()).collect();
        let slip = *path.last().unwrap();
        let rock = game.world.places[game.world.place_named(nab::BUTTON).unwrap()].pos;
        let out = (rock - slip).normalize();
        let home = path.iter().rev().copied().collect::<Vec<_>>();
        // Turn in open water, then come back between the poles.
        for (along, across) in [(30.0, 0.0), (37.0, 3.0), (40.0, 0.0), (37.0, -3.0), (30.0, 0.0)] {
            path.push(slip + out * along + out.perp() * across);
        }
        path.extend(home);
        let way = path[1] - path[0];
        game.place_rover(path[0], way.x.atan2(-way.y));
        let mut driver = Driver::along(path, 4.5);
        let mut afloat = false;
        for _ in 0..80 * 60 {
            let input = driver.controls(&game.rover);
            game.tick(&input, FRAME);
            afloat |= game.rover.afloat > 0.2;
            assert!(!game.rover.tipped() && !game.rover.swimming(), "at {}", game.rover.pos);
            if driver.arrived() {
                break;
            }
        }
        assert!(game.items[hat].fitted.is_some());
        assert!(afloat, "never left the shore");
        assert!(driver.arrived(), "stuck at {}", game.rover.pos);
    }
}

fn track(game: &Game) -> Vec<Vec2> {
    let road = |name: &str| game.world.roads.iter().find(|r| r.name == name).unwrap().pts.iter().map(|p| p.xz()).collect::<Vec<_>>();
    let (mut near, far) = (road("Bay Road"), road("Nab Track"));
    near.truncate(18);
    near.reverse();
    near.into_iter().chain(far).collect()
}

/// Whether it is on the other side after going at the bridge this fast.
fn over(laid: &[usize], parts: &[&str], pace: f32) -> bool {
    let mut game = at_the_bridge(laid, parts);
    let way = track(&game);
    let first = way[0];
    game.place_rover(first, (way[1] - first).x.atan2(-(way[1] - first).y));
    let mut driver = Driver::along(way, pace);
    for _ in 0..90 * 60 {
        let input = driver.controls(&game.rover);
        game.tick(&input, FRAME);
        if driver.arrived() || game.rover.pos.y < 6.0 {
            break;
        }
    }
    driver.arrived()
}

/// Over the hole with nothing in it, on a pair of spring legs let go of this far short of it, m.
fn leapt(pace: f32, short: f32) -> bool {
    let mut game = at_the_bridge(&[], &["leg-a", "leg-b"]);
    let way = track(&game);
    let first = way[0];
    game.place_rover(first, (way[1] - first).x.atan2(-(way[1] - first).y));
    let hole = game.works.iter().find(|w| w.wants == ItemKind::Plank).unwrap().places[0].at.xz();
    let mut driver = Driver::along(way, pace);
    for _ in 0..90 * 60 {
        let to = game.rover.pos.xz().distance(hole) - short;
        let input = Controls { jets: (0.0..9.0).contains(&to) && game.rover.pos.z < hole.y, ..driver.controls(&game.rover) };
        game.tick(&input, FRAME);
        if driver.arrived() || game.rover.pos.y < 6.0 || game.rover.tipped() {
            break;
        }
    }
    driver.arrived()
}

/// There is more room for a mistake the faster it goes, and none at the very edge.
#[test]
fn a_pair_of_spring_legs_goes_over_the_hole() {
    std::thread::scope(|s| {
        for (pace, short, gets_there) in [(4.0, 1.2, true), (4.0, 3.0, false), (8.0, 1.2, true), (8.0, 3.0, true), (8.0, 0.4, false)] {
            s.spawn(move || assert_eq!(leapt(pace, short), gets_there, "{pace} m/s, let go {short} m short"));
        }
    });
}

const ALL: [usize; 9] = [0, 1, 2, 3, 4, 5, 6, 7, 8];

/// Nobody is told how many it takes. It is up to the wheels.
#[test]
fn a_whole_bridge_is_an_easy_drive_and_a_hole_is_a_hole() {
    std::thread::scope(|s| {
        for (laid, pace, gets_there) in [(&ALL[..], 5.0, true), (&ALL[..], 9.0, true), (&[][..], 5.0, false), (&[][..], 12.5, false), (&ALL[..4], 4.0, false), (&ALL[..6], 9.0, true)] {
            s.spawn(move || assert_eq!(over(laid, &[], pace), gets_there, "{} boards at {pace} m/s", laid.len()));
        }
        // The floats are fetched from the far side, and have to fit between the rails.
        for pace in [5.0, 9.0] {
            s.spawn(move || assert!(over(&ALL, &["float-a", "float-b"], pace), "with the floats on at {pace} m/s"));
        }
    });
}

#[test]
fn a_mended_bridge_is_still_mended_when_the_island_is_opened_again() {
    let mut game = at_the_bridge(&ALL, &[]);
    game.tick(&Controls::default(), 0.2);
    let put = game.works.iter().find(|w| w.wants == ItemKind::Plank).unwrap().places[4];
    let solid = |game: &Game| game.world.solids_near(put.at.x, put.at.z).any(|o| o.to_local(put.at).abs().cmple(o.half + 0.001).all() && o.half.x > 0.6);
    assert!(solid(&game) && !solid(&new_game()));
    let again = super::save::resume(&save::snapshot(&game).unwrap()).unwrap();
    assert!(solid(&again));
}

/// From the beach by the bridge up on to the Button: how long it takes, and
/// what is still on its head.
fn to_the_button(parts: &[&str]) -> (f32, bool, bool) {
    let mut game = at_the_bridge(&[], parts);
    let hat = tagged(&game.items, "hard-hat").unwrap();
    game.fit(hat);
    let rock = game.world.places[game.world.place_named(nab::BUTTON).unwrap()].pos;
    let shore = Vec2::new(3062.0, 2944.0);
    game.place_rover(shore, (rock - shore).x.atan2(-(rock - shore).y));
    let mut driver = Driver::along(vec![shore, rock + (shore - rock).normalize() * 10.0], 5.0);
    let (mut t, mut worked) = (0.0, true);
    while t < 240.0 && !driver.arrived() {
        let input = driver.controls(&game.rover);
        game.tick(&input, FRAME);
        t += FRAME;
        worked &= !game.rover.swimming() && !game.rover.tipped();
    }
    (t, game.items[hat].fitted.is_some(), worked)
}

#[test]
fn floats_go_out_to_the_button_dry_and_a_bare_rover_does_not() {
    let (bare, floats) = std::thread::scope(|s| {
        let bare = s.spawn(|| to_the_button(&[]));
        (to_the_button(&["float-a", "float-b"]), bare.join().unwrap())
    });
    let (floats, bare) = (bare, floats);
    println!("floats {floats:?}, bare {bare:?}");
    assert!(floats.0 < 90.0 && floats.1 && floats.2, "{floats:?}");
    assert!(bare.0 > 2.0 * floats.0 && !bare.1, "{bare:?}");
}

/// Off the edge is a swim and a drive, not the end of anything.
#[test]
fn whoever_goes_through_the_hole_can_drive_out_of_the_gut() {
    let mut game = at_the_bridge(&[], &[]);
    let hole = game.works.iter().find(|w| w.wants == ItemKind::Plank).unwrap().centre;
    game.place_rover(hole, 0.0);
    let mut driver = Driver::along(vec![hole, Vec2::new(3088.0, 2945.0), Vec2::new(3094.0, 2920.0)], 5.0);
    // Up against a leg of the bridge it backs off, as anybody would.
    let (mut stuck, mut back) = (0, 0);
    for _ in 0..120 * 60 {
        let mut input = driver.controls(&game.rover);
        stuck = if game.rover.vel.length() < 0.15 { stuck + 1 } else { 0 };
        if stuck > 60 {
            (stuck, back) = (0, 90);
        }
        if back > 0 {
            back -= 1;
            input.throttle = -1.0;
        }
        game.tick(&input, FRAME);
        if driver.arrived() {
            return;
        }
    }
    panic!("still in it, at {}", game.rover.pos);
}

/// Down the middle of the bridge at a steady pace, by somebody minding the wheel.
fn along_the_deck(from: Vec2, way: Vec2) -> Driver {
    Driver::along((0..12).map(|k| from + way * (k as f32 * 5.0)).collect(), 5.0)
}

/// It is not to catch on anything while whoever drives it brings it straight.
#[test]
fn a_crooked_way_on_to_the_bridge_can_be_steered_straight() {
    for (side, off) in [(0.0, 3.0f32), (0.0, -3.0), (0.5, -4.0), (-0.5, 4.0), (0.6, 4.0), (-0.6, -4.0)] {
        let mut game = at_the_bridge(&ALL, &[]);
        let bridge = nab::Bridge::of(&game.world).unwrap();
        let from = bridge.at(0.0, 0.0, 0.0).xz();
        let way = bridge.at(1.0, 0.0, 0.0).xz() - from;
        game.place_rover(bridge.at(-5.0, side, 0.0).xz(), way.x.atan2(-way.y) + off.to_radians());
        let mut driver = along_the_deck(from, way);
        for _ in 0..15 * 60 {
            let input = driver.controls(&game.rover);
            game.tick(&input, FRAME);
        }
        let along = (game.rover.pos.xz() - from).dot(way);
        assert!(along > 40.0, "{side} m to one side and {off} degrees off, it got {along} m");
    }
}

/// Boards are what is carried here, and they are wider than the rover.
#[test]
fn a_board_in_its_mouth_catches_on_nothing() {
    for (side, off) in [(0.0, 0.0f32), (0.36, -1.0), (-0.36, 1.0)] {
        let mut game = at_the_bridge(&ALL, &[]);
        let bridge = nab::Bridge::of(&game.world).unwrap();
        let from = bridge.at(0.0, 0.0, 0.0).xz();
        let way = bridge.at(1.0, 0.0, 0.0).xz() - from;
        game.place_rover(bridge.at(-4.0, side, 0.0).xz(), way.x.atan2(-way.y) + off.to_radians());
        let board = tagged(&game.items, "board-u").unwrap();
        let at = game.rover.pos.xz() + game.rover.forward().xz() * 0.9;
        let lies = Item::on_ground(ItemKind::Plank, &game.world, at.x, at.y, game.rover.heading() + 1.5);
        game.items[board].stand(lies.pos, lies.rot);
        game.arm.chompy.start(Task::Fetch(board));
        for _ in 0..3 * 60 {
            game.tick(&Controls::default(), FRAME);
        }
        assert_eq!(game.arm.chompy.task, Task::Carry);
        let mut driver = along_the_deck(from, way);
        for _ in 0..14 * 60 {
            let input = driver.controls(&game.rover);
            game.tick(&input, FRAME);
        }
        let along = (game.rover.pos.xz() - from).dot(way);
        assert!(along > 40.0, "{side} m to one side, it got {along} m");
        assert!(game.aboard(board), "knocked out of its mouth");
    }
}

#[test]
fn the_captains_cap_can_leave_the_button_at_both_tides() {
    use tango_core::tide;
    for clock in [tide::high(-1), tide::high(-1) + tide::TURN / 2.0] {
        let mut game = at_the_bridge(&[], &["float-a", "float-b"]);
        game.clock = clock;
        let cap = tagged(&game.items, "captains-cap").unwrap();
        let rock = game.items[cap].pos.xz();
        let sea = Vec2::new(3036.0, 3061.0);
        let out = (sea - rock).normalize();
        game.place_rover(rock - out * 0.85, out.x.atan2(-out.y));
        for task in [Task::Fetch(cap), Task::Fit(Slot::Hat)] {
            game.arm.chompy.start(task);
            for _ in 0..120 {
                game.tick(&Controls::default(), FRAME);
            }
        }
        assert!(game.items[cap].fitted.is_some(), "could not collect the cap at {}", game.items[cap].pos);
        let mut driver = Driver::along(vec![rock, sea], 3.0);
        for _ in 0..30 * 60 {
            let input = driver.controls(&game.rover);
            game.tick(&input, FRAME);
            assert!(game.items[cap].fitted.is_some(), "lost the cap at {} tide {}", game.rover.pos, game.world.tide());
            if driver.arrived() {
                break;
            }
        }
        assert!(driver.arrived(), "stuck at {} tide {}", game.rover.pos, game.world.tide());
    }
}
