// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The river (`world/river.rs`) and the way up beside it (`island/spill.rs`).

use tango_core::cargo::{Item, ItemKind};
use tango_core::chompy::{Task, would_balk};
use tango_core::game::{Driver, Game};
use tango_core::glam::{Vec2, Vec3Swizzles};
use tango_core::island::{START, spill};
use tango_core::rover::Controls;
use tango_core::weather::Sky;
use tango_core::world::World;
use tango_core::world::river::{SPATE, SPILLS};

const DRY: Sky = Sky::FAIR;
const WET: Sky = Sky { cover: 1.0, rain: 0.9, fog: 0.2, wet: 1.0, wind: Vec2::new(3.5, -1.5) };

#[test]
fn a_river_runs_downhill_between_banks_that_hold_it_even_in_spate() {
    for world in [crate::shared_island().apart(), World::new(7)] {
        world.set_risen(SPATE);
        let river = &world.river;
        assert!(river.streams().all(|s| river.reaches[s].windows(2).all(|w| w[1].at.y <= w[0].at.y)), "it runs uphill");
        assert!(river.pipes().count() > 0 && river.pipes().all(|(from, to)| to.y < from.y), "or uphill in a pipe");
        let mut bad = Vec::new();
        for (r, way) in river.reaches.iter().zip(&river.across).filter(|(r, _)| r.at.y > 1.5) {
            let middle = world.ground(r.at.x, r.at.z);
            if middle.water.is_none() {
                bad.push(format!("dry at {:.0}", r.at));
            }
            for side in [-1.0, 1.0] {
                let p = r.at.xz() + way.perp() * side * (r.half + SPILLS - 0.1);
                let level = world.water_level(p.x, p.y);
                // Where it leaves a lake it has water on either side of it.
                if world.height(p.x, p.y) < level && !world.lakes.iter().any(|l| l.holds(p)) {
                    bad.push(format!("over its bank by {:.2} at {p:.0}", level - world.height(p.x, p.y)));
                }
            }
        }
        assert!(bad.is_empty(), "{} places: {bad:#?}", bad.len());
    }
}

/// Up a track, and whether the rover got to the end of it.
fn up(road: &str, from: Vec2, sky: Sky, parts: &[ItemKind]) -> (bool, Game) {
    let world = crate::shared_island();
    let road = world.roads.iter().find(|r| r.name == road).unwrap();
    let mut way: Vec<Vec2> = road.pts.iter().map(|p| p.xz()).collect();
    let first = (0..way.len()).min_by(|&a, &b| way[a].distance(from).total_cmp(&way[b].distance(from))).unwrap();
    way.drain(..first);
    let to = way[1] - way[0];
    let mut game = Game::in_world(world, way[0], to.x.atan2(-to.y));
    game.force_sky(Some(sky));
    for kind in parts {
        let i = game.item_of(*kind).unwrap();
        game.fit(i);
    }
    let end = way[way.len() - 1];
    let mut driver = Driver::along(way, 4.0);
    for _ in 0..60 * 75 {
        let input = driver.controls(&game.rover);
        game.tick(&input, 1.0 / 60.0);
        if driver.arrived() {
            break;
        }
    }
    (game.rover.pos.xz().distance(end) < 3.0, game)
}

const TALL: [ItemKind; 2] = [ItemKind::BushTyres, ItemKind::LongSprings];

#[test]
fn any_rover_gets_to_the_pool_when_it_is_dry_and_only_a_tall_one_after_rain() {
    let from = Vec2::new(2160.0, 2430.0);
    let go = |sky, parts: &[ItemKind]| up(spill::SPILL_TRACK, from, sky, parts);
    let (there, game) = go(DRY, &[]);
    assert!(there, "dry: stopped at {}", game.rover.pos);
    let (there, game) = go(WET, &[]);
    assert!(!there && game.rover.pos.y < 36.0, "in spate it should be washed down, and is at {}", game.rover.pos);
    let (there, game) = go(WET, &TALL);
    assert!(there, "tall, in spate: stopped at {}", game.rover.pos);
}

/// The other side of the lip is why anybody would want longer springs.
#[test]
fn the_ford_over_the_falls_takes_a_low_rover_over_them_and_lets_a_tall_one_by() {
    let from = Vec2::new(2210.0, 2154.0);
    let (there, game) = up(spill::SHELF_TRACK, from, DRY, &[]);
    assert!(!there && game.rover.pos.y < 80.0, "it should be in the pool, and is at {}", game.rover.pos);
    let (there, game) = up(spill::SHELF_TRACK, from, DRY, &TALL);
    assert!(there, "tall: stopped at {}", game.rover.pos);
}

/// The duck is in the bath, and whoever drives in after it can have it.
#[test]
fn chompy_gets_the_duck_out_of_the_warm() {
    let (there, mut game) = up(spill::SHELF_TRACK, Vec2::new(2210.0, 2154.0), DRY, &TALL);
    assert!(there, "stopped at {}", game.rover.pos);
    let duck = game.item_of(ItemKind::Duck).unwrap();
    let still = Controls { handbrake: true, ..Default::default() };
    // On into the water, to just short of it.
    let mut driver = Driver::along(vec![game.rover.pos.xz(), game.items[duck].pos.xz()], 1.5);
    for _ in 0..60 * 10 {
        if game.rover.pos.xz().distance(game.items[duck].pos.xz()) < 0.95 {
            break;
        }
        let input = driver.controls(&game.rover);
        game.tick(&input, 1.0 / 60.0);
    }
    for _ in 0..120 {
        game.tick(&still, 1.0 / 60.0);
    }
    assert!(!game.rover.swimming(), "it stands on the bottom: {:.2} afloat at {:.2}, {:.2} m of water", game.rover.afloat, game.rover.pos, game.world.water_level(game.rover.pos.x, game.rover.pos.z) - game.world.height(game.rover.pos.x, game.rover.pos.z));
    assert_eq!(would_balk(&game.arm, &game.world, &game.rover, &game.items, duck), None, "duck at {}, rover at {}", game.items[duck].pos, game.rover.pos);
    game.arm.chompy.start(Task::Fetch(duck));
    for _ in 0..180 {
        game.tick(&still, 1.0 / 60.0);
    }
    assert!(game.arm.held.is_some_and(|h| h.item == duck), "{:?}", game.arm.chompy);
}

/// Whether a rover set down in the water comes out along `way`.
fn out(way: &[(f32, f32)], sky: Sky, parts: &[ItemKind]) -> (bool, Game) {
    let way: Vec<Vec2> = way.iter().map(|&p| p.into()).collect();
    let (to, end) = (way[1] - way[0], way[way.len() - 1]);
    let mut game = Game::in_world(crate::shared_island(), way[0], to.x.atan2(-to.y));
    game.force_sky(Some(sky));
    for kind in parts {
        let i = game.item_of(*kind).unwrap();
        game.fit(i);
    }
    let mut driver = Driver::along(way, 4.0);
    for _ in 0..60 * 75 {
        let input = driver.controls(&game.rover);
        game.tick(&input, 1.0 / 60.0);
        if driver.arrived() {
            break;
        }
    }
    (game.rover.pos.xz().distance(end) < 3.0 && !game.rover.swimming(), game)
}

/// Being swept over the falls is a laugh as long as it is not the end of the drive.
#[test]
fn a_rover_can_always_get_out_again() {
    for sky in [DRY, WET] {
        let (dry, game) = out(&[(2144.0, 2186.0), (2151.0, 2196.4), (2155.0, 2203.0), (2158.0, 2213.0), (2160.0, 2240.0)], sky, &[]);
        assert!(dry, "still in the pool under the falls at {}", game.rover.pos);
    }
    let (dry, game) = out(&[(2146.0, 2133.0), (2151.5, 2135.5), (2159.0, 2138.5), (2168.0, 2135.5)], DRY, &TALL);
    assert!(dry, "still in the Warm at {}", game.rover.pos);
}

#[test]
fn what_falls_in_goes_down_with_the_water() {
    let mut game = Game::in_world(crate::shared_island(), START, 0.0);
    game.force_sky(Some(DRY));
    let from = Vec2::new(2204.0, 2432.0);
    for kind in [ItemKind::Ball, ItemKind::StockSprings, ItemKind::Duck] {
        let mut it = Item::on_ground(kind, &game.world, from.x, from.y, 0.0);
        it.pos.y += 0.5;
        game.items.push(it);
        let i = game.items.len() - 1;
        for _ in 0..60 * 40 {
            game.tick(&Controls::default(), 1.0 / 60.0);
        }
        let gone = game.items[i].pos.xz().distance(from);
        assert!(gone > 25.0 && game.items[i].pos.y < 15.0, "{kind:?} only went {gone:.0} m, to {}", game.items[i].pos);
    }
}

#[test]
fn it_rises_with_rain_on_the_mountain_and_goes_down_again() {
    let mut game = crate::new_game();
    let mut seen = (false, false);
    for _ in 0..24 * 14 {
        game.clock += 3600.0;
        game.look_up();
        let up = game.world.risen();
        assert!((0.0..=SPATE).contains(&up));
        seen = (seen.0 || up < 0.02, seen.1 || up > SPATE * 0.8);
    }
    assert_eq!(seen, (true, true), "in a fortnight it is both low and in spate");
}

/// The ford after rain, where the wheels have nothing to say in the matter.
#[test]
fn he_holds_on_to_the_bottom_in_a_spate() {
    let drifts = |hauls: bool| {
        let mut game = Game::in_world(crate::shared_island(), spill::FORD, 0.0);
        game.force_sky(Some(WET));
        game.tick(&Controls::default(), 0.1);
        game.place_rover(spill::FORD, 0.0);
        let from = game.rover.pos.xz();
        let down = game.world.current(from.x, from.y).with_y(0.0).normalize();
        for _ in 0..60 * 4 {
            if hauls {
                game.haul(-down, true);
            }
            game.tick(&Controls::default(), 1.0 / 60.0);
        }
        (game.rover.pos.xz() - from).dot(down.xz())
    };
    let (let_go, held) = (drifts(false), drifts(true));
    println!("{let_go:.2} m down by itself, {held:.2} holding on");
    assert!(let_go > 1.5 && held < let_go * 0.6, "{let_go} m down by itself, {held} holding on");
}
