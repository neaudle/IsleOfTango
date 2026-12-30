// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The bridge at Kelp Ford: timber that gets there is built in, and what is
//! built carries people and rovers over the water.

use crate::shared_island as island;
use tango_core::board::{Job, Pinned};
use tango_core::game::events::WorksEvent;
use tango_core::game::{DAY, Driver, Event, Game};
use tango_core::glam::{Quat, Vec2, Vec3, Vec3Swizzles};
use tango_core::island::{self as places, Town};
use tango_core::people::{self, Act, Doing};
use tango_core::rover::Controls;
use tango_core::weather::Sky;
use tango_core::works::{LOADS, SITES};
use tango_core::world::{Look, spans};

const IDLE: Controls = Controls { throttle: 0.0, steer: 0.0, handbrake: true, reach: 0.0, wrist: 0.0 };
const DOWNPOUR: Sky = Sky { cover: 1.0, rain: 1.0, fog: 0.2, wet: 1.0, ..Sky::FAIR };

fn at_hour(hour: f64) -> Game {
    let mut game = Game::in_world(island(), places::START, places::START_HEADING);
    game.force_sky(Some(Sky::FAIR));
    game.clock = 4.0 * DAY + hour * 3600.0;
    people::settle(&mut game.people, &game.errands, &game.world, game.clock);
    game
}

fn run(game: &mut Game, seconds: f32, mut done: impl FnMut(&Game, &[WorksEvent]) -> bool) -> bool {
    let mut seen = Vec::new();
    for _ in 0..(seconds * 60.0) as usize {
        game.tick(&IDLE, 1.0 / 60.0);
        seen.extend(game.events.drain(..).filter_map(|e| if let Event::Works(e) = e { Some(e) } else { None }));
        if done(game, &seen) {
            return true;
        }
    }
    false
}

fn clear(game: &Game, at: Vec2, room: f32) -> bool {
    game.world.obstacles_near(at.x, at.y).all(|o| {
        let q = o.to_local(Vec3::new(at.x, o.centre.y, at.y)).abs();
        q.x > o.half.x + room || q.z > o.half.z + room
    })
}

/// Over the bridge from one end of the road to the other. Whether it got
/// there, and how low and how far off the middle it was on the way.
fn drive_over(game: &mut Game, back: bool) -> (bool, f32, f32) {
    let span = game.world.spans[0].clone();
    let mut way: Vec<Vec2> = [-7.0, 0.0, 6.0, 12.0, 18.0, span.long(), span.long() + 6.0].map(|a| span.at(0.0, a)).to_vec();
    if back {
        way.reverse();
    }
    let along = (way[1] - way[0]).normalize();
    game.place_rover(way[0], along.x.atan2(-along.y));
    let (end, mut driver) = (*way.last().unwrap(), Driver::along(way, 2.0));
    let (mut low, mut off) = (f32::MAX, 0.0f32);
    for _ in 0..60 * 40 {
        let input = driver.controls(&game.rover);
        game.tick(&input, 1.0 / 60.0);
        let q = span.local(game.rover.pos.xz());
        if (1.0..span.long() - 1.0).contains(&q.y) {
            low = low.min(game.rover.pos.y - span.level(q.y));
            off = off.max(q.x.abs());
        }
        if driver.arrived() {
            break;
        }
    }
    (game.rover.pos.xz().distance(end) < 2.0 && !game.rover.tipped() && !game.rover.flooded, low, off)
}

#[test]
fn a_bridge_is_wanted_and_its_timber_is_lying_about() {
    let game = at_hour(10.0);
    assert_eq!(game.works.all.len(), SITES.len());
    for w in &game.works.all {
        let span = &game.world.spans[w.span];
        assert_eq!((span.laid(), span.open()), (0, false));
        let board = game.world.obstacles.iter().position(|o| spans::notice(&game.world, o) == Some(w.span)).expect("a board says what is wanted");
        assert!(game.world.dry(game.world.obstacles[board].centre.x, game.world.obstacles[board].centre.z));
        for load in &w.site().loads {
            let it = &game.items[places::tagged(&game.items, load.tag).unwrap()];
            assert!(game.world.dry(it.pos.x, it.pos.z), "{} is under water", load.tag);
            assert!(clear(&game, it.pos.xz(), 0.65), "{} is in something", load.tag);
        }
        for spot in [w.site().pile, w.site().stand] {
            assert!(game.world.dry(spot.x, spot.y) && clear(&game, spot, 0.4), "{spot}");
        }
        // Clear of the ground it goes over, all the way along the middle.
        for k in 0..=span.long() as usize {
            let p = span.at(0.0, k as f32);
            assert!(span.level(k as f32) > game.world.land_height(p.x, p.y) - 0.02, "{k} m along");
        }
    }
    let (w, k) = game.works.posted().next().unwrap();
    assert_eq!(game.pinned(Job::Timber(w, k)), Some(Pinned::Wanted));
    let town = Town::at(game.works.all[w].site().loads[k].at);
    assert!(game.nails(town).contains(&Job::Timber(w, k)));
    for town in Town::ALL {
        assert!(game.nails(town).len() <= tango_core::board::room(town), "no room on the board in {}", town.name());
    }
}

#[test]
fn timber_that_is_brought_becomes_floor() {
    let mut game = at_hour(9.0);
    let site = game.works.all[0].site();
    let i = places::tagged(&game.items, site.loads[0].tag).unwrap();
    // Brought on the lid and driven up to the end of the road.
    game.place_rover(Vec2::new(2096.0, 2559.9), -1.4);
    run(&mut game, 1.0, |_, _| false);
    game.items[i].pos = game.rover.pos + game.rover.up() * 0.5;
    game.items[i].rot = Quat::from_rotation_y(0.2);
    game.items[i].wake();
    run(&mut game, 1.5, |_, _| false);
    assert!(game.aboard(i), "it rides on the lid");
    let before = game.stores.credit;
    let me = game.road_mender().unwrap();
    let came = run(&mut game, 90.0, |_, seen| seen.contains(&WorksEvent::Stacked(me, 0, true)));
    assert!(came, "{:?} at {}, timber at {}, {:?}", game.people[me].doing, game.people[me].pos, game.items[i].pos, game.tasks[me]);
    assert!(game.stores.credit > before, "it is paid for");
    assert_eq!(game.works.wants(site.loads[0].tag), None);
    assert!(run(&mut game, 60.0, |g, _| g.works.all[0].laid >= 3.0), "{:?} at {} for {:?}", game.people[me].doing, game.people[me].pos, game.tasks[me]);
    // On to the other side of it for the next three, and down on the knees again.
    assert!(run(&mut game, 5.0, |g, _| g.people[me].doing == Doing::At(Act::Mend)), "{:?}", game.people[me].doing);
    assert!(run(&mut game, 160.0, |g, _| g.works.all[0].stacked() < 1e-6), "a load is good for a third: {}", game.works.all[0].laid);
    let laid = game.world.spans[0].laid();
    assert!(laid * 3 >= game.world.spans[0].boards() - 3 && !game.world.spans[0].open(), "{laid}");
    // What there is of it is there to stand on, and the rest is a drop.
    let span = &game.world.spans[0];
    let (on, past) = (span.at(0.0, span.reach() - 0.3), span.at(0.0, span.reach() + 0.3));
    assert!(game.world.height(on.x, on.y) - game.world.height(past.x, past.y) > 0.4);

    // And it is all still so another day.
    let mut again = at_hour(9.0);
    again.load(&game.save()).unwrap();
    assert_eq!(again.world.spans[0].laid(), laid);
    assert_eq!(again.works.all[0].came.map(|c| c.map(|c| c.by_rover)), [Some(true), None, None]);
}

#[test]
fn a_rover_goes_over_dry_in_the_worst_of_the_rain() {
    let mut game = at_hour(12.0);
    let span = game.world.spans[0].clone();
    game.hurry_works(0, LOADS, 1.0);
    assert!(span.open());
    game.force_sky(Some(DOWNPOUR));
    for back in [false, true] {
        let (over, low, off) = drive_over(&mut game, back);
        assert!(over && low > 0.05 && off < spans::HALF, "back {back}: over {over}, lowest {low:.2}, {off:.2} off the middle");
        assert_eq!(game.rover.damp, 0.0, "it never touched the water");
    }
}

#[test]
fn coming_on_wide_gets_over_all_the_same() {
    let mut game = at_hour(12.0);
    game.hurry_works(0, LOADS, 1.0);
    let span = game.world.spans[0].clone();
    // Nothing at either mouth of it to catch a wheel on, right across.
    for (end, out) in [(0.0, -1.0), (span.long(), 1.0)] {
        for across in [-1.3, -0.9, -0.5, 0.0, 0.5, 0.9, 1.3] {
            let height = |k: i32| {
                let p = span.at(across, end + out * k as f32 * 0.05);
                game.world.height(p.x, p.y)
            };
            for k in -8..40 {
                let step = (height(k + 1) - height(k)).abs();
                assert!(step < 0.05, "a step of {step:.2} m, {across} across and {:.2} out from {end}", k as f32 * 0.05);
            }
        }
    }
    // Along one edge timber or the other, with wheels up on it; and across
    // the verge from where the timber is set down, with nobody steering.
    let mut starts: Vec<(Vec2, Vec2, bool)> = Vec::new();
    for side in [-0.95, -0.7, 0.0, 0.7, 0.95] {
        starts.push((span.at(side, -5.0), span.at(side, 5.0), true));
        starts.push((span.at(side, span.long() + 5.0), span.at(side, span.long() - 5.0), true));
    }
    starts.push((Vec2::new(2088.5, 2556.4), Vec2::new(2087.52, 2556.59), false));
    let mut failed = Vec::new();
    for (from, to, steered) in starts {
        let way = (to - from).normalize();
        game.place_rover(from, way.x.atan2(-way.y));
        let mut driver = Driver::along(vec![from, from + way * 5.0, to], 3.0);
        let mut on = false;
        for _ in 0..60 * 12 {
            let straight = Controls { throttle: 0.4, handbrake: false, ..IDLE };
            let input = if steered { driver.controls(&game.rover) } else { straight };
            game.tick(&input, 1.0 / 60.0);
            let q = span.local(game.rover.pos.xz());
            // What comes of it further on is up to whoever is driving.
            on = (4.0..span.long() - 4.0).contains(&q.y) && q.x.abs() < spans::HALF;
            if on || game.rover.tipped() {
                break;
            }
        }
        if !on {
            failed.push((span.local(from), span.local(game.rover.pos.xz()), game.rover.tipped()));
        }
    }
    assert!(failed.is_empty(), "from, to, tipped: {failed:?}");
}

#[test]
fn nothing_under_the_floor_comes_up_through_it() {
    let mut game = at_hour(12.0);
    game.hurry_works(0, LOADS, 1.0);
    let span = game.world.spans[0].clone();
    // Up the burn from the ford, into the side of it.
    let from = span.at(-3.2, 9.0);
    let way = (span.at(0.0, 9.0) - from).normalize();
    game.place_rover(from, way.x.atan2(-way.y));
    for _ in 0..60 * 6 {
        game.tick(&Controls { throttle: 1.0, handbrake: false, ..IDLE }, 1.0 / 60.0);
        let q = span.local(game.rover.pos.xz());
        assert!(game.rover.pos.y < span.level(q.y) + 0.5 && game.rover.vel.length() < 5.0, "thrown to {} at {:.1} m/s", game.rover.pos, game.rover.vel.length());
        assert!(q.x < 0.0, "through to the other side");
    }
}

#[test]
fn everybody_takes_the_bridge_once_there_is_one() {
    let mut game = at_hour(12.0);
    let (east, west) = (Vec2::new(2122.0, 2561.8), Vec2::new(2020.0, 2577.0));
    let over = |game: &Game| {
        let span = &game.world.spans[0];
        let way = game.world.route(east, west);
        way.windows(2).any(|w| (0..=20).any(|k| span.crosses(w[0].lerp(w[1], k as f32 / 20.0), -0.5)))
    };
    assert!(!over(&game), "there is nothing to go over");
    game.hurry_works(0, LOADS, 0.9);
    assert!(!over(&game), "nor half of nothing");
    game.hurry_works(0, LOADS, 1.0);
    assert!(over(&game));
    // Somebody on foot keeps on the boards, on their way home from the pass.
    let far = Vec2::new(2036.0, 2572.5);
    let me = game.road_mender().unwrap();
    let p = &mut game.people[me];
    p.pos = far.extend(0.0).xzy();
    p.doing = Doing::Walking;
    let span = game.world.spans[0].clone();
    let mut on = false;
    let home = run(&mut game, 90.0, |g, _| {
        let p = &g.people[me];
        assert!(g.world.dry(p.pos.x, p.pos.z), "in the water at {}", p.pos);
        on |= span.local(p.at()).y > 10.0 && span.crosses(p.at(), 0.0);
        p.at().x > 2084.0
    });
    assert!(home && on, "over the bridge, not round by the ford: {on}, {}", game.people[me].pos);
}

#[test]
fn neighbours_build_it_in_the_end() {
    let mut game = at_hour(8.0);
    let me = game.road_mender().unwrap();
    game.clock += 3.5 * DAY;
    assert!(run(&mut game, 3.0, |_, seen| seen.contains(&WorksEvent::Stacked(me, 0, false))), "nobody sent any");
    assert_eq!(game.works.all[0].came.iter().flatten().count(), 1, "one at a time");
}

#[test]
fn the_board_can_be_read() {
    let mut game = at_hour(12.0);
    let k = game.world.obstacles.iter().position(|o| o.look == Look::Works).unwrap();
    let card = tango_core::inspect::card(&game, tango_core::inspect::Subject::Fixture(k));
    assert!(card.now.iter().any(|l| l.contains("Stavewick")), "{:?}", card.now);
    game.hurry_works(0, LOADS, 1.0);
    let card = tango_core::inspect::card(&game, tango_core::inspect::Subject::Fixture(k));
    assert!(card.now[0].starts_with("Open"), "{:?}", card.now);
}
