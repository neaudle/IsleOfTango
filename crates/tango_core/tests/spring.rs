// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Kettle Spring: a rover gets the slab out of the runnel, the water comes
//! down, the pool warms and people get into it; and all of that backwards.

use std::sync::{Arc, OnceLock};
use tango_core::game::{Driver, Game};
use tango_core::glam::{Vec2, Vec3, Vec3Swizzles};
use tango_core::ledger::Deed;
use tango_core::people::{self, heading_to};
use tango_core::rover::Controls;
use tango_core::weather::Sky;
use tango_core::world::World;
use tango_core::{island, spring};

fn world() -> Arc<World> {
    static WORLD: OnceLock<Arc<World>> = OnceLock::new();
    WORLD.get_or_init(|| Arc::new(World::new(42))).clone()
}

/// A game on a dry day with the rover below the gap, looking up through it.
fn below_the_gap() -> Game {
    let ground = world().spring.clone().unwrap();
    let mut game = Game::in_world(world(), ground.plan.gap + ground.down() * 2.6, heading_to(-ground.down()));
    game.force_sky(Some(Sky::FAIR));
    game.bot = None;
    game
}

fn run(game: &mut Game, input: Controls, seconds: f32) {
    for _ in 0..(seconds * 60.0) as usize {
        game.tick(&input, 1.0 / 60.0);
    }
}

fn slab(game: &Game) -> usize {
    island::tagged(&game.items, spring::STONE).unwrap()
}

/// Take the slab right away, however a player might have done it.
fn clear(game: &mut Game) {
    let i = slab(game);
    game.items[i].pos += Vec3::new(9.0, 0.5, 0.0);
    game.items[i].wake();
}

#[test]
fn it_starts_out_dry_below_the_slab_and_wet_above_it() {
    let mut game = below_the_gap();
    run(&mut game, Controls::default(), 3.0);
    let ground = game.world.spring.clone().unwrap();
    assert!(game.spring.choked);
    assert!(!ground.warm());
    let on = |along: f32| ground.plan.gap + ground.down() * along;
    assert!(game.world.ground(on(-3.0).x, on(-3.0).y).water.is_some(), "above");
    assert!(game.world.ground(on(3.0).x, on(3.0).y).water.is_none(), "below");
    // The runnel only ever goes down, and the pool holds water.
    assert!(ground.runnel.windows(2).chain(ground.runoff.windows(2)).all(|w| w[1].y <= w[0].y));
    let pool = game.world.ground(ground.plan.pool.x, ground.plan.pool.y);
    assert!((0.8..1.1).contains(&(pool.water.unwrap() - pool.height)), "{pool:?}");
}

#[test]
fn a_rover_can_shove_the_slab_out_and_gets_the_credit() {
    let mut game = below_the_gap();
    run(&mut game, Controls::default(), 1.0);
    for _ in 0..25 {
        run(&mut game, Controls { throttle: 0.7, ..Default::default() }, 1.0);
        if !game.spring.choked {
            break;
        }
    }
    let at = game.items[slab(&game)].pos.xz();
    assert!(!game.spring.choked, "slab {} rover {}", at - island::SPRING.gap, game.rover.pos.xz() - island::SPRING.gap);
    assert!(!game.rover.tipped() && !game.rover.flooded);
    assert_eq!(game.ledger.count(|d| matches!(d, Deed::SpringFreed)), 1);
}

#[test]
fn the_pool_warms_sanna_gets_in_and_a_cold_one_sends_her_out() {
    let mut game = below_the_gap();
    let ground = game.world.spring.clone().unwrap();
    game.place_rover(ground.plan.pool + Vec2::new(12.0, 6.0), -1.0);
    run(&mut game, Controls::default(), 0.5);
    clear(&mut game);
    run(&mut game, Controls::default(), 5.0);
    assert!(!ground.warm() && ground.wet().1 > ground.wet().0, "it takes a while");
    run(&mut game, Controls::default(), 85.0);
    assert!(ground.warm());
    let sanna = &game.people[island::SANNA];
    assert!(sanna.soaking(), "{:?} at {}", sanna.doing, sanna.at() - ground.plan.pool);
    // Sat on the ledge with head and shoulders out of the water.
    assert!((0.2..0.5).contains(&(sanna.face_at().y - ground.level)) && sanna.pos.y < ground.level - 0.6, "{} in {}", sanna.pos, ground.level);
    // The same thing after a save.
    let mut again = below_the_gap();
    again.load(&game.save()).unwrap();
    assert_eq!(again.spring.choked, game.spring.choked);
    assert!(again.world.spring.as_ref().unwrap().warm());

    // Put it back, and they get out by themselves on dry ground.
    let i = slab(&game);
    let gap = ground.plan.gap;
    game.items[i].pos = Vec3::new(gap.x, ground.gap_bed() + 0.14, gap.y);
    game.items[i].vel = Vec3::ZERO;
    run(&mut game, Controls::default(), 1.0);
    assert!(game.spring.choked);
    run(&mut game, Controls::default(), 120.0);
    assert!(!ground.warm());
    assert!(game.people.iter().all(|p| !p.bathing()), "somebody is sat in cold water");
    for p in game.people.iter().filter(|p| p.outdoors() && p.at().distance(ground.plan.pool) < 20.0) {
        assert!(game.world.dry(p.at().x, p.at().y), "{} is stood in it", p.name);
    }
}

/// A warm pool from three in the afternoon, and only the people moving.
#[test]
fn by_evening_there_is_company_and_everybody_gets_home() {
    let mut game = below_the_gap();
    let ground = game.world.spring.clone().unwrap();
    game.place_rover(Vec2::new(2300.0, 2500.0), 0.0);
    game.clock = 86_400.0 * 4.0 + 15.0 * 3600.0;
    ground.set((ground.gap_at(), 99.0), 1.0);
    people::settle(&mut game.people, &game.errands, &game.world, game.clock);
    let (dt, mut most, mut bathed) = (1.0 / 20.0, 0, std::collections::BTreeSet::new());
    let until = |game: &mut Game, hour: f64, seen: &mut dyn FnMut(&Game)| {
        while game.clock < 86_400.0 * 4.0 + hour * 3600.0 {
            game.clock += dt as f64 * 30.0;
            let around = people::Around {
                words: &[],
                world: &game.world,
                rover: &mut game.rover,
                arm: &mut game.arm,
                items: &mut game.items,
                clock: game.clock,
                over: 0.0,
                shown: None,
                gesture: None,
                bot: None,
                bot_over: 0.0,
                chores: &[],
                owed: &[],
                tasks: &[],
                sore: &[],
                bogged: 0.0,
                sights: &[],
                towing: None,
                found: &[],
            };
            people::step(&mut game.people, &mut game.errands, around, dt, &mut Vec::new());
            seen(game);
        }
    };
    until(&mut game, 19.5, &mut |game| {
        most = most.max(game.people.iter().filter(|p| p.soaking()).count());
        bathed.extend(game.people.iter().filter(|p| p.bathing()).map(|p| p.name));
    });
    assert!(most >= 4, "only {most} at once, of {bathed:?}");
    until(&mut game, 23.9, &mut |_| {});
    for p in game.people.iter().filter(|p| bathed.contains(p.name)) {
        assert!(!p.outdoors(), "{} is still {:?} at {}", p.name, p.doing, p.at());
    }
}

#[test]
fn the_track_goes_all_the_way_up() {
    let start = world().roads.iter().find(|r| r.name == island::SPRING_TRACK).unwrap().pts[0].xz();
    let mut game = Game::in_world(world(), start, 0.4);
    game.force_sky(Some(Sky::FAIR));
    game.bot = None;
    let mut driver = Driver::to(&game.world, &game.rover, Vec2::new(2404.0, 2302.0), 3.5);
    let mut spent = 0.0;
    while !driver.arrived() && spent < 200.0 {
        let input = driver.controls(&game.rover);
        run(&mut game, input, 1.0 / 60.0);
        spent += 1.0 / 60.0;
    }
    let off = game.rover.pos.xz() - Vec2::new(2404.0, 2302.0);
    assert!(driver.arrived() && !game.rover.tipped(), "{off} away after {spent} s");
    assert!(game.found[game.world.places.iter().position(|p| p.name == island::KETTLE_SPRING).unwrap()].is_some());
}
